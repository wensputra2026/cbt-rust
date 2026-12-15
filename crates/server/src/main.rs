mod ai;
mod auth;
mod config;
mod db;
mod docx_parser;
mod error;
mod excel_io;
mod image_upload;
#[cfg(test)]
mod parity_tests;
mod routes;
mod state;
mod sync;

use crate::config::AppConfig;
use crate::state::AppState;
use axum::http::{header, HeaderValue};
use std::sync::Arc;
use tower_http::compression::CompressionLayer;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "cbt_server=info,tower_http=info".into()),
        )
        .init();

    let cfg = AppConfig::from_env();
    let pool = db::init_pool(&cfg)
        .await
        .expect("Gagal terhubung ke database MySQL `cbt`");

    if let Err(err) = db::ensure_additive_tables(&pool).await {
        tracing::warn!(error = %err, "Gagal memastikan tabel aditif Kurmer/AI/Sync");
    }

    let table_count = db::count_tables(&pool).await.unwrap_or(0);
    tracing::info!(tables = table_count, "Terhubung ke MySQL (mode non-destruktif)");

    let redis_conn = if let Some(ref url) = cfg.redis_url {
        match redis::Client::open(url.as_str()) {
            Ok(client) => match redis::aio::ConnectionManager::new(client).await {
                Ok(mgr) => {
                    tracing::info!("Terhubung ke Redis session/cache store");
                    Some(mgr)
                }
                Err(err) => {
                    tracing::warn!(error = %err, "Redis tidak tersedia, menggunakan fallback session in-memory");
                    None
                }
            },
            Err(err) => {
                tracing::warn!(error = %err, "Konfigurasi REDIS_URL tidak valid, fallback in-memory");
                None
            }
        }
    } else {
        None
    };

    let bind_addr = cfg.bind_addr();
    let state = Arc::new(AppState::new(cfg, pool, redis_conn));

    // Jalankan worker asinkron koreksi esai AI (tokio::spawn)
    ai::grading_worker::spawn_grading_worker(state.clone());

    let app = routes::build_router(state)
        .layer(TraceLayer::new_for_http())
        .layer(CompressionLayer::new())
        .layer(RequestBodyLimitLayer::new(25 * 1024 * 1024))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("SAMEORIGIN"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::REFERRER_POLICY,
            HeaderValue::from_static("strict-origin-when-cross-origin"),
        ));

    let listener = tokio::net::TcpListener::bind(&bind_addr)
        .await
        .expect("Gagal bind alamat HTTP");
    tracing::info!("CBT Rust server aktif di http://{bind_addr}");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("Server HTTP berhenti dengan galat");
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("Menerima sinyal berhenti, menutup koneksi dengan aman...");
}
