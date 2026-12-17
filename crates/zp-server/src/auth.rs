//! Autentikasi: hash Auth Key, sesi cookie, dan pembatasan percobaan login.
//!
//! - Auth Key (dari browser) di-hash dengan Argon2id parameter ringan.
//!   Auth Key sendiri sudah acak 256-bit, jadi hash ini adalah pertahanan
//!   berlapis jika database bocor.
//! - Token sesi: 32 byte acak di cookie `__Host-zp_session`; database hanya
//!   menyimpan SHA-256 token.
//! - Penguncian bertahap: setelah 5 kegagalan berturut-turut, jeda 30 detik
//!   yang berlipat ganda sampai maksimal 1 jam.

use argon2::password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash};
use argon2::{Algorithm, Argon2, Params, Version};
use axum::extract::FromRequestParts;
use axum::http::HeaderMap;
use axum::http::request::Parts;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rusqlite::{Connection, OptionalExtension};
use sha2::{Digest, Sha256};

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

/// Nama cookie sesi. Awalan `__Host-` memaksa Secure, Path=/, tanpa Domain.
pub const SESSION_COOKIE: &str = "__Host-zp_session";
/// Jumlah kegagalan sebelum penguncian dimulai.
pub const FREE_ATTEMPTS: i64 = 5;
/// Jeda awal penguncian (ms).
pub const BASE_LOCK_MS: i64 = 30_000;
/// Jeda maksimum penguncian (ms).
pub const MAX_LOCK_MS: i64 = 3_600_000;

fn hasher() -> ApiResult<Argon2<'static>> {
    // Parameter rekomendasi OWASP untuk Argon2id: 19 MiB, 2 iterasi.
    let params = Params::new(19 * 1024, 2, 1, None).map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
}

/// Hash kunci rahasia (Auth Key / Recovery Auth Key) ke format PHC.
pub fn hash_secret(secret: &[u8]) -> ApiResult<String> {
    hasher()?.hash_password(secret).map(|h| h.to_string()).map_err(|e| ApiError::Internal(e.to_string()))
}

/// Memverifikasi kunci terhadap hash PHC (perbandingan waktu-konstan di library).
pub fn verify_secret(secret: &[u8], phc: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(phc) else {
        return false;
    };
    let Ok(h) = hasher() else { return false };
    h.verify_password(secret, &parsed).is_ok()
}

/// Memastikan kunci dari browser berukuran 32 byte.
pub fn require_key_len(k: &[u8]) -> ApiResult<()> {
    if k.len() == 32 { Ok(()) } else { Err(ApiError::BadRequest("panjang kunci tidak valid")) }
}

/// Membuat token sesi acak (dikembalikan: token untuk cookie, hash untuk DB).
pub fn new_session_token() -> ApiResult<(String, Vec<u8>)> {
    let raw: [u8; 32] = zp_crypto::random::array().map_err(|e| ApiError::Internal(e.to_string()))?;
    let token = URL_SAFE_NO_PAD.encode(raw);
    let hash = token_hash(&token);
    Ok((token, hash))
}

/// SHA-256 dari token.
pub fn token_hash(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

/// Header `Set-Cookie` untuk sesi baru.
pub fn session_cookie(token: &str, max_age_s: i64) -> String {
    format!("{SESSION_COOKIE}={token}; Path=/; Max-Age={max_age_s}; HttpOnly; Secure; SameSite=Strict")
}

/// Header `Set-Cookie` yang menghapus cookie.
pub fn clear_cookie() -> String {
    format!("{SESSION_COOKIE}=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Strict")
}

/// Mengambil token sesi dari header `Cookie`.
pub fn read_session_token(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(axum::http::header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|kv| kv.trim().split_once('='))
        .find(|(k, _)| *k == SESSION_COOKIE)
        .map(|(_, v)| v.to_string())
}

/// Membuat sesi baru di database.
pub fn create_session(conn: &Connection, state: &AppState, now: i64, user_agent: &str) -> ApiResult<String> {
    let (token, hash) = new_session_token()?;
    let expires = now + state.config.session_absolute_hours * 3_600_000;
    conn.execute(
        "INSERT INTO sessions (token_hash, created_at, last_seen_at, expires_at, user_agent) VALUES (?1, ?2, ?2, ?3, ?4)",
        (&hash, now, expires, crate::util::truncate(user_agent, 200)),
    )?;
    Ok(token)
}

/// Sesi yang valid (hasil extractor).
#[derive(Debug, Clone, Copy)]
pub struct Session {
    /// ID baris sesi.
    pub id: i64,
}

impl FromRequestParts<AppState> for Session {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let token = read_session_token(&parts.headers).ok_or(ApiError::Unauthorized)?;
        let hash = token_hash(&token);
        let now = state.now();
        let idle_ms = state.config.session_idle_minutes * 60_000;
        state
            .with_db(move |conn| {
                let row: Option<(i64, i64, i64)> = conn
                    .query_row(
                        "SELECT id, last_seen_at, expires_at FROM sessions WHERE token_hash = ?1",
                        [&hash],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                    )
                    .optional()?;
                let (id, last_seen, expires) = row.ok_or(ApiError::Unauthorized)?;
                if now >= expires || now - last_seen >= idle_ms {
                    conn.execute("DELETE FROM sessions WHERE id = ?1", [id])?;
                    return Err(ApiError::Unauthorized);
                }
                conn.execute("UPDATE sessions SET last_seen_at = ?1 WHERE id = ?2", (now, id))?;
                Ok(Session { id })
            })
            .await
    }
}

/// Memeriksa penguncian. Mengembalikan error 429 jika masih harus menunggu.
pub fn check_lockout(conn: &Connection, now: i64) -> ApiResult<()> {
    let last_success: i64 =
        conn.query_row("SELECT COALESCE(MAX(ts), 0) FROM login_attempts WHERE success = 1", [], |r| {
            r.get(0)
        })?;
    let (fails, last_fail): (i64, i64) = conn.query_row(
        "SELECT COUNT(*), COALESCE(MAX(ts), 0) FROM login_attempts WHERE success = 0 AND ts > ?1",
        [last_success],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if fails < FREE_ATTEMPTS {
        return Ok(());
    }
    let exp = u32::try_from((fails - FREE_ATTEMPTS).min(20)).unwrap_or(20);
    let wait = BASE_LOCK_MS.saturating_mul(1i64 << exp).min(MAX_LOCK_MS);
    let until = last_fail + wait;
    if now < until {
        let secs = (until - now + 999) / 1000;
        return Err(ApiError::TooManyAttempts(secs));
    }
    Ok(())
}

/// Sisa percobaan gagal sebelum penguncian dimulai (0 = berikutnya terkunci).
pub fn remaining_attempts(conn: &Connection) -> ApiResult<i64> {
    let last_success: i64 =
        conn.query_row("SELECT COALESCE(MAX(ts), 0) FROM login_attempts WHERE success = 1", [], |r| {
            r.get(0)
        })?;
    let fails: i64 = conn.query_row(
        "SELECT COUNT(*) FROM login_attempts WHERE success = 0 AND ts > ?1",
        [last_success],
        |r| r.get(0),
    )?;
    Ok((FREE_ATTEMPTS - fails).max(0))
}

/// Mencatat percobaan login/recovery/reauth.
pub fn record_attempt(conn: &Connection, now: i64, success: bool, kind: &str) -> ApiResult<()> {
    conn.execute(
        "INSERT INTO login_attempts (ts, success, kind) VALUES (?1, ?2, ?3)",
        (now, i64::from(success), kind),
    )?;
    // Simpan riwayat 30 hari saja.
    conn.execute("DELETE FROM login_attempts WHERE ts < ?1", [now - 30 * 86_400_000])?;
    Ok(())
}

/// Informasi klien untuk log audit (tanpa data rahasia).
pub fn client_info(headers: &HeaderMap) -> String {
    let get = |n: &str| headers.get(n).and_then(|v| v.to_str().ok()).unwrap_or("");
    let who = get("tailscale-user-login");
    let ua = crate::util::truncate(get("user-agent"), 120);
    if who.is_empty() { ua } else { format!("{who} · {ua}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_and_verify() -> ApiResult<()> {
        let h = hash_secret(&[7u8; 32])?;
        assert!(h.starts_with("$argon2id$"));
        assert!(verify_secret(&[7u8; 32], &h));
        assert!(!verify_secret(&[8u8; 32], &h));
        assert!(!verify_secret(&[7u8; 32], "bukan-phc"));
        Ok(())
    }

    #[test]
    fn cookie_parsing() {
        let mut h = HeaderMap::new();
        h.insert(
            axum::http::header::COOKIE,
            "a=1; __Host-zp_session=abc; b=2".parse().unwrap_or_else(|_| unreachable!()),
        );
        assert_eq!(read_session_token(&h).as_deref(), Some("abc"));
    }

    #[test]
    fn lockout_progression() -> ApiResult<()> {
        let conn = crate::db::open_in_memory()?;
        let t0 = 1_000_000_000;
        for i in 0..FREE_ATTEMPTS {
            check_lockout(&conn, t0 + i)?;
            record_attempt(&conn, t0 + i, false, "login")?;
        }
        // Kegagalan ke-5 → kunci 30 detik.
        assert!(matches!(check_lockout(&conn, t0 + 10), Err(ApiError::TooManyAttempts(30))));
        assert!(check_lockout(&conn, t0 + 4 + BASE_LOCK_MS).is_ok());
        // Kegagalan ke-6 → 60 detik.
        record_attempt(&conn, t0 + 40_000, false, "login")?;
        assert!(matches!(check_lockout(&conn, t0 + 40_000), Err(ApiError::TooManyAttempts(60))));
        // Login sukses mereset hitungan.
        record_attempt(&conn, t0 + 200_000, true, "login")?;
        assert!(check_lockout(&conn, t0 + 200_001).is_ok());
        Ok(())
    }
}
