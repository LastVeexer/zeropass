//! Endpoint akun (wajib login): ganti master password, Recovery Key baru,
//! 2FA TOTP, daftar sesi, log audit.
//!
//! Operasi sensitif meminta Auth Key saat ini lagi (re-autentikasi), sehingga
//! sesi yang tertinggal terbuka tidak cukup untuk mengambil alih akun.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{KdfJson, require_salt, require_wrapped};
use crate::auth::{self, Session};
use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use crate::totp;
use crate::util::b64_bytes;

const AAD_TOTP: &[u8] = b"zp1/server/totp";
const AAD_TOTP_PENDING: &[u8] = b"zp1/server/totp-pending";

fn seal_totp(state: &AppState, secret: &[u8], aad: &[u8]) -> ApiResult<Vec<u8>> {
    zp_crypto::aead::seal(&state.server_key, secret, aad)
        .map_err(|e| ApiError::Internal(e.to_string()))
}

/// Membuka rahasia TOTP aktif.
pub fn open_totp_secret(state: &AppState, enc: &[u8]) -> ApiResult<Vec<u8>> {
    zp_crypto::aead::open(&state.server_key, enc, AAD_TOTP)
        .map(|z| z.to_vec())
        .map_err(|_| {
            ApiError::Internal("rahasia TOTP tidak bisa dibuka (server.key berubah?)".into())
        })
}

/// Re-autentikasi dengan Auth Key saat ini (ikut dibatasi penguncian).
fn reauth(conn: &Connection, now: i64, key: &[u8], info: &str) -> ApiResult<()> {
    auth::require_key_len(key)?;
    auth::check_lockout(conn, now)?;
    let hash: String = conn.query_row("SELECT auth_hash FROM account WHERE id = 1", [], |r| {
        r.get(0)
    })?;
    if auth::verify_secret(key, &hash) {
        Ok(())
    } else {
        auth::record_attempt(conn, now, false, "reauth")?;
        db::audit(conn, now, "reauth_failed", info)?;
        Err(ApiError::LoginFailed)
    }
}

/// `GET /api/account`
pub async fn get_account(
    State(state): State<AppState>,
    _s: Session,
) -> ApiResult<Json<serde_json::Value>> {
    state
        .with_db(|c| {
            c.query_row(
                "SELECT totp_secret_enc IS NOT NULL, created_at, updated_at, kdf_m_kib, kdf_t, kdf_p FROM account WHERE id = 1",
                [],
                |r| {
                    Ok(json!({
                        "totp_enabled": r.get::<_, bool>(0)?,
                        "created_at": r.get::<_, i64>(1)?,
                        "updated_at": r.get::<_, i64>(2)?,
                        "kdf": { "m_kib": r.get::<_, u32>(3)?, "t": r.get::<_, u32>(4)?, "p": r.get::<_, u32>(5)? },
                    }))
                },
            )
            .map_err(ApiError::from)
        })
        .await
        .map(Json)
}

/// Body `POST /api/account/password`.
#[derive(Deserialize)]
pub struct ChangePasswordReq {
    /// Auth Key dari master password saat ini.
    #[serde(with = "b64_bytes")]
    pub current_auth_key: Vec<u8>,
    /// Salt baru.
    #[serde(with = "b64_bytes")]
    pub salt: Vec<u8>,
    /// Parameter KDF baru.
    pub kdf: KdfJson,
    /// Auth Key baru.
    #[serde(with = "b64_bytes")]
    pub auth_key: Vec<u8>,
    /// Vault Key dibungkus master password baru.
    #[serde(with = "b64_bytes")]
    pub vk_wrapped_master: Vec<u8>,
}

/// `POST /api/account/password`: ganti master password; sesi lain dicabut.
pub async fn change_password(
    State(state): State<AppState>,
    session: Session,
    headers: HeaderMap,
    Json(req): Json<ChangePasswordReq>,
) -> ApiResult<Json<serde_json::Value>> {
    require_salt(&req.salt)?;
    req.kdf.validate()?;
    auth::require_key_len(&req.auth_key)?;
    require_wrapped(&req.vk_wrapped_master)?;
    let new_hash = auth::hash_secret(&req.auth_key)?;
    let now = state.now();
    let info = auth::client_info(&headers);
    state
        .with_db(move |c| {
            reauth(c, now, &req.current_auth_key, &info)?;
            let tx = c.transaction()?;
            tx.execute(
                "UPDATE account SET salt = ?1, kdf_m_kib = ?2, kdf_t = ?3, kdf_p = ?4, auth_hash = ?5,
                    vk_wrapped_master = ?6, updated_at = ?7 WHERE id = 1",
                (&req.salt, req.kdf.m_kib, req.kdf.t, req.kdf.p, &new_hash, &req.vk_wrapped_master, now),
            )?;
            tx.execute("DELETE FROM sessions WHERE id != ?1", [session.id])?;
            db::audit(&tx, now, "password_changed", &info)?;
            tx.commit()?;
            Ok(Json(json!({ "ok": true })))
        })
        .await
}

/// Body `POST /api/account/recovery-key`.
#[derive(Deserialize)]
pub struct RotateRecoveryReq {
    /// Auth Key saat ini.
    #[serde(with = "b64_bytes")]
    pub current_auth_key: Vec<u8>,
    /// Recovery Auth Key baru.
    #[serde(with = "b64_bytes")]
    pub recovery_auth_key: Vec<u8>,
    /// Vault Key dibungkus Recovery Key baru.
    #[serde(with = "b64_bytes")]
    pub vk_wrapped_recovery: Vec<u8>,
}

/// `POST /api/account/recovery-key`: ganti Recovery Key (yang lama tidak berlaku).
pub async fn rotate_recovery_key(
    State(state): State<AppState>,
    _s: Session,
    headers: HeaderMap,
    Json(req): Json<RotateRecoveryReq>,
) -> ApiResult<Json<serde_json::Value>> {
    auth::require_key_len(&req.recovery_auth_key)?;
    require_wrapped(&req.vk_wrapped_recovery)?;
    let new_hash = auth::hash_secret(&req.recovery_auth_key)?;
    let now = state.now();
    let info = auth::client_info(&headers);
    state
        .with_db(move |c| {
            reauth(c, now, &req.current_auth_key, &info)?;
            c.execute(
                "UPDATE account SET recovery_auth_hash = ?1, vk_wrapped_recovery = ?2, updated_at = ?3 WHERE id = 1",
                (&new_hash, &req.vk_wrapped_recovery, now),
            )?;
            db::audit(c, now, "recovery_key_rotated", &info)?;
            Ok(Json(json!({ "ok": true })))
        })
        .await
}

/// Body yang hanya berisi Auth Key saat ini.
#[derive(Deserialize)]
pub struct ReauthReq {
    /// Auth Key saat ini.
    #[serde(with = "b64_bytes")]
    pub current_auth_key: Vec<u8>,
}

/// `POST /api/account/totp/setup`: buat rahasia TOTP baru (belum aktif).
pub async fn totp_setup(
    State(state): State<AppState>,
    _s: Session,
    headers: HeaderMap,
    Json(req): Json<ReauthReq>,
) -> ApiResult<Json<serde_json::Value>> {
    let now = state.now();
    let info = auth::client_info(&headers);
    let secret: [u8; totp::SECRET_LEN] =
        zp_crypto::random::array().map_err(|e| ApiError::Internal(e.to_string()))?;
    let enc = seal_totp(&state, &secret, AAD_TOTP_PENDING)?;
    state
        .with_db(move |c| {
            reauth(c, now, &req.current_auth_key, &info)?;
            c.execute(
                "UPDATE account SET totp_pending_enc = ?1 WHERE id = 1",
                [&enc],
            )?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({
        "secret": totp::secret_base32(&secret),
        "otpauth_uri": totp::otpauth_uri(&secret, "vault"),
    })))
}

/// Body berisi kode TOTP.
#[derive(Deserialize)]
pub struct TotpCodeReq {
    /// Kode 6 digit.
    pub code: String,
}

/// `POST /api/account/totp/enable`: konfirmasi kode lalu aktifkan 2FA.
pub async fn totp_enable(
    State(state): State<AppState>,
    _s: Session,
    headers: HeaderMap,
    Json(req): Json<TotpCodeReq>,
) -> ApiResult<Json<serde_json::Value>> {
    let now = state.now();
    let info = auth::client_info(&headers);
    let st = state.clone();
    state
        .with_db(move |c| {
            let pending: Option<Vec<u8>> =
                c.query_row("SELECT totp_pending_enc FROM account WHERE id = 1", [], |r| r.get(0))?;
            let pending = pending.ok_or(ApiError::BadRequest("jalankan setup TOTP dulu"))?;
            let secret = zp_crypto::aead::open(&st.server_key, &pending, AAD_TOTP_PENDING)
                .map_err(|_| ApiError::Internal("rahasia TOTP pending rusak".into()))?;
            let step = totp::verify(&secret, &req.code, now, 0).ok_or(ApiError::BadRequest("kode salah"))?;
            let enc = seal_totp(&st, &secret, AAD_TOTP)?;
            c.execute(
                "UPDATE account SET totp_secret_enc = ?1, totp_pending_enc = NULL, totp_last_step = ?2 WHERE id = 1",
                (&enc, step),
            )?;
            db::audit(c, now, "totp_enabled", &info)?;
            Ok(Json(json!({ "ok": true })))
        })
        .await
}

/// Body `POST /api/account/totp/disable`.
#[derive(Deserialize)]
pub struct TotpDisableReq {
    /// Auth Key saat ini.
    #[serde(with = "b64_bytes")]
    pub current_auth_key: Vec<u8>,
    /// Kode TOTP saat ini.
    pub code: String,
}

/// `POST /api/account/totp/disable`
pub async fn totp_disable(
    State(state): State<AppState>,
    _s: Session,
    headers: HeaderMap,
    Json(req): Json<TotpDisableReq>,
) -> ApiResult<Json<serde_json::Value>> {
    let now = state.now();
    let info = auth::client_info(&headers);
    let st = state.clone();
    state
        .with_db(move |c| {
            reauth(c, now, &req.current_auth_key, &info)?;
            let (enc, last): (Option<Vec<u8>>, i64) = c.query_row(
                "SELECT totp_secret_enc, totp_last_step FROM account WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let enc = enc.ok_or(ApiError::BadRequest("2FA belum aktif"))?;
            let secret = open_totp_secret(&st, &enc)?;
            if totp::verify(&secret, &req.code, now, last).is_none() {
                auth::record_attempt(c, now, false, "reauth")?;
                return Err(ApiError::LoginFailed);
            }
            c.execute("UPDATE account SET totp_secret_enc = NULL WHERE id = 1", [])?;
            db::audit(c, now, "totp_disabled", &info)?;
            Ok(Json(json!({ "ok": true })))
        })
        .await
}

/// Satu sesi di daftar.
#[derive(Serialize)]
pub struct SessionInfo {
    /// ID sesi.
    pub id: i64,
    /// Dibuat (ms).
    pub created_at: i64,
    /// Terakhir aktif (ms).
    pub last_seen_at: i64,
    /// Kedaluwarsa (ms).
    pub expires_at: i64,
    /// Browser/perangkat.
    pub user_agent: String,
    /// Sesi yang sedang dipakai.
    pub current: bool,
}

/// `GET /api/sessions`
pub async fn list_sessions(
    State(state): State<AppState>,
    s: Session,
) -> ApiResult<Json<Vec<SessionInfo>>> {
    state
        .with_db(move |c| {
            let mut stmt = c.prepare(
                "SELECT id, created_at, last_seen_at, expires_at, user_agent FROM sessions ORDER BY last_seen_at DESC",
            )?;
            let rows = stmt
                .query_map([], |r| {
                    let id: i64 = r.get(0)?;
                    Ok(SessionInfo {
                        id,
                        created_at: r.get(1)?,
                        last_seen_at: r.get(2)?,
                        expires_at: r.get(3)?,
                        user_agent: r.get(4)?,
                        current: id == s.id,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .await
        .map(Json)
}

/// `DELETE /api/sessions/{id}`
pub async fn revoke_session(
    State(state): State<AppState>,
    _s: Session,
    Path(id): Path<i64>,
) -> ApiResult<Json<serde_json::Value>> {
    let now = state.now();
    state
        .with_db(move |c| {
            let n = c.execute("DELETE FROM sessions WHERE id = ?1", [id])?;
            if n == 0 {
                return Err(ApiError::NotFound);
            }
            db::audit(c, now, "session_revoked", &format!("session {id}"))?;
            Ok(Json(json!({ "ok": true })))
        })
        .await
}

/// Query `GET /api/audit`.
#[derive(Deserialize)]
pub struct AuditQuery {
    /// Jumlah maksimum (default 100, maks 1000).
    pub limit: Option<i64>,
}

/// `GET /api/audit`
pub async fn audit_log(
    State(state): State<AppState>,
    _s: Session,
    Query(q): Query<AuditQuery>,
) -> ApiResult<Json<Vec<serde_json::Value>>> {
    let limit = q.limit.unwrap_or(100).clamp(1, 1000);
    state
        .with_db(move |c| {
            let mut stmt = c.prepare("SELECT ts, event, detail FROM audit_log ORDER BY id DESC LIMIT ?1")?;
            let rows = stmt
                .query_map([limit], |r| {
                    Ok(json!({ "ts": r.get::<_, i64>(0)?, "event": r.get::<_, String>(1)?, "detail": r.get::<_, String>(2)? }))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .await
        .map(Json)
}
