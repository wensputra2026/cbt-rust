use crate::auth::middleware::{
    extract_client_ip, extract_user_agent, AuthSession, RequireAdmin, RequireAdminOrGuru,
};
use crate::db::{auth_repo, settings_repo};
use crate::error::{AppError, AppResult};
use crate::image_upload::{extract_image_upload, save_uploaded_image};
use crate::state::AppState;
use axum::extract::{Multipart, Path, Query, State};
use axum::http::HeaderMap;
use axum::Json;
use std::path::PathBuf;
use cbt_shared::api::{ApiResponse, PaginatedResponse};
use cbt_shared::settings::{
    ActivityLogDetailRow, CreateCommentRequest, CreatePostRequest, CreateReplyRequest,
    PengumumanPayload, SaveRunningTextRequest, SaveSchoolProfileRequest, SchoolProfile,
};
use serde::Deserialize;
use std::sync::Arc;
use validator::Validate;

// === PROFIL SEKOLAH ===

pub async fn get_school_profile(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<SchoolProfile>>> {
    let profile = settings_repo::get_school_profile(&state.db).await?;
    Ok(Json(ApiResponse::ok(profile, "OK")))
}

pub async fn post_save_school_profile(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
    Json(req): Json<SaveSchoolProfileRequest>,
) -> AppResult<Json<ApiResponse<()>>> {
    req.validate()?;
    settings_repo::save_school_profile(&state.db, &req).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        4,
        "Memperbarui profil sekolah & pengaturan aplikasi",
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::<()>::ok_empty(
        "Profil sekolah berhasil disimpan.",
    )))
}

pub async fn post_upload_school_image(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
    multipart: Multipart,
) -> AppResult<Json<ApiResponse<String>>> {
    let (bytes, ext, slot_opt) = extract_image_upload(multipart).await?;
    let slot = slot_opt.unwrap_or_default();
    if !matches!(slot.as_str(), "logo_kiri" | "logo_kanan" | "tanda_tangan") {
        return Err(AppError::BadRequest(
            "Slot gambar wajib diisi: logo_kiri, logo_kanan, atau tanda_tangan.".into(),
        ));
    }
    let uploads_root = PathBuf::from(&state.config.rust_uploads_dir);
    let rel_path = save_uploaded_image(&uploads_root, "settings", &slot, ext, &bytes).await?;
    settings_repo::update_school_image(&state.db, &slot, &rel_path).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        4,
        &format!("Mengunggah gambar sekolah ({slot}): {rel_path}"),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(
        rel_path,
        "Gambar profil sekolah berhasil diunggah.",
    )))
}

// === PENGUMUMAN & RUNNING TEXT ===

pub async fn get_pengumuman(
    State(state): State<Arc<AppState>>,
    AuthSession(sess): AuthSession,
) -> AppResult<Json<ApiResponse<PengumumanPayload>>> {
    let payload = settings_repo::get_pengumuman_payload(&state.db, sess.role).await?;
    Ok(Json(ApiResponse::ok(payload, "OK")))
}

pub async fn post_create_post(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
    Json(req): Json<CreatePostRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    req.validate()?;
    let id = settings_repo::create_post(&state.db, sess.user_id, sess.role, &req).await?;
    Ok(Json(ApiResponse::ok(id, "Pengumuman berhasil diterbitkan.")))
}

pub async fn delete_post(
    State(state): State<Arc<AppState>>,
    Path(id_post): Path<i32>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<()>>> {
    settings_repo::delete_post(&state.db, id_post, sess.user_id, sess.role).await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Pengumuman dihapus.")))
}

pub async fn post_create_comment(
    State(state): State<Arc<AppState>>,
    AuthSession(sess): AuthSession,
    Json(req): Json<CreateCommentRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    req.validate()?;
    let id = settings_repo::create_comment(&state.db, sess.user_id, sess.role, &req).await?;
    Ok(Json(ApiResponse::ok(id, "Komentar ditambahkan.")))
}

pub async fn post_create_reply(
    State(state): State<Arc<AppState>>,
    AuthSession(sess): AuthSession,
    Json(req): Json<CreateReplyRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    req.validate()?;
    let id = settings_repo::create_reply(&state.db, sess.user_id, sess.role, &req).await?;
    Ok(Json(ApiResponse::ok(id, "Balasan ditambahkan.")))
}

pub async fn post_save_running_text(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
    Json(req): Json<SaveRunningTextRequest>,
) -> AppResult<Json<ApiResponse<i32>>> {
    req.validate()?;
    let id = settings_repo::save_running_text(&state.db, &req).await?;
    Ok(Json(ApiResponse::ok(id, "Running text disimpan.")))
}

pub async fn delete_running_text(
    State(state): State<Arc<AppState>>,
    Path(id_text): Path<i32>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<()>>> {
    settings_repo::delete_running_text(&state.db, id_text).await?;
    Ok(Json(ApiResponse::<()>::ok_empty("Running text dihapus.")))
}

// === LOG AKTIVITAS ===

#[derive(Debug, Deserialize)]
pub struct LogsQuery {
    pub q: Option<String>,
    pub group_id: Option<i32>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

pub async fn get_logs(
    State(state): State<Arc<AppState>>,
    Query(q): Query<LogsQuery>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<PaginatedResponse<ActivityLogDetailRow>>>> {
    let page = q.page.unwrap_or(1).max(1);
    let per_page = q.per_page.unwrap_or(30).clamp(1, 200);
    let only_user_id = if sess.role == cbt_shared::auth::UserRole::Guru {
        Some(sess.user_id)
    } else {
        None
    };
    let (items, total) = settings_repo::list_activity_logs(
        &state.db,
        q.q.as_deref().unwrap_or(""),
        q.group_id,
        only_user_id,
        page,
        per_page,
    )
    .await?;
    let total_pages = (total.div_ceil(per_page as u64)).max(1) as u32;
    Ok(Json(ApiResponse::ok(
        PaginatedResponse {
            items,
            total,
            page,
            per_page,
            total_pages,
        },
        "OK",
    )))
}
