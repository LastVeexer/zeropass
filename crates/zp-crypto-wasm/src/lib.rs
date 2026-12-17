//! Binding WebAssembly untuk `zp-crypto`.
//!
//! Prinsip desain: **kunci rahasia tetap tinggal di memori WASM**. JavaScript
//! hanya memegang objek buram ([`Vault`], [`LoginSession`]) dan memanggil
//! metodenya. Saat vault dikunci, UI memanggil `vault.free()` sehingga
//! kunci dihapus (zeroize) dari memori.
//!
//! Satu-satunya nilai turunan master password yang keluar ke JavaScript
//! adalah Auth Key, karena memang harus dikirim ke server.

use wasm_bindgen::prelude::*;
use zp_crypto::generator::{self, PasswordOptions};
use zp_crypto::kdf::{KdfParams, LoginKeys};
use zp_crypto::keys::{self, RecoveryKey, VaultKey};
use zp_crypto::{Error, item};

fn js_err(e: Error) -> JsError {
    JsError::new(&e.to_string())
}

fn params(m_kib: u32, t: u32, p: u32) -> KdfParams {
    KdfParams { m_kib, t, p }
}

/// Versi crate (untuk ditampilkan di UI).
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Parameter KDF default sebagai `[m_kib, t, p]`.
#[wasm_bindgen(js_name = defaultKdfParams)]
pub fn default_kdf_params() -> Vec<u32> {
    let d = KdfParams::DEFAULT;
    vec![d.m_kib, d.t, d.p]
}

/// Hasil setup akun. Kirim semua getter kecuali `recoveryKey` ke server,
/// tampilkan `recoveryKey` ke pengguna, lalu panggil `intoVault()`.
#[wasm_bindgen]
pub struct NewAccount {
    inner: keys::NewAccount,
}

#[wasm_bindgen]
impl NewAccount {
    /// Salt Argon2id.
    #[wasm_bindgen(getter)]
    pub fn salt(&self) -> Vec<u8> {
        self.inner.salt.to_vec()
    }
    /// Auth Key untuk server.
    #[wasm_bindgen(getter, js_name = authKey)]
    pub fn auth_key(&self) -> Vec<u8> {
        self.inner.auth_key.expose().to_vec()
    }
    /// Vault Key dibungkus master password.
    #[wasm_bindgen(getter, js_name = vkWrappedMaster)]
    pub fn vk_wrapped_master(&self) -> Vec<u8> {
        self.inner.vk_wrapped_master.clone()
    }
    /// Vault Key dibungkus Recovery Key.
    #[wasm_bindgen(getter, js_name = vkWrappedRecovery)]
    pub fn vk_wrapped_recovery(&self) -> Vec<u8> {
        self.inner.vk_wrapped_recovery.clone()
    }
    /// Recovery Key untuk ditampilkan sekali ke pengguna.
    #[wasm_bindgen(getter, js_name = recoveryKey)]
    pub fn recovery_key(&self) -> String {
        self.inner.recovery_key.to_display().to_string()
    }
    /// Recovery Auth Key untuk server.
    #[wasm_bindgen(getter, js_name = recoveryAuthKey)]
    pub fn recovery_auth_key(&self) -> Result<Vec<u8>, JsError> {
        Ok(self.inner.recovery_key.auth_key().map_err(js_err)?.expose().to_vec())
    }
    /// Mengubah hasil setup menjadi vault yang terbuka.
    #[wasm_bindgen(js_name = intoVault)]
    pub fn into_vault(self) -> Vault {
        Vault { key: self.inner.vault_key.clone() }
    }
}

/// Setup pertama kali.
#[wasm_bindgen(js_name = createAccount)]
pub fn create_account(password: &str, m_kib: u32, t: u32, p: u32) -> Result<NewAccount, JsError> {
    keys::create_account(password, params(m_kib, t, p)).map(|inner| NewAccount { inner }).map_err(js_err)
}

/// Kunci hasil login (sebelum vault dibuka).
#[wasm_bindgen]
pub struct LoginSession {
    keys: LoginKeys,
}

#[wasm_bindgen]
impl LoginSession {
    /// Menjalankan Argon2id. Parameter dari server divalidasi batas minimumnya.
    pub fn derive(password: &str, salt: &[u8], m_kib: u32, t: u32, p: u32) -> Result<LoginSession, JsError> {
        LoginKeys::derive(password, salt, &params(m_kib, t, p))
            .map(|keys| LoginSession { keys })
            .map_err(js_err)
    }
    /// Auth Key untuk dikirim ke `/api/login`.
    #[wasm_bindgen(getter, js_name = authKey)]
    pub fn auth_key(&self) -> Vec<u8> {
        self.keys.auth_key.expose().to_vec()
    }
    /// Membuka Vault Key. Objek ini boleh di-`free()` setelahnya.
    #[wasm_bindgen(js_name = openVault)]
    pub fn open_vault(&self, vk_wrapped_master: &[u8]) -> Result<Vault, JsError> {
        keys::open_vault(&self.keys, vk_wrapped_master).map(|key| Vault { key }).map_err(js_err)
    }
}

/// Recovery Auth Key dari Recovery Key yang diketik (dikirim ke `/api/recovery`).
#[wasm_bindgen(js_name = recoveryAuthKey)]
pub fn recovery_auth_key(recovery_key: &str) -> Result<Vec<u8>, JsError> {
    let rk = RecoveryKey::parse(recovery_key).map_err(js_err)?;
    Ok(rk.auth_key().map_err(js_err)?.expose().to_vec())
}

/// Membuka vault dengan Recovery Key.
#[wasm_bindgen(js_name = recoverVault)]
pub fn recover_vault(recovery_key: &str, vk_wrapped_recovery: &[u8]) -> Result<Vault, JsError> {
    let rk = RecoveryKey::parse(recovery_key).map_err(js_err)?;
    keys::recover_vault(&rk, vk_wrapped_recovery).map(|key| Vault { key }).map_err(js_err)
}

/// Data ganti master password untuk dikirim ke server.
#[wasm_bindgen]
pub struct PasswordChange {
    inner: keys::PasswordChange,
}

#[wasm_bindgen]
impl PasswordChange {
    /// Salt baru.
    #[wasm_bindgen(getter)]
    pub fn salt(&self) -> Vec<u8> {
        self.inner.salt.to_vec()
    }
    /// Parameter KDF sebagai `[m_kib, t, p]`.
    #[wasm_bindgen(getter, js_name = kdfParams)]
    pub fn kdf_params(&self) -> Vec<u32> {
        vec![self.inner.params.m_kib, self.inner.params.t, self.inner.params.p]
    }
    /// Auth Key baru.
    #[wasm_bindgen(getter, js_name = authKey)]
    pub fn auth_key(&self) -> Vec<u8> {
        self.inner.auth_key.expose().to_vec()
    }
    /// Vault Key dibungkus master password baru.
    #[wasm_bindgen(getter, js_name = vkWrappedMaster)]
    pub fn vk_wrapped_master(&self) -> Vec<u8> {
        self.inner.vk_wrapped_master.clone()
    }
}

/// Recovery Key baru beserta bungkusnya.
#[wasm_bindgen]
pub struct RecoveryRotation {
    display: String,
    auth: Vec<u8>,
    wrapped: Vec<u8>,
}

#[wasm_bindgen]
impl RecoveryRotation {
    /// Recovery Key baru untuk ditampilkan.
    #[wasm_bindgen(getter, js_name = recoveryKey)]
    pub fn recovery_key(&self) -> String {
        self.display.clone()
    }
    /// Recovery Auth Key baru untuk server.
    #[wasm_bindgen(getter, js_name = recoveryAuthKey)]
    pub fn recovery_auth_key(&self) -> Vec<u8> {
        self.auth.clone()
    }
    /// Bungkus baru untuk dikirim ke server.
    #[wasm_bindgen(getter, js_name = vkWrappedRecovery)]
    pub fn vk_wrapped_recovery(&self) -> Vec<u8> {
        self.wrapped.clone()
    }
}

/// Vault yang sedang terbuka. Panggil `free()` saat mengunci.
#[wasm_bindgen]
pub struct Vault {
    key: VaultKey,
}

#[wasm_bindgen]
impl Vault {
    /// Mengenkripsi JSON entri.
    #[wasm_bindgen(js_name = encryptItem)]
    pub fn encrypt_item(&self, id: &str, json: &str) -> Result<Vec<u8>, JsError> {
        item::encrypt_item_json(&self.key, id, json.as_bytes()).map_err(js_err)
    }
    /// Mendekripsi entri menjadi JSON.
    #[wasm_bindgen(js_name = decryptItem)]
    pub fn decrypt_item(&self, id: &str, blob: &[u8]) -> Result<String, JsError> {
        let json = item::decrypt_item_json(&self.key, id, blob).map_err(js_err)?;
        String::from_utf8(json.to_vec()).map_err(|_| js_err(Error::InvalidFormat))
    }
    /// Menyiapkan ganti master password.
    #[wasm_bindgen(js_name = changePassword)]
    pub fn change_password(
        &self,
        new_password: &str,
        m_kib: u32,
        t: u32,
        p: u32,
    ) -> Result<PasswordChange, JsError> {
        keys::change_password(&self.key, new_password, params(m_kib, t, p))
            .map(|inner| PasswordChange { inner })
            .map_err(js_err)
    }
    /// Membuat Recovery Key baru.
    #[wasm_bindgen(js_name = rotateRecoveryKey)]
    pub fn rotate_recovery_key(&self) -> Result<RecoveryRotation, JsError> {
        let (rk, wrapped) = keys::rotate_recovery_key(&self.key).map_err(js_err)?;
        Ok(RecoveryRotation {
            display: rk.to_display().to_string(),
            auth: rk.auth_key().map_err(js_err)?.expose().to_vec(),
            wrapped,
        })
    }
}

/// Membuat password acak.
#[wasm_bindgen(js_name = generatePassword)]
pub fn generate_password(
    length: usize,
    lowercase: bool,
    uppercase: bool,
    digits: bool,
    symbols: bool,
    avoid_ambiguous: bool,
) -> Result<String, JsError> {
    let o = PasswordOptions { length, lowercase, uppercase, digits, symbols, avoid_ambiguous };
    generator::generate_password(&o).map(|s| s.to_string()).map_err(js_err)
}

/// Perkiraan entropi password (bit) untuk pengaturan yang diberikan.
#[wasm_bindgen(js_name = passwordEntropy)]
pub fn password_entropy(
    length: usize,
    lowercase: bool,
    uppercase: bool,
    digits: bool,
    symbols: bool,
    avoid_ambiguous: bool,
) -> f64 {
    PasswordOptions { length, lowercase, uppercase, digits, symbols, avoid_ambiguous }.entropy_bits()
}

/// Membuat passphrase dari daftar kata EFF.
#[wasm_bindgen(js_name = generatePassphrase)]
pub fn generate_passphrase(
    words: usize,
    separator: &str,
    capitalize: bool,
    include_number: bool,
) -> Result<String, JsError> {
    let o =
        generator::PassphraseOptions { words, separator: separator.to_string(), capitalize, include_number };
    generator::generate_passphrase(&o).map(|s| s.to_string()).map_err(js_err)
}

/// Perkiraan entropi passphrase (bit).
#[wasm_bindgen(js_name = passphraseEntropy)]
pub fn passphrase_entropy(words: usize, include_number: bool) -> f64 {
    generator::PassphraseOptions { words, include_number, ..Default::default() }.entropy_bits()
}

/// Kode TOTP entri saat ini. Mengembalikan `[kode, sisa_detik, periode]` sebagai string,
/// atau error jika rahasia tidak valid.
#[wasm_bindgen(js_name = totpNow)]
pub fn totp_now(secret: &str, now_ms: f64) -> Result<Vec<String>, JsError> {
    let spec = zp_crypto::totp::TotpSpec::parse(secret).map_err(js_err)?;
    #[allow(clippy::cast_possible_truncation)]
    let (code, left) = spec.now(now_ms as i64);
    Ok(vec![code, left.to_string(), spec.period.to_string()])
}

/// Mengenkripsi data ekspor `.zpx` dengan password ekspor (parameter KDF default).
#[wasm_bindgen(js_name = exportSeal)]
pub fn export_seal(password: &str, data: &[u8]) -> Result<Vec<u8>, JsError> {
    zp_crypto::export::seal(password, data, &KdfParams::DEFAULT).map_err(js_err)
}

/// Membuka file `.zpx`.
#[wasm_bindgen(js_name = exportOpen)]
pub fn export_open(password: &str, data: &[u8]) -> Result<Vec<u8>, JsError> {
    zp_crypto::export::open(password, data).map(|z| z.to_vec()).map_err(js_err)
}
