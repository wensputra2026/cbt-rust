use crate::auth::middleware::{
    extract_client_ip, extract_cookie, extract_user_agent, RequireAdmin,
};
use crate::auth::session::{load_session, SESSION_COOKIE_NAME};
use crate::db::auth_repo;
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::sync::{
    export_local_snapshot, get_sync_page_payload, run_idempotent_sync, SyncSnapshot,
};
use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use cbt_shared::api::ApiResponse;
use cbt_shared::auth::UserRole;
use cbt_shared::kurmer_ai::{SyncPagePayload, SyncRequest, SyncRunResult};
use std::sync::Arc;
use subtle::ConstantTimeEq;

/// Endpoint read-only snapshot JSON bagi node CBT lokal lain untuk menarik data pusat.
/// Mengizinkan autentikasi via header `X-Sync-Token` (matching `SYNC_API_TOKEN`) ATAU sesi Admin aktif.
pub async fn get_sync_export(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> AppResult<Json<ApiResponse<SyncSnapshot>>> {
    let mut authorized = false;

    let expected_token = state.config.sync_api_token.trim();
    if !expected_token.is_empty() {
        if let Some(sent) = headers.get("x-sync-token").and_then(|v| v.to_str().ok()) {
            let eq: bool = sent.trim().as_bytes().ct_eq(expected_token.as_bytes()).into();
            if eq {
                authorized = true;
            }
        }
    }

    if !authorized {
        if let Some(sid) = extract_cookie(&headers, SESSION_COOKIE_NAME) {
            if let Some(sess) = load_session(&state, &sid).await {
                if sess.role == UserRole::Admin {
                    authorized = true;
                } else {
                    return Err(AppError::Forbidden(
                        "Ekspor snapshot sinkronisasi hanya untuk Administrator.".into(),
                    ));
                }
            }
        }
    }

    if !authorized {
        return Err(AppError::Unauthorized);
    }

    let snap = export_local_snapshot(&state.db).await?;
    Ok(Json(ApiResponse::ok(snap, "OK")))
}

pub async fn get_sync_status(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_sess): RequireAdmin,
) -> AppResult<Json<ApiResponse<SyncPagePayload>>> {
    let payload = get_sync_page_payload(&state).await?;
    Ok(Json(ApiResponse::ok(payload, "OK")))
}

pub async fn post_sync_preview(
    State(state): State<Arc<AppState>>,
    RequireAdmin(sess): RequireAdmin,
    Json(req): Json<SyncRequest>,
) -> AppResult<Json<ApiResponse<SyncRunResult>>> {
    let res = run_idempotent_sync(&state, sess.user_id, &req, true).await?;
    Ok(Json(ApiResponse::ok(
        res,
        "Preview (Dry-Run) selesai. Belum ada data yang diubah pada database lokal.",
    )))
}

pub async fn post_sync_pull(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    RequireAdmin(sess): RequireAdmin,
    Json(req): Json<SyncRequest>,
) -> AppResult<Json<ApiResponse<SyncRunResult>>> {
    let res = run_idempotent_sync(&state, sess.user_id, &req, false).await?;
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        4,
        &format!(
            "Sinkronisasi idempoten dari {} (tambah: {}, update: {}, skip: {}, media: {})",
            res.source_url,
            res.total_inserted,
            res.total_updated,
            res.total_skipped,
            res.media_downloaded
        ),
        &extract_client_ip(&headers),
        &extract_user_agent(&headers),
    )
    .await;
    Ok(Json(ApiResponse::ok(
        res,
        "Sinkronisasi data selesai tanpa pendobelan.",
    )))
}
