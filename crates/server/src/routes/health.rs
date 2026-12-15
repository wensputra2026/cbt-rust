use crate::db::{auth_repo, count_tables};
use crate::error::AppResult;
use crate::state::AppState;
use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use cbt_shared::api::ApiResponse;
use serde::Serialize;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

#[derive(Serialize)]
pub struct HealthStatus {
    pub status: &'static str,
    pub mysql_connected: bool,
    pub mysql_tables: i64,
    pub redis_connected: bool,
    pub active_tp: Option<String>,
    pub active_smt: Option<String>,
    pub version: &'static str,
}

pub async fn get_health(
    State(state): State<Arc<AppState>>,
) -> AppResult<Json<ApiResponse<HealthStatus>>> {
    let tables = count_tables(&state.db).await.unwrap_or(0);
    let period = auth_repo::get_active_period(&state.db).await.ok().flatten();

    let redis_ok = if let Some(mut conn) = state.redis.clone() {
        redis::cmd("PING")
            .query_async::<String>(&mut conn)
            .await
            .is_ok()
    } else {
        false
    };

    Ok(Json(ApiResponse::ok(
        HealthStatus {
            status: if tables >= 71 { "ok" } else { "degraded" },
            mysql_connected: tables > 0,
            mysql_tables: tables,
            redis_connected: redis_ok,
            active_tp: period.as_ref().map(|p| p.tahun.clone()),
            active_smt: period.as_ref().map(|p| p.smt.clone()),
            version: env!("CARGO_PKG_VERSION"),
        },
        "Service healthy",
    )))
}

fn safe_rel_path(raw: &str) -> Option<PathBuf> {
    let trimmed = raw
        .trim()
        .trim_start_matches('/')
        .trim_start_matches("uploads/");
    if trimmed.is_empty() {
        return None;
    }
    let mut out = PathBuf::new();
    for comp in Path::new(trimmed).components() {
        match comp {
            Component::Normal(seg) => out.push(seg),
            Component::CurDir => {}
            _ => return None,
        }
    }
    if out.as_os_str().is_empty() {
        None
    } else {
        Some(out)
    }
}

fn content_type_for_icon(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("ico") => "image/x-icon",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        _ => "image/png",
    }
}

/// Menyajikan favicon aplikasi menggunakan `setting.logo_kiri` (paritas `_header.php` CI3)
/// dengan fallback ke `uploads/settings/logo_kiri.png` dan `assets/img/favicon.png`.
pub async fn get_favicon(State(state): State<Arc<AppState>>) -> Response {
    let logo_kiri: Option<String> = sqlx::query_scalar::<_, Option<String>>(
        "SELECT logo_kiri FROM setting ORDER BY id_setting ASC LIMIT 1",
    )
    .fetch_optional(&state.db)
    .await
    .ok()
    .flatten()
    .flatten();

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(ref raw) = logo_kiri {
        if let Some(rel) = safe_rel_path(raw) {
            candidates.push(Path::new(&state.config.rust_uploads_dir).join(&rel));
            candidates.push(Path::new(&state.config.legacy_uploads_dir).join(&rel));
        }
    }
    candidates.push(Path::new(&state.config.rust_uploads_dir).join("settings/logo_kiri.png"));
    candidates.push(Path::new(&state.config.legacy_uploads_dir).join("settings/logo_kiri.png"));
    if let Some(legacy_root) = Path::new(&state.config.legacy_uploads_dir).parent() {
        candidates.push(legacy_root.join("assets/img/favicon.png"));
    }

    for path in candidates {
        if let Ok(bytes) = tokio::fs::read(&path).await {
            let ct = content_type_for_icon(&path);
            return (
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, ct),
                    (header::CACHE_CONTROL, "public, max-age=3600"),
                ],
                bytes,
            )
                .into_response();
        }
    }

    StatusCode::NOT_FOUND.into_response()
}
