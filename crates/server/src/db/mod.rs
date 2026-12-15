pub mod auth_repo;
pub mod cbt_bank_repo;
pub mod cbt_eval_repo;
pub mod cbt_exam_repo;
pub mod cbt_setup_repo;
pub mod dashboard_repo;
pub mod guru_repo;
pub mod kelas_repo;
pub mod kurmer_repo;
pub mod master_repo;
pub mod school_extra_repo;
pub mod settings_repo;
pub mod siswa_repo;

use crate::config::AppConfig;
use sqlx::mysql::{MySqlPoolOptions, MySqlRow};
use sqlx::{MySqlPool, Row};
use std::time::Duration;

/// Helper pembaca kolom integer tahan promosi tipe MySQL 8.0 (`COALESCE`, `TINYINT`, `BIGINT`, dll.)
/// agar tidak pernah memicu panic pada worker Tokio.
pub fn get_i64(r: &MySqlRow, col: &str) -> i64 {
    r.try_get::<i64, _>(col)
        .or_else(|_| r.try_get::<i32, _>(col).map(i64::from))
        .or_else(|_| r.try_get::<u32, _>(col).map(i64::from))
        .or_else(|_| r.try_get::<i16, _>(col).map(i64::from))
        .or_else(|_| r.try_get::<u16, _>(col).map(i64::from))
        .or_else(|_| r.try_get::<i8, _>(col).map(i64::from))
        .or_else(|_| r.try_get::<u8, _>(col).map(i64::from))
        .or_else(|_| r.try_get::<u64, _>(col).map(|v| v as i64))
        .unwrap_or(0)
}

pub fn get_i32(r: &MySqlRow, col: &str) -> i32 {
    get_i64(r, col) as i32
}

pub fn get_u32(r: &MySqlRow, col: &str) -> u32 {
    get_i64(r, col).max(0) as u32
}

pub fn get_opt_i32(r: &MySqlRow, col: &str) -> Option<i32> {
    r.try_get::<Option<i64>, _>(col)
        .ok()
        .flatten()
        .map(|v| v as i32)
        .or_else(|| r.try_get::<Option<i32>, _>(col).ok().flatten())
        .or_else(|| {
            r.try_get::<Option<u32>, _>(col)
                .ok()
                .flatten()
                .map(|v| v as i32)
        })
        .or_else(|| r.try_get::<Option<i8>, _>(col).ok().flatten().map(i32::from))
        .or_else(|| r.try_get::<Option<u8>, _>(col).ok().flatten().map(i32::from))
}

pub fn get_opt_u32(r: &MySqlRow, col: &str) -> Option<u32> {
    get_opt_i32(r, col).map(|v| v.max(0) as u32)
}

pub fn get_str(r: &MySqlRow, col: &str) -> String {
    r.try_get::<Option<String>, _>(col)
        .ok()
        .flatten()
        .unwrap_or_default()
}

pub fn get_opt_str(r: &MySqlRow, col: &str) -> Option<String> {
    r.try_get::<Option<String>, _>(col)
        .ok()
        .flatten()
        .filter(|s| !s.is_empty())
}

pub fn get_f64(r: &MySqlRow, col: &str) -> f64 {
    r.try_get::<f64, _>(col)
        .or_else(|_| r.try_get::<Option<f64>, _>(col).map(|v| v.unwrap_or(0.0)))
        .or_else(|_| {
            r.try_get::<String, _>(col)
                .map(|s| s.trim().parse::<f64>().unwrap_or(0.0))
        })
        .or_else(|_| {
            r.try_get::<Option<String>, _>(col)
                .map(|o| o.and_then(|s| s.trim().parse::<f64>().ok()).unwrap_or(0.0))
        })
        .unwrap_or(0.0)
}

pub fn get_opt_f64(r: &MySqlRow, col: &str) -> Option<f64> {
    if let Ok(Some(v)) = r.try_get::<Option<f64>, _>(col) {
        return Some(v);
    }
    if let Ok(Some(s)) = r.try_get::<Option<String>, _>(col) {
        return s.trim().parse::<f64>().ok();
    }
    None
}

/// Pastikan 7 tabel ekstensi aditif (Kurikulum Merdeka TP, Meta Soal, AI Drafts, Koreksi Detail,
/// Antrean AI Grading, dan Sync External Map) tersedia tanpa pernah mengubah 71 tabel legacy.
pub async fn ensure_additive_tables(pool: &MySqlPool) -> Result<(), sqlx::Error> {
    let sql = include_str!("../../../../migrations/001_kurmer_ai_sync_additive.sql");
    for stmt in sql.split(';') {
        let trimmed = stmt.trim();
        if trimmed.is_empty() || trimmed.lines().all(|l| l.trim().is_empty() || l.trim().starts_with("--")) {
            continue;
        }
        sqlx::query(trimmed).execute(pool).await?;
    }
    Ok(())
}

/// Membuat koneksi pool SQLx ke database MySQL lama (`cbt`) secara non-destruktif.
/// Tidak menjalankan DROP/TRUNCATE/ALTER otomatis.
pub async fn init_pool(cfg: &AppConfig) -> Result<MySqlPool, sqlx::Error> {
    MySqlPoolOptions::new()
        .max_connections(cfg.db_max_connections)
        .min_connections(cfg.db_min_connections)
        .acquire_timeout(Duration::from_secs(10))
        .idle_timeout(Duration::from_secs(300))
        .connect(&cfg.database_url)
        .await
}

pub async fn count_tables(pool: &MySqlPool) -> Result<i64, sqlx::Error> {
    let row: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = DATABASE()",
    )
    .fetch_one(pool)
    .await?;
    Ok(row.0)
}
