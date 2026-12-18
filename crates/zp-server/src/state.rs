//! State bersama semua handler: koneksi database, config, jam, kunci server.

use rusqlite::Connection;
use std::sync::{Arc, Mutex};
use zp_crypto::secret::Key32;

use crate::config::Config;
use crate::error::{ApiError, ApiResult};

/// Sumber waktu (milidetik Unix). Bisa diganti di test.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// State aplikasi (murah di-clone).
#[derive(Clone)]
pub struct AppState {
    db: Arc<Mutex<Connection>>,
    /// Konfigurasi.
    pub config: Arc<Config>,
    clock: Clock,
    /// Kunci lokal server: mengenkripsi rahasia TOTP. Bukan kunci vault.
    pub server_key: Arc<Key32>,
    /// Header Content-Security-Policy (berisi hash script inline UI).
    pub csp: Arc<String>,
    /// Cek dan persiapan update.
    pub update: crate::update::SharedHub,
}

impl AppState {
    /// Membuat state.
    pub fn new(conn: Connection, config: Config, server_key: Key32, clock: Clock) -> Self {
        Self {
            db: Arc::new(Mutex::new(conn)),
            config: Arc::new(config),
            clock,
            server_key: Arc::new(server_key),
            csp: Arc::new(crate::security::CSP.to_string()),
            update: Arc::new(crate::update::UpdateHub::new(zp_release::PublicKey::embedded())),
        }
    }

    /// Mengganti kunci publik rilis (untuk test).
    pub fn with_release_key(mut self, key: Option<zp_release::PublicKey>) -> Self {
        self.update = Arc::new(crate::update::UpdateHub::new(key));
        self
    }

    /// Mengatur CSP berdasarkan `index.html` UI.
    pub fn with_ui_index(mut self, index_html: &str) -> Self {
        self.csp = Arc::new(crate::security::csp_for_index(index_html));
        self
    }

    /// Waktu sekarang (ms).
    pub fn now(&self) -> i64 {
        (self.clock)()
    }

    /// Menjalankan `f` dengan koneksi database di thread blocking
    /// (SQLite dan Argon2 tidak boleh memblokir thread async).
    pub async fn with_db<T, F>(&self, f: F) -> ApiResult<T>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> ApiResult<T> + Send + 'static,
    {
        let db = self.db.clone();
        tokio::task::spawn_blocking(move || {
            let mut guard = db.lock().map_err(|_| ApiError::Internal("db mutex poisoned".into()))?;
            f(&mut guard)
        })
        .await
        .map_err(|e| ApiError::Internal(format!("join: {e}")))?
    }
}

/// Memuat `server.key` dari folder data, atau membuatnya jika belum ada.
///
/// Di Windows isinya dilindungi DPAPI (lihat [`crate::dpapi`]). File lama
/// yang masih polos (tepat 32 byte) otomatis ditulis ulang dalam bentuk terlindungi.
pub fn load_or_create_server_key(data_dir: &std::path::Path) -> std::io::Result<Key32> {
    let path = data_dir.join("server.key");
    let bad = || std::io::Error::other("server.key rusak atau dibuat di komputer lain");
    if let Ok(raw) = std::fs::read(&path) {
        if raw.len() == 32 {
            let key = Key32::from_slice(&raw).map_err(|_| bad())?;
            if crate::dpapi::is_protected() {
                crate::dpapi::write_secret_file(&path, key.expose())?;
                tracing::info!("server.key dipindahkan ke penyimpanan DPAPI");
            }
            return Ok(key);
        }
        let plain = zeroize::Zeroizing::new(crate::dpapi::unprotect(&raw).map_err(|_| bad())?);
        return Key32::from_slice(&plain).map_err(|_| bad());
    }
    let key = Key32::generate().map_err(|_| std::io::Error::other("RNG tidak tersedia"))?;
    crate::dpapi::write_secret_file(&path, key.expose())?;
    Ok(key)
}
