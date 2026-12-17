//! Hierarki kunci: Vault Key, Recovery Key, dan alur akun.
//!
//! - **Vault Key**: kunci acak 256-bit yang mengenkripsi semua entri.
//!   Disimpan di server hanya dalam bentuk terbungkus (dua salinan:
//!   dibungkus Wrapping Key dari master password, dan dibungkus Recovery Key).
//! - **Recovery Key**: 32 byte acak + 2 byte checksum, ditampilkan sebagai
//!   Base32 dalam grup 5 karakter, misalnya `ABCDE-FGHIJ-...`.
//!
//! Fungsi tingkat tinggi di modul ini adalah yang dipanggil UI:
//! [`create_account`], [`open_vault`], [`recover_vault`],
//! [`change_password`], [`rotate_recovery_key`].

use core::fmt;
use data_encoding::BASE32_NOPAD;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::kdf::{self, KdfParams, LoginKeys, SALT_LEN};
use crate::secret::{KEY_LEN, Key32};
use crate::{Error, Result, aead};

/// AAD untuk Vault Key yang dibungkus master password.
pub const AAD_VK_MASTER: &[u8] = b"zp1/vk/master";
/// AAD untuk Vault Key yang dibungkus Recovery Key.
pub const AAD_VK_RECOVERY: &[u8] = b"zp1/vk/recovery";
/// Label HKDF untuk kunci pembungkus dari Recovery Key.
pub const INFO_RECOVERY_WRAP: &[u8] = b"zp1/recovery-wrap";
/// Label HKDF untuk bukti kepemilikan Recovery Key yang dikirim ke server.
pub const INFO_RECOVERY_AUTH: &[u8] = b"zp1/recovery-auth";

const RECOVERY_CHECKSUM_LEN: usize = 2;
const RECOVERY_GROUP: usize = 5;

/// Kunci yang mengenkripsi semua entri vault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultKey(pub(crate) Key32);

impl VaultKey {
    /// Membuat Vault Key acak baru (hanya saat setup).
    pub fn generate() -> Result<Self> {
        Ok(Self(Key32::generate()?))
    }

    /// Membungkus (mengenkripsi) Vault Key dengan kunci lain.
    pub fn wrap(&self, kek: &Key32, aad: &[u8]) -> Result<Vec<u8>> {
        aead::seal(kek, self.0.expose(), aad)
    }

    /// Membuka Vault Key yang dibungkus.
    pub fn unwrap(kek: &Key32, wrapped: &[u8], aad: &[u8]) -> Result<Self> {
        let bytes = aead::open(kek, wrapped, aad)?;
        Ok(Self(Key32::from_slice(&bytes)?))
    }

    /// Akses kunci mentah (untuk modul [`crate::item`]).
    pub(crate) fn key(&self) -> &Key32 {
        &self.0
    }
}

/// Recovery Key: cadangan untuk membuka vault bila master password lupa.
#[derive(Clone, PartialEq, Eq)]
pub struct RecoveryKey(Key32);

impl RecoveryKey {
    /// Membuat Recovery Key acak baru.
    pub fn generate() -> Result<Self> {
        Ok(Self(Key32::generate()?))
    }

    fn checksum(bytes: &[u8; KEY_LEN]) -> [u8; RECOVERY_CHECKSUM_LEN] {
        let h = Sha256::digest(bytes);
        [h[0], h[1]]
    }

    /// Bentuk yang ditampilkan ke pengguna, contoh `ABCDE-FGHIJ-...` (11 grup).
    pub fn to_display(&self) -> Zeroizing<String> {
        let mut raw = Zeroizing::new([0u8; KEY_LEN + RECOVERY_CHECKSUM_LEN]);
        raw[..KEY_LEN].copy_from_slice(self.0.expose());
        raw[KEY_LEN..].copy_from_slice(&Self::checksum(self.0.expose()));
        let encoded = Zeroizing::new(BASE32_NOPAD.encode(raw.as_ref()));
        let groups: Vec<&str> = encoded
            .as_bytes()
            .chunks(RECOVERY_GROUP)
            .map(|c| core::str::from_utf8(c).unwrap_or_default())
            .collect();
        Zeroizing::new(groups.join("-"))
    }

    /// Membaca Recovery Key yang diketik pengguna. Spasi, tanda hubung, dan
    /// huruf kecil diabaikan; angka `0`/`1` dibaca sebagai `O`/`I`.
    /// Checksum mendeteksi salah ketik sebelum mencoba dekripsi.
    pub fn parse(input: &str) -> Result<Self> {
        let cleaned: Zeroizing<String> = Zeroizing::new(
            input
                .chars()
                .filter(|c| !c.is_whitespace() && *c != '-')
                .map(|c| match c.to_ascii_uppercase() {
                    '0' => 'O',
                    '1' => 'I',
                    other => other,
                })
                .collect(),
        );
        let raw = Zeroizing::new(
            BASE32_NOPAD
                .decode(cleaned.as_bytes())
                .map_err(|_| Error::InvalidRecoveryKey)?,
        );
        if raw.len() != KEY_LEN + RECOVERY_CHECKSUM_LEN {
            return Err(Error::InvalidRecoveryKey);
        }
        let key = Key32::from_slice(&raw[..KEY_LEN])?;
        if Self::checksum(key.expose()) != raw[KEY_LEN..] {
            return Err(Error::InvalidRecoveryKey);
        }
        Ok(Self(key))
    }

    /// Kunci pembungkus yang diturunkan dari Recovery Key.
    fn wrap_key(&self) -> Result<Key32> {
        kdf::hkdf_expand(&self.0, INFO_RECOVERY_WRAP)
    }

    /// Recovery Auth Key: bukti ke server bahwa pengguna memegang Recovery Key,
    /// tanpa membuka rahasianya (server menyimpan hash-nya, sama seperti Auth Key).
    pub fn auth_key(&self) -> Result<Key32> {
        kdf::hkdf_expand(&self.0, INFO_RECOVERY_AUTH)
    }
}

impl fmt::Debug for RecoveryKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RecoveryKey(<rahasia>)")
    }
}

/// Semua yang dihasilkan saat setup akun.
#[derive(Debug)]
pub struct NewAccount {
    /// Salt Argon2id (dikirim ke server).
    pub salt: [u8; SALT_LEN],
    /// Parameter Argon2id (dikirim ke server).
    pub params: KdfParams,
    /// Auth Key (dikirim ke server; server menyimpan hash-nya).
    pub auth_key: Key32,
    /// Vault Key dibungkus master password (dikirim ke server).
    pub vk_wrapped_master: Vec<u8>,
    /// Vault Key dibungkus Recovery Key (dikirim ke server).
    pub vk_wrapped_recovery: Vec<u8>,
    /// Recovery Key, **hanya** ditampilkan ke pengguna, tidak dikirim.
    pub recovery_key: RecoveryKey,
    /// Vault Key yang sudah terbuka, siap dipakai sesi ini.
    pub vault_key: VaultKey,
}

/// Setup pertama kali: membuat salt, Vault Key, dan Recovery Key.
pub fn create_account(password: &str, params: KdfParams) -> Result<NewAccount> {
    let salt = kdf::generate_salt()?;
    let login = LoginKeys::derive(password, &salt, &params)?;
    create_account_with(&login, salt, params)
}

/// Bagian deterministik dari [`create_account`] setelah kunci login diturunkan.
#[doc(hidden)]
pub fn create_account_with(
    login: &LoginKeys,
    salt: [u8; SALT_LEN],
    params: KdfParams,
) -> Result<NewAccount> {
    let vault_key = VaultKey::generate()?;
    let recovery_key = RecoveryKey::generate()?;
    Ok(NewAccount {
        salt,
        params,
        auth_key: login.auth_key.clone(),
        vk_wrapped_master: vault_key.wrap(&login.wrap_key, AAD_VK_MASTER)?,
        vk_wrapped_recovery: vault_key.wrap(&recovery_key.wrap_key()?, AAD_VK_RECOVERY)?,
        recovery_key,
        vault_key,
    })
}

/// Membuka vault setelah login berhasil.
pub fn open_vault(login: &LoginKeys, vk_wrapped_master: &[u8]) -> Result<VaultKey> {
    VaultKey::unwrap(&login.wrap_key, vk_wrapped_master, AAD_VK_MASTER)
}

/// Membuka vault memakai Recovery Key.
pub fn recover_vault(recovery_key: &RecoveryKey, vk_wrapped_recovery: &[u8]) -> Result<VaultKey> {
    VaultKey::unwrap(
        &recovery_key.wrap_key()?,
        vk_wrapped_recovery,
        AAD_VK_RECOVERY,
    )
}

/// Hasil ganti master password; semua dikirim ke server.
#[derive(Debug)]
pub struct PasswordChange {
    /// Salt baru.
    pub salt: [u8; SALT_LEN],
    /// Parameter KDF (boleh lebih kuat dari sebelumnya).
    pub params: KdfParams,
    /// Auth Key baru.
    pub auth_key: Key32,
    /// Vault Key dibungkus master password baru.
    pub vk_wrapped_master: Vec<u8>,
}

/// Ganti master password: Vault Key tetap sama, hanya dibungkus ulang.
/// Juga dipakai setelah pemulihan dengan Recovery Key.
pub fn change_password(
    vault_key: &VaultKey,
    new_password: &str,
    params: KdfParams,
) -> Result<PasswordChange> {
    let salt = kdf::generate_salt()?;
    let login = LoginKeys::derive(new_password, &salt, &params)?;
    change_password_with(vault_key, &login, salt, params)
}

/// Bagian deterministik dari [`change_password`].
#[doc(hidden)]
pub fn change_password_with(
    vault_key: &VaultKey,
    login: &LoginKeys,
    salt: [u8; SALT_LEN],
    params: KdfParams,
) -> Result<PasswordChange> {
    Ok(PasswordChange {
        salt,
        params,
        auth_key: login.auth_key.clone(),
        vk_wrapped_master: vault_key.wrap(&login.wrap_key, AAD_VK_MASTER)?,
    })
}

/// Membuat Recovery Key baru (yang lama otomatis tidak berlaku setelah
/// server menyimpan bungkus baru).
pub fn rotate_recovery_key(vault_key: &VaultKey) -> Result<(RecoveryKey, Vec<u8>)> {
    let rk = RecoveryKey::generate()?;
    let wrapped = vault_key.wrap(&rk.wrap_key()?, AAD_VK_RECOVERY)?;
    Ok((rk, wrapped))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kdf::tests::FAST;

    fn login(pw: &str, salt: &[u8; 16]) -> LoginKeys {
        kdf::derive_master_key_unchecked(pw, salt, &FAST)
            .and_then(|m| LoginKeys::from_master(&m))
            .unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn full_account_lifecycle() -> Result<()> {
        // Setup
        let l1 = login("master-lama", &[1; 16]);
        let acc = create_account_with(&l1, [1; 16], FAST)?;

        // Unlock dengan password benar
        assert_eq!(open_vault(&l1, &acc.vk_wrapped_master)?, acc.vault_key);

        // Password salah gagal
        let wrong = login("master-salah", &[1; 16]);
        assert_eq!(
            open_vault(&wrong, &acc.vk_wrapped_master),
            Err(Error::Decrypt)
        );

        // Pemulihan lewat Recovery Key yang diketik ulang
        let typed = acc
            .recovery_key
            .to_display()
            .to_lowercase()
            .replace('-', " ");
        let rk = RecoveryKey::parse(&typed)?;
        let vk = recover_vault(&rk, &acc.vk_wrapped_recovery)?;
        assert_eq!(vk, acc.vault_key);

        // Ganti password: Vault Key sama, password lama tidak berlaku
        let l2 = login("master-baru", &[2; 16]);
        let ch = change_password_with(&vk, &l2, [2; 16], FAST)?;
        assert_eq!(open_vault(&l2, &ch.vk_wrapped_master)?, acc.vault_key);
        assert_eq!(open_vault(&l1, &ch.vk_wrapped_master), Err(Error::Decrypt));
        Ok(())
    }

    #[test]
    fn wrapped_copies_are_not_interchangeable() -> Result<()> {
        let l = login("pw", &[1; 16]);
        let acc = create_account_with(&l, [1; 16], FAST)?;
        // Bungkus recovery tidak bisa dibuka sebagai bungkus master (AAD berbeda).
        assert!(open_vault(&l, &acc.vk_wrapped_recovery).is_err());
        Ok(())
    }

    #[test]
    fn recovery_key_format() -> Result<()> {
        let rk = RecoveryKey::generate()?;
        let s = rk.to_display();
        assert_eq!(s.split('-').count(), 11);
        assert_eq!(RecoveryKey::parse(&s)?, rk);
        Ok(())
    }

    #[test]
    fn recovery_key_typo_detected() -> Result<()> {
        let rk = RecoveryKey::generate()?;
        let mut s: Vec<char> = rk.to_display().chars().collect();
        s[0] = if s[0] == 'A' { 'B' } else { 'A' };
        let typo: String = s.into_iter().collect();
        assert_eq!(RecoveryKey::parse(&typo), Err(Error::InvalidRecoveryKey));
        assert_eq!(
            RecoveryKey::parse("terlalu-pendek"),
            Err(Error::InvalidRecoveryKey)
        );
        Ok(())
    }

    #[test]
    fn rotate_recovery_invalidates_old() -> Result<()> {
        let l = login("pw", &[1; 16]);
        let acc = create_account_with(&l, [1; 16], FAST)?;
        let (new_rk, new_wrapped) = rotate_recovery_key(&acc.vault_key)?;
        assert_eq!(recover_vault(&new_rk, &new_wrapped)?, acc.vault_key);
        assert!(recover_vault(&acc.recovery_key, &new_wrapped).is_err());
        Ok(())
    }
}
