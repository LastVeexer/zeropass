//! Konfigurasi dari file TOML (lihat `docs/ARCHITECTURE.md` bagian "Konfigurasi").

use serde::Deserialize;
use std::net::SocketAddr;
use std::path::PathBuf;

/// Konfigurasi lengkap server.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Alamat yang didengarkan. Wajib alamat loopback (127.0.0.1 / ::1).
    pub listen: SocketAddr,
    /// Nama host yang boleh dipakai di header `Host`, misalnya `optiplex.xxx.ts.net`.
    pub allowed_hosts: Vec<String>,
    /// Folder data (database, kunci server, backup, log).
    pub data_dir: PathBuf,
    /// Sesi berakhir jika tidak dipakai selama sekian menit.
    pub session_idle_minutes: i64,
    /// Sesi berakhir paling lambat setelah sekian jam.
    pub session_absolute_hours: i64,
    /// Setup pertama wajib memakai token dari file `setup-token.txt`.
    pub require_setup_token: bool,
    /// Entri di tempat sampah dihapus permanen setelah sekian hari.
    pub trash_retention_days: i64,
    /// Folder backup. Default `<data_dir>\\backups`. Boleh di disk lain.
    pub backup_dir: Option<PathBuf>,
    /// Backup lebih tua dari sekian hari dihapus (7 terbaru selalu disimpan).
    pub backup_retention_days: i64,
    /// Pengaturan update dari GitHub Releases (bagian `[update]`).
    pub update: UpdateConfig,
}

/// Bagian `[update]` di config.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UpdateConfig {
    /// Repo GitHub `pemilik/nama`. Kosong = cek update dimatikan.
    pub repo: String,
    /// Jarak antar cek otomatis (jam).
    pub check_interval_hours: u32,
    /// Alamat API GitHub (hanya diganti untuk test).
    pub api_base: String,
}

impl Default for UpdateConfig {
    fn default() -> Self {
        Self { repo: String::new(), check_interval_hours: 6, api_base: "https://api.github.com".into() }
    }
}

impl UpdateConfig {
    /// Apakah repo diisi.
    pub fn enabled(&self) -> bool {
        !self.repo.is_empty()
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            listen: SocketAddr::from(([127, 0, 0, 1], 8743)),
            allowed_hosts: Vec::new(),
            data_dir: PathBuf::from("zeropass-data"),
            session_idle_minutes: 30,
            session_absolute_hours: 12,
            require_setup_token: true,
            trash_retention_days: 30,
            backup_dir: None,
            backup_retention_days: 30,
            update: UpdateConfig::default(),
        }
    }
}

/// Kesalahan saat membaca atau memvalidasi konfigurasi.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// File tidak bisa dibaca.
    #[error("tidak bisa membaca {0}: {1}")]
    Read(PathBuf, std::io::Error),
    /// Isi TOML tidak valid.
    #[error("config tidak valid: {0}")]
    Parse(#[from] toml::de::Error),
    /// Nilai tidak diizinkan.
    #[error("config tidak valid: {0}")]
    Invalid(&'static str),
}

impl Config {
    /// Membaca config dari file; jika file tidak ada, memakai default.
    pub fn load(path: Option<&std::path::Path>) -> Result<Self, ConfigError> {
        let cfg: Config = match path {
            Some(p) => {
                let text = std::fs::read_to_string(p).map_err(|e| ConfigError::Read(p.to_path_buf(), e))?;
                toml::from_str(&text)?
            }
            None => Config::default(),
        };
        cfg.validate()?;
        Ok(cfg)
    }

    /// Aturan keamanan yang tidak boleh dilanggar.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if !self.listen.ip().is_loopback() {
            return Err(ConfigError::Invalid(
                "listen harus alamat loopback (127.0.0.1); akses luar lewat tailscale serve",
            ));
        }
        if !(5..=24 * 60).contains(&self.session_idle_minutes) {
            return Err(ConfigError::Invalid("session_idle_minutes harus 5..1440"));
        }
        if !(1..=24 * 30).contains(&self.session_absolute_hours) {
            return Err(ConfigError::Invalid("session_absolute_hours harus 1..720"));
        }
        if !(1..=365).contains(&self.trash_retention_days) {
            return Err(ConfigError::Invalid("trash_retention_days harus 1..365"));
        }
        if !(7..=3650).contains(&self.backup_retention_days) {
            return Err(ConfigError::Invalid("backup_retention_days harus 7..3650"));
        }
        let u = &self.update;
        let repo_ok = u.repo.is_empty()
            || (u.repo.len() <= 100
                && u.repo.split('/').count() == 2
                && u.repo.split('/').all(|p| {
                    !p.is_empty()
                        && p != "."
                        && p != ".."
                        && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
                }));
        if !repo_ok {
            return Err(ConfigError::Invalid("update.repo harus berbentuk pemilik/nama"));
        }
        if !(1..=168).contains(&u.check_interval_hours) {
            return Err(ConfigError::Invalid("update.check_interval_hours harus 1..168"));
        }
        let loopback_http = u.api_base.starts_with("http://127.0.0.1:");
        if !(u.api_base.starts_with("https://") || loopback_http) || u.api_base.ends_with('/') {
            return Err(ConfigError::Invalid("update.api_base harus https:// tanpa / di akhir"));
        }
        Ok(())
    }

    /// Folder backup yang dipakai.
    pub fn backup_dir(&self) -> PathBuf {
        self.backup_dir.clone().unwrap_or_else(|| crate::backup::default_dir(&self.data_dir))
    }

    /// Folder log.
    pub fn log_dir(&self) -> PathBuf {
        self.data_dir.join("logs")
    }

    /// Path file database.
    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("zeropass.db")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_loopback() {
        let c = Config {
            listen: "0.0.0.0:8743".parse().unwrap_or(Config::default().listen),
            ..Config::default()
        };
        assert!(c.validate().is_err());
    }

    #[test]
    fn parses_toml() -> Result<(), ConfigError> {
        let c: Config = toml::from_str("listen = \"127.0.0.1:9000\"\nallowed_hosts = [\"a.ts.net\"]\n")?;
        c.validate()?;
        assert_eq!(c.listen.port(), 9000);
        assert_eq!(c.session_idle_minutes, 30);
        Ok(())
    }

    #[test]
    fn update_section() -> Result<(), ConfigError> {
        let c: Config = toml::from_str("[update]\nrepo = \"LastVeexer/zeropass\"\n")?;
        c.validate()?;
        assert!(c.update.enabled());
        assert_eq!(c.update.check_interval_hours, 6);
        for bad in ["a", "a/b/c", "../x", "a/..", "a b/c"] {
            let c: Config = toml::from_str(&format!("[update]\nrepo = \"{bad}\"\n"))?;
            assert!(c.validate().is_err(), "{bad}");
        }
        let c: Config = toml::from_str("[update]\napi_base = \"http://evil.example\"\n")?;
        assert!(c.validate().is_err());
        Ok(())
    }

    #[test]
    fn unknown_keys_rejected() {
        assert!(toml::from_str::<Config>("lisen = \"x\"").is_err());
    }
}
