//! Endpoint publik: status, setup, prelogin, login, logout, dan pemulihan.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{AppendHeaders, IntoResponse};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use super::{KdfJson, require_salt, require_wrapped};
use crate::auth::{self, Session};
use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use crate::util::b64_bytes;

const SETUP_TOKEN_KEY: &str = "setup_token_hash";

/// `GET /api/health`
pub async fn health() -> impl IntoResponse {
    Json(json!({ "status": "ok", "version": crate::VERSION }))
}

fn account_exists(conn: &Connection) -> ApiResult<bool> {
    Ok(conn.query_row("SELECT COUNT(*) FROM account", [], |r| r.get::<_, i64>(0))? > 0)
}

/// `GET /api/status`
pub async fn status(State(state): State<AppState>) -> ApiResult<impl IntoResponse> {
    let require = state.config.require_setup_token;
    let setup = state.with_db(|c| account_exists(c)).await?;
    Ok(Json(json!({ "setup": setup, "setup_token_required": !setup && require, "version": crate::VERSION })))
}

/// Saat server start dan akun belum ada: membuat token setup sekali pakai.
/// Token ditulis ke `setup-token.txt` di folder data; hanya hash-nya di database.
pub fn prepare_setup_token(conn: &Connection, data_dir: &std::path::Path) -> ApiResult<Option<String>> {
    if account_exists(conn)? {
        let _ = std::fs::remove_file(data_dir.join("setup-token.txt"));
        return Ok(None);
    }
    let raw: [u8; 10] = zp_crypto::random::array().map_err(|e| ApiError::Internal(e.to_string()))?;
    let token = data_encoding::BASE32_NOPAD.encode(&raw);
    conn.execute(
        "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
        (SETUP_TOKEN_KEY, crate::util::b64(&Sha256::digest(token.as_bytes()))),
    )?;
    std::fs::write(data_dir.join("setup-token.txt"), &token)
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(Some(token))
}

/// Body `POST /api/setup`.
#[derive(Deserialize)]
pub struct SetupReq {
    /// Token dari `setup-token.txt` (jika diwajibkan).
    #[serde(default)]
    pub setup_token: String,
    /// Salt Argon2id.
    #[serde(with = "b64_bytes")]
    pub salt: Vec<u8>,
    /// Parameter KDF.
    pub kdf: KdfJson,
    /// Auth Key.
    #[serde(with = "b64_bytes")]
    pub auth_key: Vec<u8>,
    /// Recovery Auth Key.
    #[serde(with = "b64_bytes")]
    pub recovery_auth_key: Vec<u8>,
    /// Vault Key dibungkus master password.
    #[serde(with = "b64_bytes")]
    pub vk_wrapped_master: Vec<u8>,
    /// Vault Key dibungkus Recovery Key.
    #[serde(with = "b64_bytes")]
    pub vk_wrapped_recovery: Vec<u8>,
    /// Petunjuk master password (opsional, disimpan tanpa enkripsi).
    #[serde(default)]
    pub hint: String,
}

/// Panjang maksimum petunjuk.
pub const MAX_HINT: usize = 100;

/// `POST /api/setup`: membuat akun (sekali saja), lalu langsung login.
pub async fn setup(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SetupReq>,
) -> ApiResult<impl IntoResponse> {
    require_salt(&req.salt)?;
    req.kdf.validate()?;
    auth::require_key_len(&req.auth_key)?;
    auth::require_key_len(&req.recovery_auth_key)?;
    require_wrapped(&req.vk_wrapped_master)?;
    require_wrapped(&req.vk_wrapped_recovery)?;
    if req.hint.chars().count() > MAX_HINT {
        return Err(ApiError::BadRequest("petunjuk terlalu panjang"));
    }
    let auth_hash = auth::hash_secret(&req.auth_key)?;
    let recovery_hash = auth::hash_secret(&req.recovery_auth_key)?;
    let now = state.now();
    let info = auth::client_info(&headers);
    let st = state.clone();
    let token = state
        .with_db(move |conn| {
            if account_exists(conn)? {
                return Err(ApiError::Conflict("akun sudah dibuat"));
            }
            if st.config.require_setup_token {
                let stored: Option<String> = conn
                    .query_row("SELECT value FROM settings WHERE key = ?1", [SETUP_TOKEN_KEY], |r| r.get(0))
                    .optional()?;
                let given =
                    crate::util::b64(&Sha256::digest(req.setup_token.trim().to_ascii_uppercase().as_bytes()));
                let ok = stored.is_some_and(|s| bool::from(s.as_bytes().ct_eq(given.as_bytes())));
                if !ok {
                    db::audit(conn, now, "setup_rejected", &info)?;
                    return Err(ApiError::Forbidden("token setup salah"));
                }
            }
            let tx = conn.transaction()?;
            tx.execute(
                "INSERT INTO account (id, kdf_m_kib, kdf_t, kdf_p, salt, auth_hash, recovery_auth_hash,
                    vk_wrapped_master, vk_wrapped_recovery, hint, created_at, updated_at)
                 VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?10, ?9, ?9)",
                (
                    req.kdf.m_kib,
                    req.kdf.t,
                    req.kdf.p,
                    &req.salt,
                    &auth_hash,
                    &recovery_hash,
                    &req.vk_wrapped_master,
                    &req.vk_wrapped_recovery,
                    now,
                    req.hint.trim(),
                ),
            )?;
            tx.execute("DELETE FROM settings WHERE key = ?1", [SETUP_TOKEN_KEY])?;
            db::audit(&tx, now, "setup", &info)?;
            let token = auth::create_session(&tx, &st, now, &info)?;
            tx.commit()?;
            let _ = std::fs::remove_file(st.config.data_dir.join("setup-token.txt"));
            Ok(token)
        })
        .await?;
    let cookie = auth::session_cookie(&token, state.config.session_absolute_hours * 3600);
    Ok((StatusCode::CREATED, AppendHeaders([(header::SET_COOKIE, cookie)]), Json(json!({ "ok": true }))))
}

/// Jawaban `GET /api/prelogin`.
#[derive(Serialize)]
pub struct PreloginRes {
    /// Salt.
    #[serde(with = "b64_bytes")]
    pub salt: Vec<u8>,
    /// Parameter KDF.
    pub kdf: KdfJson,
    /// Petunjuk master password (bisa kosong).
    pub hint: String,
}

/// `GET /api/prelogin`: salt dan parameter KDF untuk menurunkan kunci di browser.
pub async fn prelogin(State(state): State<AppState>) -> ApiResult<Json<PreloginRes>> {
    state
        .with_db(|c| {
            c.query_row("SELECT salt, kdf_m_kib, kdf_t, kdf_p, hint FROM account WHERE id = 1", [], |r| {
                Ok(PreloginRes {
                    salt: r.get(0)?,
                    kdf: KdfJson { m_kib: r.get(1)?, t: r.get(2)?, p: r.get(3)? },
                    hint: r.get(4)?,
                })
            })
            .optional()?
            .ok_or(ApiError::NotFound)
        })
        .await
        .map(Json)
}

/// Body `POST /api/login`.
#[derive(Deserialize)]
pub struct LoginReq {
    /// Auth Key.
    #[serde(with = "b64_bytes")]
    pub auth_key: Vec<u8>,
    /// Kode TOTP jika 2FA aktif.
    #[serde(default)]
    pub totp_code: Option<String>,
}

/// `POST /api/login`
pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<LoginReq>,
) -> ApiResult<impl IntoResponse> {
    auth::require_key_len(&req.auth_key)?;
    let now = state.now();
    let info = auth::client_info(&headers);
    let st = state.clone();
    let token = state
        .with_db(move |conn| {
            auth::check_lockout(conn, now)?;
            let row: Option<(String, Option<Vec<u8>>, i64)> = conn
                .query_row(
                    "SELECT auth_hash, totp_secret_enc, totp_last_step FROM account WHERE id = 1",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;
            let (hash, totp_enc, last_step) = row.ok_or(ApiError::NotFound)?;
            if !auth::verify_secret(&req.auth_key, &hash) {
                auth::record_attempt(conn, now, false, "login")?;
                db::audit(conn, now, "login_failed", &info)?;
                return Err(ApiError::LoginFailedRemaining(auth::remaining_attempts(conn)?));
            }
            if let Some(enc) = totp_enc {
                let Some(code) = req.totp_code.as_deref() else {
                    return Err(ApiError::TotpRequired);
                };
                let secret = super::account::open_totp_secret(&st, &enc).map_err(|e| {
                    tracing::error!(error = %e, "rahasia 2FA tidak bisa dibuka");
                    ApiError::TotpUnavailable
                })?;
                let Some(step) = zp_crypto::totp::verify(&secret, code, now, last_step) else {
                    auth::record_attempt(conn, now, false, "login")?;
                    db::audit(conn, now, "login_failed_totp", &info)?;
                    return Err(ApiError::LoginFailedRemaining(auth::remaining_attempts(conn)?));
                };
                conn.execute("UPDATE account SET totp_last_step = ?1 WHERE id = 1", [step])?;
            }
            auth::record_attempt(conn, now, true, "login")?;
            db::audit(conn, now, "login", &info)?;
            auth::create_session(conn, &st, now, &info)
        })
        .await?;
    let cookie = auth::session_cookie(&token, state.config.session_absolute_hours * 3600);
    Ok((AppendHeaders([(header::SET_COOKIE, cookie)]), Json(json!({ "ok": true }))))
}

/// `POST /api/logout`
pub async fn logout(State(state): State<AppState>, session: Session) -> ApiResult<impl IntoResponse> {
    let now = state.now();
    state
        .with_db(move |c| {
            c.execute("DELETE FROM sessions WHERE id = ?1", [session.id])?;
            db::audit(c, now, "logout", "")?;
            Ok(())
        })
        .await?;
    Ok((AppendHeaders([(header::SET_COOKIE, auth::clear_cookie())]), Json(json!({ "ok": true }))))
}

/// `GET /api/recovery`: Vault Key yang dibungkus Recovery Key.
/// Aman dibuka publik: tanpa Recovery Key (256-bit acak) isinya tidak bisa dibuka.
pub async fn recovery_prelogin(State(state): State<AppState>) -> ApiResult<impl IntoResponse> {
    let w: Vec<u8> = state
        .with_db(|c| {
            c.query_row("SELECT vk_wrapped_recovery FROM account WHERE id = 1", [], |r| r.get(0))
                .optional()?
                .ok_or(ApiError::NotFound)
        })
        .await?;
    Ok(Json(json!({ "vk_wrapped_recovery": crate::util::b64(&w) })))
}

/// Body `POST /api/recovery`.
#[derive(Deserialize)]
pub struct RecoverReq {
    /// Bukti memegang Recovery Key.
    #[serde(with = "b64_bytes")]
    pub recovery_auth_key: Vec<u8>,
    /// Salt baru.
    #[serde(with = "b64_bytes")]
    pub salt: Vec<u8>,
    /// Parameter KDF baru.
    pub kdf: KdfJson,
    /// Auth Key dari master password baru.
    #[serde(with = "b64_bytes")]
    pub auth_key: Vec<u8>,
    /// Vault Key dibungkus master password baru.
    #[serde(with = "b64_bytes")]
    pub vk_wrapped_master: Vec<u8>,
}

/// `POST /api/recovery`: pasang master password baru memakai Recovery Key.
/// Semua sesi dicabut dan 2FA dimatikan (Recovery Key adalah jalan darurat terakhir).
pub async fn recover(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<RecoverReq>,
) -> ApiResult<impl IntoResponse> {
    auth::require_key_len(&req.recovery_auth_key)?;
    auth::require_key_len(&req.auth_key)?;
    require_salt(&req.salt)?;
    req.kdf.validate()?;
    require_wrapped(&req.vk_wrapped_master)?;
    let new_hash = auth::hash_secret(&req.auth_key)?;
    let now = state.now();
    let info = auth::client_info(&headers);
    let st = state.clone();
    let token = state
        .with_db(move |conn| {
            auth::check_lockout(conn, now)?;
            let hash: String = conn
                .query_row("SELECT recovery_auth_hash FROM account WHERE id = 1", [], |r| r.get(0))
                .optional()?
                .ok_or(ApiError::NotFound)?;
            if !auth::verify_secret(&req.recovery_auth_key, &hash) {
                auth::record_attempt(conn, now, false, "recovery")?;
                db::audit(conn, now, "recovery_failed", &info)?;
                return Err(ApiError::LoginFailed);
            }
            let tx = conn.transaction()?;
            tx.execute(
                "UPDATE account SET salt = ?1, kdf_m_kib = ?2, kdf_t = ?3, kdf_p = ?4, auth_hash = ?5,
                    vk_wrapped_master = ?6, totp_secret_enc = NULL, totp_pending_enc = NULL, updated_at = ?7
                 WHERE id = 1",
                (&req.salt, req.kdf.m_kib, req.kdf.t, req.kdf.p, &new_hash, &req.vk_wrapped_master, now),
            )?;
            tx.execute("DELETE FROM sessions", [])?;
            auth::record_attempt(&tx, now, true, "recovery")?;
            db::audit(&tx, now, "recovery_used", &info)?;
            let token = auth::create_session(&tx, &st, now, &info)?;
            tx.commit()?;
            Ok(token)
        })
        .await?;
    let cookie = auth::session_cookie(&token, state.config.session_absolute_hours * 3600);
    Ok((AppendHeaders([(header::SET_COOKIE, cookie)]), Json(json!({ "ok": true }))))
}
