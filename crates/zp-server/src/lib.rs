//! # zp-server
//!
//! Server ZeroPass (`zeropass.exe`). Tugasnya sengaja sempit:
//! menyimpan blob terenkripsi, mengatur login/sesi, dan menjaga akses.
//! Server **tidak pernah** melihat master password, Vault Key, atau isi vault.
//!
//! Urutan membaca: [`config`] → [`db`] → [`state`] → [`error`] →
//! [`security`] → [`auth`] → [`totp`] → [`routes`].

pub mod auth;
pub mod config;
pub mod db;
pub mod error;
pub mod routes;
pub mod security;
pub mod state;
pub mod totp;
pub mod util;

pub use routes::router;
pub use state::AppState;

/// Versi server (ditampilkan di `/api/health`).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
