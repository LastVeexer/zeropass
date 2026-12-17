//! Daftar semua endpoint API (lihat tabel di `docs/ARCHITECTURE.md`).

pub mod account;
pub mod auth;
pub mod vault;

use axum::extract::DefaultBodyLimit;
use axum::routing::{delete, get, post, put};
use axum::{Router, middleware};
use serde::{Deserialize, Serialize};
use zp_crypto::kdf::KdfParams;

use crate::error::{ApiError, ApiResult};
use crate::security;
use crate::state::AppState;

/// Batas ukuran body request (2 MiB).
pub const BODY_LIMIT: usize = 2 * 1024 * 1024;
/// Batas ukuran satu blob entri (1 MiB).
pub const MAX_ITEM_BLOB: usize = 1024 * 1024;
/// Ukuran Vault Key terbungkus: versi + nonce + 32 byte + tag.
pub const WRAPPED_KEY_LEN: usize = zp_crypto::aead::OVERHEAD + 32;

/// Parameter KDF dalam JSON.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct KdfJson {
    /// Memori (KiB).
    pub m_kib: u32,
    /// Iterasi.
    pub t: u32,
    /// Paralelisme.
    pub p: u32,
}

impl KdfJson {
    /// Validasi batas (server menolak parameter lemah dari klien).
    pub fn validate(self) -> ApiResult<Self> {
        KdfParams { m_kib: self.m_kib, t: self.t, p: self.p }
            .validate()
            .map_err(|_| ApiError::BadRequest("parameter KDF tidak valid"))?;
        Ok(self)
    }
}

/// Memastikan Vault Key terbungkus berukuran benar.
pub fn require_wrapped(w: &[u8]) -> ApiResult<()> {
    if w.len() == WRAPPED_KEY_LEN {
        Ok(())
    } else {
        Err(ApiError::BadRequest("kunci terbungkus tidak valid"))
    }
}

/// Memastikan salt berukuran benar.
pub fn require_salt(s: &[u8]) -> ApiResult<()> {
    if s.len() == zp_crypto::kdf::SALT_LEN { Ok(()) } else { Err(ApiError::BadRequest("salt tidak valid")) }
}

async fn api_not_found() -> ApiError {
    ApiError::NotFound
}

/// Membangun router lengkap dengan semua middleware.
pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .route("/health", get(auth::health))
        .route("/status", get(auth::status))
        .route("/setup", post(auth::setup))
        .route("/prelogin", get(auth::prelogin))
        .route("/login", post(auth::login))
        .route("/logout", post(auth::logout))
        .route("/recovery", get(auth::recovery_prelogin).post(auth::recover))
        .route("/vault", get(vault::get_vault))
        .route("/items/{id}", put(vault::put_item).delete(vault::delete_item))
        .route("/items/{id}/restore", post(vault::restore_item))
        .route("/account", get(account::get_account))
        .route("/account/password", post(account::change_password))
        .route("/account/recovery-key", post(account::rotate_recovery_key))
        .route("/account/totp/setup", post(account::totp_setup))
        .route("/account/totp/enable", post(account::totp_enable))
        .route("/account/totp/disable", post(account::totp_disable))
        .route("/sessions", get(account::list_sessions))
        .route("/sessions/{id}", delete(account::revoke_session))
        .route("/audit", get(account::audit_log))
        .fallback(api_not_found);

    let mut app = Router::new().nest("/api", api);
    if let Some(dir) = state.config.web_dir.clone() {
        // SPA: path yang bukan file dilayani index.html (routing di browser).
        let index = dir.join("index.html");
        let serve =
            tower_http::services::ServeDir::new(dir).fallback(tower_http::services::ServeFile::new(index));
        app = app.fallback_service(serve);
    }
    app.layer(DefaultBodyLimit::max(BODY_LIMIT))
        .layer(middleware::from_fn_with_state(state.clone(), security::guard))
        .layer(middleware::from_fn_with_state(state.clone(), security::headers))
        .with_state(state)
}
