//! Wadah untuk nilai rahasia.
//!
//! [`Key32`] menyimpan kunci 32 byte dan otomatis menimpa isinya dengan nol
//! saat tidak dipakai lagi (`ZeroizeOnDrop`). `Debug` sengaja tidak
//! menampilkan isi kunci supaya tidak bocor ke log.

use core::fmt;
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::{Error, Result, random};

/// Panjang semua kunci simetris ZeroPass (256 bit).
pub const KEY_LEN: usize = 32;

/// Kunci rahasia 256-bit yang dihapus dari memori saat di-drop.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct Key32([u8; KEY_LEN]);

impl Key32 {
    /// Membungkus byte kunci yang sudah ada.
    pub fn from_bytes(bytes: [u8; KEY_LEN]) -> Self {
        Self(bytes)
    }

    /// Membuat kunci dari slice; gagal jika panjangnya bukan 32 byte.
    pub fn from_slice(bytes: &[u8]) -> Result<Self> {
        let arr: [u8; KEY_LEN] = bytes.try_into().map_err(|_| Error::InvalidLength)?;
        Ok(Self(arr))
    }

    /// Membuat kunci acak baru dari CSPRNG.
    pub fn generate() -> Result<Self> {
        let mut bytes = [0u8; KEY_LEN];
        random::fill(&mut bytes)?;
        Ok(Self(bytes))
    }

    /// Akses byte kunci. Hindari menyalin hasilnya ke tempat yang tidak di-zeroize.
    pub fn expose(&self) -> &[u8; KEY_LEN] {
        &self.0
    }
}

impl PartialEq for Key32 {
    /// Perbandingan waktu-konstan agar tidak membocorkan isi lewat waktu eksekusi.
    fn eq(&self, other: &Self) -> bool {
        self.0.ct_eq(&other.0).into()
    }
}
impl Eq for Key32 {}

impl fmt::Debug for Key32 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key32(<rahasia>)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_does_not_leak() {
        let k = Key32::from_bytes([0xAB; 32]);
        assert_eq!(format!("{k:?}"), "Key32(<rahasia>)");
    }

    #[test]
    fn from_slice_rejects_wrong_length() {
        assert_eq!(Key32::from_slice(&[0u8; 31]), Err(Error::InvalidLength));
        assert!(Key32::from_slice(&[0u8; 32]).is_ok());
    }

    #[test]
    fn generated_keys_differ() -> Result<()> {
        assert_ne!(Key32::generate()?, Key32::generate()?);
        Ok(())
    }
}
