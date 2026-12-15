use std::env;

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub database_url: String,
    pub db_max_connections: u32,
    pub db_min_connections: u32,
    pub redis_url: Option<String>,
    #[allow(dead_code)]
    pub session_secret: String,
    pub session_ttl_seconds: u64,
    pub cookie_secure: bool,
    pub legacy_uploads_dir: String,
    pub rust_uploads_dir: String,
    pub static_dist_dir: String,
    pub default_cbt_mode: bool,
    // AI LLM Multi-Provider Config (gemini | openai_compat | ollama | disabled)
    pub ai_provider: String,
    pub ai_api_base_url: String,
    pub ai_api_key: String,
    pub ai_model_generator: String,
    pub ai_model_grader: String,
    pub ai_timeout_seconds: u64,
    pub ai_max_concurrent_jobs: usize,
    pub ai_confidence_review_threshold: f64,
    // Sync Engine Config (server.smanben.sch.id)
    pub sync_default_url: String,
    pub sync_api_token: String,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let _ = dotenvy::dotenv();
        let ai_provider = env::var("AI_PROVIDER")
            .unwrap_or_else(|_| "gemini".to_string())
            .trim()
            .to_ascii_lowercase();
        let default_base = match ai_provider.as_str() {
            "ollama" => "http://127.0.0.1:11434",
            "openai_compat" => "https://api.openai.com/v1",
            _ => "https://generativelanguage.googleapis.com/v1beta",
        };
        let default_model = match ai_provider.as_str() {
            "ollama" => "qwen2.5:7b",
            "openai_compat" => "gpt-4o-mini",
            _ => "gemini-3.5-flash",
        };
        Self {
            host: env::var("APP_HOST").unwrap_or_else(|_| "127.0.0.1".to_string()),
            port: env::var("APP_PORT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(8090),
            database_url: env::var("DATABASE_URL")
                .unwrap_or_else(|_| "mysql://root:@127.0.0.1:3306/cbt".to_string()),
            db_max_connections: env::var("DB_MAX_CONNECTIONS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(64),
            db_min_connections: env::var("DB_MIN_CONNECTIONS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(4),
            redis_url: env::var("REDIS_URL").ok().filter(|s| !s.trim().is_empty()),
            session_secret: env::var("SESSION_SECRET")
                .unwrap_or_else(|_| "dev-fallback-secret-replace-in-prod".to_string()),
            session_ttl_seconds: env::var("SESSION_TTL_SECONDS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(86400),
            cookie_secure: env::var("COOKIE_SECURE")
                .map(|v| v == "true" || v == "1")
                .unwrap_or(false),
            legacy_uploads_dir: env::var("LEGACY_UPLOADS_DIR")
                .unwrap_or_else(|_| "C:/laragon/www/cbt/uploads".to_string()),
            rust_uploads_dir: env::var("RUST_UPLOADS_DIR")
                .unwrap_or_else(|_| "uploads".to_string()),
            static_dist_dir: env::var("STATIC_DIST_DIR")
                .unwrap_or_else(|_| "dist".to_string()),
            default_cbt_mode: env::var("DEFAULT_CBT_MODE")
                .map(|v| v != "false" && v != "0")
                .unwrap_or(true),
            ai_api_base_url: env::var("AI_API_BASE_URL")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| default_base.to_string()),
            ai_api_key: env::var("AI_API_KEY").unwrap_or_default(),
            ai_model_generator: env::var("AI_MODEL_GENERATOR")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| default_model.to_string()),
            ai_model_grader: env::var("AI_MODEL_GRADER")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| default_model.to_string()),
            ai_timeout_seconds: env::var("AI_TIMEOUT_SECONDS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(90),
            ai_max_concurrent_jobs: env::var("AI_MAX_CONCURRENT_JOBS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(4)
                .clamp(1, 16),
            ai_confidence_review_threshold: env::var("AI_CONFIDENCE_REVIEW_THRESHOLD")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0.75),
            ai_provider,
            sync_default_url: env::var("SYNC_DEFAULT_URL")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "https://server.smanben.sch.id".to_string()),
            sync_api_token: env::var("SYNC_API_TOKEN").unwrap_or_default(),
        }
    }

    pub fn bind_addr(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}
