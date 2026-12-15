use crate::auth::middleware::{
    check_rate_limit, extract_client_ip, extract_user_agent, AuthSession,
};
use crate::auth::password::{hash_password, verify_password};
use crate::auth::session::{
    build_session_cookie, clear_session_cookie, create_session, destroy_session,
};
use crate::db::auth_repo;
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue};
use axum::response::{IntoResponse, Response};
use axum::Json;
use cbt_shared::api::ApiResponse;
use cbt_shared::auth::{
    ChangePasswordRequest, LoginRequest, SchoolSettingSummary, SessionBootstrap, UserRole,
};
use chrono::Utc;
use std::sync::Arc;
use validator::Validate;

pub async fn get_public_info(
    State(state): State<Arc<AppState>>,
) -> AppResult<Json<ApiResponse<SchoolSettingSummary>>> {
    let setting = auth_repo::get_school_setting(&state.db).await?;
    Ok(Json(ApiResponse::ok(setting, "OK")))
}

pub async fn post_login(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> AppResult<Response> {
    req.validate()?;
    let ip = extract_client_ip(&headers);
    let ua = extract_user_agent(&headers);
    check_rate_limit(&state, &format!("login:{ip}"), 30, 60)?;

    let username = req.username.trim();
    let now_ts = Utc::now().timestamp() as u32;

    // Paritas CI3: cek percobaan gagal di `login_attempts` (3x salah -> kunci 5 menit)
    let attempts = auth_repo::get_login_attempts(&state.db, username).await?;
    if attempts.len() >= 3 {
        let last = attempts.last().copied().unwrap_or(0);
        if now_ts.saturating_sub(last) < 300 {
            return Err(AppError::TooManyRequests(
                "Anda sudah 3x melakukan percobaan login. Silakan tunggu 5 menit atau hubungi Administrator."
                    .to_string(),
            ));
        } else {
            let _ = auth_repo::reset_login_attempts(&state.db, username).await;
        }
    }

    let Some(candidate) = auth_repo::find_user_for_login(&state.db, username).await? else {
        return Err(AppError::UnauthorizedMsg(
            "Username atau password salah.".to_string(),
        ));
    };

    let Some(role) = UserRole::from_group_id(candidate.group_id) else {
        return Err(AppError::Forbidden("Grup pengguna tidak dikenal.".into()));
    };

    // Paritas CI3: jika siswa, cek `buku_induk.status == 1`
    if role == UserRole::Siswa {
        if let Some(status_induk) = auth_repo::check_siswa_induk_status(&state.db, username).await? {
            if status_induk != 1 {
                return Err(AppError::Forbidden("Akun siswa Anda dinonaktifkan!".into()));
            }
        }
    }

    if candidate.active != 1 {
        return Err(AppError::Forbidden("Akun Anda dinonaktifkan!".into()));
    }

    let pw_plain = req.password.trim().to_string();
    let pw_hash = candidate.password_hash.clone();
    let pw_ok = tokio::task::spawn_blocking(move || verify_password(&pw_plain, &pw_hash))
        .await
        .unwrap_or(false);
    if !pw_ok {
        let _ = auth_repo::record_login_attempt(&state.db, &ip, username, now_ts).await;
        return Err(AppError::UnauthorizedMsg(
            "Username atau password salah.".to_string(),
        ));
    }

    let _ = auth_repo::reset_login_attempts(&state.db, username).await;
    let sess = create_session(&state, candidate.id, candidate.username.clone(), role).await;
    auth_repo::save_activity_log(&state.db, candidate.id, role, 1, "Login", &ip, &ua).await;

    let user = auth_repo::build_auth_user(&state.db, candidate.id).await?;
    let setting = auth_repo::get_school_setting(&state.db).await?;
    let active_period = auth_repo::get_active_period(&state.db).await?;

    let bootstrap = SessionBootstrap {
        user,
        csrf_token: sess.csrf_token.clone(),
        setting,
        active_period,
        default_cbt_mode: state.config.default_cbt_mode,
    };

    let cookie_val = build_session_cookie(
        &sess.session_id,
        state.config.session_ttl_seconds,
        state.config.cookie_secure,
    );
    let mut resp = Json(ApiResponse::ok(bootstrap, "Login berhasil")).into_response();
    if let Ok(hv) = HeaderValue::from_str(&cookie_val) {
        resp.headers_mut().append(header::SET_COOKIE, hv);
    }
    Ok(resp)
}

pub async fn get_me(
    State(state): State<Arc<AppState>>,
    AuthSession(sess): AuthSession,
) -> AppResult<Json<ApiResponse<SessionBootstrap>>> {
    let user = auth_repo::build_auth_user(&state.db, sess.user_id).await?;
    let setting = auth_repo::get_school_setting(&state.db).await?;
    let active_period = auth_repo::get_active_period(&state.db).await?;

    Ok(Json(ApiResponse::ok(
        SessionBootstrap {
            user,
            csrf_token: sess.csrf_token,
            setting,
            active_period,
            default_cbt_mode: state.config.default_cbt_mode,
        },
        "OK",
    )))
}

pub async fn post_logout(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    AuthSession(sess): AuthSession,
) -> AppResult<Response> {
    let ip = extract_client_ip(&headers);
    let ua = extract_user_agent(&headers);
    auth_repo::save_activity_log(&state.db, sess.user_id, sess.role, 2, "Logout", &ip, &ua).await;
    destroy_session(&state, &sess.session_id).await;

    let cookie_val = clear_session_cookie(state.config.cookie_secure);
    let mut resp = Json(ApiResponse::<()>::ok_empty("Logout berhasil")).into_response();
    if let Ok(hv) = HeaderValue::from_str(&cookie_val) {
        resp.headers_mut().append(header::SET_COOKIE, hv);
    }
    Ok(resp)
}

pub async fn post_change_password(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    AuthSession(sess): AuthSession,
    Json(req): Json<ChangePasswordRequest>,
) -> AppResult<Json<ApiResponse<()>>> {
    req.validate()?;
    if req.new_password != req.confirm_password {
        return Err(AppError::BadRequest(
            "Konfirmasi password baru tidak cocok.".into(),
        ));
    }
    let current_hash = auth_repo::get_user_password_hash(&state.db, sess.user_id)
        .await?
        .ok_or(AppError::Unauthorized)?;
    if !verify_password(&req.old_password, &current_hash) {
        return Err(AppError::BadRequest("Password lama salah.".into()));
    }
    let new_hash = hash_password(&req.new_password)
        .map_err(|e| AppError::Internal(format!("Gagal hash password: {e}")))?;
    auth_repo::update_user_password(&state.db, sess.user_id, &new_hash).await?;

    let ip = extract_client_ip(&headers);
    let ua = extract_user_agent(&headers);
    auth_repo::save_activity_log(
        &state.db,
        sess.user_id,
        sess.role,
        4,
        "Mengubah password akun",
        &ip,
        &ua,
    )
    .await;

    Ok(Json(ApiResponse::<()>::ok_empty(
        "Password berhasil diperbarui.",
    )))
}
