//! # zp-crypto
//!
//! Inti kriptografi ZeroPass. Semua operasi rahasia (turunan kunci,
//! enkripsi, pembungkusan kunci) ada di crate ini, lalu dipakai oleh
//! browser (lewat WebAssembly, lihat crate `zp-crypto-wasm`) dan oleh
//! server/alat rilis secara native.
//!
//! Spesifikasi lengkap: `docs/CRYPTO.md`. Urutan membaca modul yang
//! disarankan: [`secret`] → [`random`] → [`kdf`] → [`aead`] → [`keys`]
//! → [`item`] → [`generator`] → [`totp`] → [`export`].

pub mod aead;
pub mod error;
pub mod export;
pub mod generator;
pub mod item;
pub mod kdf;
pub mod keys;
pub mod random;
pub mod secret;
pub mod totp;

pub use error::{Error, Result};

/// Versi format kriptografi yang ditulis oleh crate ini (lihat `docs/CRYPTO.md`).
pub const FORMAT_VERSION: u8 = 0x01;
