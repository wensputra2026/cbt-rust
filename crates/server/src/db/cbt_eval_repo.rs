use crate::db::auth_repo::get_active_period;
use crate::db::cbt_bank_repo::get_jadwal_payload;
use crate::db::cbt_exam_repo::compute_objective_scores;
use crate::db::cbt_setup_repo::{list_cbt_ruang, list_cbt_sesi};
use crate::db::master_repo::list_kelas_active;
use crate::db::{get_i32, get_i64, get_opt_i32, get_str};
use crate::error::{AppError, AppResult};
use cbt_shared::auth::UserRole;
use cbt_shared::cbt_eval::{
    AnalisisSummary, AntiCheatMonitorPayload, AntiCheatMonitorRow, CbtAnalisisPayload,
    CbtNilaiPayload, CbtRekapPayload, CbtStatusPayload, CetakPayload, ItemAnalysisRow,
    KartuPesertaRow, KopAbsensiData, KopBeritaData, KopKartuData, KoreksiSiswaPayload,
    KoreksiSoalDetail, NilaiSiswaRow, OpsiDistribusi, RekapJadwalRow, RekapSiswaRow,
    SaveKoreksiRequest, StatusActionRequest, StatusPesertaRow,
};
use cbt_shared::legacy_codec::{extract_kelas_ids, parse_json_or_php_serialized};
use chrono::Local;
use serde_json::{json, Value};
use sqlx::{MySql, MySqlPool, QueryBuilder};
use std::collections::HashMap;

async fn resolve_guru_id_eval(
    pool: &MySqlPool,
    user_id: u32,
    username: &str,
) -> AppResult<Option<i32>> {
    let row = sqlx::query("SELECT id_guru FROM master_guru WHERE id_user = ? OR username = ? LIMIT 1")
        .bind(user_id as i32)
        .bind(username)
        .fetch_optional(pool)
        .await?;
    Ok(row.map(|r| get_i32(&r, "id_guru")))
}

/// Pastikan Guru hanya mengakses jadwal/rekap miliknya sendiri (menutup CRIT-03).
async fn ensure_jadwal_access(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_jadwal: i32,
) -> AppResult<()> {
    if role == UserRole::Admin {
        return Ok(());
    }
    let Some(gid) = resolve_guru_id_eval(pool, user_id, username).await? else {
        return Err(AppError::Forbidden(
            "Akun guru tidak terhubung ke profil master_guru.".into(),
        ));
    };
    let row = sqlx::query(
        "SELECT b.bank_guru_id
         FROM cbt_jadwal j
         INNER JOIN cbt_bank_soal b ON b.id_bank = j.id_bank
         WHERE j.id_jadwal = ? LIMIT 1",
    )
    .bind(id_jadwal)
    .fetch_optional(pool)
    .await?;
    if let Some(r) = row {
        if get_opt_i32(&r, "bank_guru_id") == Some(gid) {
            return Ok(());
        }
        return Err(AppError::Forbidden(
            "Anda tidak memiliki hak mengakses jadwal ujian milik guru lain.".into(),
        ));
    }
    let rec = sqlx::query("SELECT id_guru FROM cbt_rekap_jadwal WHERE id_jadwal = ? LIMIT 1")
        .bind(id_jadwal)
        .fetch_optional(pool)
        .await?;
    if let Some(r) = rec {
        if get_opt_i32(&r, "id_guru") == Some(gid) {
            return Ok(());
        }
        return Err(AppError::Forbidden(
            "Anda tidak memiliki hak mengakses arsip rekap milik guru lain.".into(),
        ));
    }
    Err(AppError::NotFound("Jadwal ujian tidak ditemukan.".into()))
}

fn parse_jawaban_queue(raw: &str) -> Vec<Value> {
    parse_json_or_php_serialized(raw)
        .and_then(|v| v.as_array().cloned())
        .or_else(|| serde_json::from_str::<Vec<Value>>(raw).ok())
        .unwrap_or_default()
}

/// 2-step covering index PK lookup pada `cbt_siswa` (0.36 MB index vs 173.6 MB full table scan -> ~1000x lebih cepat!).
async fn fetch_cbt_siswa_pks_for_jadwal(pool: &MySqlPool, id_jadwal: i32) -> AppResult<Vec<i32>> {
    let rows = sqlx::query(
        "SELECT id_cbt_siswa FROM cbt_siswa FORCE INDEX (id_siswa_id_jadwal_id_bank) WHERE id_jadwal = ?",
    )
    .bind(id_jadwal)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|r| get_i32(&r, "id_cbt_siswa")).collect())
}

/// 2-step covering index PK lookup pada `cbt_rekap_siswa` (0.09 MB index vs 70.5 MB full table scan).
async fn fetch_rekap_siswa_pks_for_jadwal(pool: &MySqlPool, id_jadwal: i32) -> AppResult<Vec<i32>> {
    let rows = sqlx::query(
        "SELECT id_rekap_siswa FROM cbt_rekap_siswa FORCE INDEX (id_siswa_id_jadwal_id_bank) WHERE id_jadwal = ?",
    )
    .bind(id_jadwal)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|r| get_i32(&r, "id_rekap_siswa")).collect())
}

fn parse_f64_json(val: Option<&Value>) -> f64 {
    match val {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(s)) => s.trim().replace(',', ".").parse::<f64>().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn count_answered_items(jw_raw: &str) -> (usize, usize) {
    let arr: Vec<Value> = parse_json_or_php_serialized(jw_raw)
        .and_then(|v| v.as_array().cloned())
        .or_else(|| serde_json::from_str::<Vec<Value>>(jw_raw).ok())
        .unwrap_or_default();
    let total = arr.len();
    let answered = arr
        .iter()
        .filter(|it| {
            let js = it.get("jawaban_siswa");
            match js {
                Some(Value::String(s)) => !s.trim().is_empty(),
                Some(Value::Array(a)) => !a.is_empty(),
                Some(Value::Object(_)) => true,
                _ => false,
            }
        })
        .count();
    (answered, total)
}

fn parse_pelanggaran_counts(raw: &str) -> (i32, i32, i32, String) {
    let obj = parse_json_or_php_serialized(raw)
        .or_else(|| serde_json::from_str::<Value>(raw).ok())
        .unwrap_or_else(|| json!({}));
    let r = obj.get("ringan").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
    let s = obj.get("sedang").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
    let b = obj.get("berat").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
    let last_event = obj
        .get("events")
        .and_then(|v| v.as_array())
        .and_then(|a| a.last())
        .and_then(|ev| {
            let t = ev.get("time").and_then(|v| v.as_str()).unwrap_or("");
            let d = ev.get("detail").and_then(|v| v.as_str()).unwrap_or("");
            (!d.is_empty()).then(|| format!("{t} — {d}"))
        })
        .unwrap_or_else(|| "-".into());
    (r, s, b, last_event)
}

// === 1. STATUS PESERTA & MONITORING ANTI-CHEAT (`Cbtstatus`) ===

pub async fn get_status_payload(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_jadwal: Option<i32>,
    id_ruang: Option<i32>,
    id_sesi: Option<i32>,
    id_kelas: Option<i32>,
) -> AppResult<CbtStatusPayload> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;

    let jp = get_jadwal_payload(pool, role, user_id, username).await?;
    let kelas_list = list_kelas_active(pool).await?;
    let ruang_list = list_cbt_ruang(pool).await?;
    let sesi_list = list_cbt_sesi(pool).await?;

    let ac_row: Option<(i8,)> = sqlx::query_as("SELECT anti_cheat_active FROM setting LIMIT 1")
        .fetch_optional(pool)
        .await?;
    let anti_cheat_global = ac_row.map(|x| x.0 != 0).unwrap_or(true);

    let mut rows = Vec::new();
    if let Some(jid) = id_jadwal.filter(|&x| x > 0) {
        ensure_jadwal_access(pool, role, user_id, username, jid).await?;
        let bank_row = sqlx::query(
            "SELECT b.bank_kelas
             FROM cbt_jadwal j
             INNER JOIN cbt_bank_soal b ON b.id_bank = j.id_bank
             WHERE j.id_jadwal = ? LIMIT 1",
        )
        .bind(jid)
        .fetch_optional(pool)
        .await?;

        let bank_kelas_ids = bank_row
            .map(|r| extract_kelas_ids(&get_str(&r, "bank_kelas")))
            .unwrap_or_default();

        let rf = id_ruang.unwrap_or(0);
        let sf = id_sesi.unwrap_or(0);
        let kf = id_kelas.unwrap_or(0);

        let stu_rows = sqlx::query(
            "SELECT s.id_siswa, s.nis, s.nama, ks.id_kelas, COALESCE(mk.nama_kelas,'-') AS nama_kelas,
                    COALESCE(np.nomor_peserta, '-') AS nomor_peserta,
                    COALESCE(ss.ruang_id, 0) AS ruang_id, COALESCE(r.nama_ruang, '-') AS nama_ruang,
                    COALESCE(ss.sesi_id, 0) AS sesi_id, COALESCE(se.nama_sesi, '-') AS nama_sesi,
                    cs.id_cbt_siswa, COALESCE(cs.status, 0) AS status,
                    COALESCE(cs.mulai, '') AS mulai, COALESCE(cs.selesai, '') AS selesai,
                    COALESCE(cs.lama_ujian, '00:00:00') AS lama_ujian,
                    COALESCE(cs.reset_izin, 0) AS reset_izin, COALESCE(cs.reset_waktu, 0) AS reset_waktu,
                    COALESCE(cs.jawaban, '[]') AS jawaban, COALESCE(cs.pelanggaran, '{}') AS pelanggaran
             FROM kelas_siswa ks
             INNER JOIN master_siswa s ON s.id_siswa = ks.id_siswa
             INNER JOIN buku_induk bi ON bi.id_siswa = s.id_siswa AND bi.status = 1
             INNER JOIN master_kelas mk ON mk.id_kelas = ks.id_kelas
             LEFT JOIN cbt_nomor_peserta np ON np.id_siswa = s.id_siswa AND np.id_tp = ks.id_tp AND np.id_smt = ks.id_smt
             LEFT JOIN cbt_sesi_siswa ss ON ss.siswa_id = s.id_siswa AND ss.tp_id = ks.id_tp AND ss.smt_id = ks.id_smt
             LEFT JOIN cbt_ruang r ON r.id_ruang = ss.ruang_id
             LEFT JOIN cbt_sesi se ON se.id_sesi = ss.sesi_id
             LEFT JOIN cbt_siswa cs ON cs.id_siswa = s.id_siswa AND cs.id_jadwal = ?
             WHERE ks.id_tp = ? AND ks.id_smt = ?
               AND (? = 0 OR ks.id_kelas = ?)
               AND (? = 0 OR ss.ruang_id = ?)
               AND (? = 0 OR ss.sesi_id = ?)
             ORDER BY mk.nama_kelas ASC, s.nama ASC",
        )
        .bind(jid)
        .bind(period.id_tp)
        .bind(period.id_smt)
        .bind(kf)
        .bind(kf)
        .bind(rf)
        .bind(rf)
        .bind(sf)
        .bind(sf)
        .fetch_all(pool)
        .await?;

        for sr in stu_rows {
            let kls_id = get_i32(&sr, "id_kelas");
            if !bank_kelas_ids.is_empty() && !bank_kelas_ids.contains(&kls_id) {
                continue;
            }
            let (terjawab, total_soal) = count_answered_items(&get_str(&sr, "jawaban"));
            let (pr, ps, pb, _) = parse_pelanggaran_counts(&get_str(&sr, "pelanggaran"));

            rows.push(StatusPesertaRow {
                id_cbt_siswa: get_opt_i32(&sr, "id_cbt_siswa"),
                id_siswa: get_i32(&sr, "id_siswa"),
                nis: get_str(&sr, "nis"),
                nama: get_str(&sr, "nama"),
                nama_kelas: get_str(&sr, "nama_kelas"),
                nomor_peserta: get_str(&sr, "nomor_peserta"),
                nama_ruang: get_str(&sr, "nama_ruang"),
                nama_sesi: get_str(&sr, "nama_sesi"),
                status: get_i32(&sr, "status"),
                mulai: get_str(&sr, "mulai"),
                selesai: get_str(&sr, "selesai"),
                lama_ujian: get_str(&sr, "lama_ujian"),
                reset_izin: get_i32(&sr, "reset_izin"),
                reset_waktu: get_i32(&sr, "reset_waktu"),
                terjawab,
                total_soal,
                pelanggaran_ringan: pr,
                pelanggaran_sedang: ps,
                pelanggaran_berat: pb,
            });
        }
    }

    Ok(CbtStatusPayload {
        jadwal_list: jp.jadwals,
        kelas_list,
        ruang_list,
        sesi_list,
        anti_cheat_global,
        rows,
    })
}

pub async fn apply_status_action(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    req: &StatusActionRequest,
) -> AppResult<u64> {
    if req.id_siswa_ids.is_empty() {
        return Err(AppError::BadRequest("Pilih minimal satu peserta.".into()));
    }
    ensure_jadwal_access(pool, role, user_id, username, req.id_jadwal).await?;
    let mut tx = pool.begin().await?;
    let mut affected = 0u64;
    let now_str = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();

    for &sid in &req.id_siswa_ids {
        match req.action.as_str() {
            "reset_izin" => {
                let res = sqlx::query(
                    "UPDATE cbt_siswa SET reset_izin = 1 WHERE id_jadwal = ? AND id_siswa = ?",
                )
                .bind(req.id_jadwal)
                .bind(sid)
                .execute(&mut *tx)
                .await?;
                affected += res.rows_affected();
            }
            "reset_waktu_0" => {
                let res = sqlx::query(
                    "UPDATE cbt_siswa SET reset_waktu = 1, lama_ujian = '00:00:00' WHERE id_jadwal = ? AND id_siswa = ?",
                )
                .bind(req.id_jadwal)
                .bind(sid)
                .execute(&mut *tx)
                .await?;
                affected += res.rows_affected();
            }
            "reset_waktu_resume" => {
                let res = sqlx::query(
                    "UPDATE cbt_siswa SET reset_waktu = 2 WHERE id_jadwal = ? AND id_siswa = ?",
                )
                .bind(req.id_jadwal)
                .bind(sid)
                .execute(&mut *tx)
                .await?;
                affected += res.rows_affected();
            }
            "paksa_selesai" => {
                let row = sqlx::query(
                    "SELECT cs.id_cbt_siswa, cs.jawaban,
                            b.tampil_pg, b.bobot_pg, b.tampil_kompleks, b.bobot_kompleks,
                            b.tampil_jodohkan, b.bobot_jodohkan, b.tampil_isian, b.bobot_isian,
                            b.tampil_esai, b.bobot_esai
                     FROM cbt_siswa cs
                     INNER JOIN cbt_bank_soal b ON b.id_bank = cs.id_bank
                     WHERE cs.id_jadwal = ? AND cs.id_siswa = ? LIMIT 1",
                )
                .bind(req.id_jadwal)
                .bind(sid)
                .fetch_optional(&mut *tx)
                .await?;

                if let Some(r) = row {
                    let pk = get_i32(&r, "id_cbt_siswa");
                    let queue = parse_jawaban_queue(&get_str(&r, "jawaban"));
                    let (_, _, _, ni) = compute_objective_scores(
                        &queue,
                        [
                            get_i32(&r, "tampil_pg"),
                            get_i32(&r, "tampil_kompleks"),
                            get_i32(&r, "tampil_jodohkan"),
                            get_i32(&r, "tampil_isian"),
                            get_i32(&r, "tampil_esai"),
                        ],
                        [
                            get_i32(&r, "bobot_pg"),
                            get_i32(&r, "bobot_kompleks"),
                            get_i32(&r, "bobot_jodohkan"),
                            get_i32(&r, "bobot_isian"),
                            get_i32(&r, "bobot_esai"),
                        ],
                    );
                    let res = sqlx::query(
                        "UPDATE cbt_siswa SET status = 2, selesai = ?, nilai_input = ? WHERE id_cbt_siswa = ?",
                    )
                    .bind(&now_str)
                    .bind(serde_json::to_string(&ni).unwrap_or_else(|_| "{}".into()))
                    .bind(pk)
                    .execute(&mut *tx)
                    .await?;
                    affected += res.rows_affected();
                }
            }
            "hapus_ujian" => {
                sqlx::query("DELETE FROM log_ujian WHERE id_jadwal = ? AND id_siswa = ?")
                    .bind(req.id_jadwal)
                    .bind(sid)
                    .execute(&mut *tx)
                    .await?;
                let res = sqlx::query("DELETE FROM cbt_siswa WHERE id_jadwal = ? AND id_siswa = ?")
                    .bind(req.id_jadwal)
                    .bind(sid)
                    .execute(&mut *tx)
                    .await?;
                affected += res.rows_affected();
            }
            _ => return Err(AppError::BadRequest("Aksi status tidak dikenal.".into())),
        }
    }

    tx.commit().await?;
    Ok(affected)
}

pub async fn get_anticheat_monitor(
    pool: &MySqlPool,
    scope: &str,
) -> AppResult<AntiCheatMonitorPayload> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;

    let ac_row: Option<(i8,)> = sqlx::query_as("SELECT anti_cheat_active FROM setting LIMIT 1")
        .fetch_optional(pool)
        .await?;
    let anti_cheat_global = ac_row.map(|x| x.0 != 0).unwrap_or(true);

    let today = Local::now().format("%Y-%m-%d").to_string();
    let only_today = scope == "today";

    let raw_rows = sqlx::query(
        "SELECT cs.id_cbt_siswa, cs.id_siswa, cs.id_jadwal, cs.status,
                COALESCE(cs.mulai, '') AS mulai, COALESCE(cs.pelanggaran, '{}') AS pelanggaran,
                s.nis, s.nama, COALESCE(mk.nama_kelas, '-') AS nama_kelas,
                b.bank_kode, COALESCE(m.nama_mapel, '-') AS nama_mapel,
                COALESCE(r.nama_ruang, '-') AS nama_ruang, COALESCE(se.nama_sesi, '-') AS nama_sesi
         FROM cbt_siswa cs
         INNER JOIN cbt_jadwal j ON j.id_jadwal = cs.id_jadwal
         INNER JOIN cbt_bank_soal b ON b.id_bank = j.id_bank
         INNER JOIN master_siswa s ON s.id_siswa = cs.id_siswa
         LEFT JOIN master_mapel m ON m.id_mapel = b.bank_mapel_id
         LEFT JOIN kelas_siswa ks ON ks.id_siswa = s.id_siswa AND ks.id_tp = ? AND ks.id_smt = ?
         LEFT JOIN master_kelas mk ON mk.id_kelas = ks.id_kelas
         LEFT JOIN cbt_sesi_siswa ss ON ss.siswa_id = s.id_siswa AND ss.tp_id = ? AND ss.smt_id = ?
         LEFT JOIN cbt_ruang r ON r.id_ruang = ss.ruang_id
         LEFT JOIN cbt_sesi se ON se.id_sesi = ss.sesi_id
         WHERE j.id_tp = ? AND j.id_smt = ?
           AND (? = 0 OR (j.tgl_mulai <= ? AND j.tgl_selesai >= ?))
           AND cs.pelanggaran IS NOT NULL AND cs.pelanggaran != '' AND cs.pelanggaran != '{}'
         ORDER BY cs.id_cbt_siswa DESC
         LIMIT 200",
    )
    .bind(period.id_tp)
    .bind(period.id_smt)
    .bind(period.id_tp)
    .bind(period.id_smt)
    .bind(period.id_tp.to_string())
    .bind(period.id_smt.to_string())
    .bind(if only_today { 1i32 } else { 0i32 })
    .bind(&today)
    .bind(&today)
    .fetch_all(pool)
    .await?;

    let mut rows = Vec::new();
    for r in raw_rows {
        let (pr, ps, pb, last_event) = parse_pelanggaran_counts(&get_str(&r, "pelanggaran"));
        let total = pr + ps + pb;
        if total == 0 {
            continue;
        }
        rows.push(AntiCheatMonitorRow {
            id_cbt_siswa: get_i32(&r, "id_cbt_siswa"),
            id_siswa: get_i32(&r, "id_siswa"),
            id_jadwal: get_i32(&r, "id_jadwal"),
            nis: get_str(&r, "nis"),
            nama: get_str(&r, "nama"),
            nama_kelas: get_str(&r, "nama_kelas"),
            bank_kode: get_str(&r, "bank_kode"),
            nama_mapel: get_str(&r, "nama_mapel"),
            nama_ruang: get_str(&r, "nama_ruang"),
            nama_sesi: get_str(&r, "nama_sesi"),
            status: get_i32(&r, "status"),
            mulai: get_str(&r, "mulai"),
            ringan: pr,
            sedang: ps,
            berat: pb,
            total_pelanggaran: total,
            last_event,
        });
    }

    Ok(AntiCheatMonitorPayload {
        anti_cheat_global,
        rows,
    })
}

pub async fn toggle_anticheat_global(pool: &MySqlPool, active: bool) -> AppResult<()> {
    sqlx::query("UPDATE setting SET anti_cheat_active = ?")
        .bind(if active { 1i8 } else { 0i8 })
        .execute(pool)
        .await?;
    Ok(())
}

// === 2. HASIL UJIAN & KOREKSI (`Cbtnilai`) ===

fn extract_nilai_row(
    r: &sqlx::mysql::MySqlRow,
    tampil: [i32; 5],
    bobots: [i32; 5],
) -> NilaiSiswaRow {
    let ni_raw = get_str(r, "nilai_input");
    let ni_obj = parse_json_or_php_serialized(&ni_raw)
        .or_else(|| serde_json::from_str::<Value>(&ni_raw).ok());

    let queue: Vec<Value> = parse_json_or_php_serialized(&get_str(r, "jawaban"))
        .and_then(|v| v.as_array().cloned())
        .or_else(|| serde_json::from_str::<Vec<Value>>(&get_str(r, "jawaban")).ok())
        .unwrap_or_default();

    let (auto_total, auto_pg_benar, _, auto_ni) = compute_objective_scores(&queue, tampil, bobots);

    let obj = ni_obj
        .as_ref()
        .filter(|v| v.is_object() && v.get("skor_total").is_some())
        .unwrap_or(&auto_ni);

    let dikoreksi = obj.get("dikoreksi").and_then(|v| v.as_str()) == Some("1")
        || obj.get("dikoreksi").and_then(|v| v.as_i64()) == Some(1);
    let pg_benar = obj
        .get("pg_benar")
        .and_then(|v| v.as_i64())
        .map(|n| n as i32)
        .unwrap_or(auto_pg_benar);
    let pg_nilai = parse_f64_json(obj.get("pg_nilai"));
    let kompleks_nilai = parse_f64_json(obj.get("kompleks_nilai"));
    let jodohkan_nilai = parse_f64_json(obj.get("jodohkan_nilai"));
    let isian_nilai = parse_f64_json(obj.get("isian_nilai"));
    let essai_nilai = parse_f64_json(obj.get("essai_nilai"));
    let potongan = parse_f64_json(obj.get("potongan"));
    let skor_asli = obj
        .get("skor_asli")
        .map(|v| parse_f64_json(Some(v)))
        .unwrap_or_else(|| {
            let s = pg_nilai + kompleks_nilai + jodohkan_nilai + isian_nilai + essai_nilai;
            if s > 0.0 { s } else { auto_total }
        });
    let skor_total = obj
        .get("skor_total")
        .map(|v| parse_f64_json(Some(v)))
        .unwrap_or((skor_asli - potongan).max(0.0));

    NilaiSiswaRow {
        id_cbt_siswa: get_i32(r, "id_cbt_siswa"),
        id_siswa: get_i32(r, "id_siswa"),
        nis: get_str(r, "nis"),
        nama: get_str(r, "nama"),
        nama_kelas: get_str(r, "nama_kelas"),
        nomor_peserta: get_str(r, "nomor_peserta"),
        mulai: get_str(r, "mulai"),
        selesai: get_str(r, "selesai"),
        lama_ujian: get_str(r, "lama_ujian"),
        status: get_i32(r, "status"),
        dikoreksi,
        pg_benar,
        pg_nilai,
        kompleks_nilai,
        jodohkan_nilai,
        isian_nilai,
        essai_nilai,
        potongan,
        skor_asli,
        skor_total,
    }
}

pub async fn get_nilai_payload(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_jadwal: Option<i32>,
    id_kelas: Option<i32>,
) -> AppResult<CbtNilaiPayload> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;

    let jp = get_jadwal_payload(pool, role, user_id, username).await?;
    let kelas_list = list_kelas_active(pool).await?;

    let mut rows = Vec::new();
    if let Some(jid) = id_jadwal.filter(|&x| x > 0) {
        ensure_jadwal_access(pool, role, user_id, username, jid).await?;
        let bank_row = sqlx::query(
            "SELECT b.tampil_pg, b.bobot_pg, b.tampil_kompleks, b.bobot_kompleks,
                    b.tampil_jodohkan, b.bobot_jodohkan, b.tampil_isian, b.bobot_isian,
                    b.tampil_esai, b.bobot_esai
             FROM cbt_jadwal j INNER JOIN cbt_bank_soal b ON b.id_bank = j.id_bank
             WHERE j.id_jadwal = ? LIMIT 1",
        )
        .bind(jid)
        .fetch_optional(pool)
        .await?;

        if let Some(br) = bank_row {
            let tampil = [
                get_i32(&br, "tampil_pg"),
                get_i32(&br, "tampil_kompleks"),
                get_i32(&br, "tampil_jodohkan"),
                get_i32(&br, "tampil_isian"),
                get_i32(&br, "tampil_esai"),
            ];
            let bobots = [
                get_i32(&br, "bobot_pg"),
                get_i32(&br, "bobot_kompleks"),
                get_i32(&br, "bobot_jodohkan"),
                get_i32(&br, "bobot_isian"),
                get_i32(&br, "bobot_esai"),
            ];
            let kf = id_kelas.unwrap_or(0);
            let pks = fetch_cbt_siswa_pks_for_jadwal(pool, jid).await?;
            if !pks.is_empty() {
                let mut qb: QueryBuilder<MySql> = QueryBuilder::new(
                    "SELECT cs.id_cbt_siswa, cs.id_siswa, cs.jawaban, cs.nilai_input, cs.status,
                            COALESCE(cs.mulai, '') AS mulai, COALESCE(cs.selesai, '') AS selesai,
                            COALESCE(cs.lama_ujian, '00:00:00') AS lama_ujian,
                            s.nis, s.nama, COALESCE(mk.nama_kelas, '-') AS nama_kelas,
                            COALESCE(np.nomor_peserta, '-') AS nomor_peserta
                     FROM cbt_siswa cs
                     INNER JOIN master_siswa s ON s.id_siswa = cs.id_siswa
                     LEFT JOIN kelas_siswa ks ON ks.id_siswa = s.id_siswa AND ks.id_tp = ",
                );
                qb.push_bind(period.id_tp);
                qb.push(" AND ks.id_smt = ");
                qb.push_bind(period.id_smt);
                qb.push(
                    " LEFT JOIN master_kelas mk ON mk.id_kelas = ks.id_kelas
                      LEFT JOIN cbt_nomor_peserta np ON np.id_siswa = s.id_siswa AND np.id_tp = ",
                );
                qb.push_bind(period.id_tp);
                qb.push(" AND np.id_smt = ");
                qb.push_bind(period.id_smt);
                qb.push(" WHERE cs.id_cbt_siswa IN (");
                {
                    let mut sep = qb.separated(", ");
                    for pk in &pks {
                        sep.push_bind(*pk);
                    }
                }
                qb.push(") AND (");
                qb.push_bind(kf);
                qb.push(" = 0 OR ks.id_kelas = ");
                qb.push_bind(kf);
                qb.push(") ORDER BY mk.nama_kelas ASC, s.nama ASC");

                let cs_rows = qb.build().fetch_all(pool).await?;
                for r in &cs_rows {
                    rows.push(extract_nilai_row(r, tampil, bobots));
                }
            }
        }
    }

    Ok(CbtNilaiPayload {
        jadwal_list: jp.jadwals,
        kelas_list,
        rows,
    })
}

pub async fn get_koreksi_siswa(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_cbt_siswa: i32,
) -> AppResult<KoreksiSiswaPayload> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;

    let r = sqlx::query(
        "SELECT cs.*, s.nis, s.nama, COALESCE(mk.nama_kelas, '-') AS nama_kelas,
                COALESCE(np.nomor_peserta, '-') AS nomor_peserta,
                b.bank_guru_id, b.tampil_pg, b.bobot_pg, b.tampil_kompleks, b.bobot_kompleks,
                b.tampil_jodohkan, b.bobot_jodohkan, b.tampil_isian, b.bobot_isian,
                b.tampil_esai, b.bobot_esai
         FROM cbt_siswa cs
         INNER JOIN master_siswa s ON s.id_siswa = cs.id_siswa
         INNER JOIN cbt_bank_soal b ON b.id_bank = cs.id_bank
         LEFT JOIN kelas_siswa ks ON ks.id_siswa = s.id_siswa AND ks.id_tp = ? AND ks.id_smt = ?
         LEFT JOIN master_kelas mk ON mk.id_kelas = ks.id_kelas
         LEFT JOIN cbt_nomor_peserta np ON np.id_siswa = s.id_siswa AND np.id_tp = ? AND np.id_smt = ?
         WHERE cs.id_cbt_siswa = ? LIMIT 1",
    )
    .bind(period.id_tp)
    .bind(period.id_smt)
    .bind(period.id_tp)
    .bind(period.id_smt)
    .bind(id_cbt_siswa)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Data pengerjaan siswa tidak ditemukan.".into()))?;

    if role == UserRole::Guru {
        let Some(gid) = resolve_guru_id_eval(pool, user_id, username).await? else {
            return Err(AppError::Forbidden(
                "Akun guru tidak terhubung ke profil master_guru.".into(),
            ));
        };
        if get_opt_i32(&r, "bank_guru_id") != Some(gid) {
            return Err(AppError::Forbidden(
                "Anda tidak memiliki hak membuka koreksi pengerjaan milik guru lain.".into(),
            ));
        }
    }

    let tampil = [
        get_i32(&r, "tampil_pg"),
        get_i32(&r, "tampil_kompleks"),
        get_i32(&r, "tampil_jodohkan"),
        get_i32(&r, "tampil_isian"),
        get_i32(&r, "tampil_esai"),
    ];
    let bobots = [
        get_i32(&r, "bobot_pg"),
        get_i32(&r, "bobot_kompleks"),
        get_i32(&r, "bobot_jodohkan"),
        get_i32(&r, "bobot_isian"),
        get_i32(&r, "bobot_esai"),
    ];
    let summary = extract_nilai_row(&r, tampil, bobots);

    let id_bank = get_i32(&r, "id_bank");
    let soals = sqlx::query(
        "SELECT s.id_soal, s.jenis, COALESCE(s.nomor_soal, 0) AS nomor_soal, COALESCE(s.soal, '') AS soal,
                m.id_tp_kurmer, tp.kode_tp, m.rubrik_penilaian
         FROM cbt_soal s
         LEFT JOIN cbt_soal_kurmer_meta m ON m.id_soal = s.id_soal
         LEFT JOIN kurmer_tujuan_pembelajaran tp ON tp.id_tp_kurmer = m.id_tp_kurmer
         WHERE s.bank_id = ? AND s.tampilkan = 1
         ORDER BY s.jenis ASC, s.nomor_soal ASC",
    )
    .bind(id_bank)
    .fetch_all(pool)
    .await?;

    let queue: Vec<Value> = parse_json_or_php_serialized(&get_str(&r, "jawaban"))
        .and_then(|v| v.as_array().cloned())
        .or_else(|| serde_json::from_str::<Vec<Value>>(&get_str(&r, "jawaban")).ok())
        .unwrap_or_default();

    let meta_map = crate::db::kurmer_repo::load_soal_meta_map(pool, id_bank)
        .await
        .unwrap_or_default();
    let (_, _, _, _, itemized) =
        crate::db::cbt_exam_repo::compute_itemized_scores(&queue, tampil, bobots, &meta_map);
    let item_auto_map: HashMap<i32, &crate::db::cbt_exam_repo::ItemizedScoreRow> =
        itemized.iter().map(|it| (it.id_soal, it)).collect();

    let det_rows = sqlx::query(
        "SELECT id_soal, CAST(skor_maksimal AS DOUBLE) AS skor_maksimal,
                CAST(skor_final AS DOUBLE) AS skor_final,
                is_ai_graded, CAST(ai_score AS DOUBLE) AS ai_score, ai_feedback,
                CAST(ai_confidence AS DOUBLE) AS ai_confidence, ai_model,
                needs_teacher_review, is_manual_override, teacher_feedback
         FROM cbt_jawaban_koreksi_detail
         WHERE id_cbt_siswa = ?",
    )
    .bind(id_cbt_siswa)
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    let mut det_map = HashMap::new();
    for dr in det_rows {
        det_map.insert(get_i32(&dr, "id_soal"), dr);
    }

    let mut qmap: HashMap<i32, Value> = HashMap::new();
    for item in queue {
        if let Some(sid) = item
            .get("id_soal")
            .and_then(|v| v.as_str().and_then(|s| s.parse::<i32>().ok()).or_else(|| v.as_i64().map(|n| n as i32)))
        {
            qmap.insert(sid, item);
        }
    }

    let mut items = Vec::new();
    for sr in soals {
        let sid = get_i32(&sr, "id_soal");
        let jns = get_i32(&sr, "jenis");
        let it = qmap.get(&sid);
        let auto_row = item_auto_map.get(&sid).copied();
        let det = det_map.get(&sid);

        let point_maks = det
            .map(|d| crate::db::get_f64(d, "skor_maksimal"))
            .filter(|&v| v > 0.0)
            .or_else(|| auto_row.map(|a| a.skor_maksimal))
            .or_else(|| it.and_then(|v| v.get("point_soal")).and_then(|v| v.as_f64()))
            .unwrap_or(0.0);

        let skor_diperoleh = det
            .map(|d| crate::db::get_f64(d, "skor_final"))
            .unwrap_or_else(|| auto_row.map(|a| a.skor_otomatis).unwrap_or(0.0));

        let kunci_text = it
            .and_then(|v| v.get("jawaban_benar"))
            .map(|v| match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            })
            .unwrap_or_default();

        let jawaban_siswa_text = it
            .and_then(|v| v.get("jawaban_siswa"))
            .map(|v| match v {
                Value::String(s) => s.clone(),
                Value::Null => "-".into(),
                other => other.to_string(),
            })
            .unwrap_or_else(|| "-".into());

        let benar = if point_maks > 0.0 {
            skor_diperoleh >= point_maks - 0.01
        } else {
            auto_row.map(|a| a.benar).unwrap_or(false)
        };

        items.push(KoreksiSoalDetail {
            id_soal: sid,
            nomor_soal: get_i32(&sr, "nomor_soal"),
            jenis: jns,
            soal_html: get_str(&sr, "soal"),
            kunci_text,
            jawaban_siswa_text,
            benar,
            point_maks,
            skor_diperoleh,
            id_tp_kurmer: get_opt_i32(&sr, "id_tp_kurmer"),
            kode_tp: crate::db::get_opt_str(&sr, "kode_tp"),
            rubrik_penilaian: crate::db::get_opt_str(&sr, "rubrik_penilaian"),
            is_ai_graded: det.map(|d| get_i32(d, "is_ai_graded") == 1).unwrap_or(false),
            ai_score: det.and_then(|d| crate::db::get_opt_f64(d, "ai_score")),
            ai_feedback: det.and_then(|d| crate::db::get_opt_str(d, "ai_feedback")),
            ai_confidence: det.and_then(|d| crate::db::get_opt_f64(d, "ai_confidence")),
            ai_model: det.and_then(|d| crate::db::get_opt_str(d, "ai_model")),
            needs_teacher_review: det.map(|d| get_i32(d, "needs_teacher_review") == 1).unwrap_or(false),
            is_manual_override: det.map(|d| get_i32(d, "is_manual_override") == 1).unwrap_or(false),
            teacher_feedback: det.and_then(|d| crate::db::get_opt_str(d, "teacher_feedback")),
        });
    }

    Ok(KoreksiSiswaPayload {
        id_cbt_siswa,
        id_jadwal: get_i32(&r, "id_jadwal"),
        id_siswa: summary.id_siswa,
        nis: summary.nis,
        nama_siswa: summary.nama,
        nama_kelas: summary.nama_kelas,
        dikoreksi: summary.dikoreksi,
        pg_nilai: summary.pg_nilai,
        kompleks_nilai: summary.kompleks_nilai,
        jodohkan_nilai: summary.jodohkan_nilai,
        isian_nilai: summary.isian_nilai,
        essai_nilai: summary.essai_nilai,
        potongan: summary.potongan,
        skor_total: summary.skor_total,
        items,
    })
}

pub async fn save_koreksi(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    req: &SaveKoreksiRequest,
) -> AppResult<f64> {
    let guru_id_opt = if role == UserRole::Guru {
        let Some(gid) = resolve_guru_id_eval(pool, user_id, username).await? else {
            return Err(AppError::Forbidden(
                "Akun guru tidak terhubung ke profil master_guru.".into(),
            ));
        };
        Some(gid)
    } else {
        None
    };

    let mut tx = pool.begin().await?;
    let r = sqlx::query(
        "SELECT cs.*, b.bank_guru_id, b.tampil_pg, b.bobot_pg, b.tampil_kompleks, b.bobot_kompleks,
                b.tampil_jodohkan, b.bobot_jodohkan, b.tampil_isian, b.bobot_isian,
                b.tampil_esai, b.bobot_esai
         FROM cbt_siswa cs
         INNER JOIN cbt_bank_soal b ON b.id_bank = cs.id_bank
         WHERE cs.id_cbt_siswa = ? LIMIT 1 FOR UPDATE",
    )
    .bind(req.id_cbt_siswa)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("Data pengerjaan siswa tidak ditemukan.".into()))?;

    if let Some(gid) = guru_id_opt {
        if get_opt_i32(&r, "bank_guru_id") != Some(gid) {
            return Err(AppError::Forbidden(
                "Anda tidak memiliki hak mengoreksi pengerjaan milik guru lain.".into(),
            ));
        }
    }

    let queue = parse_jawaban_queue(&get_str(&r, "jawaban"));
    let (_, pg_benar, _, mut ni) = compute_objective_scores(
        &queue,
        [
            get_i32(&r, "tampil_pg"),
            get_i32(&r, "tampil_kompleks"),
            get_i32(&r, "tampil_jodohkan"),
            get_i32(&r, "tampil_isian"),
            get_i32(&r, "tampil_esai"),
        ],
        [
            get_i32(&r, "bobot_pg"),
            get_i32(&r, "bobot_kompleks"),
            get_i32(&r, "bobot_jodohkan"),
            get_i32(&r, "bobot_isian"),
            get_i32(&r, "bobot_esai"),
        ],
    );

    let sanitize_score = |v: f64| if v.is_finite() { v.max(0.0) } else { 0.0 };
    let pg_nilai = sanitize_score(parse_f64_json(ni.get("pg_nilai")));
    let kom_nilai = sanitize_score(
        req.kompleks_nilai
            .unwrap_or_else(|| parse_f64_json(ni.get("kompleks_nilai"))),
    );
    let jod_nilai = sanitize_score(
        req.jodohkan_nilai
            .unwrap_or_else(|| parse_f64_json(ni.get("jodohkan_nilai"))),
    );
    let isi_nilai = sanitize_score(req.isian_nilai);
    let ess_nilai = sanitize_score(req.essai_nilai);
    let potongan = sanitize_score(req.potongan.unwrap_or(0.0));

    let skor_asli = ((pg_nilai + kom_nilai + jod_nilai + isi_nilai + ess_nilai) * 100.0).round() / 100.0;
    let skor_total = ((skor_asli - potongan).max(0.0) * 100.0).round() / 100.0;

    ni["dikoreksi"] = json!(if req.tandai_dikoreksi { "1" } else { "0" });
    ni["pg_benar"] = json!(pg_benar);
    ni["kompleks_nilai"] = json!(format!("{kom_nilai:.2}"));
    ni["jodohkan_nilai"] = json!(format!("{jod_nilai:.2}"));
    ni["isian_nilai"] = json!(format!("{isi_nilai:.2}"));
    ni["essai_nilai"] = json!(format!("{ess_nilai:.2}"));
    ni["potongan"] = json!(format!("{potongan:.2}"));
    ni["skor_asli"] = json!(skor_asli);
    ni["skor_total"] = json!(skor_total);

    sqlx::query("UPDATE cbt_siswa SET nilai_input = ? WHERE id_cbt_siswa = ?")
        .bind(serde_json::to_string(&ni).unwrap_or_else(|_| "{}".into()))
        .bind(req.id_cbt_siswa)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    Ok(skor_total)
}

// === 3. ANALISIS BUTIR SOAL PSIKOMETRIK (`Cbtanalisis`) ===

fn pearson_correlation(x: &[f64], y: &[f64]) -> f64 {
    let n = x.len().min(y.len());
    if n < 2 {
        return 0.0;
    }
    let mx = x[..n].iter().sum::<f64>() / n as f64;
    let my = y[..n].iter().sum::<f64>() / n as f64;
    let mut num = 0.0;
    let mut dx2 = 0.0;
    let mut dy2 = 0.0;
    for i in 0..n {
        let dx = x[i] - mx;
        let dy = y[i] - my;
        num += dx * dy;
        dx2 += dx * dx;
        dy2 += dy * dy;
    }
    let den = (dx2 * dy2).sqrt();
    if den > 0.0 {
        ((num / den) * 1000.0).round() / 1000.0
    } else {
        0.0
    }
}

pub fn compute_psychometric_analysis(
    id_jadwal: i32,
    bank_kode: &str,
    nama_mapel: &str,
    pg_items: &[(i32, i32, String, String)], // (id_soal, nomor_soal, soal, kunci)
    student_answers: &[HashMap<i32, String>], // per student: id_soal -> chosen answer
) -> AnalisisSummary {
    let n_students = student_answers.len();
    let n_items = pg_items.len();

    if n_students == 0 || n_items == 0 {
        return AnalisisSummary {
            id_jadwal,
            bank_kode: bank_kode.into(),
            nama_mapel: nama_mapel.into(),
            total_peserta: n_students,
            total_soal_pg: n_items,
            rata_rata: 0.0,
            skor_tertinggi: 0.0,
            skor_terendah: 0.0,
            std_deviasi: 0.0,
            kr20: 0.0,
            alpha_cronbach: 0.0,
            items: vec![],
        };
    }

    // Score matrix: students x items (1.0 if correct else 0.0)
    let mut matrix: Vec<Vec<f64>> = Vec::with_capacity(n_students);
    let mut total_scores: Vec<f64> = Vec::with_capacity(n_students);

    for stu in student_answers {
        let mut row = Vec::with_capacity(n_items);
        let mut sum = 0.0;
        for (sid, _, _, kunci) in pg_items {
            let ans = stu.get(sid).map(|s| s.trim()).unwrap_or("");
            let ok = !kunci.trim().is_empty() && ans.eq_ignore_ascii_case(kunci.trim());
            let v = if ok { 1.0 } else { 0.0 };
            sum += v;
            row.push(v);
        }
        total_scores.push(sum);
        matrix.push(row);
    }

    let mean = total_scores.iter().sum::<f64>() / n_students as f64;
    let max_s = total_scores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let min_s = total_scores.iter().copied().fold(f64::INFINITY, f64::min);
    let var_total = if n_students > 1 {
        total_scores.iter().map(|s| (s - mean).powi(2)).sum::<f64>() / n_students as f64
    } else {
        0.0
    };
    let std_dev = var_total.sqrt();

    // Sort indices by total score descending for Upper 27% / Lower 27% discrimination
    let mut order: Vec<usize> = (0..n_students).collect();
    order.sort_by(|&a, &b| total_scores[b].partial_cmp(&total_scores[a]).unwrap_or(std::cmp::Ordering::Equal));
    let grp_size = ((n_students as f64) * 0.27).round().max(1.0) as usize;
    let grp_size = grp_size.min(n_students);

    let mut sum_pq = 0.0;
    let mut items_out = Vec::with_capacity(n_items);

    for (col_idx, (sid, no, soal_html, kunci)) in pg_items.iter().enumerate() {
        let item_vec: Vec<f64> = matrix.iter().map(|r| r[col_idx]).collect();
        let jumlah_benar = item_vec.iter().filter(|&&v| v > 0.5).count();
        let p = jumlah_benar as f64 / n_students as f64;
        let q = 1.0 - p;
        sum_pq += p * q;

        let upper_ok = order[..grp_size]
            .iter()
            .filter(|&&si| matrix[si][col_idx] > 0.5)
            .count() as f64
            / grp_size as f64;
        let lower_ok = order[n_students - grp_size..]
            .iter()
            .filter(|&&si| matrix[si][col_idx] > 0.5)
            .count() as f64
            / grp_size as f64;
        let d = ((upper_ok - lower_ok) * 1000.0).round() / 1000.0;

        let kat_p = if p >= 0.70 {
            "Mudah"
        } else if p >= 0.30 {
            "Sedang"
        } else {
            "Sukar"
        };
        let kat_d = if d >= 0.40 {
            "Baik Sekali"
        } else if d >= 0.30 {
            "Baik"
        } else if d >= 0.20 {
            "Cukup"
        } else {
            "Jelek"
        };

        let r_pbi = pearson_correlation(&item_vec, &total_scores);

        let mut counts = [0i64; 5];
        for stu in student_answers {
            if let Some(ch) = stu.get(sid) {
                match ch.trim().to_ascii_uppercase().as_str() {
                    "A" => counts[0] += 1,
                    "B" => counts[1] += 1,
                    "C" => counts[2] += 1,
                    "D" => counts[3] += 1,
                    "E" => counts[4] += 1,
                    _ => {}
                }
            }
        }
        let distribusi = ["A", "B", "C", "D", "E"]
            .into_iter()
            .zip(counts)
            .map(|(lbl, count)| OpsiDistribusi {
                label: lbl.into(),
                count,
            })
            .collect();

        items_out.push(ItemAnalysisRow {
            id_soal: *sid,
            nomor_soal: *no,
            jenis: 1,
            soal_preview: soal_html.chars().take(160).collect(),
            kunci: kunci.clone(),
            jumlah_peserta: n_students,
            jumlah_benar,
            tingkat_kesukaran: (p * 1000.0).round() / 1000.0,
            kategori_kesukaran: kat_p.into(),
            daya_beda: d,
            kategori_daya_beda: kat_d.into(),
            point_biserial: r_pbi,
            distribusi,
        });
    }

    // KR-20 & Cronbach's Alpha for dichotomous items (k / (k - 1)) * (1 - sum(pq)/var_total)
    let kr20 = if n_items > 1 && var_total > 0.0 {
        let k = n_items as f64;
        let r = (k / (k - 1.0)) * (1.0 - (sum_pq / var_total));
        (r * 1000.0).round() / 1000.0
    } else {
        0.0
    };

    AnalisisSummary {
        id_jadwal,
        bank_kode: bank_kode.into(),
        nama_mapel: nama_mapel.into(),
        total_peserta: n_students,
        total_soal_pg: n_items,
        rata_rata: (mean * 100.0).round() / 100.0,
        skor_tertinggi: max_s,
        skor_terendah: min_s,
        std_deviasi: (std_dev * 100.0).round() / 100.0,
        kr20,
        alpha_cronbach: kr20,
        items: items_out,
    }
}

pub async fn get_analisis_payload(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_jadwal: Option<i32>,
) -> AppResult<CbtAnalisisPayload> {
    let jp = get_jadwal_payload(pool, role, user_id, username).await?;
    let mut summary = None;

    if let Some(jid) = id_jadwal.filter(|&x| x > 0) {
        ensure_jadwal_access(pool, role, user_id, username, jid).await?;
        let jinfo = sqlx::query(
            "SELECT j.id_bank, b.bank_kode, COALESCE(m.nama_mapel,'-') AS nama_mapel
             FROM cbt_jadwal j
             INNER JOIN cbt_bank_soal b ON b.id_bank = j.id_bank
             LEFT JOIN master_mapel m ON m.id_mapel = b.bank_mapel_id
             WHERE j.id_jadwal = ? LIMIT 1",
        )
        .bind(jid)
        .fetch_optional(pool)
        .await?;

        if let Some(jr) = jinfo {
            let id_bank = get_i32(&jr, "id_bank");
            let bank_kode = get_str(&jr, "bank_kode");
            let nama_mapel = get_str(&jr, "nama_mapel");

            let soal_rows = sqlx::query(
                "SELECT id_soal, COALESCE(nomor_soal,0) AS nomor_soal, COALESCE(soal,'') AS soal, COALESCE(jawaban,'') AS jawaban
                 FROM cbt_soal WHERE bank_id = ? AND jenis = 1 AND tampilkan = 1
                 ORDER BY nomor_soal ASC, id_soal ASC",
            )
            .bind(id_bank)
            .fetch_all(pool)
            .await?;

            let pg_items: Vec<(i32, i32, String, String)> = soal_rows
                .into_iter()
                .map(|r| {
                    (
                        get_i32(&r, "id_soal"),
                        get_i32(&r, "nomor_soal"),
                        get_str(&r, "soal"),
                        get_str(&r, "jawaban"),
                    )
                })
                .collect();

            let pks = fetch_cbt_siswa_pks_for_jadwal(pool, jid).await?;
            let cs_rows = if pks.is_empty() {
                vec![]
            } else {
                let mut qb: QueryBuilder<MySql> = QueryBuilder::new(
                    "SELECT jawaban FROM cbt_siswa WHERE status = 2 AND id_cbt_siswa IN (",
                );
                {
                    let mut sep = qb.separated(", ");
                    for pk in &pks {
                        sep.push_bind(*pk);
                    }
                }
                qb.push(")");
                qb.build().fetch_all(pool).await?
            };

            let mut stu_ans = Vec::with_capacity(cs_rows.len());
            for r in cs_rows {
                let raw = get_str(&r, "jawaban");
                let arr: Vec<Value> = parse_json_or_php_serialized(&raw)
                    .and_then(|v| v.as_array().cloned())
                    .or_else(|| serde_json::from_str(&raw).ok())
                    .unwrap_or_default();
                let mut map = HashMap::new();
                for it in arr {
                    if let Some(sid) = it.get("id_soal").and_then(|v| {
                        v.as_str()
                            .and_then(|s| s.parse::<i32>().ok())
                            .or_else(|| v.as_i64().map(|n| n as i32))
                    }) {
                        let js = it.get("jawaban_siswa").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        map.insert(sid, js);
                    }
                }
                stu_ans.push(map);
            }

            summary = Some(compute_psychometric_analysis(
                jid,
                &bank_kode,
                &nama_mapel,
                &pg_items,
                &stu_ans,
            ));
        }
    }

    Ok(CbtAnalisisPayload {
        jadwal_list: jp.jadwals,
        summary,
    })
}

// === 4. REKAP NILAI MASSAL (`Cbtrekap`) ===

pub async fn get_rekap_payload(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
) -> AppResult<CbtRekapPayload> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;
    let jp = get_jadwal_payload(pool, role, user_id, username).await?;
    let jadwal_belum_rekap = jp.jadwals.into_iter().filter(|j| j.rekap == 0).collect();

    let guru_filter = if role == UserRole::Guru {
        resolve_guru_id_eval(pool, user_id, username).await?.unwrap_or(-1)
    } else {
        0
    };

    let rows = sqlx::query(
        "SELECT r.id_rekap, r.id_jadwal, r.kode_bank, r.kode_jenis, r.nama_mapel,
                COALESCE(r.nama_guru, '-') AS nama_guru, r.tgl_mulai, r.level_bank,
                (SELECT COUNT(*) FROM cbt_rekap_siswa rs FORCE INDEX (id_siswa_id_jadwal_id_bank) WHERE rs.id_jadwal = r.id_jadwal) AS jml_siswa
         FROM cbt_rekap_jadwal r
         WHERE r.id_tp = ? AND r.id_smt = ?
           AND (? = 0 OR r.id_guru = ?)
         ORDER BY r.id_rekap DESC",
    )
    .bind(period.id_tp)
    .bind(period.id_smt)
    .bind(guru_filter)
    .bind(guru_filter)
    .fetch_all(pool)
    .await?;

    let rekap_list = rows
        .into_iter()
        .map(|r| RekapJadwalRow {
            id_rekap: get_i32(&r, "id_rekap"),
            id_jadwal: get_i32(&r, "id_jadwal"),
            kode_bank: get_str(&r, "kode_bank"),
            kode_jenis: get_str(&r, "kode_jenis"),
            nama_mapel: get_str(&r, "nama_mapel"),
            nama_guru: get_str(&r, "nama_guru"),
            tgl_mulai: get_str(&r, "tgl_mulai"),
            level_bank: get_i32(&r, "level_bank"),
            jumlah_rekap_siswa: get_i64(&r, "jml_siswa"),
        })
        .collect();

    Ok(CbtRekapPayload {
        jadwal_belum_rekap,
        rekap_list,
    })
}

pub async fn run_rekap_jadwal(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_jadwal: i32,
) -> AppResult<u64> {
    ensure_jadwal_access(pool, role, user_id, username, id_jadwal).await?;
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;

    let jr = sqlx::query(
        "SELECT j.*, b.*, COALESCE(jn.kode_jenis,'CBT') AS kode_jenis,
                COALESCE(m.kode,'') AS kode_mapel, COALESCE(m.nama_mapel,'-') AS nama_mapel,
                COALESCE(g.nama_guru,'-') AS nama_guru
         FROM cbt_jadwal j
         INNER JOIN cbt_bank_soal b ON b.id_bank = j.id_bank
         LEFT JOIN cbt_jenis jn ON jn.id_jenis = j.id_jenis
         LEFT JOIN master_mapel m ON m.id_mapel = b.bank_mapel_id
         LEFT JOIN master_guru g ON g.id_guru = b.bank_guru_id
         WHERE j.id_jadwal = ? LIMIT 1",
    )
    .bind(id_jadwal)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Jadwal tidak ditemukan.".into()))?;

    let old_rekap_pks = fetch_rekap_siswa_pks_for_jadwal(pool, id_jadwal).await?;
    let cs_pks = fetch_cbt_siswa_pks_for_jadwal(pool, id_jadwal).await?;

    let mut tx = pool.begin().await?;
    if !old_rekap_pks.is_empty() {
        let mut dqb: QueryBuilder<MySql> =
            QueryBuilder::new("DELETE FROM cbt_rekap_siswa WHERE id_rekap_siswa IN (");
        {
            let mut sep = dqb.separated(", ");
            for pk in &old_rekap_pks {
                sep.push_bind(*pk);
            }
        }
        dqb.push(")");
        dqb.build().execute(&mut *tx).await?;
    }
    sqlx::query("DELETE FROM cbt_rekap_jadwal WHERE id_jadwal = ?")
        .bind(id_jadwal)
        .execute(&mut *tx)
        .await?;

    let id_bank = get_i32(&jr, "id_bank");
    let level_bank = get_str(&jr, "bank_level").parse::<i32>().unwrap_or(0);

    sqlx::query(
        "INSERT INTO cbt_rekap_jadwal
         (id_tp, tp, id_smt, smt, id_jadwal, jadwal, id_bank, bank_soal, kode_bank, kelas_bank,
          level_bank, id_jenis, kode_jenis, id_mapel, kode_mapel, nama_mapel, tgl_mulai, tgl_selesai,
          id_guru, nama_guru)
         VALUES (?, ?, ?, ?, ?, '{}', ?, '{}', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(period.id_tp)
    .bind(&period.tahun)
    .bind(period.id_smt)
    .bind(&period.smt)
    .bind(id_jadwal)
    .bind(id_bank)
    .bind(get_str(&jr, "bank_kode"))
    .bind(get_str(&jr, "bank_kelas"))
    .bind(level_bank)
    .bind(get_i32(&jr, "id_jenis"))
    .bind(get_str(&jr, "kode_jenis"))
    .bind(get_opt_i32(&jr, "bank_mapel_id").unwrap_or(0))
    .bind(get_str(&jr, "kode_mapel"))
    .bind(get_str(&jr, "nama_mapel"))
    .bind(get_str(&jr, "tgl_mulai"))
    .bind(get_str(&jr, "tgl_selesai"))
    .bind(get_opt_i32(&jr, "bank_guru_id"))
    .bind(get_str(&jr, "nama_guru"))
    .execute(&mut *tx)
    .await?;

    let cs_rows = if cs_pks.is_empty() {
        vec![]
    } else {
        let mut qb: QueryBuilder<MySql> = QueryBuilder::new(
            "SELECT cs.*, s.nama, s.agama, COALESCE(mk.id_kelas, 0) AS id_kelas,
                    COALESCE(mk.nama_kelas, '-') AS nama_kelas,
                    COALESCE(np.nomor_peserta, '-') AS nomor_peserta
             FROM cbt_siswa cs
             INNER JOIN master_siswa s ON s.id_siswa = cs.id_siswa
             LEFT JOIN kelas_siswa ks ON ks.id_siswa = s.id_siswa AND ks.id_tp = ",
        );
        qb.push_bind(period.id_tp);
        qb.push(" AND ks.id_smt = ");
        qb.push_bind(period.id_smt);
        qb.push(
            " LEFT JOIN master_kelas mk ON mk.id_kelas = ks.id_kelas
              LEFT JOIN cbt_nomor_peserta np ON np.id_siswa = s.id_siswa AND np.id_tp = ",
        );
        qb.push_bind(period.id_tp);
        qb.push(" AND np.id_smt = ");
        qb.push_bind(period.id_smt);
        qb.push(" WHERE cs.id_cbt_siswa IN (");
        {
            let mut sep = qb.separated(", ");
            for pk in &cs_pks {
                sep.push_bind(*pk);
            }
        }
        qb.push(")");
        qb.build().fetch_all(&mut *tx).await?
    };

    let mut count = 0u64;
    for sr in cs_rows {
        sqlx::query(
            "INSERT INTO cbt_rekap_siswa
             (id_siswa, nama_siswa, agama, no_peserta, siswa, id_tp, tp, id_smt, smt, id_jadwal, id_bank,
              id_kelas, kelas, ruang_sesi, jawaban, nilai, nilai_input, status, mulai, selesai, lama_ujian, pelanggaran)
             VALUES (?, ?, ?, ?, '{}', ?, ?, ?, ?, ?, ?, ?, ?, '{}', ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(get_i32(&sr, "id_siswa"))
        .bind(get_str(&sr, "nama"))
        .bind(get_str(&sr, "agama"))
        .bind(get_str(&sr, "nomor_peserta"))
        .bind(period.id_tp)
        .bind(&period.tahun)
        .bind(period.id_smt)
        .bind(&period.smt)
        .bind(id_jadwal)
        .bind(id_bank)
        .bind(get_i32(&sr, "id_kelas"))
        .bind(get_str(&sr, "nama_kelas"))
        .bind(get_str(&sr, "jawaban"))
        .bind(get_str(&sr, "nilai"))
        .bind(get_str(&sr, "nilai_input"))
        .bind(get_i32(&sr, "status"))
        .bind(get_str(&sr, "mulai"))
        .bind(get_str(&sr, "selesai"))
        .bind(get_str(&sr, "lama_ujian"))
        .bind(get_str(&sr, "pelanggaran"))
        .execute(&mut *tx)
        .await?;
        count += 1;
    }

    sqlx::query("UPDATE cbt_jadwal SET rekap = 1 WHERE id_jadwal = ?")
        .bind(id_jadwal)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(count)
}

pub async fn list_rekap_siswa(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_jadwal: i32,
) -> AppResult<Vec<RekapSiswaRow>> {
    ensure_jadwal_access(pool, role, user_id, username, id_jadwal).await?;
    let pks = fetch_rekap_siswa_pks_for_jadwal(pool, id_jadwal).await?;
    if pks.is_empty() {
        return Ok(vec![]);
    }
    let mut qb: QueryBuilder<MySql> = QueryBuilder::new(
        "SELECT id_rekap_siswa, id_siswa, nama_siswa, no_peserta, kelas,
                mulai, selesai, COALESCE(lama_ujian,'00:00:00') AS lama_ujian,
                COALESCE(nilai_input, '{}') AS nilai_input
         FROM cbt_rekap_siswa
         WHERE id_rekap_siswa IN (",
    );
    {
        let mut sep = qb.separated(", ");
        for pk in &pks {
            sep.push_bind(*pk);
        }
    }
    qb.push(") ORDER BY kelas ASC, nama_siswa ASC");
    let rows = qb.build().fetch_all(pool).await?;

    Ok(rows
        .into_iter()
        .map(|r| {
            let ni = parse_json_or_php_serialized(&get_str(&r, "nilai_input"))
                .or_else(|| serde_json::from_str::<Value>(&get_str(&r, "nilai_input")).ok())
                .unwrap_or_else(|| json!({}));
            RekapSiswaRow {
                id_rekap_siswa: get_i32(&r, "id_rekap_siswa"),
                id_siswa: get_i32(&r, "id_siswa"),
                nama_siswa: get_str(&r, "nama_siswa"),
                no_peserta: get_str(&r, "no_peserta"),
                kelas: get_str(&r, "kelas"),
                mulai: get_str(&r, "mulai"),
                selesai: get_str(&r, "selesai"),
                lama_ujian: get_str(&r, "lama_ujian"),
                pg_benar: ni.get("pg_benar").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                essai_nilai: parse_f64_json(ni.get("essai_nilai")),
                skor_total: parse_f64_json(ni.get("skor_total")),
            }
        })
        .collect())
}

pub async fn delete_rekap_jadwal(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_jadwal: i32,
) -> AppResult<()> {
    ensure_jadwal_access(pool, role, user_id, username, id_jadwal).await?;
    let pks = fetch_rekap_siswa_pks_for_jadwal(pool, id_jadwal).await?;
    let mut tx = pool.begin().await?;
    if !pks.is_empty() {
        let mut dqb: QueryBuilder<MySql> =
            QueryBuilder::new("DELETE FROM cbt_rekap_siswa WHERE id_rekap_siswa IN (");
        {
            let mut sep = dqb.separated(", ");
            for pk in &pks {
                sep.push_bind(*pk);
            }
        }
        dqb.push(")");
        dqb.build().execute(&mut *tx).await?;
    }
    sqlx::query("DELETE FROM cbt_rekap_jadwal WHERE id_jadwal = ?")
        .bind(id_jadwal)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE cbt_jadwal SET rekap = 0 WHERE id_jadwal = ?")
        .bind(id_jadwal)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

// === 5. CETAK ADMINISTRASI CBT (`Cbtcetak`) ===

pub async fn get_cetak_payload(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_kelas: Option<i32>,
    id_ruang: Option<i32>,
    id_sesi: Option<i32>,
) -> AppResult<CetakPayload> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;

    let st_row = sqlx::query("SELECT COALESCE(sekolah,'') AS sekolah, COALESCE(kepsek,'') AS kepsek, COALESCE(nip,'') AS nip FROM setting LIMIT 1")
        .fetch_optional(pool)
        .await?;
    let (school_name, kepsek, nip_kepsek) = st_row
        .map(|r| (get_str(&r, "sekolah"), get_str(&r, "kepsek"), get_str(&r, "nip")))
        .unwrap_or_default();

    let kk = sqlx::query("SELECT * FROM cbt_kop_kartu LIMIT 1").fetch_optional(pool).await?;
    let kop_kartu = kk
        .map(|r| KopKartuData {
            header_1: get_str(&r, "header_1"),
            header_2: get_str(&r, "header_2"),
            header_3: get_str(&r, "header_3"),
            header_4: get_str(&r, "header_4"),
            tanggal: get_str(&r, "tanggal"),
            nip: get_str(&r, "nip"),
        })
        .unwrap_or_else(|| KopKartuData {
            header_1: "".into(),
            header_2: "".into(),
            header_3: school_name.clone(),
            header_4: "".into(),
            tanggal: "".into(),
            nip: nip_kepsek.clone(),
        });

    let ka = sqlx::query("SELECT * FROM cbt_kop_absensi LIMIT 1").fetch_optional(pool).await?;
    let kop_absensi = ka
        .map(|r| KopAbsensiData {
            header_1: get_str(&r, "header_1"),
            header_2: get_str(&r, "header_2"),
            header_3: get_str(&r, "header_3"),
            header_4: get_str(&r, "header_4"),
            proktor: get_str(&r, "proktor"),
            pengawas_1: get_str(&r, "pengawas_1"),
            pengawas_2: get_str(&r, "pengawas_2"),
        })
        .unwrap_or_else(|| KopAbsensiData {
            header_1: "DAFTAR HADIR".into(),
            header_2: "UJIAN CBT".into(),
            header_3: school_name.clone(),
            header_4: period.tahun.clone(),
            proktor: "".into(),
            pengawas_1: "".into(),
            pengawas_2: "".into(),
        });

    let kb = sqlx::query("SELECT * FROM cbt_kop_berita LIMIT 1").fetch_optional(pool).await?;
    let kop_berita = kb
        .map(|r| KopBeritaData {
            header_1: get_str(&r, "header_1"),
            header_2: get_str(&r, "header_2"),
            header_3: get_str(&r, "header_3"),
            header_4: get_str(&r, "header_4"),
            nip1: get_str(&r, "nip1"),
            nip2: get_str(&r, "nip2"),
        })
        .unwrap_or_else(|| KopBeritaData {
            header_1: "BERITA ACARA".into(),
            header_2: "UJIAN CBT".into(),
            header_3: school_name.clone(),
            header_4: period.tahun.clone(),
            nip1: "".into(),
            nip2: "".into(),
        });

    let kelas_list = list_kelas_active(pool).await?;
    let ruang_list = list_cbt_ruang(pool).await?;
    let sesi_list = list_cbt_sesi(pool).await?;
    let jp = get_jadwal_payload(pool, role, user_id, username).await?;

    let kf = id_kelas.unwrap_or(0);
    let rf = id_ruang.unwrap_or(0);
    let sf = id_sesi.unwrap_or(0);

    let peserta = if kf > 0 || (rf > 0 && sf > 0) {
        let rows = sqlx::query(
            "SELECT s.id_siswa, s.nis, s.nisn, s.nama, s.username,
                    COALESCE(mk.nama_kelas,'-') AS nama_kelas,
                    COALESCE(np.nomor_peserta,'-') AS nomor_peserta,
                    COALESCE(r.nama_ruang,'-') AS nama_ruang,
                    COALESCE(se.nama_sesi,'-') AS nama_sesi,
                    COALESCE(CONCAT(TIME_FORMAT(se.waktu_mulai,'%H:%i'), ' - ', TIME_FORMAT(se.waktu_akhir,'%H:%i')), '-') AS waktu_sesi
             FROM kelas_siswa ks
             INNER JOIN master_siswa s ON s.id_siswa = ks.id_siswa
             INNER JOIN buku_induk bi ON bi.id_siswa = s.id_siswa AND bi.status = 1
             INNER JOIN master_kelas mk ON mk.id_kelas = ks.id_kelas
             LEFT JOIN cbt_nomor_peserta np ON np.id_siswa = s.id_siswa AND np.id_tp = ks.id_tp AND np.id_smt = ks.id_smt
             LEFT JOIN cbt_sesi_siswa ss ON ss.siswa_id = s.id_siswa AND ss.tp_id = ks.id_tp AND ss.smt_id = ks.id_smt
             LEFT JOIN cbt_ruang r ON r.id_ruang = ss.ruang_id
             LEFT JOIN cbt_sesi se ON se.id_sesi = ss.sesi_id
             WHERE ks.id_tp = ? AND ks.id_smt = ?
               AND (? = 0 OR ks.id_kelas = ?)
               AND (? = 0 OR ss.ruang_id = ?)
               AND (? = 0 OR ss.sesi_id = ?)
             ORDER BY mk.nama_kelas ASC, s.nama ASC",
        )
        .bind(period.id_tp)
        .bind(period.id_smt)
        .bind(kf)
        .bind(kf)
        .bind(rf)
        .bind(rf)
        .bind(sf)
        .bind(sf)
        .fetch_all(pool)
        .await?;

        rows.into_iter()
            .map(|r| KartuPesertaRow {
                id_siswa: get_i32(&r, "id_siswa"),
                nis: get_str(&r, "nis"),
                nisn: get_str(&r, "nisn"),
                nama: get_str(&r, "nama"),
                username: get_str(&r, "username"),
                nama_kelas: get_str(&r, "nama_kelas"),
                nomor_peserta: get_str(&r, "nomor_peserta"),
                nama_ruang: get_str(&r, "nama_ruang"),
                nama_sesi: get_str(&r, "nama_sesi"),
                waktu_sesi: get_str(&r, "waktu_sesi"),
            })
            .collect()
    } else {
        vec![]
    };

    Ok(CetakPayload {
        school_name,
        kepsek,
        nip_kepsek,
        tahun_aktif: period.tahun,
        smt_aktif: period.smt,
        kop_kartu,
        kop_absensi,
        kop_berita,
        kelas_list,
        ruang_list,
        sesi_list,
        jadwal_list: jp.jadwals,
        peserta,
    })
}

pub async fn save_kop_kartu(pool: &MySqlPool, req: &KopKartuData) -> AppResult<()> {
    sqlx::query(
        "REPLACE INTO cbt_kop_kartu (id_set_kartu, header_1, header_2, header_3, header_4, tanggal, nip)
         VALUES (123456, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&req.header_1)
    .bind(&req.header_2)
    .bind(&req.header_3)
    .bind(&req.header_4)
    .bind(&req.tanggal)
    .bind(&req.nip)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn save_kop_absensi(pool: &MySqlPool, req: &KopAbsensiData) -> AppResult<()> {
    let existing: Option<(i32,)> = sqlx::query_as("SELECT id_kop FROM cbt_kop_absensi LIMIT 1")
        .fetch_optional(pool)
        .await?;
    if let Some((id_kop,)) = existing {
        sqlx::query(
            "UPDATE cbt_kop_absensi
             SET header_1 = ?, header_2 = ?, header_3 = ?, header_4 = ?,
                 proktor = COALESCE(NULLIF(?, ''), proktor),
                 pengawas_1 = COALESCE(NULLIF(?, ''), pengawas_1),
                 pengawas_2 = COALESCE(NULLIF(?, ''), pengawas_2)
             WHERE id_kop = ?",
        )
        .bind(&req.header_1)
        .bind(&req.header_2)
        .bind(&req.header_3)
        .bind(&req.header_4)
        .bind(&req.proktor)
        .bind(&req.pengawas_1)
        .bind(&req.pengawas_2)
        .bind(id_kop)
        .execute(pool)
        .await?;
    } else {
        sqlx::query(
            "REPLACE INTO cbt_kop_absensi (id_kop, header_1, header_2, header_3, header_4, proktor, pengawas_1, pengawas_2)
             VALUES (123456, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&req.header_1)
        .bind(&req.header_2)
        .bind(&req.header_3)
        .bind(&req.header_4)
        .bind(&req.proktor)
        .bind(&req.pengawas_1)
        .bind(&req.pengawas_2)
        .execute(pool)
        .await?;
    }
    Ok(())
}

pub async fn save_kop_berita(pool: &MySqlPool, req: &KopBeritaData) -> AppResult<()> {
    let existing: Option<(i32,)> = sqlx::query_as("SELECT id_kop FROM cbt_kop_berita LIMIT 1")
        .fetch_optional(pool)
        .await?;
    if let Some((id_kop,)) = existing {
        sqlx::query(
            "UPDATE cbt_kop_berita
             SET header_1 = ?, header_2 = ?, header_3 = ?, header_4 = ?,
                 nip1 = COALESCE(NULLIF(?, ''), nip1),
                 nip2 = COALESCE(NULLIF(?, ''), nip2)
             WHERE id_kop = ?",
        )
        .bind(&req.header_1)
        .bind(&req.header_2)
        .bind(&req.header_3)
        .bind(&req.header_4)
        .bind(&req.nip1)
        .bind(&req.nip2)
        .bind(id_kop)
        .execute(pool)
        .await?;
    } else {
        sqlx::query(
            "REPLACE INTO cbt_kop_berita (id_kop, header_1, header_2, header_3, header_4, nip1, nip2)
             VALUES (123456, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&req.header_1)
        .bind(&req.header_2)
        .bind(&req.header_3)
        .bind(&req.header_4)
        .bind(&req.nip1)
        .bind(&req.nip2)
        .execute(pool)
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::compute_psychometric_analysis;
    use std::collections::HashMap;

    #[test]
    fn psychometric_difficulty_discrimination_and_kr20_are_valid() {
        let items = vec![
            (1, 1, "Q1".into(), "A".into()),
            (2, 2, "Q2".into(), "B".into()),
            (3, 3, "Q3".into(), "C".into()),
        ];
        // 4 students: 2 high performers (all right), 2 low performers (all wrong except Q1)
        let mut s1 = HashMap::new(); s1.insert(1, "A".into()); s1.insert(2, "B".into()); s1.insert(3, "C".into());
        let mut s2 = HashMap::new(); s2.insert(1, "A".into()); s2.insert(2, "B".into()); s2.insert(3, "C".into());
        let mut s3 = HashMap::new(); s3.insert(1, "A".into()); s3.insert(2, "D".into()); s3.insert(3, "D".into());
        let mut s4 = HashMap::new(); s4.insert(1, "D".into()); s4.insert(2, "D".into()); s4.insert(3, "D".into());

        let summary = compute_psychometric_analysis(10, "TEST", "Matematika", &items, &[s1, s2, s3, s4]);
        assert_eq!(summary.total_peserta, 4);
        assert_eq!(summary.items[0].tingkat_kesukaran, 0.75);
        assert_eq!(summary.items[0].kategori_kesukaran, "Mudah");
        assert!(summary.items[1].daya_beda > 0.5);
        assert!(summary.kr20 > 0.5);
    }
}
