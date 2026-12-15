use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use cbt_shared::api::ApiResponse;
use std::collections::BTreeMap;
use thiserror::Error;
use validator::ValidationErrors;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Tidak terautentikasi")]
    Unauthorized,
    #[error("Tidak terautentikasi: {0}")]
    UnauthorizedMsg(String),
    #[error("Akses ditolak: {0}")]
    Forbidden(String),
    #[error("Data tidak ditemukan: {0}")]
    NotFound(String),
    #[error("Permintaan tidak valid: {0}")]
    BadRequest(String),
    #[error("Terlalu banyak permintaan: {0}")]
    TooManyRequests(String),
    #[error("Konflik data: {0}")]
    Conflict(String),
    #[error("Validasi gagal")]
    Validation(BTreeMap<String, Vec<String>>),
    #[error("Kesalahan internal database")]
    Database(#[from] sqlx::Error),
    #[error("Kesalahan internal server")]
    Internal(String),
}

impl From<ValidationErrors> for AppError {
    fn from(errs: ValidationErrors) -> Self {
        let mut map = BTreeMap::new();
        for (field, field_errs) in errs.field_errors() {
            let msgs = field_errs
                .iter()
                .map(|e| {
                    e.message
                        .as_ref()
                        .map(|m| m.to_string())
                        .unwrap_or_else(|| format!("Field '{field}' tidak valid"))
                })
                .collect();
            map.insert(field.to_string(), msgs);
        }
        Self::Validation(map)
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            AppError::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                Json(ApiResponse::<()>::err("Sesi login tidak valid atau telah berakhir.")),
            )
                .into_response(),
            AppError::UnauthorizedMsg(msg) => (
                StatusCode::UNAUTHORIZED,
                Json(ApiResponse::<()>::err(msg)),
            )
                .into_response(),
            AppError::Forbidden(msg) => {
                (StatusCode::FORBIDDEN, Json(ApiResponse::<()>::err(msg))).into_response()
            }
            AppError::NotFound(msg) => {
                (StatusCode::NOT_FOUND, Json(ApiResponse::<()>::err(msg))).into_response()
            }
            AppError::BadRequest(msg) => {
                (StatusCode::BAD_REQUEST, Json(ApiResponse::<()>::err(msg))).into_response()
            }
            AppError::TooManyRequests(msg) => (
                StatusCode::TOO_MANY_REQUESTS,
                Json(ApiResponse::<()>::err(msg)),
            )
                .into_response(),
            AppError::Conflict(msg) => {
                (StatusCode::CONFLICT, Json(ApiResponse::<()>::err(msg))).into_response()
            }
            AppError::Validation(map) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(ApiResponse::<()>::validation_err(
                    "Periksa kembali isian formulir Anda.",
                    map,
                )),
            )
                .into_response(),
            AppError::Database(err) => {
                // Jangan pernah membocorkan detail SQL ke client (menutup GBT-008)
                tracing::error!(error = ?err, "Database error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(ApiResponse::<()>::err(
                        "Terjadi kesalahan pada layanan basis data.",
                    )),
                )
                    .into_response()
            }
            AppError::Internal(msg) => {
                tracing::error!(error = %msg, "Internal server error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(ApiResponse::<()>::err("Terjadi kesalahan internal server.")),
                )
                    .into_response()
            }
        }
    }
}

pub type AppResult<T> = Result<T, AppError>;
