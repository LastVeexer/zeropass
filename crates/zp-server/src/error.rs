//! Error API: setiap kegagalan menjadi JSON `{ "error": "<kode>", "message": "..." }`.
//!
//! Pesan sengaja umum (misalnya "login gagal") agar tidak membocorkan
//! informasi ke penyerang. Detail teknis hanya masuk log server.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

/// Error yang dikembalikan handler.
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    /// Input tidak valid.
    #[error("{0}")]
    BadRequest(&'static str),
    /// Belum login / sesi habis.
    #[error("perlu login")]
    Unauthorized,
    /// Login gagal (password/kode salah).
    #[error("login gagal")]
    LoginFailed,
    /// Login gagal, dengan sisa percobaan sebelum penguncian.
    #[error("login gagal")]
    LoginFailedRemaining(i64),
    /// Butuh kode TOTP.
    #[error("kode 2FA diperlukan")]
    TotpRequired,
    /// 2FA aktif tetapi rahasianya tidak bisa dibuka di komputer ini
    /// (`server.key` berbeda, misalnya setelah restore ke komputer baru).
    /// Jalan keluarnya: Recovery Key (mematikan 2FA).
    #[error("2FA tidak bisa diperiksa di komputer ini; pakai Recovery Key")]
    TotpUnavailable,
    /// Ditolak (misalnya Host/Origin tidak cocok).
    #[error("{0}")]
    Forbidden(&'static str),
    /// Data tidak ditemukan.
    #[error("tidak ditemukan")]
    NotFound,
    /// Konflik (revisi berbeda, akun sudah ada).
    #[error("{0}")]
    Conflict(&'static str),
    /// Terlalu banyak percobaan.
    #[error("terlalu banyak percobaan, coba lagi dalam {0} detik")]
    TooManyAttempts(i64),
    /// Payload terlalu besar.
    #[error("data terlalu besar")]
    TooLarge,
    /// Update tidak bisa disiapkan (pesan aman untuk ditampilkan).
    #[error("{0}")]
    UpdateFailed(String),
    /// Kesalahan internal (detail di log).
    #[error("kesalahan internal")]
    Internal(String),
}

impl ApiError {
    fn code(&self) -> (StatusCode, &'static str) {
        match self {
            Self::BadRequest(_) => (StatusCode::BAD_REQUEST, "bad_request"),
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
            Self::LoginFailed | Self::LoginFailedRemaining(_) => (StatusCode::UNAUTHORIZED, "login_failed"),
            Self::TotpRequired => (StatusCode::UNAUTHORIZED, "totp_required"),
            Self::TotpUnavailable => (StatusCode::CONFLICT, "totp_unavailable"),
            Self::Forbidden(_) => (StatusCode::FORBIDDEN, "forbidden"),
            Self::NotFound => (StatusCode::NOT_FOUND, "not_found"),
            Self::Conflict(_) => (StatusCode::CONFLICT, "conflict"),
            Self::TooManyAttempts(_) => (StatusCode::TOO_MANY_REQUESTS, "too_many_attempts"),
            Self::TooLarge => (StatusCode::PAYLOAD_TOO_LARGE, "too_large"),
            Self::UpdateFailed(_) => (StatusCode::BAD_GATEWAY, "update_failed"),
            Self::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "internal"),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code) = self.code();
        if let Self::Internal(detail) = &self {
            tracing::error!(%detail, "internal error");
        }
        let mut body = json!({ "error": code, "message": self.to_string() });
        match self {
            Self::TooManyAttempts(s) => body["retry_after"] = json!(s),
            Self::LoginFailedRemaining(n) => body["remaining_attempts"] = json!(n),
            _ => {}
        }
        (status, Json(body)).into_response()
    }
}

impl From<rusqlite::Error> for ApiError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Internal(format!("db: {e}"))
    }
}

/// Alias hasil handler.
pub type ApiResult<T> = Result<T, ApiError>;
