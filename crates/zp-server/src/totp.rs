//! TOTP (RFC 6238) untuk 2FA login: HMAC-SHA1, 6 digit, periode 30 detik.
//!
//! Rahasia TOTP akun disimpan terenkripsi dengan kunci server (`server.key`).
//! Kode yang sudah dipakai tidak bisa dipakai ulang (`totp_last_step`).

use data_encoding::BASE32_NOPAD;
use hmac::{Hmac, KeyInit, Mac};
use sha1::Sha1;
use subtle::ConstantTimeEq;

/// Panjang rahasia TOTP (160 bit, sesuai rekomendasi RFC 4226).
pub const SECRET_LEN: usize = 20;
/// Periode dalam detik.
pub const PERIOD: i64 = 30;
/// Toleransi selisih jam: 1 langkah sebelum/sesudah.
pub const WINDOW: i64 = 1;

/// Menghitung kode 6 digit untuk langkah waktu `step`.
pub fn code_at(secret: &[u8], step: i64) -> u32 {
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
    bin % 1_000_000
}

/// Memeriksa kode. Mengembalikan langkah yang cocok jika valid dan lebih baru dari `last_step`.
pub fn verify(secret: &[u8], code: &str, now_ms: i64, last_step: i64) -> Option<i64> {
    let code = code.trim();
    if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let now_step = now_ms / 1000 / PERIOD;
    let mut found = None;
    // Periksa semua langkah di jendela tanpa berhenti lebih awal (waktu konstan).
    for step in (now_step - WINDOW)..=(now_step + WINDOW) {
        let expected = format!("{:06}", code_at(secret, step));
        if bool::from(expected.as_bytes().ct_eq(code.as_bytes())) && step > last_step {
            found = Some(step);
        }
    }
    found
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
        // (waktu Unix, 8 digit dari RFC) -> 6 digit terakhir
        for (t, full) in [
            (59i64, 94287082u32),
            (1111111109, 7081804),
            (1111111111, 14050471),
            (1234567890, 89005924),
            (2000000000, 69279037),
        ] {
            assert_eq!(code_at(key, t / PERIOD), full % 1_000_000, "t={t}");
        }
    }

    #[test]
    fn verify_window_and_replay() {
        let key = b"12345678901234567890";
        let now = 1_111_111_111_000;
        let code = format!("{:06}", code_at(key, now / 1000 / PERIOD));
        let step = verify(key, &code, now, 0);
        assert!(step.is_some());
        // Tidak bisa dipakai ulang.
        assert!(verify(key, &code, now, step.unwrap_or(0)).is_none());
        // Kode jauh di masa lalu ditolak.
        let old = format!("{:06}", code_at(key, now / 1000 / PERIOD - 5));
        assert!(verify(key, &old, now, 0).is_none());
        assert!(verify(key, "12a456", now, 0).is_none());
    }
}
