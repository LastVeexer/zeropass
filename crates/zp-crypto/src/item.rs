//! Entri vault (login, catatan aman) dan enkripsinya.
//!
//! Seluruh entri, termasuk nama dan URL, diserialisasi ke JSON lalu
//! dienkripsi dengan Vault Key. AAD = `"zp1/item/" + id`, sehingga
//! server tidak bisa menukar isi dua entri tanpa ketahuan.
//!
//! JSON diberi padding spasi sampai kelipatan [`PAD_BLOCK`] byte supaya
//! ukuran ciphertext tidak membocorkan panjang password.

use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::keys::VaultKey;
use crate::{Error, Result, aead};

/// Ukuran blok padding plaintext.
pub const PAD_BLOCK: usize = 256;

/// Jenis entri.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ItemType {
    /// Akun dengan username/password.
    #[default]
    Login,
    /// Catatan teks rahasia.
    SecureNote,
}

/// Kolom tambahan bebas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default, Zeroize)]
pub struct CustomField {
    /// Nama kolom.
    pub name: String,
    /// Isi kolom.
    pub value: String,
    /// Disembunyikan di UI seperti password.
    #[serde(default)]
    pub hidden: bool,
}

/// Isi satu entri vault (plaintext, hanya ada di memori browser).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default, Zeroize, ZeroizeOnDrop)]
pub struct VaultItem {
    /// Jenis entri.
    #[zeroize(skip)]
    #[serde(rename = "type")]
    #[serde(default)]
    pub item_type: ItemType,
    /// Nama tampilan, misalnya "Gmail pribadi".
    #[serde(default)]
    pub name: String,
    /// Username atau email.
    #[serde(default)]
    pub username: String,
    /// Password.
    #[serde(default)]
    pub password: String,
    /// Daftar URL situs.
    #[serde(default)]
    pub urls: Vec<String>,
    /// Catatan bebas.
    #[serde(default)]
    pub notes: String,
    /// Rahasia TOTP (otpauth:// atau Base32), opsional.
    #[serde(default)]
    pub totp: String,
    /// Kolom tambahan.
    #[serde(default)]
    pub fields: Vec<CustomField>,
    /// Ditandai favorit.
    #[serde(default)]
    pub favorite: bool,
    /// Waktu dibuat (milidetik Unix).
    #[serde(default)]
    pub created: i64,
    /// Waktu terakhir diubah (milidetik Unix).
    #[serde(default)]
    pub modified: i64,
}

/// Memastikan ID berbentuk UUID (36 karakter heks dan tanda hubung).
pub fn validate_item_id(id: &str) -> Result<()> {
    let ok = id.len() == 36
        && id.char_indices().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_hexdigit(),
        });
    if ok {
        Ok(())
    } else {
        Err(Error::InvalidFormat)
    }
}

fn item_aad(id: &str) -> Result<Vec<u8>> {
    validate_item_id(id)?;
    Ok([b"zp1/item/".as_slice(), id.to_ascii_lowercase().as_bytes()].concat())
}

/// Mengenkripsi JSON entri mentah (dipakai binding WASM).
pub fn encrypt_item_json(vault_key: &VaultKey, id: &str, json: &[u8]) -> Result<Vec<u8>> {
    let aad = item_aad(id)?;
    let padded_len = json.len().div_ceil(PAD_BLOCK).max(1) * PAD_BLOCK;
    let mut padded = Zeroizing::new(Vec::with_capacity(padded_len));
    padded.extend_from_slice(json);
    padded.resize(padded_len, b' ');
    aead::seal(vault_key.key(), &padded, &aad)
}

/// Mendekripsi ke JSON mentah (padding spasi dibuang).
pub fn decrypt_item_json(
    vault_key: &VaultKey,
    id: &str,
    blob: &[u8],
) -> Result<Zeroizing<Vec<u8>>> {
    let aad = item_aad(id)?;
    let mut pt = aead::open(vault_key.key(), blob, &aad)?;
    let end = pt.iter().rposition(|b| *b != b' ').map_or(0, |i| i + 1);
    pt.truncate(end);
    Ok(pt)
}

/// Mengenkripsi entri.
pub fn encrypt_item(vault_key: &VaultKey, id: &str, item: &VaultItem) -> Result<Vec<u8>> {
    let json = Zeroizing::new(serde_json::to_vec(item).map_err(|_| Error::InvalidFormat)?);
    encrypt_item_json(vault_key, id, &json)
}

/// Mendekripsi entri.
pub fn decrypt_item(vault_key: &VaultKey, id: &str, blob: &[u8]) -> Result<VaultItem> {
    let json = decrypt_item_json(vault_key, id, blob)?;
    serde_json::from_slice(&json).map_err(|_| Error::InvalidFormat)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID_A: &str = "0f8fad5b-d9cb-469f-a165-70867728950e";
    const ID_B: &str = "7c9e6679-7425-40de-944b-e07fc1f90ae7";

    fn sample() -> VaultItem {
        let mut it = VaultItem::default();
        it.name = "Gmail".into();
        it.username = "saya@example.com".into();
        it.password = "S4ngat-Rahasia!".into();
        it.urls = vec!["https://mail.google.com".into()];
        it
    }

    #[test]
    fn roundtrip() -> Result<()> {
        let vk = VaultKey::generate()?;
        let blob = encrypt_item(&vk, ID_A, &sample())?;
        assert_eq!(decrypt_item(&vk, ID_A, &blob)?, sample());
        Ok(())
    }

    #[test]
    fn swapped_id_detected() -> Result<()> {
        let vk = VaultKey::generate()?;
        let blob = encrypt_item(&vk, ID_A, &sample())?;
        assert_eq!(decrypt_item(&vk, ID_B, &blob), Err(Error::Decrypt));
        Ok(())
    }

    #[test]
    fn id_case_insensitive() -> Result<()> {
        let vk = VaultKey::generate()?;
        let blob = encrypt_item(&vk, ID_A, &sample())?;
        assert!(decrypt_item(&vk, &ID_A.to_uppercase(), &blob).is_ok());
        Ok(())
    }

    #[test]
    fn invalid_id_rejected() -> Result<()> {
        let vk = VaultKey::generate()?;
        assert_eq!(
            encrypt_item(&vk, "../etc", &sample()),
            Err(Error::InvalidFormat)
        );
        Ok(())
    }

    #[test]
    fn length_is_padded() -> Result<()> {
        let vk = VaultKey::generate()?;
        let mut short = sample();
        short.password = "a".into();
        let mut long = sample();
        long.password = "a".repeat(60);
        assert_eq!(
            encrypt_item(&vk, ID_A, &short)?.len(),
            encrypt_item(&vk, ID_A, &long)?.len()
        );
        assert_eq!(
            encrypt_item(&vk, ID_A, &short)?.len(),
            PAD_BLOCK + aead::OVERHEAD
        );
        Ok(())
    }

    #[test]
    fn unknown_fields_and_missing_fields_tolerated() -> Result<()> {
        let vk = VaultKey::generate()?;
        let blob = encrypt_item_json(&vk, ID_A, br#"{"name":"x","future_field":1}"#)?;
        let item = decrypt_item(&vk, ID_A, &blob)?;
        assert_eq!(item.name, "x");
        assert_eq!(item.item_type, ItemType::Login);
        Ok(())
    }
}
