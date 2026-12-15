use crate::auth::middleware::{extract_client_ip, extract_user_agent, RequireAdmin};
use crate::auth::password::hash_password;
use crate::db::auth_repo;
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::Json;
use cbt_shared::api::{ApiResponse, PaginatedResponse};
use cbt_shared::auth::{
    AdminUserRow, BulkToggleActiveResponse, CreateAdminRequest, EditAdminInfoRequest, GuruUserRow,
    ResetUserLoginRequest, SiswaUserRow, ToggleActiveRequest,
};
use chrono::Utc;
use serde::Deserialize;
use std::sync::Arc;
use validator::Validate;

#[derive(Deserialize)]
pub struct SiswaUserQuery {
    pub q: Option<String>,
    pub id_kelas: Option<i32>,
    pub status_induk: Option<i32>,
    pub active: Option<String>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

pub async fn get_admins(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_): RequireAdmin,
) -> AppResult<Json<ApiResponse<Vec<AdminUserRow>>>> {
    let rows = auth_repo::list_admin_users(&state.db).await?;
    Ok(Json(ApiResponse::ok(rows, "OK")))
}

pub async fn post_create_admin(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(admin): RequireAdmin,
    Json(req): Json<CreateAdminRequest>,
) -> AppResult<Json<ApiResponse<u32>>> {
    req.validate()?;
    let exists: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users WHERE username = ?")
        .bind(req.username.trim())
        .fetch_one(&state.db)
        .await?;
    if exists.0 > 0 {
        return Err(AppError::Conflict("Username sudah terdaftar.".into()));
    }

    let ip = extract_client_ip(&headers);
    let ua = extract_user_agent(&headers);
    let hash = hash_password(&req.password)
        .map_err(|e| AppError::Internal(format!("Hash gagal: {e}")))?;
    let now_ts = Utc::now().timestamp() as u32;

    let mut tx = state.db.begin().await?;
    let res = sqlx::query(
        "INSERT INTO users (ip_address, username, password, email, created_on, active, first_name, last_name)
         VALUES (?, ?, ?, ?, ?, 1, ?, ?)",
    )
    .bind(&ip)
    .bind(req.username.trim())
    .bind(&hash)
    .bind(req.email.as_deref().unwrap_or(""))
    .bind(now_ts)
    .bind(req.first_name.trim())
    .bind(req.last_name.as_deref().unwrap_or("").trim())
    .execute(&mut *tx)
    .await?;

    let new_id = res.last_insert_id() as u32;
    sqlx::query("INSERT INTO users_groups (user_id, group_id) VALUES (?, 1)")
        .bind(new_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    auth_repo::save_activity_log(
        &state.db,
        admin.user_id,
        admin.role,
        3,
        &format!("Menambah administrator {}", req.username.trim()),
        &ip,
        &ua,
    )
    .await;

    Ok(Json(ApiResponse::ok(
        new_id,
        "Administrator berhasil ditambahkan.",
    )))
}

pub async fn post_edit_admin(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u32>,
    RequireAdmin(admin): RequireAdmin,
    Json(req): Json<EditAdminInfoRequest>,
) -> AppResult<Json<ApiResponse<()>>> {
    req.validate()?;
    auth_repo::edit_admin_info(&state.db, id, &req).await?;
    let ip = extract_client_ip(&headers);
    let ua = extract_user_agent(&headers);
    auth_repo::save_activity_log(
        &state.db,
        admin.user_id,
        admin.role,
        3,
        &format!("Memperbarui info administrator #{id}"),
        &ip,
        &ua,
    )
    .await;
    Ok(Json(ApiResponse::<()>::ok_empty(
        "Informasi administrator berhasil diperbarui.",
    )))
}

pub async fn post_reset_admin_login(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u32>,
    RequireAdmin(admin): RequireAdmin,
    Json(req): Json<ResetUserLoginRequest>,
) -> AppResult<Json<ApiResponse<String>>> {
    req.validate()?;
    let uname = auth_repo::reset_admin_login(&state.db, id, &req).await?;
    let ip = extract_client_ip(&headers);
    let ua = extract_user_agent(&headers);
    auth_repo::save_activity_log(
        &state.db,
        admin.user_id,
        admin.role,
        3,
        &format!("Mereset login/password administrator {uname}"),
        &ip,
        &ua,
    )
    .await;
    Ok(Json(ApiResponse::ok(
        uname,
        "Login dan password administrator berhasil direset.",
    )))
}

pub async fn post_toggle_admin(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<u32>,
    RequireAdmin(admin): RequireAdmin,
    Json(req): Json<ToggleActiveRequest>,
) -> AppResult<Json<ApiResponse<()>>> {
    if id == admin.user_id && !req.active {
        return Err(AppError::BadRequest(
            "Anda tidak dapat menonaktifkan akun sendiri.".into(),
        ));
    }
    sqlx::query("UPDATE users SET active = ? WHERE id = ?")
        .bind(if req.active { 1u8 } else { 0u8 })
        .bind(id)
        .execute(&state.db)
        .await?;
    let ip = extract_client_ip(&headers);
    let ua = extract_user_agent(&headers);
    auth_repo::save_activity_log(
        &state.db,
        admin.user_id,
        admin.role,
        3,
        &format!(
            "{} administrator #{id}",
            if req.active { "Mengaktifkan" } else { "Menonaktifkan" }
        ),
        &ip,
        &ua,
    )
    .await;
    Ok(Json(ApiResponse::<()>::ok_empty(
        "Status administrator diperbarui.",
    )))
}

pub async fn get_gurus(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_): RequireAdmin,
) -> AppResult<Json<ApiResponse<Vec<GuruUserRow>>>> {
    let rows = auth_repo::list_guru_users(&state.db).await?;
    Ok(Json(ApiResponse::ok(rows, "OK")))
}

pub async fn post_toggle_guru(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id_guru): Path<i32>,
    RequireAdmin(admin): RequireAdmin,
    Json(req): Json<ToggleActiveRequest>,
) -> AppResult<Json<ApiResponse<()>>> {
    let ip = extract_client_ip(&headers);
    let ua = extract_user_agent(&headers);
    let nama = auth_repo::toggle_guru_active(&state.db, id_guru, req.active, &ip).await?;
    let aksi = if req.active { "Mengaktifkan" } else { "Menonaktifkan" };
    auth_repo::save_activity_log(
        &state.db,
        admin.user_id,
        admin.role,
        3,
        &format!("{aksi} akun guru {nama}"),
        &ip,
        &ua,
    )
    .await;
    Ok(Json(ApiResponse::<()>::ok_empty(format!(
        "Akun guru '{nama}' berhasil {}.",
        if req.active { "diaktifkan" } else { "dinonaktifkan" }
    ))))
}

pub async fn post_bulk_toggle_guru(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(admin): RequireAdmin,
    Json(req): Json<ToggleActiveRequest>,
) -> AppResult<Json<ApiResponse<BulkToggleActiveResponse>>> {
    let ip = extract_client_ip(&headers);
    let ua = extract_user_agent(&headers);
    let res = auth_repo::bulk_toggle_guru_active(&state.db, req.active, &ip).await?;
    let aksi = if req.active {
        "Mengaktifkan seluruh"
    } else {
        "Menonaktifkan seluruh"
    };
    auth_repo::save_activity_log(
        &state.db,
        admin.user_id,
        admin.role,
        3,
        &format!("{aksi} akun guru (terdampak: {}, baru: {})", res.affected, res.created),
        &ip,
        &ua,
    )
    .await;
    let msg = format!(
        "{} akun guru selesai ({} diproses, {} akun baru dibuat).",
        if req.active { "Aktivasi" } else { "Penonaktifan" },
        res.affected,
        res.created
    );
    Ok(Json(ApiResponse::ok(res, msg)))
}

pub async fn post_reset_guru_login(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id_guru): Path<i32>,
    RequireAdmin(admin): RequireAdmin,
    Json(req): Json<ResetUserLoginRequest>,
) -> AppResult<Json<ApiResponse<String>>> {
    req.validate()?;
    let ip = extract_client_ip(&headers);
    let ua = extract_user_agent(&headers);
    let uname = auth_repo::reset_guru_login(&state.db, id_guru, &req, &ip).await?;
    auth_repo::save_activity_log(
        &state.db,
        admin.user_id,
        admin.role,
        3,
        &format!("Mereset login/password guru #{id_guru} ({uname})"),
        &ip,
        &ua,
    )
    .await;
    Ok(Json(ApiResponse::ok(
        uname,
        "Username & password guru berhasil diperbarui.",
    )))
}

pub async fn post_reset_guru_attempts(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id_guru): Path<i32>,
    RequireAdmin(admin): RequireAdmin,
) -> AppResult<Json<ApiResponse<u64>>> {
    let ip = extract_client_ip(&headers);
    let ua = extract_user_agent(&headers);
    let (uname, cleared) = auth_repo::reset_guru_login_attempts(&state.db, id_guru).await?;
    auth_repo::save_activity_log(
        &state.db,
        admin.user_id,
        admin.role,
        3,
        &format!("Mereset percobaan login guru {uname} ({cleared} record)"),
        &ip,
        &ua,
    )
    .await;
    Ok(Json(ApiResponse::ok(
        cleared,
        format!("Percobaan login guru '{uname}' berhasil direset ({cleared} record)."),
    )))
}

pub async fn get_siswas(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_): RequireAdmin,
    Query(q): Query<SiswaUserQuery>,
) -> AppResult<Json<ApiResponse<PaginatedResponse<SiswaUserRow>>>> {
    let page = q.page.unwrap_or(1).max(1);
    let per_page = q.per_page.unwrap_or(25).clamp(5, 100);
    let search = q.q.unwrap_or_default();
    let active_filter = q.active.as_deref().and_then(|raw| {
        match raw.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "aktif" => Some(1i8),
            "0" | "false" | "nonaktif" | "tidak_aktif" => Some(0i8),
            _ => None,
        }
    });
    let (items, total) = auth_repo::list_siswa_users(
        &state.db,
        &search,
        q.id_kelas,
        q.status_induk,
        active_filter,
        page,
        per_page,
    )
    .await?;
    let total_pages = ((total as f64) / (per_page as f64)).ceil().max(1.0) as u32;
    Ok(Json(ApiResponse::ok(
        PaginatedResponse {
            items,
            page,
            per_page,
            total,
            total_pages,
        },
        "OK",
    )))
}

pub async fn post_toggle_siswa(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id_siswa): Path<i32>,
    RequireAdmin(admin): RequireAdmin,
    Json(req): Json<ToggleActiveRequest>,
) -> AppResult<Json<ApiResponse<()>>> {
    let ip = extract_client_ip(&headers);
    let ua = extract_user_agent(&headers);
    let nama = auth_repo::toggle_siswa_active(&state.db, id_siswa, req.active, &ip).await?;
    let aksi = if req.active { "Mengaktifkan" } else { "Menonaktifkan" };
    auth_repo::save_activity_log(
        &state.db,
        admin.user_id,
        admin.role,
        3,
        &format!("{aksi} akun siswa {nama}"),
        &ip,
        &ua,
    )
    .await;
    Ok(Json(ApiResponse::<()>::ok_empty(format!(
        "Akun siswa '{nama}' berhasil {}.",
        if req.active { "diaktifkan" } else { "dinonaktifkan" }
    ))))
}

pub async fn post_bulk_toggle_siswa(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(admin): RequireAdmin,
    Json(req): Json<ToggleActiveRequest>,
) -> AppResult<Json<ApiResponse<BulkToggleActiveResponse>>> {
    let ip = extract_client_ip(&headers);
    let ua = extract_user_agent(&headers);
    let res =
        auth_repo::bulk_toggle_siswa_active(&state.db, req.active, req.id_kelas, &ip).await?;
    let aksi = if req.active {
        "Mengaktifkan akun siswa aktif"
    } else {
        "Menonaktifkan akun siswa aktif"
    };
    auth_repo::save_activity_log(
        &state.db,
        admin.user_id,
        admin.role,
        3,
        &format!("{aksi} (terdampak: {}, baru: {})", res.affected, res.created),
        &ip,
        &ua,
    )
    .await;
    let msg = format!(
        "{} akun siswa aktif selesai ({} diproses, {} akun baru dibuat; alumni tidak diubah).",
        if req.active { "Aktivasi" } else { "Penonaktifan" },
        res.affected,
        res.created
    );
    Ok(Json(ApiResponse::ok(res, msg)))
}

pub async fn post_reset_siswa_login(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id_siswa): Path<i32>,
    RequireAdmin(admin): RequireAdmin,
    Json(req): Json<ResetUserLoginRequest>,
) -> AppResult<Json<ApiResponse<String>>> {
    req.validate()?;
    let ip = extract_client_ip(&headers);
    let ua = extract_user_agent(&headers);
    let uname = auth_repo::reset_siswa_login(&state.db, id_siswa, &req, &ip).await?;
    auth_repo::save_activity_log(
        &state.db,
        admin.user_id,
        admin.role,
        3,
        &format!("Mereset login/password siswa #{id_siswa} ({uname})"),
        &ip,
        &ua,
    )
    .await;
    Ok(Json(ApiResponse::ok(
        uname,
        "Username & password siswa berhasil diperbarui.",
    )))
}

pub async fn post_reset_siswa_attempts(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id_siswa): Path<i32>,
    RequireAdmin(admin): RequireAdmin,
) -> AppResult<Json<ApiResponse<u64>>> {
    let ip = extract_client_ip(&headers);
    let ua = extract_user_agent(&headers);
    let (uname, cleared) = auth_repo::reset_siswa_login_attempts(&state.db, id_siswa).await?;
    auth_repo::save_activity_log(
        &state.db,
        admin.user_id,
        admin.role,
        3,
        &format!("Mereset percobaan login siswa {uname} ({cleared} record)"),
        &ip,
        &ua,
    )
    .await;
    Ok(Json(ApiResponse::ok(
        cleared,
        format!("Percobaan login siswa '{uname}' berhasil direset ({cleared} record)."),
    )))
}
