use crate::db::auth_repo::get_active_period;
use crate::db::cbt_setup_repo::{list_cbt_jenis, list_cbt_ruang, list_cbt_sesi};
use crate::db::master_repo::{get_datamapel, get_datatahun, list_jurusan, list_kelas_active};
use crate::db::{get_i32, get_i64, get_opt_i32, get_str};
use crate::docx_parser::{parse_soal_docx, ImageOutputMode};
use crate::error::{AppError, AppResult};
use cbt_shared::auth::UserRole;
use cbt_shared::cbt::{
    AktivasiPayload, AktivasiPesertaRow, BankDetailPayload, BankReadyOption, BankSoalPayload,
    BankSoalRow, BulkActivateRequest, DocxImportCommitResult, GuruMapelAssignment, JadwalItem,
    JadwalPayload, ReorderSoalsRequest, SaveBankSoalRequest, SaveJadwalRequest,
    SaveSelectedSoalsRequest, SaveSoalRequest, SoalItem, TambahSoalResult,
};
use cbt_shared::legacy_codec::{extract_kelas_ids, parse_json_or_php_serialized};
use cbt_shared::master::{GuruSimpleItem, LevelKelasItem};
use chrono::{Local, Utc};
use rand::Rng;
use serde_json::json;
use sqlx::MySqlPool;
use std::collections::HashMap;
use std::path::Path;

pub async fn resolve_guru_id_for_user(
    pool: &MySqlPool,
    user_id: u32,
    username: &str,
) -> AppResult<Option<i32>> {
    let row: Option<(i32,)> = sqlx::query_as(
        "SELECT id_guru FROM master_guru WHERE id_user = ? OR username = ? LIMIT 1",
    )
    .bind(user_id as i32)
    .bind(username)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|r| r.0))
}

/// Membaca penugasan mapel -> daftar kelas milik guru dari `jabatan_guru.mapel_kelas`
/// pada periode tertentu (mendukung JSON maupun format PHP serialized legacy).
pub async fn load_guru_mapel_assignments(
    pool: &MySqlPool,
    id_guru: i32,
    id_tp: i32,
    id_smt: i32,
) -> AppResult<Vec<GuruMapelAssignment>> {
    let rows = sqlx::query(
        "SELECT COALESCE(mapel_kelas, '') AS mapel_kelas
         FROM jabatan_guru
         WHERE id_guru = ? AND id_tp = ? AND id_smt = ?",
    )
    .bind(id_guru)
    .bind(id_tp)
    .bind(id_smt)
    .fetch_all(pool)
    .await?;

    let mut by_mapel: std::collections::BTreeMap<i32, std::collections::BTreeSet<i32>> =
        std::collections::BTreeMap::new();
    for r in rows {
        let raw = get_str(&r, "mapel_kelas");
        let Some(val) = parse_json_or_php_serialized(&raw) else {
            continue;
        };
        let Some(arr) = val.as_array() else {
            continue;
        };
        for item in arr {
            let Some(mid) = item.get("id_mapel").and_then(|v| {
                v.as_i64()
                    .map(|n| n as i32)
                    .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i32>().ok()))
            }) else {
                continue;
            };
            if mid <= 0 {
                continue;
            }
            let entry = by_mapel.entry(mid).or_default();
            if let Some(km) = item.get("kelas_mapel").and_then(|v| v.as_array()) {
                for k in km {
                    if let Some(kid) = k.get("kelas").and_then(|v| {
                        v.as_i64()
                            .map(|n| n as i32)
                            .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i32>().ok()))
                    }) {
                        if kid > 0 {
                            entry.insert(kid);
                        }
                    }
                }
            }
        }
    }

    Ok(by_mapel
        .into_iter()
        .map(|(id_mapel, kset)| GuruMapelAssignment {
            id_mapel,
            kelas_ids: kset.into_iter().collect(),
        })
        .collect())
}

fn serialize_bank_kelas(ids: &[i32]) -> String {
    let arr: Vec<serde_json::Value> = ids
        .iter()
        .filter(|&&id| id > 0)
        .map(|id| json!({ "kelas_id": id.to_string() }))
        .collect();
    serde_json::to_string(&arr).unwrap_or_else(|_| "[]".to_string())
}

// === 1. BANK SOAL & SOAL ===

pub async fn get_bank_soal_payload(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    filter_tp: Option<i32>,
    filter_smt: Option<i32>,
) -> AppResult<BankSoalPayload> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;

    let selected_tp = filter_tp.filter(|&v| v > 0).unwrap_or(period.id_tp);
    let selected_smt = filter_smt.filter(|&v| v > 0).unwrap_or(period.id_smt);
    let is_arsip = selected_tp != period.id_tp || selected_smt != period.id_smt;

    let guru_filter = if role == UserRole::Guru {
        resolve_guru_id_for_user(pool, user_id, username)
            .await?
            .unwrap_or(-1)
    } else {
        0
    };

    let kelas_list = list_kelas_active(pool).await?;
    let period_kelas_rows = sqlx::query(
        "SELECT id_kelas, nama_kelas FROM master_kelas WHERE id_tp = ? AND id_smt = ?",
    )
    .bind(selected_tp)
    .bind(selected_smt)
    .fetch_all(pool)
    .await?;
    let mut kelas_map: HashMap<i32, String> = HashMap::new();
    for k in &kelas_list {
        kelas_map.insert(k.id_kelas, k.nama_kelas.clone());
    }
    for kr in period_kelas_rows {
        kelas_map.insert(get_i32(&kr, "id_kelas"), get_str(&kr, "nama_kelas"));
    }

    let rows = sqlx::query(
        "SELECT b.*, COALESCE(m.nama_mapel, '-') AS nama_mapel,
                COALESCE(g.nama_guru, 'Admin') AS nama_guru,
                (SELECT COUNT(*) FROM cbt_soal s WHERE s.bank_id = b.id_bank) AS soal_terisi,
                (SELECT COUNT(*) FROM cbt_jadwal j WHERE j.id_bank = b.id_bank) AS dipakai_jadwal,
                (SELECT COUNT(*) FROM cbt_siswa cs FORCE INDEX (id_siswa_id_jadwal_id_bank) WHERE cs.id_bank = b.id_bank) AS total_siswa
         FROM cbt_bank_soal b
         LEFT JOIN master_mapel m ON m.id_mapel = b.bank_mapel_id
         LEFT JOIN master_guru g ON g.id_guru = b.bank_guru_id
         WHERE b.id_tp = ? AND b.id_smt = ?
           AND (? = 0 OR b.bank_guru_id = ?)
         ORDER BY b.id_bank DESC",
    )
    .bind(selected_tp)
    .bind(selected_smt)
    .bind(guru_filter)
    .bind(guru_filter)
    .fetch_all(pool)
    .await?;

    let banks: Vec<BankSoalRow> = rows
        .into_iter()
        .map(|r| {
            let raw_kls = get_str(&r, "bank_kelas");
            let kls_ids = extract_kelas_ids(&raw_kls);
            let kelas_names: Vec<String> = kls_ids
                .iter()
                .filter_map(|id| kelas_map.get(id).cloned())
                .collect();
            let t_pg = get_i32(&r, "tampil_pg");
            let t_kom = get_i32(&r, "tampil_kompleks");
            let t_jod = get_i32(&r, "tampil_jodohkan");
            let t_is = get_i32(&r, "tampil_isian");
            let t_es = get_i32(&r, "tampil_esai");

            BankSoalRow {
                id_bank: get_i32(&r, "id_bank"),
                bank_kode: get_str(&r, "bank_kode"),
                bank_nama: get_str(&r, "bank_nama"),
                bank_level: get_str(&r, "bank_level"),
                bank_kelas_ids: kls_ids,
                kelas_names,
                bank_mapel_id: get_opt_i32(&r, "bank_mapel_id"),
                nama_mapel: get_str(&r, "nama_mapel"),
                bank_jurusan_id: get_i32(&r, "bank_jurusan_id"),
                bank_guru_id: get_opt_i32(&r, "bank_guru_id"),
                nama_guru: get_str(&r, "nama_guru"),
                opsi: get_i32(&r, "opsi"),
                kkm: get_i32(&r, "kkm"),
                jml_soal: get_i32(&r, "jml_soal"),
                tampil_pg: t_pg,
                bobot_pg: get_i32(&r, "bobot_pg"),
                jml_kompleks: get_i32(&r, "jml_kompleks"),
                tampil_kompleks: t_kom,
                bobot_kompleks: get_i32(&r, "bobot_kompleks"),
                jml_jodohkan: get_i32(&r, "jml_jodohkan"),
                tampil_jodohkan: t_jod,
                bobot_jodohkan: get_i32(&r, "bobot_jodohkan"),
                jml_isian: get_i32(&r, "jml_isian"),
                tampil_isian: t_is,
                bobot_isian: get_i32(&r, "bobot_isian"),
                jml_esai: get_i32(&r, "jml_esai"),
                tampil_esai: t_es,
                bobot_esai: get_i32(&r, "bobot_esai"),
                total_tampil: t_pg + t_kom + t_jod + t_is + t_es,
                soal_terisi: get_i64(&r, "soal_terisi"),
                status: get_i32(&r, "status"),
                status_soal: get_i32(&r, "status_soal"),
                soal_agama: get_str(&r, "soal_agama"),
                dipakai_jadwal: get_i64(&r, "dipakai_jadwal"),
                total_siswa: get_i64(&r, "total_siswa"),
            }
        })
        .collect();

    let jenis_list = list_cbt_jenis(pool).await?;
    let mut mapel_list = get_datamapel(pool).await?.mapel_list;
    let jurusan_list = list_jurusan(pool).await?;
    let tahun_payload = get_datatahun(pool).await?;

    let lvl_rows = sqlx::query("SELECT id_level, COALESCE(level,'') AS level FROM level_kelas ORDER BY id_level ASC")
        .fetch_all(pool)
        .await?;
    let mut level_list: Vec<LevelKelasItem> = lvl_rows
        .into_iter()
        .map(|r| LevelKelasItem {
            id_level: get_i32(&r, "id_level"),
            level: get_str(&r, "level"),
        })
        .collect();

    let guru_rows = sqlx::query(
        "SELECT id_guru, COALESCE(nip,'') AS nip, nama_guru, kode_guru FROM master_guru ORDER BY nama_guru ASC",
    )
    .fetch_all(pool)
    .await?;
    let mut guru_list: Vec<GuruSimpleItem> = guru_rows
        .into_iter()
        .map(|r| GuruSimpleItem {
            id_guru: get_i32(&r, "id_guru"),
            nip: get_str(&r, "nip"),
            nama_guru: get_str(&r, "nama_guru"),
            kode_guru: None,
        })
        .collect();

    let mut kelas_list = kelas_list;
    let mut guru_assignments: Vec<GuruMapelAssignment> = Vec::new();
    let mut current_guru_id: Option<i32> = None;

    if role == UserRole::Guru {
        if guru_filter > 0 {
            current_guru_id = Some(guru_filter);
            guru_list.retain(|g| g.id_guru == guru_filter);

            // Penugasan mapel & kelas guru dari jabatan_guru (fallback periode aktif bila melihat arsip)
            let mut assigns =
                load_guru_mapel_assignments(pool, guru_filter, selected_tp, selected_smt).await?;
            if assigns.is_empty() && (selected_tp != period.id_tp || selected_smt != period.id_smt) {
                assigns =
                    load_guru_mapel_assignments(pool, guru_filter, period.id_tp, period.id_smt)
                        .await?;
            }

            let mut allowed_mapels: std::collections::HashSet<i32> =
                assigns.iter().map(|a| a.id_mapel).collect();
            let mut allowed_kelas: std::collections::HashSet<i32> = assigns
                .iter()
                .flat_map(|a| a.kelas_ids.iter().copied())
                .collect();

            // Pastikan mapel/kelas dari bank soal eksisting milik guru juga tetap terlihat saat filter/edit
            for b in &banks {
                if let Some(mid) = b.bank_mapel_id.filter(|&x| x > 0) {
                    allowed_mapels.insert(mid);
                }
                for &kid in &b.bank_kelas_ids {
                    if kid > 0 {
                        allowed_kelas.insert(kid);
                    }
                }
            }

            mapel_list.retain(|m| allowed_mapels.contains(&m.id_mapel));
            kelas_list.retain(|k| allowed_kelas.contains(&k.id_kelas));

            let mut allowed_levels: std::collections::HashSet<String> = kelas_list
                .iter()
                .map(|k| k.level_id.to_string())
                .collect();
            for b in &banks {
                if !b.bank_level.trim().is_empty() {
                    allowed_levels.insert(b.bank_level.trim().to_string());
                }
            }
            if !allowed_levels.is_empty() {
                level_list.retain(|lv| allowed_levels.contains(lv.level.trim()));
            }

            guru_assignments = assigns;
        } else {
            guru_list.clear();
            mapel_list.clear();
            kelas_list.clear();
            level_list.clear();
        }
    }

    Ok(BankSoalPayload {
        banks,
        jenis_list,
        mapel_list,
        jurusan_list,
        kelas_list,
        level_list,
        guru_list,
        tahun_list: tahun_payload.tahun_list,
        semester_list: tahun_payload.semester_list,
        selected_tp_id: selected_tp,
        selected_smt_id: selected_smt,
        active_tp_id: period.id_tp,
        active_smt_id: period.id_smt,
        is_arsip,
        guru_assignments,
        current_guru_id,
    })
}

pub async fn refresh_bank_soal_status(pool: &MySqlPool, id_bank: i32) -> AppResult<()> {
    let bank = sqlx::query(
        "SELECT tampil_pg, tampil_kompleks, tampil_jodohkan, tampil_isian, tampil_esai FROM cbt_bank_soal WHERE id_bank = ? LIMIT 1",
    )
    .bind(id_bank)
    .fetch_optional(pool)
    .await?;
    let Some(b) = bank else {
        return Ok(());
    };

    let c1: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM cbt_soal WHERE bank_id = ? AND jenis = 1 AND tampilkan = 1").bind(id_bank).fetch_one(pool).await?;
    let c2: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM cbt_soal WHERE bank_id = ? AND jenis = 2 AND tampilkan = 1").bind(id_bank).fetch_one(pool).await?;
    let c3: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM cbt_soal WHERE bank_id = ? AND jenis = 3 AND tampilkan = 1").bind(id_bank).fetch_one(pool).await?;
    let c4: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM cbt_soal WHERE bank_id = ? AND jenis = 4 AND tampilkan = 1").bind(id_bank).fetch_one(pool).await?;
    let c5: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM cbt_soal WHERE bank_id = ? AND jenis = 5 AND tampilkan = 1").bind(id_bank).fetch_one(pool).await?;

    let tp1 = get_i64(&b, "tampil_pg");
    let tp2 = get_i64(&b, "tampil_kompleks");
    let tp3 = get_i64(&b, "tampil_jodohkan");
    let tp4 = get_i64(&b, "tampil_isian");
    let tp5 = get_i64(&b, "tampil_esai");

    let ready = (tp1 + tp2 + tp3 + tp4 + tp5 > 0)
        && c1.0 >= tp1
        && c2.0 >= tp2
        && c3.0 >= tp3
        && c4.0 >= tp4
        && c5.0 >= tp5;

    sqlx::query(
        "UPDATE cbt_bank_soal
         SET jml_soal = ?, jml_kompleks = ?, jml_jodohkan = ?, jml_isian = ?, jml_esai = ?, status_soal = ?
         WHERE id_bank = ?",
    )
    .bind(c1.0 as i32)
    .bind(c2.0 as i32)
    .bind(c3.0 as i32)
    .bind(c4.0 as i32)
    .bind(c5.0 as i32)
    .bind(if ready { 1 } else { 0 })
    .bind(id_bank)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn save_bank_soal(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    req: &SaveBankSoalRequest,
) -> AppResult<i32> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;

    let guru_id = if role == UserRole::Guru {
        let Some(gid) = resolve_guru_id_for_user(pool, user_id, username).await? else {
            return Err(AppError::Forbidden(
                "Akun guru tidak terhubung ke profil master_guru.".into(),
            ));
        };
        if req.bank_mapel_id <= 0 {
            return Err(AppError::BadRequest("Mata pelajaran wajib dipilih.".into()));
        }
        // Validasi mapel & kelas sesuai penugasan jabatan_guru periode aktif
        let assigns =
            load_guru_mapel_assignments(pool, gid, period.id_tp, period.id_smt).await?;
        if !assigns.is_empty() {
            let Some(a) = assigns.iter().find(|x| x.id_mapel == req.bank_mapel_id) else {
                return Err(AppError::Forbidden(
                    "Anda hanya dapat membuat/mengubah bank soal untuk mata pelajaran yang Anda ampu."
                        .into(),
                ));
            };
            if !a.kelas_ids.is_empty() && !req.bank_kelas_ids.is_empty() {
                let bad_kls = req
                    .bank_kelas_ids
                    .iter()
                    .any(|kid| *kid > 0 && !a.kelas_ids.contains(kid));
                if bad_kls {
                    return Err(AppError::Forbidden(
                        "Terdapat kelas yang bukan termasuk rombel penugasan Anda untuk mata pelajaran ini."
                            .into(),
                    ));
                }
            }
        }
        Some(gid)
    } else {
        req.bank_guru_id.filter(|&x| x > 0)
    };

    let bank_kelas_json = serialize_bank_kelas(&req.bank_kelas_ids);
    let nama_bank = req
        .bank_nama
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(req.bank_kode.trim());
    let soal_agama_opt: Option<&str> = req
        .soal_agama
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let soal_agama = soal_agama_opt.unwrap_or("-");

    let id_bank = if let Some(id) = req.id_bank.filter(|&x| x > 0) {
        if role == UserRole::Guru {
            let Some(gid) = guru_id else {
                return Err(AppError::Forbidden(
                    "Akun guru tidak terhubung ke profil master_guru.".into(),
                ));
            };
            let owner: Option<(Option<i32>,)> =
                sqlx::query_as("SELECT bank_guru_id FROM cbt_bank_soal WHERE id_bank = ? LIMIT 1")
                    .bind(id)
                    .fetch_optional(pool)
                    .await?;
            if owner.and_then(|o| o.0) != Some(gid) {
                return Err(AppError::Forbidden(
                    "Anda tidak memiliki hak mengedit bank soal milik guru lain.".into(),
                ));
            }
        }
        let dup: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM cbt_bank_soal WHERE bank_kode = ? AND id_bank <> ?",
        )
        .bind(req.bank_kode.trim())
        .bind(id)
        .fetch_one(pool)
        .await?;
        if dup.0 > 0 {
            return Err(AppError::Conflict(format!(
                "Kode bank soal '{}' sudah dipakai bank lain.",
                req.bank_kode.trim()
            )));
        }
        sqlx::query(
            "UPDATE cbt_bank_soal
             SET bank_jenis_id = COALESCE(?, bank_jenis_id), bank_kode = ?, bank_nama = ?, bank_level = ?, bank_kelas = ?,
                 bank_mapel_id = ?, bank_jurusan_id = COALESCE(?, bank_jurusan_id), bank_guru_id = COALESCE(?, bank_guru_id),
                 opsi = ?, kkm = COALESCE(?, kkm), tampil_pg = ?, bobot_pg = ?,
                 tampil_kompleks = ?, bobot_kompleks = ?,
                 tampil_jodohkan = ?, bobot_jodohkan = ?,
                 tampil_isian = ?, bobot_isian = ?,
                 tampil_esai = ?, bobot_esai = ?,
                 status = ?, soal_agama = COALESCE(?, soal_agama)
             WHERE id_bank = ?",
        )
        .bind(req.bank_jenis_id.filter(|&v| v > 0))
        .bind(req.bank_kode.trim())
        .bind(nama_bank)
        .bind(req.bank_level.trim())
        .bind(&bank_kelas_json)
        .bind(req.bank_mapel_id)
        .bind(req.bank_jurusan_id.filter(|&v| v > 0))
        .bind(guru_id)
        .bind(req.opsi.clamp(2, 5))
        .bind(req.kkm.filter(|&v| v > 0))
        .bind(req.tampil_pg.max(0))
        .bind(req.bobot_pg.max(0))
        .bind(req.tampil_kompleks.max(0))
        .bind(req.bobot_kompleks.max(0))
        .bind(req.tampil_jodohkan.max(0))
        .bind(req.bobot_jodohkan.max(0))
        .bind(req.tampil_isian.max(0))
        .bind(req.bobot_isian.max(0))
        .bind(req.tampil_esai.max(0))
        .bind(req.bobot_esai.max(0))
        .bind(req.status)
        .bind(soal_agama_opt)
        .bind(id)
        .execute(pool)
        .await?;
        id
    } else {
        let dup: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM cbt_bank_soal WHERE bank_kode = ?")
            .bind(req.bank_kode.trim())
            .fetch_one(pool)
            .await?;
        if dup.0 > 0 {
            return Err(AppError::Conflict(format!(
                "Kode bank soal '{}' sudah terdaftar.",
                req.bank_kode.trim()
            )));
        }

        let res = sqlx::query(
            "INSERT INTO cbt_bank_soal
             (bank_jenis_id, bank_kode, bank_level, bank_kelas, bank_mapel_id, bank_jurusan_id,
              bank_guru_id, bank_nama, kkm, jml_soal, tampil_pg, bobot_pg, jml_esai, tampil_esai,
              bobot_esai, opsi, status, soal_agama, id_tp, id_smt, deskripsi,
              jml_kompleks, tampil_kompleks, bobot_kompleks,
              jml_jodohkan, tampil_jodohkan, bobot_jodohkan,
              jml_isian, tampil_isian, bobot_isian, status_soal)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, '', ?, ?, ?, ?, ?, ?, ?, ?, ?, 0)",
        )
        .bind(req.bank_jenis_id.unwrap_or(0))
        .bind(req.bank_kode.trim())
        .bind(req.bank_level.trim())
        .bind(&bank_kelas_json)
        .bind(req.bank_mapel_id)
        .bind(req.bank_jurusan_id.unwrap_or(0))
        .bind(guru_id)
        .bind(nama_bank)
        .bind(req.kkm.unwrap_or(75))
        .bind(req.tampil_pg.max(0))
        .bind(req.tampil_pg.max(0))
        .bind(req.bobot_pg.max(0))
        .bind(req.tampil_esai.max(0))
        .bind(req.tampil_esai.max(0))
        .bind(req.bobot_esai.max(0))
        .bind(req.opsi.clamp(2, 5))
        .bind(req.status)
        .bind(soal_agama)
        .bind(period.id_tp)
        .bind(period.id_smt)
        .bind(req.tampil_kompleks.max(0))
        .bind(req.tampil_kompleks.max(0))
        .bind(req.bobot_kompleks.max(0))
        .bind(req.tampil_jodohkan.max(0))
        .bind(req.tampil_jodohkan.max(0))
        .bind(req.bobot_jodohkan.max(0))
        .bind(req.tampil_isian.max(0))
        .bind(req.tampil_isian.max(0))
        .bind(req.bobot_isian.max(0))
        .execute(pool)
        .await?;
        res.last_insert_id() as i32
    };

    refresh_bank_soal_status(pool, id_bank).await?;
    Ok(id_bank)
}

pub async fn delete_bank_soal_ids(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    ids: &[i32],
) -> AppResult<u64> {
    if ids.is_empty() {
        return Err(AppError::BadRequest("Pilih minimal satu bank soal.".into()));
    }
    let guru_id = if role == UserRole::Guru {
        resolve_guru_id_for_user(pool, user_id, username).await?
    } else {
        None
    };

    let mut tx = pool.begin().await?;
    let mut deleted = 0u64;
    for &id in ids {
        if role == UserRole::Guru {
            let Some(gid) = guru_id else {
                return Err(AppError::Forbidden(
                    "Akun guru tidak terhubung ke profil master_guru.".into(),
                ));
            };
            let owner: Option<(Option<i32>,)> =
                sqlx::query_as("SELECT bank_guru_id FROM cbt_bank_soal WHERE id_bank = ? LIMIT 1")
                    .bind(id)
                    .fetch_optional(&mut *tx)
                    .await?;
            if owner.and_then(|o| o.0) != Some(gid) {
                return Err(AppError::Forbidden(
                    "Anda tidak berhak menghapus bank soal milik guru lain.".into(),
                ));
            }
        }
        let used: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM cbt_jadwal WHERE id_bank = ?")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
        if used.0 > 0 {
            return Err(AppError::Conflict(format!(
                "Bank soal ID {id} masih dipakai oleh {} jadwal ujian.",
                used.0
            )));
        }
        sqlx::query("DELETE FROM cbt_soal WHERE bank_id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        let res = sqlx::query("DELETE FROM cbt_bank_soal WHERE id_bank = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        deleted += res.rows_affected();
    }
    tx.commit().await?;
    Ok(deleted)
}

pub async fn get_bank_detail(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_bank: i32,
) -> AppResult<BankDetailPayload> {
    let r = sqlx::query(
        "SELECT b.*, COALESCE(m.nama_mapel, '-') AS nama_mapel,
                COALESCE(g.nama_guru, 'Admin') AS nama_guru,
                (SELECT COUNT(*) FROM cbt_soal s WHERE s.bank_id = b.id_bank) AS soal_terisi,
                (SELECT COUNT(*) FROM cbt_jadwal j WHERE j.id_bank = b.id_bank) AS dipakai_jadwal,
                (SELECT COUNT(*) FROM cbt_siswa cs FORCE INDEX (id_siswa_id_jadwal_id_bank) WHERE cs.id_bank = b.id_bank) AS total_siswa
         FROM cbt_bank_soal b
         LEFT JOIN master_mapel m ON m.id_mapel = b.bank_mapel_id
         LEFT JOIN master_guru g ON g.id_guru = b.bank_guru_id
         WHERE b.id_bank = ? LIMIT 1",
    )
    .bind(id_bank)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Bank soal tidak ditemukan.".into()))?;

    if role == UserRole::Guru {
        let Some(gid) = resolve_guru_id_for_user(pool, user_id, username).await? else {
            return Err(AppError::Forbidden(
                "Akun guru tidak terhubung ke profil master_guru.".into(),
            ));
        };
        if get_opt_i32(&r, "bank_guru_id") != Some(gid) {
            return Err(AppError::NotFound(
                "Bank soal tidak ditemukan atau akses ditolak.".into(),
            ));
        }
    }

    let bank_tp = get_i32(&r, "id_tp");
    let bank_smt = get_i32(&r, "id_smt");
    let kls_rows = sqlx::query(
        "SELECT id_kelas, nama_kelas FROM master_kelas WHERE (id_tp = ? AND id_smt = ?) OR id_kelas > 0",
    )
    .bind(bank_tp)
    .bind(bank_smt)
    .fetch_all(pool)
    .await?;
    let mut kelas_map: HashMap<i32, String> = HashMap::new();
    for kr in kls_rows {
        kelas_map.insert(get_i32(&kr, "id_kelas"), get_str(&kr, "nama_kelas"));
    }

    let raw_kls = get_str(&r, "bank_kelas");
    let kls_ids = extract_kelas_ids(&raw_kls);
    let kelas_names: Vec<String> = kls_ids
        .iter()
        .filter_map(|id| kelas_map.get(id).cloned())
        .collect();
    let t_pg = get_i32(&r, "tampil_pg");
    let t_kom = get_i32(&r, "tampil_kompleks");
    let t_jod = get_i32(&r, "tampil_jodohkan");
    let t_is = get_i32(&r, "tampil_isian");
    let t_es = get_i32(&r, "tampil_esai");
    let total_siswa = get_i64(&r, "total_siswa");

    let bank = BankSoalRow {
        id_bank: get_i32(&r, "id_bank"),
        bank_kode: get_str(&r, "bank_kode"),
        bank_nama: get_str(&r, "bank_nama"),
        bank_level: get_str(&r, "bank_level"),
        bank_kelas_ids: kls_ids,
        kelas_names,
        bank_mapel_id: get_opt_i32(&r, "bank_mapel_id"),
        nama_mapel: get_str(&r, "nama_mapel"),
        bank_jurusan_id: get_i32(&r, "bank_jurusan_id"),
        bank_guru_id: get_opt_i32(&r, "bank_guru_id"),
        nama_guru: get_str(&r, "nama_guru"),
        opsi: get_i32(&r, "opsi"),
        kkm: get_i32(&r, "kkm"),
        jml_soal: get_i32(&r, "jml_soal"),
        tampil_pg: t_pg,
        bobot_pg: get_i32(&r, "bobot_pg"),
        jml_kompleks: get_i32(&r, "jml_kompleks"),
        tampil_kompleks: t_kom,
        bobot_kompleks: get_i32(&r, "bobot_kompleks"),
        jml_jodohkan: get_i32(&r, "jml_jodohkan"),
        tampil_jodohkan: t_jod,
        bobot_jodohkan: get_i32(&r, "bobot_jodohkan"),
        jml_isian: get_i32(&r, "jml_isian"),
        tampil_isian: t_is,
        bobot_isian: get_i32(&r, "bobot_isian"),
        jml_esai: get_i32(&r, "jml_esai"),
        tampil_esai: t_es,
        bobot_esai: get_i32(&r, "bobot_esai"),
        total_tampil: t_pg + t_kom + t_jod + t_is + t_es,
        soal_terisi: get_i64(&r, "soal_terisi"),
        status: get_i32(&r, "status"),
        status_soal: get_i32(&r, "status_soal"),
        soal_agama: get_str(&r, "soal_agama"),
        dipakai_jadwal: get_i64(&r, "dipakai_jadwal"),
        total_siswa,
    };

    let rows = sqlx::query(
        "SELECT s.id_soal, COALESCE(s.bank_id,0) AS bank_id, COALESCE(s.mapel_id,0) AS mapel_id,
                s.jenis, COALESCE(s.nomor_soal,0) AS nomor_soal,
                COALESCE(s.soal,'') AS soal,
                COALESCE(s.opsi_a,'') AS opsi_a, COALESCE(s.opsi_b,'') AS opsi_b,
                COALESCE(s.opsi_c,'') AS opsi_c, COALESCE(s.opsi_d,'') AS opsi_d,
                COALESCE(s.opsi_e,'') AS opsi_e,
                COALESCE(s.jawaban,'') AS jawaban, s.tampilkan,
                m.id_tp_kurmer, tp.kode_tp, m.level_kognitif,
                CAST(m.skor_maksimal AS DOUBLE) AS skor_maksimal,
                m.scoring_mode, m.rubrik_penilaian, m.penjelasan_kunci, m.sumber_soal
         FROM cbt_soal s
         LEFT JOIN cbt_soal_kurmer_meta m ON m.id_soal = s.id_soal
         LEFT JOIN kurmer_tujuan_pembelajaran tp ON tp.id_tp_kurmer = m.id_tp_kurmer
         WHERE s.bank_id = ?
         ORDER BY s.jenis ASC, s.nomor_soal ASC, s.id_soal ASC",
    )
    .bind(id_bank)
    .fetch_all(pool)
    .await?;

    let mut count_pg = 0i64;
    let mut count_kompleks = 0i64;
    let mut count_jodohkan = 0i64;
    let mut count_isian = 0i64;
    let mut count_esai = 0i64;

    let soals: Vec<SoalItem> = rows
        .into_iter()
        .map(|r| {
            let jenis = get_i32(&r, "jenis");
            let tampil = get_i32(&r, "tampilkan");
            if tampil == 1 {
                match jenis {
                    1 => count_pg += 1,
                    2 => count_kompleks += 1,
                    3 => count_jodohkan += 1,
                    4 => count_isian += 1,
                    5 => count_esai += 1,
                    _ => {}
                }
            }
            SoalItem {
                id_soal: get_i32(&r, "id_soal"),
                bank_id: get_i32(&r, "bank_id"),
                mapel_id: get_i32(&r, "mapel_id"),
                jenis,
                nomor_soal: get_i32(&r, "nomor_soal"),
                soal: get_str(&r, "soal"),
                opsi_a: get_str(&r, "opsi_a"),
                opsi_b: get_str(&r, "opsi_b"),
                opsi_c: get_str(&r, "opsi_c"),
                opsi_d: get_str(&r, "opsi_d"),
                opsi_e: get_str(&r, "opsi_e"),
                jawaban: get_str(&r, "jawaban"),
                tampilkan: tampil,
                id_tp_kurmer: get_opt_i32(&r, "id_tp_kurmer"),
                kode_tp: crate::db::get_opt_str(&r, "kode_tp"),
                level_kognitif: crate::db::get_opt_str(&r, "level_kognitif"),
                skor_maksimal: crate::db::get_opt_f64(&r, "skor_maksimal"),
                scoring_mode: crate::db::get_opt_str(&r, "scoring_mode"),
                rubrik_penilaian: crate::db::get_opt_str(&r, "rubrik_penilaian"),
                penjelasan_kunci: crate::db::get_opt_str(&r, "penjelasan_kunci"),
                sumber_soal: crate::db::get_opt_str(&r, "sumber_soal"),
            }
        })
        .collect();

    Ok(BankDetailPayload {
        bank,
        soals,
        count_pg,
        count_kompleks,
        count_jodohkan,
        count_isian,
        count_esai,
        total_siswa,
    })
}

/// Paritas `Cbtbanksoal::saveSelected()` — pilih butir soal yang ditampilkan pada ujian & perbarui `status_soal`.
pub async fn save_selected_soals(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_bank: i32,
    req: &SaveSelectedSoalsRequest,
) -> AppResult<usize> {
    if !(1..=5).contains(&req.jenis) {
        return Err(AppError::BadRequest("Jenis soal tidak valid (1..5).".into()));
    }
    let (_mapel_id, targets) =
        verify_bank_write_access(pool, role, user_id, username, id_bank).await?;

    let used_jadwal: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM cbt_jadwal WHERE id_bank = ?")
        .bind(id_bank)
        .fetch_one(pool)
        .await?;
    let used_siswa: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM cbt_siswa FORCE INDEX (id_siswa_id_jadwal_id_bank) WHERE id_bank = ?",
    )
    .bind(id_bank)
    .fetch_one(pool)
    .await?;
    if used_jadwal.0 > 0 || used_siswa.0 > 0 {
        return Err(AppError::Conflict(
            "Soal sudah dijadwalkan atau digunakan siswa, tidak bisa memilih ulang butir soal.".into(),
        ));
    }

    let expected = targets[(req.jenis - 1) as usize].max(0) as usize;
    if req.checked_ids.len() != expected {
        return Err(AppError::BadRequest(format!(
            "Jumlah soal terpilih: {}, seharusnya: {expected}.",
            req.checked_ids.len()
        )));
    }

    let mut tx = pool.begin().await?;
    let mut updated = 0usize;
    for &sid in &req.checked_ids {
        let res = sqlx::query(
            "UPDATE cbt_soal SET tampilkan = 1 WHERE id_soal = ? AND bank_id = ? AND jenis = ?",
        )
        .bind(sid)
        .bind(id_bank)
        .bind(req.jenis)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() > 0 {
            updated += 1;
        }
    }
    for &sid in &req.unchecked_ids {
        sqlx::query(
            "UPDATE cbt_soal SET tampilkan = 0 WHERE id_soal = ? AND bank_id = ? AND jenis = ?",
        )
        .bind(sid)
        .bind(id_bank)
        .bind(req.jenis)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    refresh_bank_soal_status(pool, id_bank).await?;
    Ok(updated)
}

/// Paritas `Cbtbanksoal::resetNumber()` — urutkan ulang `nomor_soal = 1..N`.
pub async fn reorder_soals(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_bank: i32,
    req: &ReorderSoalsRequest,
) -> AppResult<usize> {
    if !(1..=5).contains(&req.jenis) || req.ordered_ids.is_empty() {
        return Err(AppError::BadRequest("Daftar urutan soal tidak valid.".into()));
    }
    let _ = verify_bank_write_access(pool, role, user_id, username, id_bank).await?;
    let mut tx = pool.begin().await?;
    for (idx, &sid) in req.ordered_ids.iter().enumerate() {
        sqlx::query(
            "UPDATE cbt_soal SET nomor_soal = ? WHERE id_soal = ? AND bank_id = ? AND jenis = ?",
        )
        .bind((idx + 1) as i32)
        .bind(sid)
        .bind(id_bank)
        .bind(req.jenis)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(req.ordered_ids.len())
}

/// Paritas `Cbtbanksoal::copyBankSoal($id_bank)` — salin bank soal & seluruh butir soal ke TP/Semester aktif.
pub async fn copy_bank_soal(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_bank: i32,
) -> AppResult<i32> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;

    let src = sqlx::query("SELECT * FROM cbt_bank_soal WHERE id_bank = ? LIMIT 1")
        .bind(id_bank)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Bank soal sumber tidak ditemukan.".into()))?;

    if role == UserRole::Guru {
        let Some(gid) = resolve_guru_id_for_user(pool, user_id, username).await? else {
            return Err(AppError::Forbidden(
                "Akun guru tidak terhubung ke profil master_guru.".into(),
            ));
        };
        if get_opt_i32(&src, "bank_guru_id") != Some(gid) {
            return Err(AppError::Forbidden(
                "Anda tidak memiliki hak menyalin bank soal milik guru lain.".into(),
            ));
        }
    }

    // Petakan kode kelas lama ke ID kelas di periode aktif (paritas Cbtbanksoal::copyBankSoal)
    let old_kls_ids = extract_kelas_ids(&get_str(&src, "bank_kelas"));
    let norm = |s: &str| -> String {
        s.chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_ascii_lowercase()
    };
    let mut old_codes = Vec::new();
    for oid in old_kls_ids {
        if let Some((kode,)) = sqlx::query_as::<_, (String,)>(
            "SELECT COALESCE(kode_kelas,'') FROM master_kelas WHERE id_kelas = ? LIMIT 1",
        )
        .bind(oid)
        .fetch_optional(pool)
        .await?
        {
            old_codes.push(norm(&kode));
        }
    }
    let active_kelas = list_kelas_active(pool).await?;
    let mapped_ids: Vec<i32> = active_kelas
        .iter()
        .filter(|k| old_codes.contains(&norm(&k.kode_kelas)))
        .map(|k| k.id_kelas)
        .collect();
    let new_kelas_json = serialize_bank_kelas(&mapped_ids);

    let suffix: String = {
        let mut rng = rand::thread_rng();
        const ALPH: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
        (0..4).map(|_| ALPH[rng.gen_range(0..ALPH.len())] as char).collect()
    };
    let new_kode = format!("{}_{}", get_str(&src, "bank_kode"), suffix);
    let now_dt = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let now_ts = Utc::now().timestamp() as i32;

    let mut tx = pool.begin().await?;
    let res = sqlx::query(
        "INSERT INTO cbt_bank_soal
         (bank_jenis_id, bank_kode, bank_nama, bank_level, bank_kelas, bank_mapel_id, bank_jurusan_id,
          bank_guru_id, id_tp, id_smt, opsi, kkm, jml_soal, tampil_pg, bobot_pg,
          jml_kompleks, tampil_kompleks, bobot_kompleks, jml_jodohkan, tampil_jodohkan, bobot_jodohkan,
          jml_isian, tampil_isian, bobot_isian, jml_esai, tampil_esai, bobot_esai,
          date, status, status_soal, soal_agama)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(get_i32(&src, "bank_jenis_id"))
    .bind(&new_kode)
    .bind(get_str(&src, "bank_nama"))
    .bind(get_str(&src, "bank_level"))
    .bind(&new_kelas_json)
    .bind(get_opt_i32(&src, "bank_mapel_id"))
    .bind(get_i32(&src, "bank_jurusan_id"))
    .bind(get_opt_i32(&src, "bank_guru_id"))
    .bind(period.id_tp)
    .bind(period.id_smt)
    .bind(get_i32(&src, "opsi"))
    .bind(get_i32(&src, "kkm"))
    .bind(get_i32(&src, "jml_soal"))
    .bind(get_i32(&src, "tampil_pg"))
    .bind(get_i32(&src, "bobot_pg"))
    .bind(get_i32(&src, "jml_kompleks"))
    .bind(get_i32(&src, "tampil_kompleks"))
    .bind(get_i32(&src, "bobot_kompleks"))
    .bind(get_i32(&src, "jml_jodohkan"))
    .bind(get_i32(&src, "tampil_jodohkan"))
    .bind(get_i32(&src, "bobot_jodohkan"))
    .bind(get_i32(&src, "jml_isian"))
    .bind(get_i32(&src, "tampil_isian"))
    .bind(get_i32(&src, "bobot_isian"))
    .bind(get_i32(&src, "jml_esai"))
    .bind(get_i32(&src, "tampil_esai"))
    .bind(get_i32(&src, "bobot_esai"))
    .bind(&now_dt)
    .bind(get_i32(&src, "status"))
    .bind(get_i32(&src, "status_soal"))
    .bind(get_str(&src, "soal_agama"))
    .execute(&mut *tx)
    .await?;

    let new_bank_id = res.last_insert_id() as i32;

    sqlx::query(
        "INSERT INTO cbt_soal
         (bank_id, mapel_id, jenis, nomor_soal, file, file1, tipe_file, soal,
          opsi_a, opsi_b, opsi_c, opsi_d, opsi_e, file_a, file_b, file_c, file_d, file_e,
          jawaban, created_on, updated_on, tampilkan, deskripsi, kesulitan, timer, timer_menit)
         SELECT ?, mapel_id, jenis, nomor_soal, file, file1, tipe_file, soal,
                opsi_a, opsi_b, opsi_c, opsi_d, opsi_e, file_a, file_b, file_c, file_d, file_e,
                jawaban, ?, ?, tampilkan, deskripsi, kesulitan, timer, timer_menit
         FROM cbt_soal
         WHERE bank_id = ?",
    )
    .bind(new_bank_id)
    .bind(now_ts)
    .bind(now_ts)
    .bind(id_bank)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    refresh_bank_soal_status(pool, new_bank_id).await?;
    Ok(new_bank_id)
}

/// Paritas `Cbtbanksoal::tambahSoal()` — membuat slot butir soal baru dengan nomor berikutnya (`tampilkan = 0`).
pub async fn tambah_soal(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_bank: i32,
    jenis: i32,
) -> AppResult<TambahSoalResult> {
    if !(1..=5).contains(&jenis) {
        return Err(AppError::BadRequest(
            "Jenis soal tidak valid (harus 1..5).".into(),
        ));
    }
    let (mapel_id, _targets) =
        verify_bank_write_access(pool, role, user_id, username, id_bank).await?;
    let max_no: (i32,) = sqlx::query_as(
        "SELECT COALESCE(MAX(nomor_soal), 0) FROM cbt_soal WHERE bank_id = ? AND jenis = ?",
    )
    .bind(id_bank)
    .bind(jenis)
    .fetch_one(pool)
    .await?;
    let next_no = max_no.0 + 1;
    let now_ts = Utc::now().timestamp() as i32;

    let res = sqlx::query(
        "INSERT INTO cbt_soal
         (bank_id, mapel_id, jenis, nomor_soal, soal, opsi_a, opsi_b, opsi_c, opsi_d, opsi_e,
          jawaban, created_on, updated_on, tampilkan, deskripsi, kesulitan, timer, timer_menit)
         VALUES (?, ?, ?, ?, '', '', '', '', '', '', '', ?, ?, 0, '', 8, 0, 0)",
    )
    .bind(id_bank)
    .bind(mapel_id)
    .bind(jenis)
    .bind(next_no)
    .bind(now_ts)
    .bind(now_ts)
    .execute(pool)
    .await?;

    let id_soal = res.last_insert_id() as i32;
    refresh_bank_soal_status(pool, id_bank).await?;
    Ok(TambahSoalResult {
        id_soal,
        nomor_soal: next_no,
        jenis,
    })
}

pub async fn save_soal(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    req: &SaveSoalRequest,
) -> AppResult<i32> {
    let bank_row = sqlx::query(
        "SELECT bank_guru_id, COALESCE(bank_mapel_id, 0) AS bank_mapel_id FROM cbt_bank_soal WHERE id_bank = ? LIMIT 1",
    )
    .bind(req.bank_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Bank soal tidak ditemukan.".into()))?;

    if !(1..=5).contains(&req.jenis) {
        return Err(AppError::BadRequest(
            "Jenis soal tidak valid (harus 1..5).".into(),
        ));
    }

    if role == UserRole::Guru {
        let Some(gid) = resolve_guru_id_for_user(pool, user_id, username).await? else {
            return Err(AppError::Forbidden(
                "Akun guru tidak terhubung ke profil master_guru.".into(),
            ));
        };
        if get_opt_i32(&bank_row, "bank_guru_id") != Some(gid) {
            return Err(AppError::Forbidden(
                "Anda tidak berhak mengubah soal milik guru lain.".into(),
            ));
        }
    }

    let mapel_id = get_i32(&bank_row, "bank_mapel_id");
    let now_ts = Utc::now().timestamp() as i32;

    // Resolve existing id_soal (baik dikirim eksplisit maupun berdasarkan (bank_id, jenis, nomor_soal))
    let existing_id: Option<i32> = if let Some(id) = req.id_soal.filter(|&x| x > 0) {
        Some(id)
    } else {
        sqlx::query_as::<_, (i32,)>(
            "SELECT id_soal FROM cbt_soal WHERE bank_id = ? AND jenis = ? AND nomor_soal = ? LIMIT 1",
        )
        .bind(req.bank_id)
        .bind(req.jenis)
        .bind(req.nomor_soal)
        .fetch_optional(pool)
        .await?
        .map(|r| r.0)
    };

    let id_soal = if let Some(id) = existing_id {
        if req.preserve_tampilkan {
            sqlx::query(
                "UPDATE cbt_soal
                 SET jenis = ?, nomor_soal = ?, soal = ?, opsi_a = ?, opsi_b = ?, opsi_c = ?,
                     opsi_d = ?, opsi_e = ?, jawaban = ?, updated_on = ?
                 WHERE id_soal = ? AND bank_id = ?",
            )
            .bind(req.jenis)
            .bind(req.nomor_soal)
            .bind(&req.soal)
            .bind(&req.opsi_a)
            .bind(&req.opsi_b)
            .bind(&req.opsi_c)
            .bind(&req.opsi_d)
            .bind(&req.opsi_e)
            .bind(&req.jawaban)
            .bind(now_ts)
            .bind(id)
            .bind(req.bank_id)
            .execute(pool)
            .await?;
        } else {
            sqlx::query(
                "UPDATE cbt_soal
                 SET jenis = ?, nomor_soal = ?, soal = ?, opsi_a = ?, opsi_b = ?, opsi_c = ?,
                     opsi_d = ?, opsi_e = ?, jawaban = ?, updated_on = ?, tampilkan = ?
                 WHERE id_soal = ? AND bank_id = ?",
            )
            .bind(req.jenis)
            .bind(req.nomor_soal)
            .bind(&req.soal)
            .bind(&req.opsi_a)
            .bind(&req.opsi_b)
            .bind(&req.opsi_c)
            .bind(&req.opsi_d)
            .bind(&req.opsi_e)
            .bind(&req.jawaban)
            .bind(now_ts)
            .bind(req.tampilkan)
            .bind(id)
            .bind(req.bank_id)
            .execute(pool)
            .await?;
        }
        id
    } else {
        let res = sqlx::query(
            "INSERT INTO cbt_soal
             (bank_id, mapel_id, jenis, nomor_soal, soal, opsi_a, opsi_b, opsi_c, opsi_d, opsi_e,
              jawaban, created_on, updated_on, tampilkan, deskripsi, kesulitan, timer, timer_menit)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, '', 1, 0, 0)",
        )
        .bind(req.bank_id)
        .bind(mapel_id)
        .bind(req.jenis)
        .bind(req.nomor_soal)
        .bind(&req.soal)
        .bind(&req.opsi_a)
        .bind(&req.opsi_b)
        .bind(&req.opsi_c)
        .bind(&req.opsi_d)
        .bind(&req.opsi_e)
        .bind(&req.jawaban)
        .bind(now_ts)
        .bind(now_ts)
        .bind(req.tampilkan)
        .execute(pool)
        .await?;
        res.last_insert_id() as i32
    };

    let has_meta = req.id_tp_kurmer.is_some()
        || req.level_kognitif.is_some()
        || req.skor_maksimal.is_some()
        || req.scoring_mode.is_some()
        || req.rubrik_penilaian.is_some()
        || req.penjelasan_kunci.is_some();
    if has_meta {
        crate::db::kurmer_repo::upsert_soal_kurmer_meta(
            pool,
            id_soal,
            req.id_tp_kurmer,
            req.level_kognitif.as_deref(),
            req.skor_maksimal,
            req.scoring_mode.as_deref(),
            req.rubrik_penilaian.as_deref(),
            req.penjelasan_kunci.as_deref(),
            Some("manual"),
        )
        .await?;
    }

    refresh_bank_soal_status(pool, req.bank_id).await?;
    Ok(id_soal)
}

pub async fn delete_soal(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_soal: i32,
) -> AppResult<()> {
    let row = sqlx::query(
        "SELECT s.bank_id, s.jenis, b.bank_guru_id
         FROM cbt_soal s
         INNER JOIN cbt_bank_soal b ON b.id_bank = s.bank_id
         WHERE s.id_soal = ? LIMIT 1",
    )
    .bind(id_soal)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Soal tidak ditemukan.".into()))?;

    let bank_id = get_i32(&row, "bank_id");
    let jenis = get_i32(&row, "jenis");
    if role == UserRole::Guru {
        let Some(gid) = resolve_guru_id_for_user(pool, user_id, username).await? else {
            return Err(AppError::Forbidden(
                "Akun guru tidak terhubung ke profil master_guru.".into(),
            ));
        };
        if get_opt_i32(&row, "bank_guru_id") != Some(gid) {
            return Err(AppError::Forbidden(
                "Anda tidak berhak menghapus soal milik guru lain.".into(),
            ));
        }
    }

    let used_siswa: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM cbt_siswa FORCE INDEX (id_siswa_id_jadwal_id_bank) WHERE id_bank = ?",
    )
    .bind(bank_id)
    .fetch_one(pool)
    .await?;
    if used_siswa.0 > 0 {
        return Err(AppError::Conflict(
            "Bank soal sudah digunakan oleh siswa sehingga butir soal tidak dapat dihapus.".into(),
        ));
    }

    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM cbt_soal WHERE id_soal = ?")
        .bind(id_soal)
        .execute(&mut *tx)
        .await?;

    // Paritas Cbtbanksoal::hapusSoal — urutkan ulang nomor_soal 1..N pada (bank_id, jenis)
    let remaining: Vec<(i32,)> = sqlx::query_as(
        "SELECT id_soal FROM cbt_soal WHERE bank_id = ? AND jenis = ? ORDER BY nomor_soal ASC, id_soal ASC",
    )
    .bind(bank_id)
    .bind(jenis)
    .fetch_all(&mut *tx)
    .await?;
    for (idx, (sid,)) in remaining.into_iter().enumerate() {
        sqlx::query("UPDATE cbt_soal SET nomor_soal = ? WHERE id_soal = ?")
            .bind((idx + 1) as i32)
            .bind(sid)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    refresh_bank_soal_status(pool, bank_id).await?;
    Ok(())
}

pub async fn verify_bank_write_access(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_bank: i32,
) -> AppResult<(i32, [i32; 5])> {
    let row = sqlx::query(
        "SELECT bank_guru_id, COALESCE(bank_mapel_id, 0) AS bank_mapel_id,
                COALESCE(tampil_pg, 0) AS tampil_pg,
                COALESCE(tampil_kompleks, 0) AS tampil_kompleks,
                COALESCE(tampil_jodohkan, 0) AS tampil_jodohkan,
                COALESCE(tampil_isian, 0) AS tampil_isian,
                COALESCE(tampil_esai, 0) AS tampil_esai
         FROM cbt_bank_soal WHERE id_bank = ? LIMIT 1",
    )
    .bind(id_bank)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Bank soal tidak ditemukan.".into()))?;

    if role == UserRole::Guru {
        let Some(gid) = resolve_guru_id_for_user(pool, user_id, username).await? else {
            return Err(AppError::Forbidden(
                "Akun guru tidak terhubung ke profil master_guru.".into(),
            ));
        };
        if get_opt_i32(&row, "bank_guru_id") != Some(gid) {
            return Err(AppError::Forbidden(
                "Anda tidak berhak mengimpor soal ke bank soal milik guru lain.".into(),
            ));
        }
    }

    Ok((
        get_i32(&row, "bank_mapel_id"),
        [
            get_i32(&row, "tampil_pg"),
            get_i32(&row, "tampil_kompleks"),
            get_i32(&row, "tampil_jodohkan"),
            get_i32(&row, "tampil_isian"),
            get_i32(&row, "tampil_esai"),
        ],
    ))
}

pub async fn import_docx_soals_into_bank(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_bank: i32,
    docx_bytes: &[u8],
    replace_existing: bool,
    uploads_root: &Path,
) -> AppResult<DocxImportCommitResult> {
    let (mapel_id, tampil_targets) =
        verify_bank_write_access(pool, role, user_id, username, id_bank).await?;

    if replace_existing {
        let used_attempts: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM cbt_siswa cs FORCE INDEX (id_siswa_id_jadwal_id_bank) WHERE cs.id_bank = ?",
        )
        .bind(id_bank)
        .fetch_one(pool)
        .await?;
        if used_attempts.0 > 0 {
            return Err(AppError::Conflict(format!(
                "Mode ganti semua soal ditolak: bank soal ini sudah dipakai oleh {} pengerjaan siswa. Gunakan mode 'Tambah (Append)' atau buat bank soal baru.",
                used_attempts.0
            )));
        }
    }

    let bytes_owned = docx_bytes.to_vec();
    let root_owned = uploads_root.to_path_buf();
    let bundle = tokio::task::spawn_blocking(move || {
        parse_soal_docx(
            &bytes_owned,
            ImageOutputMode::PersistToDisk {
                uploads_root: &root_owned,
                id_bank,
            },
        )
    })
    .await
    .map_err(|e| AppError::Internal(format!("Task parse DOCX gagal: {e}")))?
    .map_err(AppError::BadRequest)?;

    if bundle.items.is_empty() {
        return Err(AppError::BadRequest(
            "Tidak ada butir soal valid yang dapat diimpor dari file .docx ini.".into(),
        ));
    }

    let now_ts = Utc::now().timestamp() as i32;
    let mut tx = pool.begin().await?;

    if replace_existing {
        sqlx::query("DELETE FROM cbt_soal WHERE bank_id = ?")
            .bind(id_bank)
            .execute(&mut *tx)
            .await?;
    }

    let counts_by_jenis = [
        bundle.count_pg as i32,
        bundle.count_kompleks as i32,
        bundle.count_jodohkan as i32,
        bundle.count_isian as i32,
        bundle.count_esai as i32,
    ];

    let mut per_jenis_seen = [0i32; 5];
    let mut inserted = 0usize;

    for item in &bundle.items {
        let idx = (item.jenis - 1).clamp(0, 4) as usize;
        per_jenis_seen[idx] += 1;
        let target = tampil_targets[idx];
        let tampilkan = if target <= 0 || counts_by_jenis[idx] <= target || per_jenis_seen[idx] <= target {
            1
        } else {
            0
        };

        sqlx::query(
            "INSERT INTO cbt_soal
             (bank_id, mapel_id, jenis, nomor_soal, soal, opsi_a, opsi_b, opsi_c, opsi_d, opsi_e,
              jawaban, file, created_on, updated_on, tampilkan, deskripsi, kesulitan, timer, timer_menit)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, '[]', ?, ?, ?, '', 8, 0, 0)",
        )
        .bind(id_bank)
        .bind(mapel_id)
        .bind(item.jenis)
        .bind(item.nomor_soal)
        .bind(&item.soal_html)
        .bind(&item.opsi_a)
        .bind(&item.opsi_b)
        .bind(&item.opsi_c)
        .bind(&item.opsi_d)
        .bind(&item.opsi_e)
        .bind(&item.jawaban)
        .bind(now_ts)
        .bind(now_ts)
        .bind(tampilkan)
        .execute(&mut *tx)
        .await?;
        inserted += 1;
    }

    tx.commit().await?;
    refresh_bank_soal_status(pool, id_bank).await?;

    let status_row = sqlx::query(
        "SELECT COALESCE(status_soal, 0) AS status_soal FROM cbt_bank_soal WHERE id_bank = ? LIMIT 1",
    )
    .bind(id_bank)
    .fetch_one(pool)
    .await?;

    Ok(DocxImportCommitResult {
        total_parsed: bundle.items.len(),
        inserted,
        mode: if replace_existing {
            "replace".into()
        } else {
            "append".into()
        },
        count_pg: bundle.count_pg,
        count_kompleks: bundle.count_kompleks,
        count_jodohkan: bundle.count_jodohkan,
        count_isian: bundle.count_isian,
        count_esai: bundle.count_esai,
        saved_images: bundle.saved_images,
        status_soal_lengkap: get_i32(&status_row, "status_soal") == 1,
    })
}

// === 2. JADWAL UJIAN (`cbt_jadwal`) ===

pub async fn get_jadwal_payload(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
) -> AppResult<JadwalPayload> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;

    let guru_filter = if role == UserRole::Guru {
        resolve_guru_id_for_user(pool, user_id, username)
            .await?
            .unwrap_or(-1)
    } else {
        0
    };

    let kelas_list = list_kelas_active(pool).await?;
    let mut kelas_map: HashMap<i32, String> = HashMap::new();
    for k in &kelas_list {
        kelas_map.insert(k.id_kelas, k.nama_kelas.clone());
    }

    let rows = sqlx::query(
        "SELECT j.*, COALESCE(jn.kode_jenis, 'CBT') AS kode_jenis,
                COALESCE(b.bank_kode, '-') AS bank_kode,
                COALESCE(b.bank_level, '-') AS bank_level,
                COALESCE(b.bank_kelas, '[]') AS bank_kelas,
                COALESCE(m.nama_mapel, '-') AS nama_mapel,
                COALESCE(g.nama_guru, 'Admin') AS nama_guru,
                (SELECT COUNT(*) FROM cbt_siswa cs WHERE cs.id_jadwal = j.id_jadwal) AS jml_peserta
         FROM cbt_jadwal j
         LEFT JOIN cbt_jenis jn ON jn.id_jenis = j.id_jenis
         LEFT JOIN cbt_bank_soal b ON b.id_bank = j.id_bank
         LEFT JOIN master_mapel m ON m.id_mapel = b.bank_mapel_id
         LEFT JOIN master_guru g ON g.id_guru = b.bank_guru_id
         WHERE j.id_tp = ? AND j.id_smt = ?
           AND (? = 0 OR b.bank_guru_id = ?)
         ORDER BY j.tgl_mulai DESC, j.jam_ke ASC, j.id_jadwal DESC",
    )
    .bind(period.id_tp.to_string())
    .bind(period.id_smt.to_string())
    .bind(guru_filter)
    .bind(guru_filter)
    .fetch_all(pool)
    .await?;

    let jadwals = rows
        .into_iter()
        .map(|r| {
            let kls_ids = extract_kelas_ids(&get_str(&r, "bank_kelas"));
            let kelas_names: Vec<String> = kls_ids
                .iter()
                .filter_map(|id| kelas_map.get(id).cloned())
                .collect();
            JadwalItem {
                id_jadwal: get_i32(&r, "id_jadwal"),
                id_bank: get_i32(&r, "id_bank"),
                bank_kode: get_str(&r, "bank_kode"),
                bank_level: get_str(&r, "bank_level"),
                kelas_names,
                id_jenis: get_i32(&r, "id_jenis"),
                kode_jenis: get_str(&r, "kode_jenis"),
                nama_mapel: get_str(&r, "nama_mapel"),
                nama_guru: get_str(&r, "nama_guru"),
                tgl_mulai: get_str(&r, "tgl_mulai"),
                tgl_selesai: get_str(&r, "tgl_selesai"),
                durasi_ujian: get_i32(&r, "durasi_ujian"),
                jam_ke: get_i32(&r, "jam_ke"),
                jarak: get_i32(&r, "jarak"),
                acak_soal: get_i32(&r, "acak_soal") == 1,
                acak_opsi: get_i32(&r, "acak_opsi") == 1,
                hasil_tampil: get_i32(&r, "hasil_tampil") == 1,
                token: get_i32(&r, "token") == 1,
                status: get_i32(&r, "status") == 1,
                ulang: get_i32(&r, "ulang") == 1,
                reset_login: get_i32(&r, "reset_login") == 1,
                pelanggaran: get_str(&r, "pelanggaran") == "1",
                rekap: get_i32(&r, "rekap"),
                jumlah_peserta: get_i64(&r, "jml_peserta"),
            }
        })
        .collect();

    let jenis_list = list_cbt_jenis(pool).await?;

    let bank_rows = sqlx::query(
        "SELECT b.id_bank, b.bank_kode, COALESCE(m.nama_mapel,'-') AS nama_mapel, b.bank_level, b.status_soal,
                (SELECT COUNT(*) FROM cbt_soal s WHERE s.bank_id = b.id_bank AND s.tampilkan = 1) AS total_soal
         FROM cbt_bank_soal b
         LEFT JOIN master_mapel m ON m.id_mapel = b.bank_mapel_id
         WHERE b.id_tp = ? AND b.id_smt = ?
           AND (? = 0 OR b.bank_guru_id = ?)
         ORDER BY b.bank_kode ASC",
    )
    .bind(period.id_tp)
    .bind(period.id_smt)
    .bind(guru_filter)
    .bind(guru_filter)
    .fetch_all(pool)
    .await?;

    let bank_options = bank_rows
        .into_iter()
        .map(|r| BankReadyOption {
            id_bank: get_i32(&r, "id_bank"),
            bank_kode: get_str(&r, "bank_kode"),
            nama_mapel: get_str(&r, "nama_mapel"),
            bank_level: get_str(&r, "bank_level"),
            total_soal: get_i64(&r, "total_soal"),
            status_soal: get_i32(&r, "status_soal"),
        })
        .collect();

    Ok(JadwalPayload {
        jadwals,
        jenis_list,
        bank_options,
    })
}

pub async fn save_jadwal(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    req: &SaveJadwalRequest,
) -> AppResult<i32> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;

    let bank = sqlx::query(
        "SELECT id_bank, bank_guru_id FROM cbt_bank_soal WHERE id_bank = ? LIMIT 1",
    )
    .bind(req.id_bank)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Bank soal tidak ditemukan.".into()))?;

    let guru_id_opt = if role == UserRole::Guru {
        let Some(gid) = resolve_guru_id_for_user(pool, user_id, username).await? else {
            return Err(AppError::Forbidden(
                "Akun guru tidak terhubung ke profil master_guru.".into(),
            ));
        };
        if get_opt_i32(&bank, "bank_guru_id") != Some(gid) {
            return Err(AppError::Forbidden(
                "Anda tidak berhak menjadwalkan bank soal milik guru lain.".into(),
            ));
        }
        Some(gid)
    } else {
        None
    };

    let b = |v: bool| if v { 1i32 } else { 0i32 };
    let pel = if req.pelanggaran { "1" } else { "0" };

    if let Some(id) = req.id_jadwal.filter(|&x| x > 0) {
        if let Some(gid) = guru_id_opt {
            let cur_owner = sqlx::query(
                "SELECT b.bank_guru_id
                 FROM cbt_jadwal j
                 INNER JOIN cbt_bank_soal b ON b.id_bank = j.id_bank
                 WHERE j.id_jadwal = ? LIMIT 1",
            )
            .bind(id)
            .fetch_optional(pool)
            .await?
            .ok_or_else(|| AppError::NotFound("Jadwal tidak ditemukan.".into()))?;
            if get_opt_i32(&cur_owner, "bank_guru_id") != Some(gid) {
                return Err(AppError::Forbidden(
                    "Anda tidak berhak mengubah jadwal ujian milik guru lain.".into(),
                ));
            }
        }
        let dup: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM cbt_jadwal WHERE id_bank = ? AND id_jadwal <> ?",
        )
        .bind(req.id_bank)
        .bind(id)
        .fetch_one(pool)
        .await?;
        if dup.0 > 0 {
            return Err(AppError::Conflict(
                "Bank soal ini sudah dipakai oleh jadwal lain (1 bank = 1 jadwal).".into(),
            ));
        }
        sqlx::query(
            "UPDATE cbt_jadwal
             SET id_bank = ?, id_jenis = ?, tgl_mulai = ?, tgl_selesai = ?, durasi_ujian = ?,
                 pelanggaran = ?, acak_soal = ?, acak_opsi = ?, hasil_tampil = ?, token = ?,
                 status = ?, ulang = ?, reset_login = ?, jam_ke = COALESCE(?, jam_ke), jarak = COALESCE(?, jarak)
             WHERE id_jadwal = ?",
        )
        .bind(req.id_bank)
        .bind(req.id_jenis)
        .bind(req.tgl_mulai.trim())
        .bind(req.tgl_selesai.trim())
        .bind(req.durasi_ujian)
        .bind(pel)
        .bind(b(req.acak_soal))
        .bind(b(req.acak_opsi))
        .bind(b(req.hasil_tampil))
        .bind(b(req.token))
        .bind(b(req.status))
        .bind(b(req.ulang))
        .bind(b(req.reset_login))
        .bind(req.jam_ke)
        .bind(req.jarak)
        .bind(id)
        .execute(pool)
        .await?;
        Ok(id)
    } else {
        let dup: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM cbt_jadwal WHERE id_bank = ?")
            .bind(req.id_bank)
            .fetch_one(pool)
            .await?;
        if dup.0 > 0 {
            return Err(AppError::Conflict(
                "Bank soal ini sudah memiliki jadwal ujian (1 bank = 1 jadwal). Edit jadwal yang sudah ada atau buat bank soal baru."
                    .into(),
            ));
        }
        let res = sqlx::query(
            "INSERT INTO cbt_jadwal
             (id_tp, id_smt, id_bank, id_jenis, tgl_mulai, tgl_selesai, durasi_ujian, pelanggaran,
              acak_soal, acak_opsi, hasil_tampil, token, status, ulang, reset_login, rekap, jam_ke, jarak)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0, ?, ?)",
        )
        .bind(period.id_tp.to_string())
        .bind(period.id_smt.to_string())
        .bind(req.id_bank)
        .bind(req.id_jenis)
        .bind(req.tgl_mulai.trim())
        .bind(req.tgl_selesai.trim())
        .bind(req.durasi_ujian)
        .bind(pel)
        .bind(b(req.acak_soal))
        .bind(b(req.acak_opsi))
        .bind(b(req.hasil_tampil))
        .bind(b(req.token))
        .bind(b(req.status))
        .bind(b(req.ulang))
        .bind(b(req.reset_login))
        .bind(req.jam_ke.unwrap_or(1))
        .bind(req.jarak.unwrap_or(0))
        .execute(pool)
        .await?;
        Ok(res.last_insert_id() as i32)
    }
}

pub async fn toggle_jadwal_status(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    id_jadwal: i32,
) -> AppResult<bool> {
    let row = sqlx::query(
        "SELECT j.status, b.bank_guru_id
         FROM cbt_jadwal j
         LEFT JOIN cbt_bank_soal b ON b.id_bank = j.id_bank
         WHERE j.id_jadwal = ? LIMIT 1",
    )
    .bind(id_jadwal)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Jadwal tidak ditemukan.".into()))?;
    if role == UserRole::Guru {
        let Some(gid) = resolve_guru_id_for_user(pool, user_id, username).await? else {
            return Err(AppError::Forbidden(
                "Akun guru tidak terhubung ke profil master_guru.".into(),
            ));
        };
        if get_opt_i32(&row, "bank_guru_id") != Some(gid) {
            return Err(AppError::Forbidden(
                "Anda tidak berhak mengubah status jadwal milik guru lain.".into(),
            ));
        }
    }
    let next = if get_i32(&row, "status") == 1 { 0 } else { 1 };
    sqlx::query("UPDATE cbt_jadwal SET status = ? WHERE id_jadwal = ?")
        .bind(next)
        .bind(id_jadwal)
        .execute(pool)
        .await?;
    Ok(next == 1)
}

pub async fn delete_jadwal_ids(
    pool: &MySqlPool,
    role: UserRole,
    user_id: u32,
    username: &str,
    ids: &[i32],
) -> AppResult<u64> {
    if ids.is_empty() {
        return Err(AppError::BadRequest("Pilih minimal satu jadwal.".into()));
    }
    let guru_id = if role == UserRole::Guru {
        let Some(gid) = resolve_guru_id_for_user(pool, user_id, username).await? else {
            return Err(AppError::Forbidden(
                "Akun guru tidak terhubung ke profil master_guru.".into(),
            ));
        };
        Some(gid)
    } else {
        None
    };

    let mut deleted = 0u64;
    for &id in ids {
        if let Some(gid) = guru_id {
            let owner = sqlx::query(
                "SELECT b.bank_guru_id
                 FROM cbt_jadwal j
                 LEFT JOIN cbt_bank_soal b ON b.id_bank = j.id_bank
                 WHERE j.id_jadwal = ? LIMIT 1",
            )
            .bind(id)
            .fetch_optional(pool)
            .await?;
            if let Some(r) = owner {
                if get_opt_i32(&r, "bank_guru_id") != Some(gid) {
                    return Err(AppError::Forbidden(
                        "Anda tidak berhak menghapus jadwal ujian milik guru lain.".into(),
                    ));
                }
            }
        }
        let used: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM cbt_siswa FORCE INDEX (id_siswa_id_jadwal_id_bank) WHERE id_jadwal = ?",
        )
        .bind(id)
        .fetch_one(pool)
        .await?;
        if used.0 > 0 {
            return Err(AppError::Conflict(format!(
                "Jadwal ID {id} sudah memiliki {} riwayat pengerjaan siswa. Nonaktifkan statusnya sebagai gantinya.",
                used.0
            )));
        }
        sqlx::query("DELETE FROM cbt_pengawas WHERE id_jadwal = ?")
            .bind(id.to_string())
            .execute(pool)
            .await?;
        let res = sqlx::query("DELETE FROM cbt_jadwal WHERE id_jadwal = ?")
            .bind(id)
            .execute(pool)
            .await?;
        deleted += res.rows_affected();
    }
    Ok(deleted)
}

// === 3. AKTIVASI PESERTA (`Cbtactivate`) ===

pub async fn get_aktivasi_payload(
    pool: &MySqlPool,
    id_ruang: Option<i32>,
    id_sesi: Option<i32>,
) -> AppResult<AktivasiPayload> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;

    let ruang_list = list_cbt_ruang(pool).await?;
    let sesi_list = list_cbt_sesi(pool).await?;

    let rf = id_ruang.unwrap_or(0);
    let sf = id_sesi.unwrap_or(0);

    let rows = if rf > 0 && sf > 0 {
        sqlx::query(
            "SELECT u.id AS id_user, s.id_siswa, s.nis, s.nama, s.username,
                    COALESCE(mk.nama_kelas, '-') AS nama_kelas,
                    COALESCE(np.nomor_peserta, '-') AS nomor_peserta,
                    COALESCE(u.active, 0) AS active
             FROM cbt_sesi_siswa ss
             INNER JOIN master_siswa s ON s.id_siswa = ss.siswa_id
             INNER JOIN users u ON u.username = s.username
             LEFT JOIN master_kelas mk ON mk.id_kelas = ss.kelas_id
             LEFT JOIN cbt_nomor_peserta np ON np.id_siswa = s.id_siswa AND np.id_tp = ss.tp_id AND np.id_smt = ss.smt_id
             WHERE ss.tp_id = ? AND ss.smt_id = ? AND ss.ruang_id = ? AND ss.sesi_id = ?
             ORDER BY mk.nama_kelas ASC, s.nama ASC",
        )
        .bind(period.id_tp)
        .bind(period.id_smt)
        .bind(rf)
        .bind(sf)
        .fetch_all(pool)
        .await?
    } else {
        vec![]
    };

    let siswa_rows = rows
        .into_iter()
        .map(|r| AktivasiPesertaRow {
            id_user: get_i32(&r, "id_user") as u32,
            id_siswa: get_i32(&r, "id_siswa"),
            nis: get_str(&r, "nis"),
            nama: get_str(&r, "nama"),
            username: get_str(&r, "username"),
            nama_kelas: get_str(&r, "nama_kelas"),
            nomor_peserta: get_str(&r, "nomor_peserta"),
            active: get_i64(&r, "active") == 1,
        })
        .collect();

    Ok(AktivasiPayload {
        ruang_list,
        sesi_list,
        siswa_rows,
    })
}

pub async fn bulk_activate_peserta(pool: &MySqlPool, req: &BulkActivateRequest) -> AppResult<u64> {
    if req.user_ids.is_empty() {
        return Err(AppError::BadRequest("Pilih minimal satu peserta.".into()));
    }
    let active_val: u8 = if req.active { 1 } else { 0 };
    let mut tx = pool.begin().await?;
    let mut updated = 0u64;
    for &uid in &req.user_ids {
        // CRIT-01: Wajib batasi hanya akun Siswa (group_id = 3) agar Admin/Guru tidak pernah bisa dinonaktifkan!
        let res = sqlx::query(
            "UPDATE users u
             INNER JOIN users_groups ug ON ug.user_id = u.id AND ug.group_id = 3
             SET u.active = ?
             WHERE u.id = ?",
        )
        .bind(active_val)
        .bind(uid)
        .execute(&mut *tx)
        .await?;
        updated += res.rows_affected();
    }
    tx.commit().await?;
    Ok(updated)
}
