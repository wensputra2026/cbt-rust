use crate::auth::session::{load_session, SessionRecord, SESSION_COOKIE_NAME};
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{header, HeaderMap, Method};
use cbt_shared::auth::UserRole;
use cookie::Cookie;
use std::sync::Arc;
use std::time::{Duration, Instant};
use subtle::ConstantTimeEq;

pub fn extract_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in raw.split(';') {
        if let Ok(c) = Cookie::parse(part.trim()) {
            if c.name() == name {
                return Some(c.value().to_string());
            }
        }
    }
    None
}

pub fn extract_client_ip(headers: &HeaderMap) -> String {
    if let Some(v) = headers.get("x-forwarded-for").and_then(|h| h.to_str().ok()) {
        if let Some(first) = v.split(',').next() {
            let trimmed = first.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }
    if let Some(v) = headers.get("x-real-ip").and_then(|h| h.to_str().ok()) {
        let trimmed = v.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    "127.0.0.1".to_string()
}

pub fn extract_user_agent(headers: &HeaderMap) -> String {
    headers
        .get(header::USER_AGENT)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("unknown")
        .chars()
        .take(200)
        .collect()
}

pub fn check_rate_limit(state: &AppState, key: &str, max_hits: u32, window_secs: u64) -> Result<(), AppError> {
    let now = Instant::now();
    let window = Duration::from_secs(window_secs);
    let mut entry = state
        .rate_limits
        .entry(key.to_string())
        .or_insert((0, now + window));
    if now >= entry.1 {
        entry.0 = 1;
        entry.1 = now + window;
        return Ok(());
    }
    entry.0 += 1;
    if entry.0 > max_hits {
        return Err(AppError::TooManyRequests(
            "Terlalu banyak permintaan dalam waktu singkat. Coba lagi beberapa saat.".to_string(),
        ));
    }
    Ok(())
}

/// Extractor sesi terautentikasi + validasi CSRF otomatis untuk seluruh mutasi (POST/PUT/PATCH/DELETE).
#[derive(Debug, Clone)]
pub struct AuthSession(pub SessionRecord);

impl FromRequestParts<Arc<AppState>> for AuthSession {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        let sid = extract_cookie(&parts.headers, SESSION_COOKIE_NAME)
            .ok_or(AppError::Unauthorized)?;
        let record = load_session(state, &sid)
            .await
            .ok_or(AppError::Unauthorized)?;

        // Validasi CSRF untuk semua method mutasi (POST/PUT/PATCH/DELETE)
        if matches!(
            parts.method,
            Method::POST | Method::PUT | Method::PATCH | Method::DELETE
        ) {
            let sent = parts
                .headers
                .get("x-csrf-token")
                .and_then(|h| h.to_str().ok())
                .unwrap_or("");
            let valid: bool = sent.as_bytes().ct_eq(record.csrf_token.as_bytes()).into();
            if !valid {
                return Err(AppError::Forbidden(
                    "Token CSRF tidak valid atau hilang.".to_string(),
                ));
            }
        }

        Ok(AuthSession(record))
    }
}

#[derive(Debug, Clone)]
pub struct RequireAdmin(pub SessionRecord);

impl FromRequestParts<Arc<AppState>> for RequireAdmin {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        let AuthSession(rec) = AuthSession::from_request_parts(parts, state).await?;
        if rec.role != UserRole::Admin {
            return Err(AppError::Forbidden(
                "Hanya Administrator yang memiliki hak akses.".to_string(),
            ));
        }
        Ok(RequireAdmin(rec))
    }
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct RequireAdminOrGuru(pub SessionRecord);

impl FromRequestParts<Arc<AppState>> for RequireAdminOrGuru {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        let AuthSession(rec) = AuthSession::from_request_parts(parts, state).await?;
        if !matches!(rec.role, UserRole::Admin | UserRole::Guru) {
            return Err(AppError::Forbidden(
                "Hanya Administrator dan Guru yang memiliki hak akses.".to_string(),
            ));
        }
        Ok(RequireAdminOrGuru(rec))
    }
}

#[derive(Debug, Clone)]
pub struct RequireSiswa(pub SessionRecord);

impl FromRequestParts<Arc<AppState>> for RequireSiswa {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        let AuthSession(rec) = AuthSession::from_request_parts(parts, state).await?;
        if rec.role != UserRole::Siswa {
            return Err(AppError::Forbidden(
                "Halaman ini khusus untuk akun Siswa.".to_string(),
            ));
        }
        Ok(RequireSiswa(rec))
    }
}
