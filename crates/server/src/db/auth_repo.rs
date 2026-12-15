use crate::auth::password::hash_password;
use crate::db::{get_i32, get_i64, get_opt_i32, get_opt_str, get_opt_u32, get_str, get_u32};
use crate::error::{AppError, AppResult};
use cbt_shared::auth::{
    ActivePeriod, AdminUserRow, AuthUser, BulkToggleActiveResponse, EditAdminInfoRequest,
    GuruUserRow, ResetUserLoginRequest, SchoolSettingSummary, SiswaUserRow, UserRole,
};
use chrono::Utc;
use sqlx::MySqlPool;

#[allow(dead_code)]
pub struct LoginCandidate {
    pub id: u32,
    pub username: String,
    pub password_hash: String,
    pub active: u8,
    pub first_name: String,
    pub last_name: String,
    pub foto: Option<String>,
    pub group_id: u32,
}

pub async fn find_user_for_login(
    pool: &MySqlPool,
    username: &str,
) -> AppResult<Option<LoginCandidate>> {
    let row = sqlx::query(
        "SELECT a.id, COALESCE(a.username, '') AS username, a.password,
                COALESCE(a.active, 0) AS active,
                COALESCE(a.first_name, '') AS first_name,
                COALESCE(a.last_name, '') AS last_name,
                a.foto, b.group_id
         FROM users a
         INNER JOIN users_groups b ON a.id = b.user_id
         INNER JOIN `groups` c ON b.group_id = c.id
         WHERE a.username = ?
         LIMIT 1",
    )
    .bind(username)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|r| LoginCandidate {
        id: get_u32(&r, "id"),
        username: get_str(&r, "username"),
        password_hash: get_str(&r, "password"),
        active: get_i64(&r, "active") as u8,
        first_name: get_str(&r, "first_name"),
        last_name: get_str(&r, "last_name"),
        foto: get_opt_str(&r, "foto"),
        group_id: get_u32(&r, "group_id"),
    }))
}

pub async fn check_siswa_induk_status(pool: &MySqlPool, username: &str) -> AppResult<Option<i32>> {
    let row = sqlx::query(
        "SELECT b.status
         FROM master_siswa a
         LEFT JOIN buku_induk b ON a.id_siswa = b.id_siswa
         WHERE a.username = ?
         LIMIT 1",
    )
    .bind(username)
    .fetch_optional(pool)
    .await?;

    Ok(row.and_then(|r| get_opt_i32(&r, "status")))
}

pub async fn get_login_attempts(pool: &MySqlPool, username: &str) -> AppResult<Vec<u32>> {
    let rows = sqlx::query(
        "SELECT COALESCE(time, 0) AS t FROM login_attempts WHERE login = ? ORDER BY id ASC",
    )
    .bind(username)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|r| get_u32(&r, "t")).collect())
}

pub async fn record_login_attempt(pool: &MySqlPool, ip: &str, username: &str, unix_ts: u32) -> AppResult<()> {
    sqlx::query("INSERT INTO login_attempts (ip_address, login, time) VALUES (?, ?, ?)")
        .bind(ip)
        .bind(username)
        .bind(unix_ts)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn reset_login_attempts(pool: &MySqlPool, username: &str) -> AppResult<()> {
    sqlx::query("DELETE FROM login_attempts WHERE login = ?")
        .bind(username)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn save_activity_log(
    pool: &MySqlPool,
    user_id: u32,
    role: UserRole,
    log_type: i32,
    log_desc: &str,
    ip: &str,
    agent: &str,
) {
    let _ = sqlx::query(
        "INSERT INTO log (id_user, id_group, name_group, log_type, log_desc, address, agent, device)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(user_id as i32)
    .bind(role.group_id() as i32)
    .bind(role.as_str())
    .bind(log_type)
    .bind(log_desc)
    .bind(ip)
    .bind(agent)
    .bind("web")
    .execute(pool)
    .await;
}

pub async fn get_active_period(pool: &MySqlPool) -> AppResult<Option<ActivePeriod>> {
    let tp = sqlx::query("SELECT id_tp, tahun FROM master_tp WHERE active = 1 LIMIT 1")
        .fetch_optional(pool)
        .await?;
    let smt = sqlx::query("SELECT id_smt, smt, nama_smt FROM master_smt WHERE active = 1 LIMIT 1")
        .fetch_optional(pool)
        .await?;

    match (tp, smt) {
        (Some(t), Some(s)) => Ok(Some(ActivePeriod {
            id_tp: get_i32(&t, "id_tp"),
            tahun: get_str(&t, "tahun"),
            id_smt: get_i32(&s, "id_smt"),
            smt: get_str(&s, "smt"),
            nama_smt: get_str(&s, "nama_smt"),
        })),
        _ => Ok(None),
    }
}

pub async fn get_school_setting(pool: &MySqlPool) -> AppResult<SchoolSettingSummary> {
    let row = sqlx::query(
        "SELECT COALESCE(nama_aplikasi, 'CBT App') AS nama_aplikasi,
                COALESCE(sekolah, 'Sekolah') AS sekolah,
                COALESCE(jenjang, 3) AS jenjang,
                logo_kiri, logo_kanan,
                COALESCE(anti_cheat_active, 1) AS anti_cheat_active
         FROM setting
         LIMIT 1",
    )
    .fetch_optional(pool)
    .await?;

    if let Some(r) = row {
        Ok(SchoolSettingSummary {
            nama_aplikasi: get_str(&r, "nama_aplikasi"),
            sekolah: get_str(&r, "sekolah"),
            jenjang: get_i32(&r, "jenjang"),
            logo_kiri: get_opt_str(&r, "logo_kiri"),
            logo_kanan: get_opt_str(&r, "logo_kanan"),
            anti_cheat_active: get_i64(&r, "anti_cheat_active") != 0,
        })
    } else {
        Ok(SchoolSettingSummary {
            nama_aplikasi: "CBT Rust".to_string(),
            sekolah: "Sekolah".to_string(),
            jenjang: 3,
            logo_kiri: None,
            logo_kanan: None,
            anti_cheat_active: true,
        })
    }
}

pub async fn build_auth_user(pool: &MySqlPool, user_id: u32) -> AppResult<AuthUser> {
    let row = sqlx::query(
        "SELECT a.id, COALESCE(a.username, '') AS username,
                COALESCE(a.first_name, '') AS first_name,
                COALESCE(a.last_name, '') AS last_name,
                a.foto, b.group_id
         FROM users a
         INNER JOIN users_groups b ON a.id = b.user_id
         WHERE a.id = ?
         LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::Unauthorized)?;

    let username = get_str(&row, "username");
    let first = get_str(&row, "first_name");
    let last = get_str(&row, "last_name");
    let group_id = get_u32(&row, "group_id");
    let role = UserRole::from_group_id(group_id).ok_or(AppError::Unauthorized)?;
    let mut nama_lengkap = if first == last {
        first.clone()
    } else {
        format!("{first} {last}").trim().to_string()
    };
    if nama_lengkap.is_empty() {
        nama_lengkap = username.clone();
    }

    let mut auth_user = AuthUser {
        user_id,
        username: username.clone(),
        nama_lengkap,
        role,
        foto: get_opt_str(&row, "foto"),
        id_guru: None,
        id_jabatan: None,
        is_wali_kelas: false,
        id_siswa: None,
        nis: None,
        nama_kelas: None,
    };

    let period = get_active_period(pool).await?;

    if role == UserRole::Guru {
        if let Some(g) = sqlx::query(
            "SELECT id_guru, nama_guru, foto FROM master_guru WHERE id_user = ? OR username = ? LIMIT 1",
        )
        .bind(user_id as i32)
        .bind(&username)
        .fetch_optional(pool)
        .await?
        {
            let id_guru = get_i32(&g, "id_guru");
            auth_user.id_guru = Some(id_guru);
            auth_user.nama_lengkap = get_str(&g, "nama_guru");
            if auth_user.foto.is_none() {
                auth_user.foto = get_opt_str(&g, "foto");
            }
            if let Some(ref p) = period {
                if let Some(j) = sqlx::query(
                    "SELECT id_jabatan FROM jabatan_guru WHERE id_guru = ? AND id_tp = ? AND id_smt = ? LIMIT 1",
                )
                .bind(id_guru)
                .bind(p.id_tp)
                .bind(p.id_smt)
                .fetch_optional(pool)
                .await?
                {
                    let jab = get_i32(&j, "id_jabatan");
                    auth_user.id_jabatan = Some(jab);
                    auth_user.is_wali_kelas = jab == 4;
                }
            }
        }
    } else if role == UserRole::Siswa {
        if let Some(s) = sqlx::query(
            "SELECT id_siswa, nis, nama, foto FROM master_siswa WHERE username = ? LIMIT 1",
        )
        .bind(&username)
        .fetch_optional(pool)
        .await?
        {
            let id_siswa = get_i32(&s, "id_siswa");
            auth_user.id_siswa = Some(id_siswa);
            auth_user.nis = Some(get_str(&s, "nis"));
            auth_user.nama_lengkap = get_str(&s, "nama");
            if auth_user.foto.is_none() {
                auth_user.foto = get_opt_str(&s, "foto");
            }
            if let Some(ref p) = period {
                if let Some(k) = sqlx::query(
                    "SELECT mk.nama_kelas
                     FROM kelas_siswa ks
                     INNER JOIN master_kelas mk ON mk.id_kelas = ks.id_kelas
                     WHERE ks.id_siswa = ? AND ks.id_tp = ? AND ks.id_smt = ?
                     LIMIT 1",
                )
                .bind(id_siswa)
                .bind(p.id_tp)
                .bind(p.id_smt)
                .fetch_optional(pool)
                .await?
                {
                    auth_user.nama_kelas = Some(get_str(&k, "nama_kelas"));
                }
            }
        }
    }

    Ok(auth_user)
}

pub async fn update_user_password(
    pool: &MySqlPool,
    user_id: u32,
    new_hash: &str,
) -> AppResult<()> {
    sqlx::query("UPDATE users SET password = ? WHERE id = ?")
        .bind(new_hash)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn get_user_password_hash(pool: &MySqlPool, user_id: u32) -> AppResult<Option<String>> {
    let row = sqlx::query("SELECT password FROM users WHERE id = ? LIMIT 1")
        .bind(user_id)
        .fetch_optional(pool)
        .await?;
    Ok(row.map(|r| get_str(&r, "password")))
}

pub async fn list_admin_users(pool: &MySqlPool) -> AppResult<Vec<AdminUserRow>> {
    let rows = sqlx::query(
        "SELECT u.id, COALESCE(u.username,'') AS username,
                COALESCE(u.first_name,'') AS first_name,
                COALESCE(u.last_name,'') AS last_name,
                u.email, COALESCE(u.active, 0) AS active, u.foto
         FROM users u
         INNER JOIN users_groups ug ON ug.user_id = u.id
         WHERE ug.group_id = 1
         ORDER BY u.id ASC",
    )
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| AdminUserRow {
            id: get_u32(&r, "id"),
            username: get_str(&r, "username"),
            first_name: get_str(&r, "first_name"),
            last_name: get_str(&r, "last_name"),
            email: get_opt_str(&r, "email"),
            active: get_i64(&r, "active") == 1,
            foto: get_opt_str(&r, "foto"),
        })
        .collect())
}

pub async fn list_guru_users(pool: &MySqlPool) -> AppResult<Vec<GuruUserRow>> {
    let rows = sqlx::query(
        "SELECT g.id_guru, g.id_user, g.nip, g.nama_guru, g.username,
                COALESCE(u.active, 0) AS active,
                (SELECT COUNT(*) FROM login_attempts la WHERE la.login = g.username) AS login_attempts
         FROM master_guru g
         LEFT JOIN users u ON u.id = g.id_user
         ORDER BY g.nama_guru ASC",
    )
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| GuruUserRow {
            id_guru: get_i32(&r, "id_guru"),
            id_user: get_opt_i32(&r, "id_user"),
            nip: get_str(&r, "nip"),
            nama_guru: get_str(&r, "nama_guru"),
            username: get_opt_str(&r, "username"),
            active: get_i64(&r, "active") == 1,
            login_attempts: get_i64(&r, "login_attempts"),
        })
        .collect())
}

pub async fn list_siswa_users(
    pool: &MySqlPool,
    search: &str,
    id_kelas: Option<i32>,
    status_induk: Option<i32>,
    active_filter: Option<i8>,
    page: u32,
    per_page: u32,
) -> AppResult<(Vec<SiswaUserRow>, u64)> {
    let period = get_active_period(pool).await?;
    let (id_tp, id_smt) = period.map(|p| (p.id_tp, p.id_smt)).unwrap_or((0, 0));
    let q = search.trim();
    let pattern = format!("%{q}%");
    let offset = (page.saturating_sub(1) * per_page) as i64;
    let kls_filter = id_kelas.unwrap_or(0);
    let st_filter = status_induk.unwrap_or(0);
    let act_filter: i8 = active_filter.unwrap_or(-1);

    let total: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM master_siswa s
         LEFT JOIN users u ON u.username = s.username
         LEFT JOIN buku_induk bi ON bi.id_siswa = s.id_siswa
         LEFT JOIN kelas_siswa ks ON ks.id_siswa = s.id_siswa AND ks.id_tp = ? AND ks.id_smt = ?
         WHERE (? = 0 OR COALESCE(bi.status, 1) = ?)
           AND (? = 0 OR ks.id_kelas = ?)
           AND (? < 0 OR COALESCE(u.active, 0) = ?)
           AND (? = '' OR s.nama LIKE ? OR s.nis LIKE ? OR s.username LIKE ?)",
    )
    .bind(id_tp)
    .bind(id_smt)
    .bind(st_filter)
    .bind(st_filter)
    .bind(kls_filter)
    .bind(kls_filter)
    .bind(act_filter)
    .bind(act_filter)
    .bind(q)
    .bind(&pattern)
    .bind(&pattern)
    .bind(&pattern)
    .fetch_one(pool)
    .await?;

    let rows = sqlx::query(
        "SELECT s.id_siswa, u.id AS id_user, s.nis, s.nama, mk.nama_kelas,
                s.username, COALESCE(u.active, 0) AS active,
                COALESCE(bi.status, 1) AS status_induk,
                (SELECT COUNT(*) FROM login_attempts la WHERE la.login = s.username) AS login_attempts
         FROM master_siswa s
         LEFT JOIN users u ON u.username = s.username
         LEFT JOIN buku_induk bi ON bi.id_siswa = s.id_siswa
         LEFT JOIN kelas_siswa ks ON ks.id_siswa = s.id_siswa AND ks.id_tp = ? AND ks.id_smt = ?
         LEFT JOIN master_kelas mk ON mk.id_kelas = ks.id_kelas
         WHERE (? = 0 OR COALESCE(bi.status, 1) = ?)
           AND (? = 0 OR ks.id_kelas = ?)
           AND (? < 0 OR COALESCE(u.active, 0) = ?)
           AND (? = '' OR s.nama LIKE ? OR s.nis LIKE ? OR s.username LIKE ?)
         ORDER BY mk.nama_kelas ASC, s.nama ASC
         LIMIT ? OFFSET ?",
    )
    .bind(id_tp)
    .bind(id_smt)
    .bind(st_filter)
    .bind(st_filter)
    .bind(kls_filter)
    .bind(kls_filter)
    .bind(act_filter)
    .bind(act_filter)
    .bind(q)
    .bind(&pattern)
    .bind(&pattern)
    .bind(&pattern)
    .bind(per_page as i64)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    let items = rows
        .into_iter()
        .map(|r| SiswaUserRow {
            id_siswa: get_i32(&r, "id_siswa"),
            id_user: get_opt_u32(&r, "id_user"),
            nis: get_str(&r, "nis"),
            nama: get_str(&r, "nama"),
            nama_kelas: get_opt_str(&r, "nama_kelas"),
            username: get_str(&r, "username"),
            active: get_i64(&r, "active") == 1,
            status_induk: get_i32(&r, "status_induk"),
            login_attempts: get_i64(&r, "login_attempts"),
        })
        .collect();

    Ok((items, total.0.max(0) as u64))
}

pub async fn edit_admin_info(
    pool: &MySqlPool,
    id: u32,
    req: &EditAdminInfoRequest,
) -> AppResult<()> {
    let exists: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM users u INNER JOIN users_groups ug ON ug.user_id = u.id
         WHERE u.id = ? AND ug.group_id = 1",
    )
    .bind(id)
    .fetch_one(pool)
    .await?;
    if exists.0 == 0 {
        return Err(AppError::NotFound("Administrator tidak ditemukan.".into()));
    }
    sqlx::query("UPDATE users SET first_name = ?, last_name = ?, email = ? WHERE id = ?")
        .bind(req.first_name.trim())
        .bind(req.last_name.as_deref().unwrap_or("").trim())
        .bind(req.email.as_deref().unwrap_or("").trim())
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn reset_admin_login(
    pool: &MySqlPool,
    id: u32,
    req: &ResetUserLoginRequest,
) -> AppResult<String> {
    let row = sqlx::query(
        "SELECT u.username FROM users u INNER JOIN users_groups ug ON ug.user_id = u.id
         WHERE u.id = ? AND ug.group_id = 1 LIMIT 1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Administrator tidak ditemukan.".into()))?;

    let old_uname = get_str(&row, "username");
    let new_uname = req
        .username
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&old_uname)
        .to_string();

    if !new_uname.eq_ignore_ascii_case(&old_uname) {
        let clash: (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM users WHERE username = ? AND id <> ?")
                .bind(&new_uname)
                .bind(id)
                .fetch_one(pool)
                .await?;
        if clash.0 > 0 {
            return Err(AppError::Conflict(format!(
                "Username '{new_uname}' sudah digunakan akun lain."
            )));
        }
    }

    let hash = hash_password(req.password.trim())
        .map_err(|e| AppError::Internal(format!("Hash password gagal: {e}")))?;
    sqlx::query("UPDATE users SET username = ?, password = ? WHERE id = ?")
        .bind(&new_uname)
        .bind(&hash)
        .bind(id)
        .execute(pool)
        .await?;
    let _ = reset_login_attempts(pool, &old_uname).await;
    let _ = reset_login_attempts(pool, &new_uname).await;
    Ok(new_uname)
}

pub async fn toggle_guru_active(
    pool: &MySqlPool,
    id_guru: i32,
    active: bool,
    ip: &str,
) -> AppResult<String> {
    let mut tx = pool.begin().await?;
    let g = sqlx::query(
        "SELECT id_guru, id_user, COALESCE(nip,'') AS nip, COALESCE(nama_guru,'') AS nama_guru,
                COALESCE(username,'') AS username, COALESCE(password,'') AS password,
                COALESCE(email,'') AS email
         FROM master_guru WHERE id_guru = ? LIMIT 1",
    )
    .bind(id_guru)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("Data guru tidak ditemukan.".into()))?;

    let id_user = get_opt_i32(&g, "id_user").filter(|&x| x > 0);
    let nip = get_str(&g, "nip");
    let nama = get_str(&g, "nama_guru");
    let raw_uname = get_str(&g, "username");
    let raw_pass = get_str(&g, "password");
    let email = get_str(&g, "email");

    let existing_user_id: Option<u32> = if let Some(uid) = id_user {
        let found: Option<(u32,)> = sqlx::query_as("SELECT id FROM users WHERE id = ? LIMIT 1")
            .bind(uid as u32)
            .fetch_optional(&mut *tx)
            .await?;
        found.map(|f| f.0)
    } else if !raw_uname.trim().is_empty() {
        let found: Option<(u32,)> = sqlx::query_as(
            "SELECT u.id FROM users u INNER JOIN users_groups ug ON ug.user_id = u.id
             WHERE u.username = ? AND ug.group_id = 2 LIMIT 1",
        )
        .bind(raw_uname.trim())
        .fetch_optional(&mut *tx)
        .await?;
        found.map(|f| f.0)
    } else {
        None
    };

    if let Some(uid) = existing_user_id {
        sqlx::query("UPDATE users SET active = ? WHERE id = ?")
            .bind(if active { 1u8 } else { 0u8 })
            .bind(uid)
            .execute(&mut *tx)
            .await?;
        if id_user != Some(uid as i32) {
            sqlx::query("UPDATE master_guru SET id_user = ? WHERE id_guru = ?")
                .bind(uid as i32)
                .bind(id_guru)
                .execute(&mut *tx)
                .await?;
        }
    } else if active {
        let uname = if !raw_uname.trim().is_empty() {
            raw_uname.trim().to_string()
        } else if !nip.trim().is_empty() {
            nip.trim().to_string()
        } else {
            return Err(AppError::BadRequest(format!(
                "Guru '{nama}' belum memiliki username maupun NIP."
            )));
        };
        let clash: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users WHERE username = ?")
            .bind(&uname)
            .fetch_one(&mut *tx)
            .await?;
        if clash.0 > 0 {
            return Err(AppError::Conflict(format!(
                "Username '{uname}' sudah digunakan akun lain."
            )));
        }
        let plain_pass = if !raw_pass.trim().is_empty() {
            raw_pass.trim().to_string()
        } else if !nip.trim().is_empty() {
            nip.trim().to_string()
        } else {
            "123456".to_string()
        };
        let hash = hash_password(&plain_pass)
            .map_err(|e| AppError::Internal(format!("Hash gagal: {e}")))?;
        let now_ts = Utc::now().timestamp() as u32;
        let res = sqlx::query(
            "INSERT INTO users (ip_address, username, password, email, created_on, active, first_name, last_name)
             VALUES (?, ?, ?, ?, ?, 1, ?, '')",
        )
        .bind(ip)
        .bind(&uname)
        .bind(&hash)
        .bind(&email)
        .bind(now_ts)
        .bind(&nama)
        .execute(&mut *tx)
        .await?;
        let new_uid = res.last_insert_id() as u32;
        sqlx::query("INSERT INTO users_groups (user_id, group_id) VALUES (?, 2)")
            .bind(new_uid)
            .execute(&mut *tx)
            .await?;
        sqlx::query("UPDATE master_guru SET id_user = ?, username = ? WHERE id_guru = ?")
            .bind(new_uid as i32)
            .bind(&uname)
            .bind(id_guru)
            .execute(&mut *tx)
            .await?;
    }

    tx.commit().await?;
    Ok(nama)
}

pub async fn bulk_toggle_guru_active(
    pool: &MySqlPool,
    active: bool,
    ip: &str,
) -> AppResult<BulkToggleActiveResponse> {
    if active {
        let dupes: Vec<(String, i64)> = sqlx::query_as(
            "SELECT username, COUNT(*) AS cnt FROM master_guru
             WHERE username IS NOT NULL AND TRIM(username) <> ''
             GROUP BY username HAVING COUNT(*) > 1",
        )
        .fetch_all(pool)
        .await?;
        if !dupes.is_empty() {
            let names: Vec<String> = dupes.into_iter().map(|(u, _)| u).collect();
            return Err(AppError::Conflict(format!(
                "Terdapat username guru ganda: {}. Perbaiki terlebih dahulu sebelum aktivasi massal.",
                names.join(", ")
            )));
        }
    }

    let gurus = sqlx::query(
        "SELECT id_guru, id_user, COALESCE(nip,'') AS nip, COALESCE(nama_guru,'') AS nama_guru,
                COALESCE(username,'') AS username, COALESCE(password,'') AS password,
                COALESCE(email,'') AS email
         FROM master_guru ORDER BY id_guru ASC",
    )
    .fetch_all(pool)
    .await?;

    let mut affected = 0u64;
    let mut created = 0u64;
    let now_ts = Utc::now().timestamp() as u32;

    if !active {
        let res = sqlx::query(
            "UPDATE users u
             INNER JOIN users_groups ug ON ug.user_id = u.id AND ug.group_id = 2
             SET u.active = 0
             WHERE u.active <> 0",
        )
        .execute(pool)
        .await?;
        return Ok(BulkToggleActiveResponse {
            affected: res.rows_affected(),
            created: 0,
        });
    }

    for g in gurus {
        let id_guru = get_i32(&g, "id_guru");
        let id_user = get_opt_i32(&g, "id_user").filter(|&x| x > 0);
        let nip = get_str(&g, "nip");
        let nama = get_str(&g, "nama_guru");
        let raw_uname = get_str(&g, "username");
        let raw_pass = get_str(&g, "password");
        let email = get_str(&g, "email");

        let existing: Option<u32> = if let Some(uid) = id_user {
            sqlx::query_as::<_, (u32,)>("SELECT id FROM users WHERE id = ? LIMIT 1")
                .bind(uid as u32)
                .fetch_optional(pool)
                .await?
                .map(|r| r.0)
        } else if !raw_uname.trim().is_empty() {
            sqlx::query_as::<_, (u32,)>(
                "SELECT u.id FROM users u INNER JOIN users_groups ug ON ug.user_id = u.id
                 WHERE u.username = ? AND ug.group_id = 2 LIMIT 1",
            )
            .bind(raw_uname.trim())
            .fetch_optional(pool)
            .await?
            .map(|r| r.0)
        } else {
            None
        };

        if let Some(uid) = existing {
            sqlx::query("UPDATE users SET active = 1 WHERE id = ?")
                .bind(uid)
                .execute(pool)
                .await?;
            if id_user != Some(uid as i32) {
                sqlx::query("UPDATE master_guru SET id_user = ? WHERE id_guru = ?")
                    .bind(uid as i32)
                    .bind(id_guru)
                    .execute(pool)
                    .await?;
            }
            affected += 1;
        } else {
            let uname = if !raw_uname.trim().is_empty() {
                raw_uname.trim().to_string()
            } else if !nip.trim().is_empty() {
                nip.trim().to_string()
            } else {
                continue;
            };
            let clash: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users WHERE username = ?")
                .bind(&uname)
                .fetch_one(pool)
                .await?;
            if clash.0 > 0 {
                continue;
            }
            let plain_pass = if !raw_pass.trim().is_empty() {
                raw_pass.trim().to_string()
            } else if !nip.trim().is_empty() {
                nip.trim().to_string()
            } else {
                "123456".to_string()
            };
            let hash = hash_password(&plain_pass)
                .map_err(|e| AppError::Internal(format!("Hash gagal: {e}")))?;
            let mut tx = pool.begin().await?;
            let res = sqlx::query(
                "INSERT INTO users (ip_address, username, password, email, created_on, active, first_name, last_name)
                 VALUES (?, ?, ?, ?, ?, 1, ?, '')",
            )
            .bind(ip)
            .bind(&uname)
            .bind(&hash)
            .bind(&email)
            .bind(now_ts)
            .bind(&nama)
            .execute(&mut *tx)
            .await?;
            let new_uid = res.last_insert_id() as u32;
            sqlx::query("INSERT INTO users_groups (user_id, group_id) VALUES (?, 2)")
                .bind(new_uid)
                .execute(&mut *tx)
                .await?;
            sqlx::query("UPDATE master_guru SET id_user = ?, username = ? WHERE id_guru = ?")
                .bind(new_uid as i32)
                .bind(&uname)
                .bind(id_guru)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            created += 1;
            affected += 1;
        }
    }

    Ok(BulkToggleActiveResponse { affected, created })
}

pub async fn reset_guru_login(
    pool: &MySqlPool,
    id_guru: i32,
    req: &ResetUserLoginRequest,
    ip: &str,
) -> AppResult<String> {
    let mut tx = pool.begin().await?;
    let g = sqlx::query(
        "SELECT id_guru, id_user, COALESCE(nip,'') AS nip, COALESCE(nama_guru,'') AS nama_guru,
                COALESCE(username,'') AS username, COALESCE(email,'') AS email
         FROM master_guru WHERE id_guru = ? LIMIT 1",
    )
    .bind(id_guru)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("Data guru tidak ditemukan.".into()))?;

    let id_user = get_opt_i32(&g, "id_user").filter(|&x| x > 0);
    let old_uname = get_str(&g, "username");
    let nip = get_str(&g, "nip");
    let nama = get_str(&g, "nama_guru");
    let email = get_str(&g, "email");

    let new_uname = req
        .username
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(|| {
            if !old_uname.trim().is_empty() {
                old_uname.trim().to_string()
            } else {
                nip.trim().to_string()
            }
        });
    if new_uname.len() < 3 {
        return Err(AppError::BadRequest(
            "Username minimal 3 karakter.".into(),
        ));
    }

    let existing_uid: Option<u32> = if let Some(uid) = id_user {
        sqlx::query_as::<_, (u32,)>("SELECT id FROM users WHERE id = ? LIMIT 1")
            .bind(uid as u32)
            .fetch_optional(&mut *tx)
            .await?
            .map(|r| r.0)
    } else if !old_uname.trim().is_empty() {
        sqlx::query_as::<_, (u32,)>(
            "SELECT u.id FROM users u INNER JOIN users_groups ug ON ug.user_id = u.id
             WHERE u.username = ? AND ug.group_id = 2 LIMIT 1",
        )
        .bind(old_uname.trim())
        .fetch_optional(&mut *tx)
        .await?
        .map(|r| r.0)
    } else {
        None
    };

    let clash_u: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM users WHERE username = ? AND id <> ?",
    )
    .bind(&new_uname)
    .bind(existing_uid.unwrap_or(0))
    .fetch_one(&mut *tx)
    .await?;
    if clash_u.0 > 0 {
        return Err(AppError::Conflict(format!(
            "Username '{new_uname}' sudah digunakan akun lain."
        )));
    }
    let clash_g: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM master_guru WHERE username = ? AND id_guru <> ?",
    )
    .bind(&new_uname)
    .bind(id_guru)
    .fetch_one(&mut *tx)
    .await?;
    if clash_g.0 > 0 {
        return Err(AppError::Conflict(format!(
            "Username '{new_uname}' sudah dipakai guru lain."
        )));
    }

    let plain_pass = req.password.trim();
    let hash = hash_password(plain_pass)
        .map_err(|e| AppError::Internal(format!("Hash gagal: {e}")))?;

    let final_uid = if let Some(uid) = existing_uid {
        sqlx::query("UPDATE users SET username = ?, password = ? WHERE id = ?")
            .bind(&new_uname)
            .bind(&hash)
            .bind(uid)
            .execute(&mut *tx)
            .await?;
        uid
    } else {
        let now_ts = Utc::now().timestamp() as u32;
        let res = sqlx::query(
            "INSERT INTO users (ip_address, username, password, email, created_on, active, first_name, last_name)
             VALUES (?, ?, ?, ?, ?, 1, ?, '')",
        )
        .bind(ip)
        .bind(&new_uname)
        .bind(&hash)
        .bind(&email)
        .bind(now_ts)
        .bind(&nama)
        .execute(&mut *tx)
        .await?;
        let new_uid = res.last_insert_id() as u32;
        sqlx::query("INSERT INTO users_groups (user_id, group_id) VALUES (?, 2)")
            .bind(new_uid)
            .execute(&mut *tx)
            .await?;
        new_uid
    };

    sqlx::query(
        "UPDATE master_guru SET id_user = ?, username = ?, password = ? WHERE id_guru = ?",
    )
    .bind(final_uid as i32)
    .bind(&new_uname)
    .bind(plain_pass)
    .bind(id_guru)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    let _ = reset_login_attempts(pool, &old_uname).await;
    let _ = reset_login_attempts(pool, &new_uname).await;
    Ok(new_uname)
}

pub async fn reset_guru_login_attempts(pool: &MySqlPool, id_guru: i32) -> AppResult<(String, u64)> {
    let row = sqlx::query("SELECT COALESCE(username,'') AS username FROM master_guru WHERE id_guru = ? LIMIT 1")
        .bind(id_guru)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Data guru tidak ditemukan.".into()))?;
    let uname = get_str(&row, "username");
    if uname.trim().is_empty() {
        return Ok((uname, 0));
    }
    let res = sqlx::query("DELETE FROM login_attempts WHERE login = ?")
        .bind(uname.trim())
        .execute(pool)
        .await?;
    Ok((uname, res.rows_affected()))
}

pub async fn toggle_siswa_active(
    pool: &MySqlPool,
    id_siswa: i32,
    active: bool,
    ip: &str,
) -> AppResult<String> {
    let mut tx = pool.begin().await?;
    let s = sqlx::query(
        "SELECT s.id_siswa, COALESCE(s.nis,'') AS nis, COALESCE(s.nama,'') AS nama,
                COALESCE(s.username,'') AS username, COALESCE(s.password,'') AS password,
                COALESCE(s.email,'') AS email, COALESCE(bi.status, 1) AS status_induk
         FROM master_siswa s
         LEFT JOIN buku_induk bi ON bi.id_siswa = s.id_siswa
         WHERE s.id_siswa = ? LIMIT 1",
    )
    .bind(id_siswa)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("Data siswa tidak ditemukan.".into()))?;

    let nis = get_str(&s, "nis");
    let nama = get_str(&s, "nama");
    let raw_uname = get_str(&s, "username");
    let raw_pass = get_str(&s, "password");
    let email = get_str(&s, "email");
    let status_induk = get_i32(&s, "status_induk");

    if active && status_induk != 1 {
        return Err(AppError::BadRequest(format!(
            "Siswa '{nama}' berstatus Alumni/Nonaktif di Buku Induk dan tidak dapat diaktifkan."
        )));
    }

    let uname = if !raw_uname.trim().is_empty() {
        raw_uname.trim().to_string()
    } else if !nis.trim().is_empty() {
        nis.trim().to_string()
    } else {
        return Err(AppError::BadRequest(format!(
            "Siswa '{nama}' belum memiliki username maupun NIS."
        )));
    };

    let existing: Option<(u32, u32)> = sqlx::query_as(
        "SELECT u.id, ug.group_id
         FROM users u
         INNER JOIN users_groups ug ON ug.user_id = u.id
         WHERE u.username = ? LIMIT 1",
    )
    .bind(&uname)
    .fetch_optional(&mut *tx)
    .await?;

    if let Some((uid, gid)) = existing {
        if gid != 3 {
            return Err(AppError::Conflict(format!(
                "Username '{uname}' bentrok dengan akun non-siswa."
            )));
        }
        sqlx::query("UPDATE users SET active = ? WHERE id = ?")
            .bind(if active { 1u8 } else { 0u8 })
            .bind(uid)
            .execute(&mut *tx)
            .await?;
    } else if active {
        let plain_pass = if !raw_pass.trim().is_empty() {
            raw_pass.trim().to_string()
        } else if !nis.trim().is_empty() {
            nis.trim().to_string()
        } else {
            "123456".to_string()
        };
        let hash = hash_password(&plain_pass)
            .map_err(|e| AppError::Internal(format!("Hash gagal: {e}")))?;
        let now_ts = Utc::now().timestamp() as u32;
        let res = sqlx::query(
            "INSERT INTO users (ip_address, username, password, email, created_on, active, first_name, last_name)
             VALUES (?, ?, ?, ?, ?, 1, ?, '')",
        )
        .bind(ip)
        .bind(&uname)
        .bind(&hash)
        .bind(&email)
        .bind(now_ts)
        .bind(&nama)
        .execute(&mut *tx)
        .await?;
        let new_uid = res.last_insert_id() as u32;
        sqlx::query("INSERT INTO users_groups (user_id, group_id) VALUES (?, 3)")
            .bind(new_uid)
            .execute(&mut *tx)
            .await?;
        if raw_uname.trim().is_empty() {
            sqlx::query("UPDATE master_siswa SET username = ? WHERE id_siswa = ?")
                .bind(&uname)
                .bind(id_siswa)
                .execute(&mut *tx)
                .await?;
        }
    }

    tx.commit().await?;
    Ok(nama)
}

pub async fn bulk_toggle_siswa_active(
    pool: &MySqlPool,
    active: bool,
    id_kelas: Option<i32>,
    ip: &str,
) -> AppResult<BulkToggleActiveResponse> {
    let period = get_active_period(pool).await?;
    let (id_tp, id_smt) = period.map(|p| (p.id_tp, p.id_smt)).unwrap_or((0, 0));
    let kls_filter = id_kelas.unwrap_or(0);

    if !active {
        let res = sqlx::query(
            "UPDATE users u
             INNER JOIN users_groups ug ON ug.user_id = u.id AND ug.group_id = 3
             INNER JOIN master_siswa s ON s.username = u.username
             LEFT JOIN buku_induk bi ON bi.id_siswa = s.id_siswa
             LEFT JOIN kelas_siswa ks ON ks.id_siswa = s.id_siswa AND ks.id_tp = ? AND ks.id_smt = ?
             SET u.active = 0
             WHERE COALESCE(bi.status, 1) = 1
               AND (? = 0 OR ks.id_kelas = ?)
               AND u.active <> 0",
        )
        .bind(id_tp)
        .bind(id_smt)
        .bind(kls_filter)
        .bind(kls_filter)
        .execute(pool)
        .await?;
        return Ok(BulkToggleActiveResponse {
            affected: res.rows_affected(),
            created: 0,
        });
    }

    // Activate existing student users (only active buku_induk.status = 1!)
    let upd = sqlx::query(
        "UPDATE users u
         INNER JOIN users_groups ug ON ug.user_id = u.id AND ug.group_id = 3
         INNER JOIN master_siswa s ON s.username = u.username
         LEFT JOIN buku_induk bi ON bi.id_siswa = s.id_siswa
         LEFT JOIN kelas_siswa ks ON ks.id_siswa = s.id_siswa AND ks.id_tp = ? AND ks.id_smt = ?
         SET u.active = 1
         WHERE COALESCE(bi.status, 1) = 1
           AND (? = 0 OR ks.id_kelas = ?)",
    )
    .bind(id_tp)
    .bind(id_smt)
    .bind(kls_filter)
    .bind(kls_filter)
    .execute(pool)
    .await?;
    let mut affected = upd.rows_affected();

    // Create missing users rows for active students
    let missing = sqlx::query(
        "SELECT s.id_siswa, COALESCE(s.nis,'') AS nis, COALESCE(s.nama,'') AS nama,
                COALESCE(s.username,'') AS username, COALESCE(s.password,'') AS password,
                COALESCE(s.email,'') AS email
         FROM master_siswa s
         LEFT JOIN buku_induk bi ON bi.id_siswa = s.id_siswa
         LEFT JOIN users u ON u.username = s.username
         LEFT JOIN kelas_siswa ks ON ks.id_siswa = s.id_siswa AND ks.id_tp = ? AND ks.id_smt = ?
         WHERE COALESCE(bi.status, 1) = 1
           AND (? = 0 OR ks.id_kelas = ?)
           AND u.id IS NULL",
    )
    .bind(id_tp)
    .bind(id_smt)
    .bind(kls_filter)
    .bind(kls_filter)
    .fetch_all(pool)
    .await?;

    let mut created = 0u64;
    let now_ts = Utc::now().timestamp() as u32;
    for s in missing {
        let id_siswa = get_i32(&s, "id_siswa");
        let nis = get_str(&s, "nis");
        let nama = get_str(&s, "nama");
        let raw_uname = get_str(&s, "username");
        let raw_pass = get_str(&s, "password");
        let email = get_str(&s, "email");
        let uname = if !raw_uname.trim().is_empty() {
            raw_uname.trim().to_string()
        } else if !nis.trim().is_empty() {
            nis.trim().to_string()
        } else {
            continue;
        };
        let clash: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users WHERE username = ?")
            .bind(&uname)
            .fetch_one(pool)
            .await?;
        if clash.0 > 0 {
            continue;
        }
        let plain_pass = if !raw_pass.trim().is_empty() {
            raw_pass.trim().to_string()
        } else if !nis.trim().is_empty() {
            nis.trim().to_string()
        } else {
            "123456".to_string()
        };
        let hash = hash_password(&plain_pass)
            .map_err(|e| AppError::Internal(format!("Hash gagal: {e}")))?;
        let mut tx = pool.begin().await?;
        let res = sqlx::query(
            "INSERT INTO users (ip_address, username, password, email, created_on, active, first_name, last_name)
             VALUES (?, ?, ?, ?, ?, 1, ?, '')",
        )
        .bind(ip)
        .bind(&uname)
        .bind(&hash)
        .bind(&email)
        .bind(now_ts)
        .bind(&nama)
        .execute(&mut *tx)
        .await?;
        let new_uid = res.last_insert_id() as u32;
        sqlx::query("INSERT INTO users_groups (user_id, group_id) VALUES (?, 3)")
            .bind(new_uid)
            .execute(&mut *tx)
            .await?;
        if raw_uname.trim().is_empty() {
            sqlx::query("UPDATE master_siswa SET username = ? WHERE id_siswa = ?")
                .bind(&uname)
                .bind(id_siswa)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        created += 1;
        affected += 1;
    }

    Ok(BulkToggleActiveResponse { affected, created })
}

pub async fn reset_siswa_login(
    pool: &MySqlPool,
    id_siswa: i32,
    req: &ResetUserLoginRequest,
    ip: &str,
) -> AppResult<String> {
    let mut tx = pool.begin().await?;
    let s = sqlx::query(
        "SELECT s.id_siswa, COALESCE(s.nis,'') AS nis, COALESCE(s.nama,'') AS nama,
                COALESCE(s.username,'') AS username, COALESCE(s.email,'') AS email,
                COALESCE(bi.status, 1) AS status_induk
         FROM master_siswa s
         LEFT JOIN buku_induk bi ON bi.id_siswa = s.id_siswa
         WHERE s.id_siswa = ? LIMIT 1",
    )
    .bind(id_siswa)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("Data siswa tidak ditemukan.".into()))?;

    let old_uname = get_str(&s, "username");
    let nis = get_str(&s, "nis");
    let nama = get_str(&s, "nama");
    let email = get_str(&s, "email");
    let status_induk = get_i32(&s, "status_induk");

    let new_uname = req
        .username
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(String::from)
        .unwrap_or_else(|| {
            if !old_uname.trim().is_empty() {
                old_uname.trim().to_string()
            } else {
                nis.trim().to_string()
            }
        });
    if new_uname.len() < 3 {
        return Err(AppError::BadRequest(
            "Username minimal 3 karakter.".into(),
        ));
    }

    let existing_uid: Option<u32> = if !old_uname.trim().is_empty() {
        sqlx::query_as::<_, (u32,)>(
            "SELECT u.id FROM users u INNER JOIN users_groups ug ON ug.user_id = u.id
             WHERE u.username = ? AND ug.group_id = 3 LIMIT 1",
        )
        .bind(old_uname.trim())
        .fetch_optional(&mut *tx)
        .await?
        .map(|r| r.0)
    } else {
        None
    };

    let clash_u: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM users WHERE username = ? AND id <> ?",
    )
    .bind(&new_uname)
    .bind(existing_uid.unwrap_or(0))
    .fetch_one(&mut *tx)
    .await?;
    if clash_u.0 > 0 {
        return Err(AppError::Conflict(format!(
            "Username '{new_uname}' sudah digunakan akun lain."
        )));
    }
    let clash_s: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM master_siswa WHERE username = ? AND id_siswa <> ?",
    )
    .bind(&new_uname)
    .bind(id_siswa)
    .fetch_one(&mut *tx)
    .await?;
    if clash_s.0 > 0 {
        return Err(AppError::Conflict(format!(
            "Username '{new_uname}' sudah dipakai siswa lain."
        )));
    }

    let plain_pass = req.password.trim();
    let hash = hash_password(plain_pass)
        .map_err(|e| AppError::Internal(format!("Hash gagal: {e}")))?;

    if let Some(uid) = existing_uid {
        sqlx::query("UPDATE users SET username = ?, password = ? WHERE id = ?")
            .bind(&new_uname)
            .bind(&hash)
            .bind(uid)
            .execute(&mut *tx)
            .await?;
    } else if status_induk == 1 {
        let now_ts = Utc::now().timestamp() as u32;
        let res = sqlx::query(
            "INSERT INTO users (ip_address, username, password, email, created_on, active, first_name, last_name)
             VALUES (?, ?, ?, ?, ?, 1, ?, '')",
        )
        .bind(ip)
        .bind(&new_uname)
        .bind(&hash)
        .bind(&email)
        .bind(now_ts)
        .bind(&nama)
        .execute(&mut *tx)
        .await?;
        let new_uid = res.last_insert_id() as u32;
        sqlx::query("INSERT INTO users_groups (user_id, group_id) VALUES (?, 3)")
            .bind(new_uid)
            .execute(&mut *tx)
            .await?;
    }

    sqlx::query("UPDATE master_siswa SET username = ?, password = ? WHERE id_siswa = ?")
        .bind(&new_uname)
        .bind(plain_pass)
        .bind(id_siswa)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    let _ = reset_login_attempts(pool, &old_uname).await;
    let _ = reset_login_attempts(pool, &new_uname).await;
    Ok(new_uname)
}

pub async fn reset_siswa_login_attempts(pool: &MySqlPool, id_siswa: i32) -> AppResult<(String, u64)> {
    let row = sqlx::query("SELECT COALESCE(username,'') AS username FROM master_siswa WHERE id_siswa = ? LIMIT 1")
        .bind(id_siswa)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Data siswa tidak ditemukan.".into()))?;
    let uname = get_str(&row, "username");
    if uname.trim().is_empty() {
        return Ok((uname, 0));
    }
    let res = sqlx::query("DELETE FROM login_attempts WHERE login = ?")
        .bind(uname.trim())
        .execute(pool)
        .await?;
    Ok((uname, res.rows_affected()))
}
