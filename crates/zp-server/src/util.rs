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
        STANDARD
            .decode(s.as_bytes())
            .map_err(serde::de::Error::custom)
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
