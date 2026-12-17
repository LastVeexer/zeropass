//! Turunan kunci dari master password.
//!
//! Alur (lihat `docs/CRYPTO.md` bagian "Hierarki kunci"):
//!
//! ```text
//! master password ──NFKC──► Argon2id(salt, params) ──► Master Key
//! Master Key ──HKDF-SHA256 "zp1/wrap"──► Wrapping Key (membuka Vault Key)
//! Master Key ──HKDF-SHA256 "zp1/auth"──► Auth Key (dikirim ke server untuk login)
//! ```
//!
//! Auth Key dan Wrapping Key adalah keluaran HKDF dengan label berbeda,
//! sehingga mengetahui Auth Key tidak membantu menebak Wrapping Key.

use argon2::{Algorithm, Argon2, Params, Version};
use hkdf::Hkdf;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use unicode_normalization::UnicodeNormalization;
use zeroize::Zeroizing;

use crate::secret::{KEY_LEN, Key32};
use crate::{Error, Result, random};

/// Panjang salt Argon2id dalam byte.
pub const SALT_LEN: usize = 16;

/// Label HKDF untuk Wrapping Key.
pub const INFO_WRAP: &[u8] = b"zp1/wrap";
/// Label HKDF untuk Auth Key.
pub const INFO_AUTH: &[u8] = b"zp1/auth";

/// Parameter Argon2id yang disimpan bersama akun.
///
/// Browser **selalu** memvalidasi parameter yang diterima dari server
/// dengan [`KdfParams::validate`], supaya server yang disusupi tidak bisa
/// diam-diam menurunkan biaya brute force.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KdfParams {
    /// Memori dalam KiB.
    pub m_kib: u32,
    /// Jumlah iterasi.
    pub t: u32,
    /// Paralelisme (jumlah lane).
    pub p: u32,
}

impl KdfParams {
    /// Parameter default ZP1: 128 MiB, 3 iterasi, 1 lane.
    pub const DEFAULT: Self = Self {
        m_kib: 128 * 1024,
        t: 3,
        p: 1,
    };
    /// Batas minimum yang diterima: 64 MiB, 2 iterasi.
    pub const MIN: Self = Self {
        m_kib: 64 * 1024,
        t: 2,
        p: 1,
    };
    /// Batas maksimum (mencegah server membuat browser kehabisan memori).
    pub const MAX: Self = Self {
        m_kib: 1024 * 1024,
        t: 20,
        p: 8,
    };

    /// Memastikan parameter ada di antara [`Self::MIN`] dan [`Self::MAX`].
    pub fn validate(&self) -> Result<()> {
        let ok = (Self::MIN.m_kib..=Self::MAX.m_kib).contains(&self.m_kib)
            && (Self::MIN.t..=Self::MAX.t).contains(&self.t)
            && (Self::MIN.p..=Self::MAX.p).contains(&self.p);
        if ok {
            Ok(())
        } else {
            Err(Error::WeakKdfParams)
        }
    }
}

impl Default for KdfParams {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Membuat salt acak baru (dipakai saat setup dan saat ganti master password).
pub fn generate_salt() -> Result<[u8; SALT_LEN]> {
    random::array()
}

/// Menormalkan password ke Unicode NFKC agar karakter yang tampak sama
/// (misalnya dari keyboard ponsel dan laptop) menghasilkan kunci yang sama.
fn normalize(password: &str) -> Zeroizing<String> {
    Zeroizing::new(password.nfkc().collect())
}

/// Menjalankan Argon2id dan menghasilkan Master Key.
pub fn derive_master_key(password: &str, salt: &[u8], params: &KdfParams) -> Result<Key32> {
    params.validate()?;
    derive_master_key_unchecked(password, salt, params)
}

/// Seperti [`derive_master_key`] tapi tanpa validasi batas minimum.
/// Hanya untuk test (parameter kecil agar cepat).
#[doc(hidden)]
pub fn derive_master_key_unchecked(
    password: &str,
    salt: &[u8],
    params: &KdfParams,
) -> Result<Key32> {
    if salt.len() != SALT_LEN {
        return Err(Error::InvalidLength);
    }
    let argon_params = Params::new(params.m_kib, params.t, params.p, Some(KEY_LEN))
        .map_err(|_| Error::WeakKdfParams)?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);
    let pwd = normalize(password);
    let mut out = Zeroizing::new([0u8; KEY_LEN]);
    argon
        .hash_password_into(pwd.as_bytes(), salt, out.as_mut())
        .map_err(|_| Error::Kdf)?;
    Ok(Key32::from_bytes(*out))
}

/// Menurunkan subkunci 32 byte dari kunci induk dengan HKDF-SHA256.
pub fn hkdf_expand(ikm: &Key32, info: &[u8]) -> Result<Key32> {
    let hk = Hkdf::<Sha256>::new(None, ikm.expose());
    let mut out = Zeroizing::new([0u8; KEY_LEN]);
    hk.expand(info, out.as_mut()).map_err(|_| Error::Kdf)?;
    Ok(Key32::from_bytes(*out))
}

/// Pasangan kunci hasil login: satu untuk membuka vault, satu untuk server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginKeys {
    /// Membuka Vault Key yang dibungkus. Tidak pernah meninggalkan browser.
    pub wrap_key: Key32,
    /// Dikirim ke server sebagai bukti login. Tidak bisa membuka vault.
    pub auth_key: Key32,
}

impl LoginKeys {
    /// Menurunkan kedua kunci dari Master Key.
    pub fn from_master(master: &Key32) -> Result<Self> {
        Ok(Self {
            wrap_key: hkdf_expand(master, INFO_WRAP)?,
            auth_key: hkdf_expand(master, INFO_AUTH)?,
        })
    }

    /// Jalan pintas: master password → Argon2id → HKDF.
    pub fn derive(password: &str, salt: &[u8], params: &KdfParams) -> Result<Self> {
        Self::from_master(&derive_master_key(password, salt, params)?)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Parameter sangat kecil khusus test supaya cepat.
    pub(crate) const FAST: KdfParams = KdfParams {
        m_kib: 64,
        t: 1,
        p: 1,
    };

    #[test]
    fn validate_bounds() {
        assert!(KdfParams::DEFAULT.validate().is_ok());
        assert!(KdfParams::MIN.validate().is_ok());
        assert_eq!(FAST.validate(), Err(Error::WeakKdfParams));
        let too_big = KdfParams {
            m_kib: KdfParams::MAX.m_kib + 1,
            ..KdfParams::DEFAULT
        };
        assert_eq!(too_big.validate(), Err(Error::WeakKdfParams));
    }

    #[test]
    fn derive_rejects_weak_params() {
        assert_eq!(
            derive_master_key("pw", &[0u8; SALT_LEN], &FAST).map(|_| ()),
            Err(Error::WeakKdfParams)
        );
    }

    #[test]
    fn derive_rejects_bad_salt() {
        assert_eq!(
            derive_master_key_unchecked("pw", &[0u8; 8], &FAST).map(|_| ()),
            Err(Error::InvalidLength)
        );
    }

    #[test]
    fn deterministic_and_salt_sensitive() -> Result<()> {
        let a = derive_master_key_unchecked("correct horse", &[1u8; 16], &FAST)?;
        let b = derive_master_key_unchecked("correct horse", &[1u8; 16], &FAST)?;
        let c = derive_master_key_unchecked("correct horse", &[2u8; 16], &FAST)?;
        assert_eq!(a, b);
        assert_ne!(a, c);
        Ok(())
    }

    #[test]
    fn nfkc_normalization() -> Result<()> {
        // "é" sebagai satu karakter vs "e" + aksen gabungan.
        let a = derive_master_key_unchecked("caf\u{00E9}", &[3u8; 16], &FAST)?;
        let b = derive_master_key_unchecked("cafe\u{0301}", &[3u8; 16], &FAST)?;
        assert_eq!(a, b);
        Ok(())
    }

    #[test]
    fn wrap_and_auth_keys_differ() -> Result<()> {
        let m = Key32::from_bytes([7u8; 32]);
        let lk = LoginKeys::from_master(&m)?;
        assert_ne!(lk.wrap_key, lk.auth_key);
        Ok(())
    }

    /// Nilai diverifikasi silang dengan argon2-cffi + cryptography (Python),
    /// lihat `crosscheck/README.md`.
    ///
    /// Argon2id RFC 9106 tidak punya vektor resmi untuk varian tanpa secret/AD
    /// dengan output 32 byte, jadi kita mengunci (pin) hasilnya agar perubahan
    /// library atau kode tidak diam-diam mengubah kunci pengguna.
    #[test]
    fn golden_vector_default_params() -> Result<()> {
        let lk = LoginKeys::derive("ZeroPass-golden-vector", &[0x11; 16], &KdfParams::DEFAULT)?;
        assert_eq!(hex::encode(lk.wrap_key.expose()), GOLDEN_WRAP);
        assert_eq!(hex::encode(lk.auth_key.expose()), GOLDEN_AUTH);
        Ok(())
    }

    const GOLDEN_WRAP: &str = "93e4fc79f8d4e80b877436fd04ec8cde5c53d972179f5ada583c749c86c90972";
    const GOLDEN_AUTH: &str = "e6290019b791809842767811f6772935039f891912f59971e654904ed128e5db";
}
