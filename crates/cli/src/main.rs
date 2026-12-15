use sqlx::mysql::MySqlPoolOptions;
use sqlx::Row;
use std::env;

/// CLI read-only untuk verifikasi baseline 71 tabel MySQL `cbt` (tanpa DDL/modifikasi data).
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();
    let db_url = env::var("DATABASE_URL")
        .unwrap_or_else(|_| "mysql://root:@127.0.0.1:3306/cbt".to_string());
    let pool = MySqlPoolOptions::new()
        .max_connections(4)
        .connect(&db_url)
        .await?;

    let rows = sqlx::query(
        "SELECT CAST(table_name AS CHAR) AS table_name FROM information_schema.tables
         WHERE table_schema = DATABASE()
         ORDER BY table_name ASC",
    )
    .fetch_all(&pool)
    .await?;

    println!("=== CBT RUST READ-ONLY DB BASELINE ({} tables) ===", rows.len());
    let mut total_rows: i64 = 0;
    for r in rows {
        let tbl: String = r.get("table_name");
        // Validasi nama tabel alfanumerik + underscore sebelum dibungkus backtick
        if !tbl.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            continue;
        }
        let q = format!("SELECT COUNT(*) FROM `{tbl}`");
        let cnt: (i64,) = sqlx::query_as(&q).fetch_one(&pool).await?;
        total_rows += cnt.0;
        println!("{tbl:<30} {:>10}", cnt.0);
    }
    println!("------------------------------------------");
    println!("{:<30} {:>10}", "TOTAL_ROWS", total_rows);
    Ok(())
}
