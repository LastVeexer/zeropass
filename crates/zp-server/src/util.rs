//! Fungsi kecil yang dipakai di banyak tempat.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Deserializer, Serializer};

/// Encode byte ke Base64 standar.
pub fn b64(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

/// Serde: `Vec<u8>` sebagai string Base64 di JSON.
pub mod b64_bytes {
    use super::*;

    /// Serialisasi.
    pub fn serialize<S: Serializer>(v: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&b64(v))
    }

    /// Deserialisasi.
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        let s = String::deserialize(d)?;
        STANDARD.decode(s.as_bytes()).map_err(serde::de::Error::custom)
    }
}

/// Waktu sekarang dalam milidetik Unix.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// Memotong string ke panjang maksimum (aman untuk UTF-8).
pub fn truncate(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

/// Encode byte ke heksadesimal huruf kecil.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Tanggal-waktu UTC dari milidetik Unix, format `YYYYMMDD-HHMMSS` (untuk nama file).
pub fn utc_stamp(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400);
    // Algoritma "civil_from_days" (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}", sod / 3600, sod % 3600 / 60, sod % 60)
}

/// Kebalikan [`utc_stamp`]: `YYYYMMDD-HHMMSS` → milidetik Unix.
pub fn parse_utc_stamp(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() != 15 || b[8] != b'-' || !s[..8].bytes().chain(s[9..].bytes()).all(|c| c.is_ascii_digit()) {
        return None;
    }
    let n = |r: std::ops::Range<usize>| s[r].parse::<i64>().ok();
    let (y, m, d) = (n(0..4)?, n(4..6)?, n(6..8)?);
    let (hh, mm, ss) = (n(9..11)?, n(11..13)?, n(13..15)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || hh > 23 || mm > 59 || ss > 59 {
        return None;
    }
    // Algoritma "days_from_civil" (Howard Hinnant).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some((days * 86_400 + hh * 3600 + mm * 60 + ss) * 1000)
}

/// Menjalankan operasi file dan mengulanginya sebentar bila Windows melaporkan
/// file sedang dipakai (error 32/33) atau akses ditolak sementara (error 5).
/// Ini biasa terjadi sesaat setelah file ditulis, misalnya karena antivirus
/// (Windows Defender) atau indexer sedang membacanya.
pub fn retry_io<T>(mut op: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    const ATTEMPTS: u32 = 20;
    let mut attempt = 1;
    loop {
        match op() {
            Err(e)
                if attempt < ATTEMPTS && matches!(e.raw_os_error(), Some(5 | 32 | 33)) && cfg!(windows) =>
            {
                std::thread::sleep(std::time::Duration::from_millis(50 * u64::from(attempt.min(4))));
                attempt += 1;
            }
            other => return other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_stamp_known_dates() {
        assert_eq!(utc_stamp(0), "19700101-000000");
        assert_eq!(utc_stamp(951_782_400_000), "20000229-000000");
        assert_eq!(utc_stamp(1_797_525_380_123), "20261217-163620");
    }

    #[test]
    fn utc_stamp_roundtrip() {
        for ms in [0, 951_782_400_000, 1_797_525_380_000, 4_102_444_799_000] {
            assert_eq!(parse_utc_stamp(&utc_stamp(ms)), Some(ms));
        }
        assert_eq!(parse_utc_stamp("20261317-000000"), None);
        assert_eq!(parse_utc_stamp("2026121-0000000"), None);
    }
}
