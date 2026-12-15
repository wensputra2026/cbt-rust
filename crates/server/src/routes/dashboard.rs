use crate::auth::middleware::{RequireAdmin, RequireAdminOrGuru, RequireSiswa};
use crate::db::dashboard_repo;
use crate::error::AppResult;
use crate::state::AppState;
use axum::extract::State;
use axum::Json;
use cbt_shared::api::ApiResponse;
use cbt_shared::dashboard::{AdminDashboardData, SiswaDashboardData, TokenInfo};
use std::sync::Arc;

pub async fn get_admin(
    State(state): State<Arc<AppState>>,
    RequireAdmin(_): RequireAdmin,
) -> AppResult<Json<ApiResponse<AdminDashboardData>>> {
    let data = dashboard_repo::get_admin_dashboard(&state.db).await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn get_guru(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(sess): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<AdminDashboardData>>> {
    let data = if sess.role == cbt_shared::auth::UserRole::Admin {
        dashboard_repo::get_admin_dashboard(&state.db).await?
    } else {
        dashboard_repo::get_guru_dashboard(&state.db, sess.user_id, &sess.username).await?
    };
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn get_siswa(
    State(state): State<Arc<AppState>>,
    RequireSiswa(sess): RequireSiswa,
) -> AppResult<Json<ApiResponse<SiswaDashboardData>>> {
    let data = dashboard_repo::get_siswa_dashboard(&state.db, &sess.username).await?;
    Ok(Json(ApiResponse::ok(data, "OK")))
}

pub async fn get_token(
    State(state): State<Arc<AppState>>,
    RequireAdminOrGuru(_): RequireAdminOrGuru,
) -> AppResult<Json<ApiResponse<TokenInfo>>> {
    let token = dashboard_repo::get_token_info(&state.db).await?;
    Ok(Json(ApiResponse::ok(token, "OK")))
}
