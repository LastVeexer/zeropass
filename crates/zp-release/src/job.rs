//! Berkas yang dipakai bersama server dan `zeropass-updater.exe`.
//!
//! ```text
//! <data_dir>\update\    ← ditulis server (akun zeropass): zip, manifest.json, manifest.sig, request.json
//! <data_dir>\updater\   ← milik updater (SYSTEM), server hanya membaca: status.json, log
//! ```
//!
//! Updater **tidak mempercayai** isi folder `update\`: semua diverifikasi ulang
//! dengan kunci publik yang tertanam di updater itu sendiri.

use serde::{Deserialize, Serialize};

/// Folder staging yang ditulis server.
pub const UPDATE_DIR: &str = "update";
/// Folder milik updater (status dan log).
pub const UPDATER_DIR: &str = "updater";
/// Permintaan update dari server.
pub const REQUEST_FILE: &str = "request.json";
/// Status pekerjaan update terakhir (ditulis updater).
pub const STATUS_FILE: &str = "status.json";
/// Nama file manifest di staging.
pub const MANIFEST_FILE: &str = "manifest.json";
/// Nama file tanda tangan di staging.
pub const SIG_FILE: &str = "manifest.sig";

/// Permintaan update (ditulis server setelah semua verifikasi lulus).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Request {
    /// Id acak (32 hex) supaya satu permintaan hanya diproses sekali.
    pub id: String,
    /// Versi tujuan.
    pub version: String,
    /// Versi yang sedang berjalan saat diminta.
    pub from_version: String,
    /// Nama file backup database pra-update (di folder backup).
    pub backup: Option<String>,
    /// Waktu permintaan (ms Unix).
    pub requested_at: i64,
}

impl Request {
    /// Validasi format (tanpa menyentuh file).
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.id.len() != 32 || !self.id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("id tidak valid");
        }
        crate::Version::parse(&self.version).map_err(|_| "versi tidak valid")?;
        crate::Version::parse(&self.from_version).map_err(|_| "versi asal tidak valid")?;
        if let Some(b) = &self.backup
            && !is_backup_name(b)
        {
            return Err("nama backup tidak valid");
        }
        Ok(())
    }
}

/// Nama backup yang aman: `zeropass-<...>.db`, hanya huruf/angka/`-`/`.`, tanpa pemisah folder.
pub fn is_backup_name(name: &str) -> bool {
    name.starts_with("zeropass-")
        && name.ends_with(".db")
        && name.len() <= 100
        && !name.contains("..")
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
}

/// Tahap pekerjaan update.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    /// Sedang berjalan.
    Running,
    /// Berhasil; versi baru berjalan.
    Done,
    /// Gagal sebelum exe diganti (tidak ada yang berubah).
    Failed,
    /// Versi baru gagal start; versi lama dan database dipulihkan.
    RolledBack,
}

/// Status pekerjaan (ditulis updater).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Status {
    /// Id permintaan.
    pub id: String,
    /// Tahap.
    pub state: JobState,
    /// Versi tujuan.
    pub version: String,
    /// Pesan untuk pengguna (Bahasa Indonesia).
    pub message: String,
    /// Waktu terakhir diperbarui (ms Unix).
    pub updated_at: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_names() {
        assert!(is_backup_name("zeropass-20261218-010203-pre-update-0.1.0.db"));
        for bad in [
            "../zeropass-x.db",
            "zeropass-..\\x.db",
            "zeropass-a/b.db",
            "x.db",
            "zeropass-x.exe",
            "zeropass-a b.db",
        ] {
            assert!(!is_backup_name(bad), "{bad}");
        }
    }

    #[test]
    fn request_validation() {
        let ok = Request {
            id: "0123456789abcdef0123456789abcdef".into(),
            version: "0.2.0".into(),
            from_version: "0.1.0".into(),
            backup: Some("zeropass-20261218-010203-pre-update-0.1.0.db".into()),
            requested_at: 1,
        };
        assert!(ok.validate().is_ok());
        assert!(Request { id: "x".into(), ..ok.clone() }.validate().is_err());
        assert!(Request { backup: Some("..\\..\\Windows\\x.db".into()), ..ok }.validate().is_err());
    }
}
