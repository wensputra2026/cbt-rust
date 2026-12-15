use crate::db::auth_repo::get_active_period;
use crate::db::master_repo::list_kelas_active;
use crate::db::{get_i32, get_opt_i32, get_opt_str, get_str};
use crate::error::{AppError, AppResult};
use cbt_shared::cbt_setup::{
    AlokasiJadwalRow, CbtAlokasiPayload, CbtJenisItem, CbtPengawasPayload, CbtRuangItem,
    CbtSesiItem, GenerateNomorPesertaRequest, NomorPesertaPayload, NomorPesertaRow,
    PengawasSlotRow, SaveAlokasiRequest, SaveCbtJenisRequest, SaveCbtRuangRequest,
    SaveCbtSesiRequest, SaveNomorPesertaRequest, SavePengawasRequest, SaveSesiSiswaRequest,
    SaveTokenRequest, SesiSiswaPayload, SesiSiswaRow,
};
use cbt_shared::dashboard::TokenInfo;
use cbt_shared::legacy_codec::extract_kelas_ids;
use cbt_shared::master::GuruSimpleItem;
use chrono::{Local, NaiveDateTime};
use rand::rngs::OsRng;
use rand::Rng;
use sqlx::MySqlPool;
use std::collections::HashMap;

// === CSPRNG TOKEN GENERATOR ===

const TOKEN_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

pub fn generate_csprng_token(len: usize) -> String {
    let mut rng = OsRng;
    (0..len)
        .map(|_| {
            let idx = rng.gen_range(0..TOKEN_ALPHABET.len());
            TOKEN_ALPHABET[idx] as char
        })
        .collect()
}

// === 1. JENIS UJIAN (`cbt_jenis`) ===

pub async fn list_cbt_jenis(pool: &MySqlPool) -> AppResult<Vec<CbtJenisItem>> {
    let rows = sqlx::query(
        "SELECT id_jenis, nama_jenis, kode_jenis FROM cbt_jenis ORDER BY id_jenis ASC",
    )
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| CbtJenisItem {
            id_jenis: get_i32(&r, "id_jenis"),
            nama_jenis: get_str(&r, "nama_jenis"),
            kode_jenis: get_str(&r, "kode_jenis"),
        })
        .collect())
}

pub async fn save_cbt_jenis(pool: &MySqlPool, req: &SaveCbtJenisRequest) -> AppResult<i32> {
    if let Some(id) = req.id_jenis.filter(|&x| x > 0) {
        sqlx::query("UPDATE cbt_jenis SET nama_jenis = ?, kode_jenis = ? WHERE id_jenis = ?")
            .bind(req.nama_jenis.trim())
            .bind(req.kode_jenis.trim())
            .bind(id)
            .execute(pool)
            .await?;
        Ok(id)
    } else {
        let res = sqlx::query("INSERT INTO cbt_jenis (nama_jenis, kode_jenis) VALUES (?, ?)")
            .bind(req.nama_jenis.trim())
            .bind(req.kode_jenis.trim())
            .execute(pool)
            .await?;
        Ok(res.last_insert_id() as i32)
    }
}

pub async fn delete_cbt_jenis_ids(pool: &MySqlPool, ids: &[i32]) -> AppResult<u64> {
    if ids.is_empty() {
        return Err(AppError::BadRequest("Pilih minimal satu jenis ujian.".into()));
    }
    let mut deleted = 0u64;
    for &id in ids {
        let used: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM cbt_jadwal WHERE id_jenis = ?")
            .bind(id)
            .fetch_one(pool)
            .await?;
        if used.0 > 0 {
            return Err(AppError::Conflict(format!(
                "Jenis ujian ID {id} masih digunakan oleh {} jadwal ujian.",
                used.0
            )));
        }
        let res = sqlx::query("DELETE FROM cbt_jenis WHERE id_jenis = ?")
            .bind(id)
            .execute(pool)
            .await?;
        deleted += res.rows_affected();
    }
    Ok(deleted)
}

// === 2. SESI UJIAN (`cbt_sesi`) ===

pub async fn list_cbt_sesi(pool: &MySqlPool) -> AppResult<Vec<CbtSesiItem>> {
    let rows = sqlx::query(
        "SELECT id_sesi, nama_sesi, kode_sesi,
                TIME_FORMAT(waktu_mulai, '%H:%i:%s') AS waktu_mulai,
                TIME_FORMAT(waktu_akhir, '%H:%i:%s') AS waktu_akhir,
                COALESCE(istirahat, 0) AS istirahat,
                aktif
         FROM cbt_sesi
         ORDER BY id_sesi ASC",
    )
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| CbtSesiItem {
            id_sesi: get_i32(&r, "id_sesi"),
            nama_sesi: get_str(&r, "nama_sesi"),
            kode_sesi: get_str(&r, "kode_sesi"),
            waktu_mulai: get_str(&r, "waktu_mulai"),
            waktu_akhir: get_str(&r, "waktu_akhir"),
            istirahat: get_i32(&r, "istirahat"),
            aktif: get_i32(&r, "aktif"),
        })
        .collect())
}

fn normalize_time_str(raw: &str) -> String {
    let t = raw.trim();
    if t.len() == 5 {
        format!("{t}:00")
    } else {
        t.to_string()
    }
}

pub async fn save_cbt_sesi(pool: &MySqlPool, req: &SaveCbtSesiRequest) -> AppResult<i32> {
    let mulai = normalize_time_str(&req.waktu_mulai);
    let akhir = normalize_time_str(&req.waktu_akhir);
    let istirahat = req.istirahat.unwrap_or(0);
    let aktif = req.aktif.unwrap_or(1);

    if let Some(id) = req.id_sesi.filter(|&x| x > 0) {
        sqlx::query(
            "UPDATE cbt_sesi
             SET nama_sesi = ?, kode_sesi = ?, waktu_mulai = ?, waktu_akhir = ?, istirahat = ?, aktif = ?
             WHERE id_sesi = ?",
        )
        .bind(req.nama_sesi.trim())
        .bind(req.kode_sesi.trim())
        .bind(&mulai)
        .bind(&akhir)
        .bind(istirahat)
        .bind(aktif)
        .bind(id)
        .execute(pool)
        .await?;
        Ok(id)
    } else {
        let res = sqlx::query(
            "INSERT INTO cbt_sesi (nama_sesi, kode_sesi, waktu_mulai, waktu_akhir, istirahat, aktif)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(req.nama_sesi.trim())
        .bind(req.kode_sesi.trim())
        .bind(&mulai)
        .bind(&akhir)
        .bind(istirahat)
        .bind(aktif)
        .execute(pool)
        .await?;
        Ok(res.last_insert_id() as i32)
    }
}

pub async fn delete_cbt_sesi_ids(pool: &MySqlPool, ids: &[i32]) -> AppResult<u64> {
    if ids.is_empty() {
        return Err(AppError::BadRequest("Pilih minimal satu sesi.".into()));
    }
    let mut deleted = 0u64;
    for &id in ids {
        let used: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM cbt_sesi_siswa WHERE sesi_id = ?")
            .bind(id)
            .fetch_one(pool)
            .await?;
        if used.0 > 0 {
            return Err(AppError::Conflict(format!(
                "Sesi ID {id} masih dipakai oleh {} penugasan siswa.",
                used.0
            )));
        }
        let res = sqlx::query("DELETE FROM cbt_sesi WHERE id_sesi = ?")
            .bind(id)
            .execute(pool)
            .await?;
        deleted += res.rows_affected();
    }
    Ok(deleted)
}

// === 3. RUANG UJIAN (`cbt_ruang`) ===

pub async fn list_cbt_ruang(pool: &MySqlPool) -> AppResult<Vec<CbtRuangItem>> {
    let rows = sqlx::query(
        "SELECT id_ruang, nama_ruang, kode_ruang FROM cbt_ruang ORDER BY id_ruang ASC",
    )
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| CbtRuangItem {
            id_ruang: get_i32(&r, "id_ruang"),
            nama_ruang: get_str(&r, "nama_ruang"),
            kode_ruang: get_str(&r, "kode_ruang"),
        })
        .collect())
}

pub async fn save_cbt_ruang(pool: &MySqlPool, req: &SaveCbtRuangRequest) -> AppResult<i32> {
    if let Some(id) = req.id_ruang.filter(|&x| x > 0) {
        sqlx::query("UPDATE cbt_ruang SET nama_ruang = ?, kode_ruang = ? WHERE id_ruang = ?")
            .bind(req.nama_ruang.trim())
            .bind(req.kode_ruang.trim())
            .bind(id)
            .execute(pool)
            .await?;
        Ok(id)
    } else {
        let res = sqlx::query("INSERT INTO cbt_ruang (nama_ruang, kode_ruang) VALUES (?, ?)")
            .bind(req.nama_ruang.trim())
            .bind(req.kode_ruang.trim())
            .execute(pool)
            .await?;
        Ok(res.last_insert_id() as i32)
    }
}

pub async fn delete_cbt_ruang_ids(pool: &MySqlPool, ids: &[i32]) -> AppResult<u64> {
    if ids.is_empty() {
        return Err(AppError::BadRequest("Pilih minimal satu ruang.".into()));
    }
    let mut deleted = 0u64;
    for &id in ids {
        let used: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM cbt_sesi_siswa WHERE ruang_id = ?")
            .bind(id)
            .fetch_one(pool)
            .await?;
        if used.0 > 0 {
            return Err(AppError::Conflict(format!(
                "Ruang ID {id} masih dipakai oleh {} siswa.",
                used.0
            )));
        }
        let res = sqlx::query("DELETE FROM cbt_ruang WHERE id_ruang = ?")
            .bind(id)
            .execute(pool)
            .await?;
        deleted += res.rows_affected();
    }
    Ok(deleted)
}

// === 4. NOMOR PESERTA (`cbt_nomor_peserta`) ===

fn make_nomor_pk(id_siswa: i32, id_tp: i32, id_smt: i32) -> i32 {
    format!("{id_siswa}{id_tp}{id_smt}")
        .parse::<i32>()
        .unwrap_or(id_siswa * 100 + id_tp * 10 + id_smt)
}

pub async fn get_nomor_peserta_payload(
    pool: &MySqlPool,
    id_kelas: Option<i32>,
) -> AppResult<NomorPesertaPayload> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;
    let kelas_list = list_kelas_active(pool).await?;
    let kls_filter = id_kelas.unwrap_or(0);

    let rows = if kls_filter > 0 {
        sqlx::query(
            "SELECT s.id_siswa, s.nis, s.nisn, s.nama, mk.id_kelas, mk.nama_kelas, mk.level_id,
                    COALESCE(np.nomor_peserta, '') AS nomor_peserta
             FROM kelas_siswa ks
             INNER JOIN master_siswa s ON s.id_siswa = ks.id_siswa
             INNER JOIN master_kelas mk ON mk.id_kelas = ks.id_kelas
             LEFT JOIN cbt_nomor_peserta np ON np.id_siswa = s.id_siswa AND np.id_tp = ks.id_tp AND np.id_smt = ks.id_smt
             WHERE ks.id_tp = ? AND ks.id_smt = ? AND ks.id_kelas = ?
             ORDER BY s.nama ASC",
        )
        .bind(period.id_tp)
        .bind(period.id_smt)
        .bind(kls_filter)
        .fetch_all(pool)
        .await?
    } else {
        vec![]
    };

    let mapped = rows
        .into_iter()
        .map(|r| NomorPesertaRow {
            id_siswa: get_i32(&r, "id_siswa"),
            nis: get_str(&r, "nis"),
            nisn: get_str(&r, "nisn"),
            nama: get_str(&r, "nama"),
            id_kelas: get_i32(&r, "id_kelas"),
            nama_kelas: get_str(&r, "nama_kelas"),
            level_id: get_i32(&r, "level_id"),
            nomor_peserta: get_str(&r, "nomor_peserta"),
        })
        .collect();

    Ok(NomorPesertaPayload {
        kelas_list,
        rows: mapped,
    })
}

pub async fn save_nomor_peserta(pool: &MySqlPool, req: &SaveNomorPesertaRequest) -> AppResult<u64> {
    if req.entries.is_empty() {
        return Err(AppError::BadRequest("Daftar nomor peserta kosong.".into()));
    }
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;

    let mut tx = pool.begin().await?;
    let mut saved = 0u64;
    for e in &req.entries {
        let pk = make_nomor_pk(e.id_siswa, period.id_tp, period.id_smt);
        sqlx::query(
            "REPLACE INTO cbt_nomor_peserta (id_nomor, id_siswa, id_tp, id_smt, nomor_peserta)
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(pk)
        .bind(e.id_siswa)
        .bind(period.id_tp)
        .bind(period.id_smt)
        .bind(e.nomor_peserta.trim())
        .execute(&mut *tx)
        .await?;
        saved += 1;
    }
    tx.commit().await?;
    Ok(saved)
}

pub async fn generate_nomor_peserta(
    pool: &MySqlPool,
    req: &GenerateNomorPesertaRequest,
) -> AppResult<u64> {
    if req.kelas_ids.is_empty() {
        return Err(AppError::BadRequest("Pilih minimal satu kelas.".into()));
    }
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;

    let yr_short = period
        .tahun
        .split('/')
        .next()
        .and_then(|y| y.get(y.len().saturating_sub(2)..))
        .unwrap_or("26")
        .to_string();
    let sep = if req.separator.is_empty() {
        "-".to_string()
    } else {
        req.separator.clone()
    };

    let mut tx = pool.begin().await?;
    let mut urut = 1usize;
    let mut generated = 0u64;

    for &kls_id in &req.kelas_ids {
        let siswa_rows = sqlx::query(
            "SELECT s.id_siswa, s.nis, mk.level_id
             FROM kelas_siswa ks
             INNER JOIN master_siswa s ON s.id_siswa = ks.id_siswa
             INNER JOIN master_kelas mk ON mk.id_kelas = ks.id_kelas
             WHERE ks.id_tp = ? AND ks.id_smt = ? AND ks.id_kelas = ?
             ORDER BY s.nama ASC",
        )
        .bind(period.id_tp)
        .bind(period.id_smt)
        .bind(kls_id)
        .fetch_all(&mut *tx)
        .await?;

        for r in siswa_rows {
            let sid = get_i32(&r, "id_siswa");
            let nis = get_str(&r, "nis");
            let lvl = get_i32(&r, "level_id");

            let mut parts = Vec::new();
            if !req.prefix.trim().is_empty() {
                parts.push(req.prefix.trim().to_string());
            }
            if req.include_tahun {
                parts.push(yr_short.clone());
            }
            if req.include_level {
                parts.push(lvl.to_string());
            }
            if req.include_nis && !nis.trim().is_empty() {
                parts.push(nis.trim().to_string());
            }
            parts.push(format!("{urut:03}"));

            let nomor = parts.join(&sep);
            let pk = make_nomor_pk(sid, period.id_tp, period.id_smt);

            sqlx::query(
                "REPLACE INTO cbt_nomor_peserta (id_nomor, id_siswa, id_tp, id_smt, nomor_peserta)
                 VALUES (?, ?, ?, ?, ?)",
            )
            .bind(pk)
            .bind(sid)
            .bind(period.id_tp)
            .bind(period.id_smt)
            .bind(&nomor)
            .execute(&mut *tx)
            .await?;

            urut += 1;
            generated += 1;
        }
    }

    tx.commit().await?;
    Ok(generated)
}

pub async fn reset_nomor_peserta(pool: &MySqlPool, kelas_ids: &[i32]) -> AppResult<u64> {
    if kelas_ids.is_empty() {
        return Err(AppError::BadRequest("Pilih minimal satu kelas untuk direset.".into()));
    }
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;

    let mut tx = pool.begin().await?;
    let mut deleted = 0u64;
    for &kid in kelas_ids {
        let res = sqlx::query(
            "DELETE np FROM cbt_nomor_peserta np
             INNER JOIN kelas_siswa ks ON ks.id_siswa = np.id_siswa AND ks.id_tp = np.id_tp AND ks.id_smt = np.id_smt
             WHERE np.id_tp = ? AND np.id_smt = ? AND ks.id_kelas = ?",
        )
        .bind(period.id_tp)
        .bind(period.id_smt)
        .bind(kid)
        .execute(&mut *tx)
        .await?;
        deleted += res.rows_affected();
    }
    tx.commit().await?;
    Ok(deleted)
}

// === 5. ATUR RUANG & SESI SISWA (`cbt_sesi_siswa`) ===

pub async fn get_sesi_siswa_payload(
    pool: &MySqlPool,
    id_kelas: Option<i32>,
) -> AppResult<SesiSiswaPayload> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;

    let kelas_list = list_kelas_active(pool).await?;
    let ruang_list = list_cbt_ruang(pool).await?;
    let sesi_list = list_cbt_sesi(pool).await?;
    let kls_filter = id_kelas.unwrap_or(0);

    let rows = if kls_filter > 0 {
        sqlx::query(
            "SELECT s.id_siswa, s.nis, s.nama, mk.id_kelas, mk.nama_kelas,
                    ss.ruang_id, r.nama_ruang, ss.sesi_id, se.nama_sesi
             FROM kelas_siswa ks
             INNER JOIN master_siswa s ON s.id_siswa = ks.id_siswa
             INNER JOIN master_kelas mk ON mk.id_kelas = ks.id_kelas
             LEFT JOIN cbt_sesi_siswa ss ON ss.siswa_id = s.id_siswa AND ss.tp_id = ks.id_tp AND ss.smt_id = ks.id_smt
             LEFT JOIN cbt_ruang r ON r.id_ruang = ss.ruang_id
             LEFT JOIN cbt_sesi se ON se.id_sesi = ss.sesi_id
             WHERE ks.id_tp = ? AND ks.id_smt = ? AND ks.id_kelas = ?
             ORDER BY s.nama ASC",
        )
        .bind(period.id_tp)
        .bind(period.id_smt)
        .bind(kls_filter)
        .fetch_all(pool)
        .await?
    } else {
        vec![]
    };

    let siswa_rows = rows
        .into_iter()
        .map(|r| SesiSiswaRow {
            id_siswa: get_i32(&r, "id_siswa"),
            nis: get_str(&r, "nis"),
            nama: get_str(&r, "nama"),
            id_kelas: get_i32(&r, "id_kelas"),
            nama_kelas: get_str(&r, "nama_kelas"),
            ruang_id: get_opt_i32(&r, "ruang_id"),
            nama_ruang: get_opt_str(&r, "nama_ruang"),
            sesi_id: get_opt_i32(&r, "sesi_id"),
            nama_sesi: get_opt_str(&r, "nama_sesi"),
        })
        .collect();

    Ok(SesiSiswaPayload {
        kelas_list,
        ruang_list,
        sesi_list,
        siswa_rows,
    })
}

pub async fn save_sesi_siswa(pool: &MySqlPool, req: &SaveSesiSiswaRequest) -> AppResult<u64> {
    if req.assignments.is_empty() {
        return Err(AppError::BadRequest("Daftar penugasan ruang/sesi kosong.".into()));
    }
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;

    let mut tx = pool.begin().await?;
    let mut saved = 0u64;
    for a in &req.assignments {
        let existing: Option<(i32,)> = sqlx::query_as(
            "SELECT id_sesi_siswa FROM cbt_sesi_siswa WHERE siswa_id = ? AND tp_id = ? AND smt_id = ? LIMIT 1",
        )
        .bind(a.id_siswa)
        .bind(period.id_tp)
        .bind(period.id_smt)
        .fetch_optional(&mut *tx)
        .await?;

        if let Some((pk,)) = existing {
            sqlx::query(
                "UPDATE cbt_sesi_siswa SET kelas_id = ?, ruang_id = ?, sesi_id = ? WHERE id_sesi_siswa = ?",
            )
            .bind(a.id_kelas)
            .bind(a.id_ruang)
            .bind(a.id_sesi)
            .bind(pk)
            .execute(&mut *tx)
            .await?;
        } else {
            sqlx::query(
                "INSERT INTO cbt_sesi_siswa (siswa_id, kelas_id, ruang_id, sesi_id, tp_id, smt_id)
                 VALUES (?, ?, ?, ?, ?, ?)",
            )
            .bind(a.id_siswa)
            .bind(a.id_kelas)
            .bind(a.id_ruang)
            .bind(a.id_sesi)
            .bind(period.id_tp)
            .bind(period.id_smt)
            .execute(&mut *tx)
            .await?;
        }
        saved += 1;
    }
    tx.commit().await?;
    Ok(saved)
}

// === 6. ALOKASI WAKTU (`cbt_jadwal`) ===

pub async fn get_alokasi_payload(
    pool: &MySqlPool,
    id_jenis: Option<i32>,
    tanggal: Option<&str>,
) -> AppResult<CbtAlokasiPayload> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;
    let jenis_list = list_cbt_jenis(pool).await?;
    let sesi_list = list_cbt_sesi(pool).await?;

    let j_filter = id_jenis.unwrap_or(0);
    let t_filter = tanggal.unwrap_or("").trim();

    let rows = sqlx::query(
        "SELECT j.id_jadwal, COALESCE(j.id_jenis, 0) AS id_jenis,
                COALESCE(jn.kode_jenis, 'CBT') AS kode_jenis,
                COALESCE(b.bank_kode, '-') AS bank_kode,
                COALESCE(m.nama_mapel, '-') AS nama_mapel,
                COALESCE(b.bank_level, '-') AS bank_level,
                j.tgl_mulai, j.tgl_selesai, j.durasi_ujian, j.jam_ke, j.jarak
         FROM cbt_jadwal j
         LEFT JOIN cbt_jenis jn ON jn.id_jenis = j.id_jenis
         LEFT JOIN cbt_bank_soal b ON b.id_bank = j.id_bank
         LEFT JOIN master_mapel m ON m.id_mapel = b.bank_mapel_id
         WHERE j.id_tp = ? AND j.id_smt = ?
           AND (? = 0 OR j.id_jenis = ?)
           AND (? = '' OR j.tgl_mulai = ?)
         ORDER BY j.tgl_mulai ASC, j.jam_ke ASC, j.id_jadwal ASC",
    )
    .bind(period.id_tp.to_string())
    .bind(period.id_smt.to_string())
    .bind(j_filter)
    .bind(j_filter)
    .bind(t_filter)
    .bind(t_filter)
    .fetch_all(pool)
    .await?;

    let mapped = rows
        .into_iter()
        .map(|r| AlokasiJadwalRow {
            id_jadwal: get_i32(&r, "id_jadwal"),
            id_jenis: get_i32(&r, "id_jenis"),
            kode_jenis: get_str(&r, "kode_jenis"),
            bank_kode: get_str(&r, "bank_kode"),
            nama_mapel: get_str(&r, "nama_mapel"),
            bank_level: get_str(&r, "bank_level"),
            tgl_mulai: get_str(&r, "tgl_mulai"),
            tgl_selesai: get_str(&r, "tgl_selesai"),
            durasi_ujian: get_i32(&r, "durasi_ujian"),
            jam_ke: get_i32(&r, "jam_ke"),
            jarak: get_i32(&r, "jarak"),
        })
        .collect();

    Ok(CbtAlokasiPayload {
        jenis_list,
        sesi_list,
        rows: mapped,
    })
}

pub async fn save_alokasi(pool: &MySqlPool, req: &SaveAlokasiRequest) -> AppResult<u64> {
    if req.entries.is_empty() {
        return Err(AppError::BadRequest("Daftar alokasi waktu kosong.".into()));
    }
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;

    let mut tx = pool.begin().await?;
    let mut updated = 0u64;
    for e in &req.entries {
        sqlx::query("UPDATE cbt_jadwal SET jam_ke = ?, jarak = ? WHERE id_jadwal = ?")
            .bind(e.jam_ke)
            .bind(e.jarak)
            .bind(e.id_jadwal)
            .execute(&mut *tx)
            .await?;

        sqlx::query(
            "UPDATE cbt_pengawas SET jam_ke = ? WHERE id_jadwal = ? AND id_tp = ? AND id_smt = ?",
        )
        .bind(e.jam_ke.to_string())
        .bind(e.id_jadwal.to_string())
        .bind(period.id_tp)
        .bind(period.id_smt)
        .execute(&mut *tx)
        .await?;

        updated += 1;
    }
    tx.commit().await?;
    Ok(updated)
}

// === 7. PENGAWAS (`cbt_pengawas`) ===

pub async fn get_pengawas_payload(
    pool: &MySqlPool,
    id_jenis: Option<i32>,
    tanggal: Option<&str>,
) -> AppResult<CbtPengawasPayload> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;
    let jenis_list = list_cbt_jenis(pool).await?;
    let ruang_list = list_cbt_ruang(pool).await?;
    let sesi_list = list_cbt_sesi(pool).await?;

    let tgl_rows = sqlx::query(
        "SELECT DISTINCT tgl_mulai FROM cbt_jadwal WHERE id_tp = ? AND id_smt = ? ORDER BY tgl_mulai DESC",
    )
    .bind(period.id_tp.to_string())
    .bind(period.id_smt.to_string())
    .fetch_all(pool)
    .await?;
    let tanggal_list: Vec<String> = tgl_rows.into_iter().map(|r| get_str(&r, "tgl_mulai")).collect();

    let guru_rows = sqlx::query(
        "SELECT id_guru, COALESCE(nip,'') AS nip, nama_guru, kode_guru FROM master_guru ORDER BY nama_guru ASC",
    )
    .fetch_all(pool)
    .await?;
    let guru_list: Vec<GuruSimpleItem> = guru_rows
        .into_iter()
        .map(|r| GuruSimpleItem {
            id_guru: get_i32(&r, "id_guru"),
            nip: get_str(&r, "nip"),
            nama_guru: get_str(&r, "nama_guru"),
            kode_guru: get_opt_str(&r, "kode_guru"),
        })
        .collect();

    let j_filter = id_jenis.unwrap_or(0);
    let t_filter = tanggal.unwrap_or("").trim();

    let jadwal_rows = sqlx::query(
        "SELECT j.id_jadwal, COALESCE(b.bank_kode, '-') AS bank_kode,
                COALESCE(b.bank_kelas, '[]') AS bank_kelas,
                COALESCE(m.nama_mapel, '-') AS nama_mapel,
                j.tgl_mulai, j.jam_ke
         FROM cbt_jadwal j
         LEFT JOIN cbt_bank_soal b ON b.id_bank = j.id_bank
         LEFT JOIN master_mapel m ON m.id_mapel = b.bank_mapel_id
         WHERE j.id_tp = ? AND j.id_smt = ?
           AND (? = 0 OR j.id_jenis = ?)
           AND (? = '' OR j.tgl_mulai = ?)
         ORDER BY j.tgl_mulai ASC, j.jam_ke ASC, j.id_jadwal ASC
         LIMIT 60",
    )
    .bind(period.id_tp.to_string())
    .bind(period.id_smt.to_string())
    .bind(j_filter)
    .bind(j_filter)
    .bind(t_filter)
    .bind(t_filter)
    .fetch_all(pool)
    .await?;

    // Map ruang+sesi per kelas pada periode aktif
    let ss_rows = sqlx::query(
        "SELECT DISTINCT ss.kelas_id, ss.ruang_id, r.nama_ruang, r.kode_ruang, ss.sesi_id, se.nama_sesi
         FROM cbt_sesi_siswa ss
         INNER JOIN cbt_ruang r ON r.id_ruang = ss.ruang_id
         INNER JOIN cbt_sesi se ON se.id_sesi = ss.sesi_id
         WHERE ss.tp_id = ? AND ss.smt_id = ?
         ORDER BY ss.ruang_id ASC, ss.sesi_id ASC",
    )
    .bind(period.id_tp)
    .bind(period.id_smt)
    .fetch_all(pool)
    .await?;

    // Lookup existing pengawas
    let pw_rows = sqlx::query(
        "SELECT id_jadwal, id_ruang, id_sesi, id_guru
         FROM cbt_pengawas
         WHERE id_tp = ? AND id_smt = ?",
    )
    .bind(period.id_tp)
    .bind(period.id_smt)
    .fetch_all(pool)
    .await?;

    let mut pw_map: HashMap<(String, String, String), Vec<i32>> = HashMap::new();
    for p in pw_rows {
        let gids: Vec<i32> = get_str(&p, "id_guru")
            .split(',')
            .filter_map(|s| s.trim().parse::<i32>().ok())
            .collect();
        pw_map.insert(
            (get_str(&p, "id_jadwal"), get_str(&p, "id_ruang"), get_str(&p, "id_sesi")),
            gids,
        );
    }

    let mut slots = Vec::new();
    for j in jadwal_rows {
        let id_jadwal = get_i32(&j, "id_jadwal");
        let bank_kelas = get_str(&j, "bank_kelas");
        let target_kelas = extract_kelas_ids(&bank_kelas);
        let bank_kode = get_str(&j, "bank_kode");
        let nama_mapel = get_str(&j, "nama_mapel");
        let tgl_mulai = get_str(&j, "tgl_mulai");
        let jam_ke = get_i32(&j, "jam_ke");

        let mut seen_rs: Vec<(i32, i32, String, String, String)> = Vec::new();
        for sr in &ss_rows {
            let kls_id = get_opt_i32(sr, "kelas_id").unwrap_or(0);
            if !target_kelas.is_empty() && !target_kelas.contains(&kls_id) {
                continue;
            }
            let rid = get_i32(sr, "ruang_id");
            let sid = get_i32(sr, "sesi_id");
            if !seen_rs.iter().any(|x| x.0 == rid && x.1 == sid) {
                seen_rs.push((
                    rid,
                    sid,
                    get_str(sr, "nama_ruang"),
                    get_str(sr, "kode_ruang"),
                    get_str(sr, "nama_sesi"),
                ));
            }
        }
        // Fallback jika cbt_sesi_siswa belum diisi untuk bank tsb: tampilkan daftar ruang x sesi pertama
        if seen_rs.is_empty() {
            if let Some(se) = sesi_list.first() {
                for r in &ruang_list {
                    seen_rs.push((
                        r.id_ruang,
                        se.id_sesi,
                        r.nama_ruang.clone(),
                        r.kode_ruang.clone(),
                        se.nama_sesi.clone(),
                    ));
                }
            }
        }

        for (rid, sid, nr, kr, ns) in seen_rs {
            let gids = pw_map
                .get(&(id_jadwal.to_string(), rid.to_string(), sid.to_string()))
                .cloned()
                .unwrap_or_default();
            slots.push(PengawasSlotRow {
                id_jadwal,
                bank_kode: bank_kode.clone(),
                nama_mapel: nama_mapel.clone(),
                tgl_mulai: tgl_mulai.clone(),
                jam_ke,
                id_ruang: rid,
                nama_ruang: nr,
                kode_ruang: kr,
                id_sesi: sid,
                nama_sesi: ns,
                guru_ids: gids,
            });
        }
    }

    Ok(CbtPengawasPayload {
        jenis_list,
        tanggal_list,
        ruang_list,
        sesi_list,
        guru_list,
        slots,
    })
}

pub async fn save_pengawas(pool: &MySqlPool, req: &SavePengawasRequest) -> AppResult<u64> {
    if req.slots.is_empty() {
        return Err(AppError::BadRequest("Tidak ada data pengawas untuk disimpan.".into()));
    }
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;

    let mut tx = pool.begin().await?;
    let mut saved = 0u64;
    for s in &req.slots {
        let g_str = s
            .guru_ids
            .iter()
            .map(|id| id.to_string())
            .collect::<Vec<_>>()
            .join(",");

        let existing: Option<(i32,)> = sqlx::query_as(
            "SELECT id_pengawas FROM cbt_pengawas
             WHERE id_jadwal = ? AND id_tp = ? AND id_smt = ? AND id_ruang = ? AND id_sesi = ?
             LIMIT 1",
        )
        .bind(s.id_jadwal.to_string())
        .bind(period.id_tp)
        .bind(period.id_smt)
        .bind(s.id_ruang.to_string())
        .bind(s.id_sesi.to_string())
        .fetch_optional(&mut *tx)
        .await?;

        if let Some((pk,)) = existing {
            sqlx::query("UPDATE cbt_pengawas SET id_guru = ?, jam_ke = ? WHERE id_pengawas = ?")
                .bind(&g_str)
                .bind(s.jam_ke.to_string())
                .bind(pk)
                .execute(&mut *tx)
                .await?;
        } else {
            let pk_raw = format!(
                "{}{}{}{}{}",
                period.id_tp, period.id_smt, s.id_jadwal, s.id_ruang, s.id_sesi
            );
            let pk = pk_raw.parse::<i32>().unwrap_or_else(|_| {
                let h: i32 = (s.id_jadwal * 10000) + (s.id_ruang * 100) + s.id_sesi;
                h.abs().max(1)
            });
            sqlx::query(
                "REPLACE INTO cbt_pengawas (id_pengawas, id_jadwal, id_tp, id_smt, id_ruang, id_sesi, jam_ke, id_guru)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(pk)
            .bind(s.id_jadwal.to_string())
            .bind(period.id_tp)
            .bind(period.id_smt)
            .bind(s.id_ruang.to_string())
            .bind(s.id_sesi.to_string())
            .bind(s.jam_ke.to_string())
            .bind(&g_str)
            .execute(&mut *tx)
            .await?;
        }
        saved += 1;
    }

    tx.commit().await?;
    Ok(saved)
}

// === 8. TOKEN UJIAN CSPRNG (`cbt_token`) ===

pub async fn get_or_rotate_token(pool: &MySqlPool, allow_auto_rotate: bool) -> AppResult<TokenInfo> {
    let now_dt = Local::now().naive_local();
    let now_str = now_dt.format("%Y-%m-%d %H:%M:%S").to_string();

    if !allow_auto_rotate {
        let row = sqlx::query(
            "SELECT id_token, token, auto, jarak, COALESCE(updated, '') AS updated FROM cbt_token ORDER BY id_token ASC LIMIT 1",
        )
        .fetch_optional(pool)
        .await?;
        if let Some(r) = row {
            return Ok(TokenInfo {
                token: get_str(&r, "token"),
                auto: get_i32(&r, "auto") == 1,
                jarak_menit: get_i32(&r, "jarak").max(1),
                updated: get_str(&r, "updated"),
                server_now: now_str,
            });
        }
    }

    let mut tx = pool.begin().await?;
    let row = sqlx::query(
        "SELECT id_token, token, auto, jarak, COALESCE(updated, '') AS updated FROM cbt_token ORDER BY id_token ASC LIMIT 1 FOR UPDATE",
    )
    .fetch_optional(&mut *tx)
    .await?;

    if let Some(r) = row {
        let id_token = get_i32(&r, "id_token");
        let mut token = get_str(&r, "token");
        let auto = get_i32(&r, "auto") == 1;
        let jarak = get_i32(&r, "jarak").max(1);
        let mut updated = get_str(&r, "updated");

        if allow_auto_rotate && auto {
            let should_rotate = NaiveDateTime::parse_from_str(&updated, "%Y-%m-%d %H:%M:%S")
                .map(|prev| (now_dt - prev).num_minutes() >= i64::from(jarak))
                .unwrap_or(true);
            if should_rotate {
                token = generate_csprng_token(6);
                updated = now_str.clone();
                sqlx::query("UPDATE cbt_token SET token = ?, updated = ? WHERE id_token = ?")
                    .bind(&token)
                    .bind(&updated)
                    .bind(id_token)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        tx.commit().await?;

        Ok(TokenInfo {
            token,
            auto,
            jarak_menit: jarak,
            updated,
            server_now: now_str,
        })
    } else {
        let fresh = generate_csprng_token(6);
        sqlx::query("INSERT INTO cbt_token (token, auto, jarak, updated) VALUES (?, 0, 15, ?)")
            .bind(&fresh)
            .bind(&now_str)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(TokenInfo {
            token: fresh,
            auto: false,
            jarak_menit: 15,
            updated: now_str.clone(),
            server_now: now_str,
        })
    }
}

pub async fn save_token_settings(pool: &MySqlPool, req: &SaveTokenRequest) -> AppResult<TokenInfo> {
    let now_str = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let auto_int = if req.auto { 1 } else { 0 };
    let jarak = req.jarak_menit.clamp(1, 1440);

    let existing = sqlx::query(
        "SELECT id_token, token, COALESCE(updated, '') AS updated FROM cbt_token ORDER BY id_token ASC LIMIT 1",
    )
    .fetch_optional(pool)
    .await?;

    let (token, updated) = if let Some(r) = existing {
        let id_token = get_i32(&r, "id_token");
        let cur_token = get_str(&r, "token");
        let cur_updated = get_str(&r, "updated");

        let (new_tok, new_upd) = if req.force_new || cur_token.trim().is_empty() {
            (generate_csprng_token(6), now_str.clone())
        } else {
            (cur_token, if cur_updated.is_empty() { now_str.clone() } else { cur_updated })
        };

        sqlx::query(
            "UPDATE cbt_token SET token = ?, auto = ?, jarak = ?, updated = ? WHERE id_token = ?",
        )
        .bind(&new_tok)
        .bind(auto_int)
        .bind(jarak)
        .bind(&new_upd)
        .bind(id_token)
        .execute(pool)
        .await?;
        (new_tok, new_upd)
    } else {
        let fresh = generate_csprng_token(6);
        sqlx::query("INSERT INTO cbt_token (token, auto, jarak, updated) VALUES (?, ?, ?, ?)")
            .bind(&fresh)
            .bind(auto_int)
            .bind(jarak)
            .bind(&now_str)
            .execute(pool)
            .await?;
        (fresh, now_str.clone())
    };

    Ok(TokenInfo {
        token,
        auto: req.auto,
        jarak_menit: jarak,
        updated,
        server_now: now_str,
    })
}

#[cfg(test)]
mod tests {
    use super::{generate_csprng_token, TOKEN_ALPHABET};

    #[test]
    fn csprng_token_has_exact_length_and_safe_alphabet() {
        let t1 = generate_csprng_token(6);
        let t2 = generate_csprng_token(6);
        assert_eq!(t1.len(), 6);
        assert_eq!(t2.len(), 6);
        assert!(t1.bytes().all(|b| TOKEN_ALPHABET.contains(&b)));
        assert!(!t1.contains('0') && !t1.contains('O') && !t1.contains('1') && !t1.contains('I'));
    }
}
