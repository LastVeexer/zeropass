//! Enkripsi terautentikasi XChaCha20-Poly1305 dengan format blob ZP1.
//!
//! Format blob:
//!
//! ```text
//! [0]      versi format (0x01)
//! [1..25]  nonce acak 24 byte
//! [25..]   ciphertext + tag Poly1305 (16 byte)
//! ```
//!
//! AAD (data tambahan) wajib diisi konteks, misalnya `"zp1/item/<uuid>"`,
//! sehingga blob tidak bisa dipindah ke entri lain tanpa ketahuan.
//! Byte versi juga ikut diautentikasi (digabung ke AAD).

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use zeroize::Zeroizing;

use crate::secret::Key32;
use crate::{Error, FORMAT_VERSION, Result, random};

/// Panjang nonce XChaCha20 (192 bit).
pub const NONCE_LEN: usize = 24;
/// Panjang tag autentikasi Poly1305.
pub const TAG_LEN: usize = 16;
/// Panjang header blob (versi + nonce).
pub const HEADER_LEN: usize = 1 + NONCE_LEN;
/// Ukuran overhead total per blob.
pub const OVERHEAD: usize = HEADER_LEN + TAG_LEN;

fn full_aad(aad: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(aad.len() + 1);
    v.push(FORMAT_VERSION);
    v.extend_from_slice(aad);
    v
}

fn cipher(key: &Key32) -> Result<XChaCha20Poly1305> {
    XChaCha20Poly1305::new_from_slice(key.expose()).map_err(|_| Error::InvalidLength)
}

/// Mengenkripsi `plaintext` dengan nonce acak baru.
pub fn seal(key: &Key32, plaintext: &[u8], aad: &[u8]) -> Result<Vec<u8>> {
    seal_with_nonce(key, &random::array::<NONCE_LEN>()?, plaintext, aad)
}

/// Mengenkripsi dengan nonce yang ditentukan. **Hanya untuk test vector**:
/// memakai nonce yang sama dua kali dengan kunci yang sama merusak keamanan.
#[doc(hidden)]
pub fn seal_with_nonce(
    key: &Key32,
    nonce: &[u8; NONCE_LEN],
    plaintext: &[u8],
    aad: &[u8],
) -> Result<Vec<u8>> {
    let aad = full_aad(aad);
    let ct = cipher(key)?
        .encrypt(
            &XNonce::from(*nonce),
            Payload {
                msg: plaintext,
                aad: &aad,
            },
        )
        .map_err(|_| Error::Encrypt)?;
    let mut out = Vec::with_capacity(HEADER_LEN + ct.len());
    out.push(FORMAT_VERSION);
    out.extend_from_slice(nonce);
    out.extend_from_slice(&ct);
    Ok(out)
}

/// Mendekripsi blob. Gagal jika kunci, AAD, atau isi blob tidak cocok.
/// Hasil dibungkus `Zeroizing` sehingga plaintext dihapus saat di-drop.
pub fn open(key: &Key32, blob: &[u8], aad: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    if blob.len() < OVERHEAD {
        return Err(Error::InvalidFormat);
    }
    if blob[0] != FORMAT_VERSION {
        return Err(Error::InvalidFormat);
    }
    let nonce: [u8; NONCE_LEN] = blob[1..HEADER_LEN]
        .try_into()
        .map_err(|_| Error::InvalidFormat)?;
    let aad = full_aad(aad);
    cipher(key)?
        .decrypt(
            &XNonce::from(nonce),
            Payload {
                msg: &blob[HEADER_LEN..],
                aad: &aad,
            },
        )
        .map(Zeroizing::new)
        .map_err(|_| Error::Decrypt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn key(b: u8) -> Key32 {
        Key32::from_bytes([b; 32])
    }

    #[test]
    fn roundtrip() -> Result<()> {
        let blob = seal(&key(1), b"halo dunia", b"ctx")?;
        assert_eq!(blob.len(), OVERHEAD + 10);
        assert_eq!(&*open(&key(1), &blob, b"ctx")?, b"halo dunia");
        Ok(())
    }

    #[test]
    fn nonces_are_unique() -> Result<()> {
        let a = seal(&key(1), b"x", b"")?;
        let b = seal(&key(1), b"x", b"")?;
        assert_ne!(a[1..HEADER_LEN], b[1..HEADER_LEN]);
        Ok(())
    }

    #[test]
    fn wrong_key_fails() -> Result<()> {
        let blob = seal(&key(1), b"rahasia", b"ctx")?;
        assert_eq!(
            open(&key(2), &blob, b"ctx").map(|_| ()),
            Err(Error::Decrypt)
        );
        Ok(())
    }

    #[test]
    fn wrong_aad_fails() -> Result<()> {
        let blob = seal(&key(1), b"rahasia", b"zp1/item/a")?;
        assert_eq!(
            open(&key(1), &blob, b"zp1/item/b").map(|_| ()),
            Err(Error::Decrypt)
        );
        Ok(())
    }

    #[test]
    fn short_or_unknown_version_rejected() -> Result<()> {
        assert_eq!(
            open(&key(1), &[1u8; OVERHEAD - 1], b"").map(|_| ()),
            Err(Error::InvalidFormat)
        );
        let mut blob = seal(&key(1), b"x", b"")?;
        blob[0] = 0x02;
        assert_eq!(
            open(&key(1), &blob, b"").map(|_| ()),
            Err(Error::InvalidFormat)
        );
        Ok(())
    }

    /// Mengunci format blob. Nilai diverifikasi silang dengan implementasi
    /// independen (PyNaCl/libsodium), lihat `crosscheck/README.md`.
    #[test]
    fn golden_vector() -> Result<()> {
        let blob = seal_with_nonce(&key(0x42), &[0x24; NONCE_LEN], b"ZeroPass", b"zp1/test")?;
        assert_eq!(hex::encode(&blob), GOLDEN_BLOB);
        Ok(())
    }
    const GOLDEN_BLOB: &str = "01242424242424242424242424242424242424242424242424ff3ba50a3e453fd55989f91599df02e61fc42a080fa8c739";

    proptest! {
        #[test]
        fn any_single_bit_flip_is_detected(msg in proptest::collection::vec(any::<u8>(), 0..256), pos in any::<prop::sample::Index>(), bit in 0u8..8) {
            let k = key(9);
            let mut blob = seal(&k, &msg, b"ctx").map_err(|e| TestCaseError::fail(e.to_string()))?;
            let i = pos.index(blob.len());
            blob[i] ^= 1 << bit;
            prop_assert!(open(&k, &blob, b"ctx").is_err());
        }

        #[test]
        fn roundtrip_any(msg in proptest::collection::vec(any::<u8>(), 0..4096), aad in proptest::collection::vec(any::<u8>(), 0..64)) {
            let k = key(5);
            let blob = seal(&k, &msg, &aad).map_err(|e| TestCaseError::fail(e.to_string()))?;
            let pt = open(&k, &blob, &aad).map_err(|e| TestCaseError::fail(e.to_string()))?;
            prop_assert_eq!(&*pt, &msg);
        }
    }
}
