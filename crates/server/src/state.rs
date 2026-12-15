use crate::auth::session::SessionRecord;
use crate::config::AppConfig;
use dashmap::DashMap;
use redis::aio::ConnectionManager;
use sqlx::MySqlPool;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Notify;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub db: MySqlPool,
    pub redis: Option<ConnectionManager>,
    pub mem_sessions: Arc<DashMap<String, (SessionRecord, Instant)>>,
    pub rate_limits: Arc<DashMap<String, (u32, Instant)>>,
    pub attempt_sessions: Arc<DashMap<(i32, i32), String>>,
    pub ai_grading_notify: Arc<Notify>,
    pub http_client: reqwest::Client,
}

impl AppState {
    pub fn new(config: AppConfig, db: MySqlPool, redis: Option<ConnectionManager>) -> Self {
        let http_client = reqwest::Client::builder()
            .timeout(Duration::from_secs(config.ai_timeout_seconds.max(15)))
            .user_agent("CBT-Rust/1.0")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            config: Arc::new(config),
            db,
            redis,
            mem_sessions: Arc::new(DashMap::new()),
            rate_limits: Arc::new(DashMap::new()),
            attempt_sessions: Arc::new(DashMap::new()),
            ai_grading_notify: Arc::new(Notify::new()),
            http_client,
        }
    }
}
