use crate::state::AppState;
use cbt_shared::auth::UserRole;
use cookie::{Cookie, SameSite};
use rand::Rng;
use redis::AsyncCommands;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

pub const SESSION_COOKIE_NAME: &str = "cbt_rust_session";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionRecord {
    pub session_id: String,
    pub user_id: u32,
    pub username: String,
    pub role: UserRole,
    pub csrf_token: String,
}

fn random_hex(bytes_len: usize) -> String {
    let mut rng = rand::rngs::OsRng;
    let mut buf = vec![0u8; bytes_len];
    rng.fill(&mut buf[..]);
    let mut out = String::with_capacity(bytes_len * 2);
    for b in buf {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

pub async fn create_session(
    state: &AppState,
    user_id: u32,
    username: String,
    role: UserRole,
) -> SessionRecord {
    let record = SessionRecord {
        session_id: random_hex(32),
        user_id,
        username,
        role,
        csrf_token: random_hex(24),
    };
    let ttl = state.config.session_ttl_seconds;
    let key = format!("cbt:sess:{}", record.session_id);

    if let Some(mut conn) = state.redis.clone() {
        if let Ok(json) = serde_json::to_string(&record) {
            let _: Result<(), _> = conn.set_ex(&key, json, ttl).await;
        }
    }

    state.mem_sessions.insert(
        record.session_id.clone(),
        (record.clone(), Instant::now() + Duration::from_secs(ttl)),
    );
    record
}

pub async fn load_session(state: &AppState, session_id: &str) -> Option<SessionRecord> {
    if session_id.len() < 32 {
        return None;
    }

    if let Some(entry) = state.mem_sessions.get(session_id) {
        if Instant::now() < entry.value().1 {
            return Some(entry.value().0.clone());
        }
        drop(entry);
        state.mem_sessions.remove(session_id);
    }

    if let Some(mut conn) = state.redis.clone() {
        let key = format!("cbt:sess:{session_id}");
        if let Ok(Some(json)) = conn.get::<_, Option<String>>(&key).await {
            if let Ok(rec) = serde_json::from_str::<SessionRecord>(&json) {
                let ttl = state.config.session_ttl_seconds;
                state.mem_sessions.insert(
                    session_id.to_string(),
                    (rec.clone(), Instant::now() + Duration::from_secs(ttl)),
                );
                return Some(rec);
            }
        }
    }
    None
}

pub async fn destroy_session(state: &AppState, session_id: &str) {
    state.mem_sessions.remove(session_id);
    if let Some(mut conn) = state.redis.clone() {
        let key = format!("cbt:sess:{session_id}");
        let _: Result<(), _> = conn.del(&key).await;
    }
}

pub fn build_session_cookie(session_id: &str, ttl_seconds: u64, secure: bool) -> String {
    Cookie::build((SESSION_COOKIE_NAME, session_id.to_string()))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(secure)
        .max_age(cookie::time::Duration::seconds(ttl_seconds as i64))
        .build()
        .to_string()
}

pub fn clear_session_cookie(secure: bool) -> String {
    Cookie::build((SESSION_COOKIE_NAME, ""))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(secure)
        .max_age(cookie::time::Duration::seconds(0))
        .build()
        .to_string()
}
