//! TOTP (RFC 6238): HMAC-SHA1, 6 digit, periode 30 detik.
//!
//! Dipakai di dua tempat: browser (menampilkan kode 2FA milik entri vault)
//! dan server (2FA untuk login ZeroPass sendiri).

use data_encoding::BASE32_NOPAD;
use hmac::{Hmac, KeyInit, Mac};
use sha1::Sha1;
use subtle::ConstantTimeEq;

use crate::{Error, Result};

/// Periode default dalam detik.
pub const PERIOD: i64 = 30;
/// Toleransi selisih jam saat verifikasi: 1 langkah sebelum/sesudah.
pub const WINDOW: i64 = 1;

/// Menghitung kode `digits` digit untuk langkah waktu `step`.
pub fn code_at(secret: &[u8], step: i64, digits: u32) -> u32 {
    let Ok(mut mac) = <Hmac<Sha1> as KeyInit>::new_from_slice(secret) else {
        return 0;
    };
    mac.update(&step.to_be_bytes());
    let h = mac.finalize().into_bytes();
    let offset = (h[h.len() - 1] & 0x0f) as usize;
    let bin = (u32::from(h[offset]) & 0x7f) << 24
        | u32::from(h[offset + 1]) << 16
        | u32::from(h[offset + 2]) << 8
        | u32::from(h[offset + 3]);
    bin % 10u32.pow(digits.clamp(6, 8))
}

/// Memeriksa kode 6 digit. Mengembalikan langkah yang cocok jika valid dan
/// lebih baru dari `last_step` (mencegah kode dipakai ulang).
pub fn verify(secret: &[u8], code: &str, now_ms: i64, last_step: i64) -> Option<i64> {
    let code = code.trim();
    if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let now_step = now_ms / 1000 / PERIOD;
    let mut found = None;
    // Semua langkah di jendela diperiksa (tanpa berhenti lebih awal).
    for step in (now_step - WINDOW)..=(now_step + WINDOW) {
        let expected = format!("{:06}", code_at(secret, step, 6));
        if bool::from(expected.as_bytes().ct_eq(code.as_bytes())) && step > last_step {
            found = Some(step);
        }
    }
    found
}

/// Rahasia TOTP dari entri vault: menerima Base32 (spasi diabaikan) atau URI
/// `otpauth://totp/...?secret=...&digits=..&period=..`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TotpSpec {
    /// Kunci rahasia.
    pub secret: Vec<u8>,
    /// Jumlah digit (6–8).
    pub digits: u32,
    /// Periode detik.
    pub period: i64,
}

impl TotpSpec {
    /// Parse input pengguna.
    pub fn parse(input: &str) -> Result<Self> {
        let input = input.trim();
        let (secret_str, digits, period) = if let Some(rest) = input.strip_prefix("otpauth://totp/") {
            let query = rest.split_once('?').map(|(_, q)| q).unwrap_or("");
            let mut secret = None;
            let mut digits = 6;
            let mut period = PERIOD;
            for kv in query.split('&') {
                let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
                match k.to_ascii_lowercase().as_str() {
                    "secret" => secret = Some(v.to_string()),
                    "digits" => digits = v.parse().map_err(|_| Error::InvalidFormat)?,
                    "period" => period = v.parse().map_err(|_| Error::InvalidFormat)?,
                    "algorithm" if !v.eq_ignore_ascii_case("SHA1") => {
                        return Err(Error::InvalidFormat);
                    }
                    _ => {}
                }
            }
            (secret.ok_or(Error::InvalidFormat)?, digits, period)
        } else {
            (input.to_string(), 6, PERIOD)
        };
        if !(6..=8).contains(&digits) || !(10..=120).contains(&period) {
            return Err(Error::InvalidFormat);
        }
        let cleaned: String = secret_str
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '-' && *c != '=')
            .map(|c| c.to_ascii_uppercase())
            .collect();
        let secret = BASE32_NOPAD.decode(cleaned.as_bytes()).map_err(|_| Error::InvalidFormat)?;
        if secret.len() < 10 {
            return Err(Error::InvalidFormat);
        }
        Ok(Self { secret, digits, period })
    }

    /// Kode saat ini dan sisa detik sebelum berganti.
    pub fn now(&self, now_ms: i64) -> (String, i64) {
        let secs = now_ms / 1000;
        let step = secs / self.period;
        let code = code_at(&self.secret, step, self.digits);
        let width = self.digits as usize;
        (format!("{code:0width$}"), self.period - secs % self.period)
    }
}

/// Rahasia dalam Base32 (untuk dimasukkan manual ke aplikasi authenticator).
pub fn secret_base32(secret: &[u8]) -> String {
    BASE32_NOPAD.encode(secret)
}

/// URI `otpauth://` untuk QR code.
pub fn otpauth_uri(secret: &[u8], label: &str) -> String {
    format!(
        "otpauth://totp/ZeroPass:{label}?secret={}&issuer=ZeroPass&algorithm=SHA1&digits=6&period={PERIOD}",
        secret_base32(secret)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vektor uji resmi RFC 6238 lampiran B (SHA1, kunci "12345678901234567890").
    #[test]
    fn rfc6238_vectors() {
        let key = b"12345678901234567890";
        for (t, full) in [
            (59i64, 94287082u32),
            (1111111109, 7081804),
            (1111111111, 14050471),
            (1234567890, 89005924),
            (2000000000, 69279037),
            (20000000000, 65353130),
        ] {
            assert_eq!(code_at(key, t / PERIOD, 8), full, "t={t}");
            assert_eq!(code_at(key, t / PERIOD, 6), full % 1_000_000, "t={t}");
        }
    }

    #[test]
    fn verify_window_and_replay() {
        let key = b"12345678901234567890";
        let now = 1_111_111_111_000;
        let code = format!("{:06}", code_at(key, now / 1000 / PERIOD, 6));
        let step = verify(key, &code, now, 0);
        assert!(step.is_some());
        assert!(verify(key, &code, now, step.unwrap_or(0)).is_none());
        let old = format!("{:06}", code_at(key, now / 1000 / PERIOD - 5, 6));
        assert!(verify(key, &old, now, 0).is_none());
        assert!(verify(key, "12a456", now, 0).is_none());
    }

    #[test]
    fn parse_base32_and_uri() -> Result<()> {
        // "12345678901234567890" dalam Base32.
        let b32 = "GEZD GNBV GY3T QOJQ GEZD GNBV GY3T QOJQ";
        let a = TotpSpec::parse(b32)?;
        assert_eq!(a.secret, b"12345678901234567890");
        let b = TotpSpec::parse(
            "otpauth://totp/GitHub:me?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=GitHub&digits=8&period=30",
        )?;
        assert_eq!(b.digits, 8);
        assert_eq!(b.now(59_000), ("94287082".to_string(), 1));
        assert!(TotpSpec::parse("otpauth://totp/x?secret=AAAA&algorithm=SHA256").is_err());
        assert!(TotpSpec::parse("bukan base32!").is_err());
        Ok(())
    }
}
