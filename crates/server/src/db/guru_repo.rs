use crate::auth::password::hash_password;
use crate::db::auth_repo::get_active_period;
use crate::db::master_repo::{get_datamapel, list_ekstra, list_kelas_active};
use crate::db::{get_i32, get_i64, get_opt_i32, get_opt_str, get_str};
use crate::error::{AppError, AppResult};
use cbt_shared::legacy_codec::parse_json_or_php_serialized;
use cbt_shared::master::{
    AssignedKelasOwner, DataGuruPayload, GuruEkstraKelasEntry, GuruJabatanDetailPayload,
    GuruMapelKelasEntry, GuruRow, JabatanBeforeSnapshot, JabatanLevelItem, KelasItem,
    SaveGuruRequest, SaveJabatanGuruRequest, SaveJabatanLevelRequest, WaliKelasOwner,
};
use chrono::Utc;
use serde_json::json;
use sqlx::MySqlPool;
use std::collections::HashMap;

fn parse_mapel_kelas_json(raw: &str) -> Vec<GuruMapelKelasEntry> {
    let Some(val) = parse_json_or_php_serialized(raw) else {
        return vec![];
    };
    let Some(arr) = val.as_array() else {
        return vec![];
    };
    let mut out = Vec::new();
    for item in arr {
        let id_mapel = item
            .get("id_mapel")
            .and_then(|v| v.as_str().map(String::from).or_else(|| v.as_i64().map(|n| n.to_string())))
            .unwrap_or_default();
        let nama_mapel = item
            .get("nama_mapel")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let mut kelas_ids = Vec::new();
        if let Some(km) = item.get("kelas_mapel").and_then(|v| v.as_array()) {
            for k in km {
                if let Some(kid) = k
                    .get("kelas")
                    .and_then(|v| v.as_str().and_then(|s| s.parse::<i32>().ok()).or_else(|| v.as_i64().map(|n| n as i32)))
                {
                    kelas_ids.push(kid);
                }
            }
        }
        if !id_mapel.is_empty() {
            out.push(GuruMapelKelasEntry {
                id_mapel,
                nama_mapel,
                kelas_ids,
            });
        }
    }
    out
}

fn serialize_mapel_kelas_legacy(entries: &[GuruMapelKelasEntry]) -> String {
    let arr: Vec<serde_json::Value> = entries
        .iter()
        .map(|e| {
            let km: Vec<serde_json::Value> = e
                .kelas_ids
                .iter()
                .map(|kid| json!({ "kelas": kid.to_string() }))
                .collect();
            json!({
                "id_mapel": e.id_mapel,
                "nama_mapel": e.nama_mapel,
                "kelas_mapel": km
            })
        })
        .collect();
    serde_json::to_string(&arr).unwrap_or_else(|_| "[]".to_string())
}

fn parse_ekstra_kelas_json(raw: &str) -> Vec<GuruEkstraKelasEntry> {
    let Some(val) = parse_json_or_php_serialized(raw) else {
        return vec![];
    };
    let Some(arr) = val.as_array() else {
        return vec![];
    };
    let mut out = Vec::new();
    for item in arr {
        let id_ekstra = item
            .get("id_ekstra")
            .and_then(|v| {
                v.as_str()
                    .map(String::from)
                    .or_else(|| v.as_i64().map(|n| n.to_string()))
            })
            .unwrap_or_default();
        let nama_ekstra = item
            .get("nama_ekstra")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let mut kelas_ids = Vec::new();
        if let Some(ke) = item.get("kelas_ekstra").and_then(|v| v.as_array()) {
            for k in ke {
                if let Some(kid) = k.get("kelas").and_then(|v| {
                    v.as_str()
                        .and_then(|s| s.parse::<i32>().ok())
                        .or_else(|| v.as_i64().map(|n| n as i32))
                }) {
                    if kid > 0 {
                        kelas_ids.push(kid);
                    }
                }
            }
        }
        if !id_ekstra.is_empty() {
            out.push(GuruEkstraKelasEntry {
                id_ekstra,
                nama_ekstra,
                kelas_ids,
            });
        }
    }
    out
}

fn serialize_ekstra_kelas_legacy(entries: &[GuruEkstraKelasEntry]) -> String {
    let arr: Vec<serde_json::Value> = entries
        .iter()
        .map(|e| {
            let ke: Vec<serde_json::Value> = e
                .kelas_ids
                .iter()
                .filter(|&&kid| kid > 0)
                .map(|kid| json!({ "kelas": kid.to_string() }))
                .collect();
            json!({
                "id_ekstra": e.id_ekstra,
                "nama_ekstra": e.nama_ekstra,
                "kelas_ekstra": ke
            })
        })
        .collect();
    serde_json::to_string(&arr).unwrap_or_else(|_| "[]".to_string())
}

fn normalize_kelas_kode(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace() && *c != '.' && *c != '-' && *c != '_')
        .collect::<String>()
        .to_ascii_lowercase()
}

pub async fn update_guru_foto(
    pool: &MySqlPool,
    id_guru: i32,
    foto: Option<&str>,
) -> AppResult<()> {
    let row = sqlx::query("SELECT id_user FROM master_guru WHERE id_guru = ? LIMIT 1")
        .bind(id_guru)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Data guru tidak ditemukan.".into()))?;
    let id_user = get_opt_i32(&row, "id_user").filter(|&x| x > 0);
    sqlx::query("UPDATE master_guru SET foto = ? WHERE id_guru = ?")
        .bind(foto)
        .bind(id_guru)
        .execute(pool)
        .await?;
    if let Some(uid) = id_user {
        let _ = sqlx::query("UPDATE users SET foto = ? WHERE id = ?")
            .bind(foto)
            .bind(uid)
            .execute(pool)
            .await;
    }
    Ok(())
}

pub async fn get_dataguru_payload(pool: &MySqlPool) -> AppResult<DataGuruPayload> {
    let period = get_active_period(pool).await?;
    let (id_tp, id_smt) = period.map(|p| (p.id_tp, p.id_smt)).unwrap_or((0, 0));

    let rows = sqlx::query(
        "SELECT g.id_guru, g.id_user, COALESCE(g.nip,'') AS nip, g.nama_guru, g.kode_guru,
                g.username, g.email, g.no_hp, g.jenis_kelamin, g.status_aktif, g.foto,
                jg.id_jabatan, lg.level AS nama_jabatan,
                jg.id_kelas AS wali_kelas_id, mk.nama_kelas AS wali_kelas_nama,
                COALESCE(jg.mapel_kelas, '') AS mapel_kelas,
                COALESCE(jg.ekstra_kelas, '') AS ekstra_kelas,
                COALESCE(u.active, 0) AS active_account
         FROM master_guru g
         LEFT JOIN users u ON u.id = g.id_user
         LEFT JOIN jabatan_guru jg ON jg.id_guru = g.id_guru AND jg.id_tp = ? AND jg.id_smt = ?
         LEFT JOIN level_guru lg ON lg.id_level = jg.id_jabatan
         LEFT JOIN master_kelas mk ON mk.id_kelas = jg.id_kelas
         ORDER BY g.nama_guru ASC",
    )
    .bind(id_tp)
    .bind(id_smt)
    .fetch_all(pool)
    .await?;

    let guru_list = rows
        .into_iter()
        .map(|r| {
            let mk_raw = get_str(&r, "mapel_kelas");
            let ek_raw = get_str(&r, "ekstra_kelas");
            GuruRow {
                id_guru: get_i32(&r, "id_guru"),
                id_user: get_opt_i32(&r, "id_user"),
                nip: get_str(&r, "nip"),
                nama_guru: get_str(&r, "nama_guru"),
                kode_guru: get_opt_str(&r, "kode_guru"),
                username: get_opt_str(&r, "username"),
                email: get_opt_str(&r, "email"),
                no_hp: get_opt_str(&r, "no_hp"),
                jenis_kelamin: get_opt_str(&r, "jenis_kelamin"),
                status_aktif: get_opt_str(&r, "status_aktif"),
                id_jabatan: get_opt_i32(&r, "id_jabatan"),
                nama_jabatan: get_opt_str(&r, "nama_jabatan"),
                wali_kelas_id: get_opt_i32(&r, "wali_kelas_id").filter(|&x| x > 0),
                wali_kelas_nama: get_opt_str(&r, "wali_kelas_nama"),
                mapel_kelas: parse_mapel_kelas_json(&mk_raw),
                ekstra_kelas: parse_ekstra_kelas_json(&ek_raw),
                active_account: get_i64(&r, "active_account") == 1,
                foto: get_opt_str(&r, "foto"),
            }
        })
        .collect();

    let level_rows = sqlx::query("SELECT id_level, COALESCE(level,'') AS level FROM level_guru ORDER BY id_level ASC")
        .fetch_all(pool)
        .await?;
    let jabatan_levels = level_rows
        .into_iter()
        .map(|r| JabatanLevelItem {
            id_level: get_i32(&r, "id_level"),
            level: get_str(&r, "level"),
        })
        .collect();

    let kelas_list = list_kelas_active(pool).await?;
    let mapel_payload = get_datamapel(pool).await?;

    Ok(DataGuruPayload {
        guru_list,
        jabatan_levels,
        kelas_list,
        mapel_list: mapel_payload.mapel_list,
    })
}

pub async fn save_guru(pool: &MySqlPool, req: &SaveGuruRequest) -> AppResult<i32> {
    let mut tx = pool.begin().await?;

    let id_guru = if let Some(id) = req.id_guru.filter(|&x| x > 0) {
        let cur_row = sqlx::query("SELECT id_user, username FROM master_guru WHERE id_guru = ? LIMIT 1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| AppError::NotFound("Data guru tidak ditemukan.".into()))?;
        let cur_id_user = get_opt_i32(&cur_row, "id_user");
        let cur_uname = get_str(&cur_row, "username");
        let new_uname = req
            .username
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());

        if let Some(nu) = new_uname {
            if !nu.eq_ignore_ascii_case(&cur_uname) {
                let clash: (i64,) = sqlx::query_as(
                    "SELECT COUNT(*) FROM users WHERE username = ? AND id <> ?",
                )
                .bind(nu)
                .bind(cur_id_user.unwrap_or(-1))
                .fetch_one(&mut *tx)
                .await?;
                if clash.0 > 0 {
                    return Err(AppError::Conflict(format!(
                        "Username '{nu}' sudah digunakan akun lain."
                    )));
                }
            }
        }

        sqlx::query(
            "UPDATE master_guru
             SET nip = ?, nama_guru = ?, kode_guru = COALESCE(?, kode_guru),
                 username = COALESCE(?, username), email = COALESCE(?, email),
                 no_hp = COALESCE(?, no_hp), jenis_kelamin = COALESCE(?, jenis_kelamin),
                 agama = COALESCE(?, agama), tempat_lahir = COALESCE(?, tempat_lahir),
                 tgl_lahir = COALESCE(NULLIF(?, ''), tgl_lahir),
                 alamat_jalan = COALESCE(?, alamat_jalan),
                 status_aktif = COALESCE(?, status_aktif)
             WHERE id_guru = ?",
        )
        .bind(req.nip.trim())
        .bind(req.nama_guru.trim())
        .bind(req.kode_guru.as_deref())
        .bind(new_uname)
        .bind(req.email.as_deref())
        .bind(req.no_hp.as_deref())
        .bind(req.jenis_kelamin.as_deref())
        .bind(req.agama.as_deref())
        .bind(req.tempat_lahir.as_deref())
        .bind(req.tgl_lahir.as_deref().unwrap_or(""))
        .bind(req.alamat_jalan.as_deref())
        .bind(req.status_aktif.as_deref())
        .bind(id)
        .execute(&mut *tx)
        .await?;

        if let Some(uid) = cur_id_user {
            if let Some(nu) = new_uname {
                sqlx::query("UPDATE users SET username = ? WHERE id = ?")
                    .bind(nu)
                    .bind(uid)
                    .execute(&mut *tx)
                    .await?;
            }
            if let Some(pwd) = req.password.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                sqlx::query("UPDATE master_guru SET password = ? WHERE id_guru = ?")
                    .bind(pwd)
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                if let Ok(hashed) = hash_password(pwd) {
                    sqlx::query("UPDATE users SET password = ? WHERE id = ?")
                        .bind(&hashed)
                        .bind(uid)
                        .execute(&mut *tx)
                        .await?;
                }
            }
        }
        id
    } else {
        let uname = req
            .username
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(req.nip.trim());
        let raw_pwd = req
            .password
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(req.nip.trim());

        let mut id_user: Option<i32> = None;
        if req.create_account.unwrap_or(true) {
            let exists: Option<(u32,)> =
                sqlx::query_as("SELECT id FROM users WHERE username = ? LIMIT 1")
                    .bind(uname)
                    .fetch_optional(&mut *tx)
                    .await?;
            if exists.is_some() {
                return Err(AppError::Conflict(format!(
                    "Username '{uname}' sudah terdaftar pada akun pengguna lain."
                )));
            }
            let hashed = hash_password(raw_pwd)
                .map_err(|e| AppError::Internal(format!("Gagal hash password guru: {e}")))?;
            let now = Utc::now().timestamp() as u32;
            let u_res = sqlx::query(
                "INSERT INTO users (ip_address, username, password, email, created_on, active, first_name, last_name)
                 VALUES ('127.0.0.1', ?, ?, ?, ?, 1, ?, '')",
            )
            .bind(uname)
            .bind(&hashed)
            .bind(req.email.as_deref().unwrap_or(""))
            .bind(now)
            .bind(req.nama_guru.trim())
            .execute(&mut *tx)
            .await?;
            let uid_int = u_res.last_insert_id() as u32;
            sqlx::query("INSERT INTO users_groups (user_id, group_id) VALUES (?, 2)")
                .bind(uid_int)
                .execute(&mut *tx)
                .await?;
            id_user = Some(uid_int as i32);
        }

        let res = sqlx::query(
            "INSERT INTO master_guru
             (id_user, nip, nama_guru, email, kode_guru, username, password,
              tempat_lahir, tgl_lahir, jenis_kelamin, agama, no_hp, alamat_jalan, status_aktif)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, NULLIF(?, ''), ?, ?, ?, ?, ?)",
        )
        .bind(id_user)
        .bind(req.nip.trim())
        .bind(req.nama_guru.trim())
        .bind(req.email.as_deref())
        .bind(req.kode_guru.as_deref())
        .bind(uname)
        .bind(raw_pwd)
        .bind(req.tempat_lahir.as_deref())
        .bind(req.tgl_lahir.as_deref().unwrap_or(""))
        .bind(req.jenis_kelamin.as_deref())
        .bind(req.agama.as_deref())
        .bind(req.no_hp.as_deref())
        .bind(req.alamat_jalan.as_deref())
        .bind(req.status_aktif.as_deref().unwrap_or("Aktif"))
        .execute(&mut *tx)
        .await?;
        res.last_insert_id() as i32
    };

    tx.commit().await?;
    Ok(id_guru)
}

pub async fn delete_guru(pool: &MySqlPool, id_guru: i32) -> AppResult<()> {
    let used_bank: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM cbt_bank_soal WHERE bank_guru_id = ?")
            .bind(id_guru)
            .fetch_one(pool)
            .await?;
    if used_bank.0 > 0 {
        return Err(AppError::Conflict(format!(
            "Guru masih memiliki {} bank soal CBT.",
            used_bank.0
        )));
    }
    let mut tx = pool.begin().await?;
    let linked: Option<(Option<i32>,)> =
        sqlx::query_as("SELECT id_user FROM master_guru WHERE id_guru = ? LIMIT 1")
            .bind(id_guru)
            .fetch_optional(&mut *tx)
            .await?;
    sqlx::query("DELETE FROM jabatan_guru WHERE id_guru = ?")
        .bind(id_guru)
        .execute(&mut *tx)
        .await?;
    let res = sqlx::query("DELETE FROM master_guru WHERE id_guru = ?")
        .bind(id_guru)
        .execute(&mut *tx)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Guru tidak ditemukan.".into()));
    }
    if let Some((Some(uid),)) = linked {
        // Nonaktifkan akun login guru yang dihapus (jangan hapus akun Admin).
        sqlx::query(
            "UPDATE users u
             INNER JOIN users_groups ug ON ug.user_id = u.id AND ug.group_id = 2
             SET u.active = 0
             WHERE u.id = ?",
        )
        .bind(uid)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Paritas `Dataguru::editJabatan($id)` + `Dataguru::getDataKelas()`.
pub async fn get_guru_jabatan_detail(
    pool: &MySqlPool,
    id_guru: i32,
) -> AppResult<GuruJabatanDetailPayload> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif tidak ditemukan.".into()))?;

    let row = sqlx::query(
        "SELECT g.id_guru, g.id_user, COALESCE(g.nip,'') AS nip, g.nama_guru, g.kode_guru,
                g.username, g.email, g.no_hp, g.jenis_kelamin, g.status_aktif, g.foto,
                jg.id_jabatan, lg.level AS nama_jabatan,
                jg.id_kelas AS wali_kelas_id, mk.nama_kelas AS wali_kelas_nama,
                COALESCE(jg.mapel_kelas, '') AS mapel_kelas,
                COALESCE(jg.ekstra_kelas, '') AS ekstra_kelas,
                COALESCE(u.active, 0) AS active_account
         FROM master_guru g
         LEFT JOIN users u ON u.id = g.id_user
         LEFT JOIN jabatan_guru jg ON jg.id_guru = g.id_guru AND jg.id_tp = ? AND jg.id_smt = ?
         LEFT JOIN level_guru lg ON lg.id_level = jg.id_jabatan
         LEFT JOIN master_kelas mk ON mk.id_kelas = jg.id_kelas
         WHERE g.id_guru = ? LIMIT 1",
    )
    .bind(period.id_tp)
    .bind(period.id_smt)
    .bind(id_guru)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Data guru tidak ditemukan.".into()))?;

    let guru = GuruRow {
        id_guru: get_i32(&row, "id_guru"),
        id_user: get_opt_i32(&row, "id_user"),
        nip: get_str(&row, "nip"),
        nama_guru: get_str(&row, "nama_guru"),
        kode_guru: get_opt_str(&row, "kode_guru"),
        username: get_opt_str(&row, "username"),
        email: get_opt_str(&row, "email"),
        no_hp: get_opt_str(&row, "no_hp"),
        jenis_kelamin: get_opt_str(&row, "jenis_kelamin"),
        status_aktif: get_opt_str(&row, "status_aktif"),
        id_jabatan: get_opt_i32(&row, "id_jabatan"),
        nama_jabatan: get_opt_str(&row, "nama_jabatan"),
        wali_kelas_id: get_opt_i32(&row, "wali_kelas_id").filter(|&x| x > 0),
        wali_kelas_nama: get_opt_str(&row, "wali_kelas_nama"),
        mapel_kelas: parse_mapel_kelas_json(&get_str(&row, "mapel_kelas")),
        ekstra_kelas: parse_ekstra_kelas_json(&get_str(&row, "ekstra_kelas")),
        active_account: get_i64(&row, "active_account") == 1,
        foto: get_opt_str(&row, "foto"),
    };

    let level_rows =
        sqlx::query("SELECT id_level, COALESCE(level,'') AS level FROM level_guru ORDER BY id_level ASC")
            .fetch_all(pool)
            .await?;
    let jabatan_levels = level_rows
        .into_iter()
        .map(|r| JabatanLevelItem {
            id_level: get_i32(&r, "id_level"),
            level: get_str(&r, "level"),
        })
        .collect();

    let kelas_list = list_kelas_active(pool).await?;
    let mapel_payload = get_datamapel(pool).await?;
    let ekstra_list = list_ekstra(pool).await?;

    // Paritas Dataguru::getDataKelas — konflik penugasan mapel/ekstra/wali kelas oleh guru lain di periode aktif
    let all_jab = sqlx::query(
        "SELECT jg.id_guru, g.nama_guru, COALESCE(jg.id_jabatan, 0) AS id_jabatan,
                COALESCE(jg.id_kelas, 0) AS id_kelas,
                COALESCE(jg.mapel_kelas, '') AS mapel_kelas,
                COALESCE(jg.ekstra_kelas, '') AS ekstra_kelas
         FROM jabatan_guru jg
         INNER JOIN master_guru g ON g.id_guru = jg.id_guru
         WHERE jg.id_tp = ? AND jg.id_smt = ?",
    )
    .bind(period.id_tp)
    .bind(period.id_smt)
    .fetch_all(pool)
    .await?;

    let mut mapel_terisi: HashMap<String, Vec<AssignedKelasOwner>> = HashMap::new();
    let mut ekstra_terisi: HashMap<String, Vec<AssignedKelasOwner>> = HashMap::new();
    let mut wali_terisi: Vec<WaliKelasOwner> = Vec::new();

    for jr in all_jab {
        let gid = get_i32(&jr, "id_guru");
        let gname = get_str(&jr, "nama_guru");
        let jid = get_i32(&jr, "id_jabatan");
        let kls_id = get_i32(&jr, "id_kelas");
        if jid == 4 && kls_id > 0 {
            wali_terisi.push(WaliKelasOwner {
                id_kelas: kls_id,
                id_guru: gid,
                nama_guru: gname.clone(),
            });
        }
        for mk in parse_mapel_kelas_json(&get_str(&jr, "mapel_kelas")) {
            if !mk.kelas_ids.is_empty() {
                mapel_terisi
                    .entry(mk.id_mapel)
                    .or_default()
                    .push(AssignedKelasOwner {
                        id_guru: gid,
                        nama_guru: gname.clone(),
                        kelas_ids: mk.kelas_ids,
                    });
            }
        }
        for ek in parse_ekstra_kelas_json(&get_str(&jr, "ekstra_kelas")) {
            if !ek.kelas_ids.is_empty() {
                ekstra_terisi
                    .entry(ek.id_ekstra)
                    .or_default()
                    .push(AssignedKelasOwner {
                        id_guru: gid,
                        nama_guru: gname.clone(),
                        kelas_ids: ek.kelas_ids,
                    });
            }
        }
    }

    // Semester sebelumnya (paritas Dataguru.php:605-613)
    let (tp_before, smt_before) = if period.id_smt == 1 {
        (period.id_tp - 1, 2)
    } else {
        (period.id_tp, 1)
    };
    let before = if tp_before > 0 {
        let jb_row = sqlx::query(
            "SELECT jg.id_jabatan, lg.level AS nama_jabatan,
                    jg.id_kelas AS wali_kelas_id, mk.nama_kelas AS wali_kelas_nama,
                    COALESCE(jg.mapel_kelas, '') AS mapel_kelas,
                    COALESCE(jg.ekstra_kelas, '') AS ekstra_kelas,
                    COALESCE(tp.tahun, '') AS tahun,
                    COALESCE(smt.nama_smt, '') AS nama_smt
             FROM jabatan_guru jg
             LEFT JOIN level_guru lg ON lg.id_level = jg.id_jabatan
             LEFT JOIN master_kelas mk ON mk.id_kelas = jg.id_kelas
             LEFT JOIN master_tp tp ON tp.id_tp = jg.id_tp
             LEFT JOIN master_smt smt ON smt.id_smt = jg.id_smt
             WHERE jg.id_guru = ? AND jg.id_tp = ? AND jg.id_smt = ? LIMIT 1",
        )
        .bind(id_guru)
        .bind(tp_before)
        .bind(smt_before)
        .fetch_optional(pool)
        .await?;

        if let Some(br) = jb_row {
            let kb_rows = sqlx::query(
                "SELECT id_kelas, nama_kelas, COALESCE(kode_kelas,'') AS kode_kelas, level_id, jurusan_id
                 FROM master_kelas WHERE id_tp = ? AND id_smt = ?
                 ORDER BY level_id ASC, nama_kelas ASC",
            )
            .bind(tp_before)
            .bind(smt_before)
            .fetch_all(pool)
            .await?;
            let kelas_before = kb_rows
                .into_iter()
                .map(|kr| KelasItem {
                    id_kelas: get_i32(&kr, "id_kelas"),
                    nama_kelas: get_str(&kr, "nama_kelas"),
                    kode_kelas: get_str(&kr, "kode_kelas"),
                    level_id: get_i32(&kr, "level_id"),
                    jurusan_id: get_opt_i32(&kr, "jurusan_id"),
                    nama_jurusan: None,
                    guru_id: None,
                    wali_kelas: None,
                    siswa_id: None,
                    ketua_kelas: None,
                    jumlah_siswa: 0,
                })
                .collect();

            Some(JabatanBeforeSnapshot {
                id_tp: tp_before,
                tahun: get_str(&br, "tahun"),
                id_smt: smt_before,
                nama_smt: get_str(&br, "nama_smt"),
                id_jabatan: get_opt_i32(&br, "id_jabatan"),
                nama_jabatan: get_opt_str(&br, "nama_jabatan"),
                wali_kelas_id: get_opt_i32(&br, "wali_kelas_id").filter(|&x| x > 0),
                wali_kelas_nama: get_opt_str(&br, "wali_kelas_nama"),
                mapel_kelas: parse_mapel_kelas_json(&get_str(&br, "mapel_kelas")),
                ekstra_kelas: parse_ekstra_kelas_json(&get_str(&br, "ekstra_kelas")),
                kelas_before,
            })
        } else {
            None
        }
    } else {
        None
    };

    Ok(GuruJabatanDetailPayload {
        guru,
        jabatan_levels,
        kelas_list,
        mapel_list: mapel_payload.mapel_list,
        ekstra_list,
        mapel_terisi,
        ekstra_terisi,
        wali_terisi,
        before,
    })
}

/// Paritas Dataguru::saveJabatan:
/// PK `jabatan_guru.id_jabatan_guru` = `{id_guru}{id_tp}{id_smt}`.
pub async fn save_jabatan_guru(pool: &MySqlPool, req: &SaveJabatanGuruRequest) -> AppResult<()> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif tidak ditemukan.".into()))?;

    let pk = format!("{}{}{}", req.id_guru, period.id_tp, period.id_smt);
    let mapel_json = serialize_mapel_kelas_legacy(&req.mapel_kelas);
    let ekstra_json = serialize_ekstra_kelas_legacy(&req.ekstra_kelas);
    let id_kelas = if req.id_jabatan == 4 { req.id_kelas } else { 0 };

    let mut tx = pool.begin().await?;
    sqlx::query(
        "REPLACE INTO jabatan_guru (id_jabatan_guru, id_guru, id_jabatan, id_kelas, mapel_kelas, ekstra_kelas, id_tp, id_smt)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&pk)
    .bind(req.id_guru)
    .bind(req.id_jabatan)
    .bind(id_kelas)
    .bind(&mapel_json)
    .bind(&ekstra_json)
    .bind(period.id_tp)
    .bind(period.id_smt)
    .execute(&mut *tx)
    .await?;

    // Bersihkan guru_id kelas lama milik guru ini pada periode aktif, lalu set kelas baru jika Walikelas
    sqlx::query(
        "UPDATE master_kelas SET guru_id = NULL WHERE guru_id = ? AND id_tp = ? AND id_smt = ? AND id_kelas <> ?",
    )
    .bind(req.id_guru)
    .bind(period.id_tp)
    .bind(period.id_smt)
    .bind(id_kelas)
    .execute(&mut *tx)
    .await?;

    if req.id_jabatan == 4 && id_kelas > 0 {
        sqlx::query("UPDATE master_kelas SET guru_id = ? WHERE id_kelas = ?")
            .bind(req.id_guru)
            .bind(id_kelas)
            .execute(&mut *tx)
            .await?;
    }

    tx.commit().await?;
    Ok(())
}

/// Paritas `Dataguru::saveJabatan` mode `copy=copy` — salin jabatan, mapel, dan ekstra dari semester sebelumnya
/// dengan pemetaan kode kelas ter-normalisasi (7.A / 7-A / 7 A / 7_A / 7A dianggap sama).
pub async fn copy_jabatan_from_before(pool: &MySqlPool, id_guru: i32) -> AppResult<()> {
    let detail = get_guru_jabatan_detail(pool, id_guru).await?;
    let Some(before) = detail.before else {
        return Err(AppError::NotFound(
            "Tidak ada data jabatan guru pada semester sebelumnya.".into(),
        ));
    };

    let mut active_by_norm: HashMap<String, i32> = HashMap::new();
    for k in &detail.kelas_list {
        let key_kode = normalize_kelas_kode(&k.kode_kelas);
        if !key_kode.is_empty() {
            active_by_norm.insert(key_kode, k.id_kelas);
        }
        let key_nama = normalize_kelas_kode(&k.nama_kelas);
        if !key_nama.is_empty() {
            active_by_norm.entry(key_nama).or_insert(k.id_kelas);
        }
    }

    let mut before_by_id: HashMap<i32, (&str, &str)> = HashMap::new();
    for k in &before.kelas_before {
        before_by_id.insert(k.id_kelas, (&k.kode_kelas, &k.nama_kelas));
    }

    let map_kelas_id = |old_id: i32| -> Option<i32> {
        let (old_kode, old_nama) = before_by_id.get(&old_id)?;
        let nk = normalize_kelas_kode(old_kode);
        if let Some(&new_id) = active_by_norm.get(&nk) {
            return Some(new_id);
        }
        let nn = normalize_kelas_kode(old_nama);
        active_by_norm.get(&nn).copied()
    };

    let new_wali_id = before.wali_kelas_id.and_then(map_kelas_id).unwrap_or(0);
    let new_mapel: Vec<GuruMapelKelasEntry> = before
        .mapel_kelas
        .into_iter()
        .filter_map(|m| {
            let kids: Vec<i32> = m.kelas_ids.into_iter().filter_map(map_kelas_id).collect();
            if kids.is_empty() {
                None
            } else {
                Some(GuruMapelKelasEntry {
                    id_mapel: m.id_mapel,
                    nama_mapel: m.nama_mapel,
                    kelas_ids: kids,
                })
            }
        })
        .collect();
    let new_ekstra: Vec<GuruEkstraKelasEntry> = before
        .ekstra_kelas
        .into_iter()
        .filter_map(|e| {
            let kids: Vec<i32> = e.kelas_ids.into_iter().filter_map(map_kelas_id).collect();
            if kids.is_empty() {
                None
            } else {
                Some(GuruEkstraKelasEntry {
                    id_ekstra: e.id_ekstra,
                    nama_ekstra: e.nama_ekstra,
                    kelas_ids: kids,
                })
            }
        })
        .collect();

    let req = SaveJabatanGuruRequest {
        id_guru,
        id_jabatan: before.id_jabatan.unwrap_or(5),
        id_kelas: new_wali_id,
        mapel_kelas: new_mapel,
        ekstra_kelas: new_ekstra,
    };
    save_jabatan_guru(pool, &req).await
}

/// Paritas `Dataguru::addjabatan` mode=1 (simpan/edit level jabatan kustom, melindungi ID 1..5).
pub async fn save_jabatan_level(
    pool: &MySqlPool,
    req: &SaveJabatanLevelRequest,
) -> AppResult<i32> {
    let nama = req.level.trim();
    if nama.is_empty() {
        return Err(AppError::BadRequest("Nama jabatan wajib diisi.".into()));
    }
    let id_level = if let Some(id) = req.id_level.filter(|&x| x > 0) {
        if id <= 5 {
            return Err(AppError::BadRequest(
                "Jabatan bawaan nomor 1 sampai 5 tidak boleh diubah atau dihapus.".into(),
            ));
        }
        id
    } else {
        let max_id: (i32,) =
            sqlx::query_as("SELECT COALESCE(MAX(id_level), 5) FROM level_guru")
                .fetch_one(pool)
                .await?;
        max_id.0.max(5) + 1
    };

    sqlx::query("REPLACE INTO level_guru (id_level, level) VALUES (?, ?)")
        .bind(id_level)
        .bind(nama)
        .execute(pool)
        .await?;
    Ok(id_level)
}

/// Paritas `Dataguru::addjabatan` mode=2 (hapus level jabatan kustom, melindungi ID 1..5).
pub async fn delete_jabatan_level(pool: &MySqlPool, id_level: i32) -> AppResult<()> {
    if id_level <= 5 {
        return Err(AppError::BadRequest(
            "Jabatan bawaan nomor 1 sampai 5 tidak boleh dihapus.".into(),
        ));
    }
    let used: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM jabatan_guru WHERE id_jabatan = ?")
        .bind(id_level)
        .fetch_one(pool)
        .await?;
    if used.0 > 0 {
        return Err(AppError::Conflict(format!(
            "Level jabatan ini masih dipakai oleh {} data penugasan guru.",
            used.0
        )));
    }
    let res = sqlx::query("DELETE FROM level_guru WHERE id_level = ?")
        .bind(id_level)
        .execute(pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Level jabatan tidak ditemukan.".into()));
    }
    Ok(())
}
