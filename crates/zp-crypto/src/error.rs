//! Tipe error tunggal untuk seluruh crate.
//!
//! Pesan error sengaja tidak memuat data rahasia apa pun.

use thiserror::Error;

/// Semua kegagalan yang bisa terjadi di `zp-crypto`.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum Error {
    /// Parameter Argon2id di bawah batas minimum (bisa jadi server mencoba menurunkan keamanan).
    #[error("parameter KDF terlalu lemah atau tidak valid")]
    WeakKdfParams,
    /// Argon2id gagal dijalankan (misalnya memori tidak cukup).
    #[error("turunan kunci gagal")]
    Kdf,
    /// Data terenkripsi rusak, diubah, memakai kunci yang salah, atau konteks (AAD) salah.
    #[error("dekripsi gagal: kunci salah atau data rusak")]
    Decrypt,
    /// Enkripsi gagal (seharusnya tidak pernah terjadi).
    #[error("enkripsi gagal")]
    Encrypt,
    /// Format blob tidak dikenal atau terlalu pendek.
    #[error("format data tidak valid")]
    InvalidFormat,
    /// Panjang kunci atau salt tidak sesuai.
    #[error("panjang kunci tidak valid")]
    InvalidLength,
    /// Recovery Key salah ketik atau tidak valid.
    #[error("Recovery Key tidak valid")]
    InvalidRecoveryKey,
    /// Pengaturan generator password tidak masuk akal.
    #[error("pengaturan generator tidak valid")]
    InvalidGeneratorOptions,
    /// Sistem operasi/browser tidak bisa memberikan angka acak.
    #[error("sumber angka acak tidak tersedia")]
    Random,
}

/// Alias `Result` dengan [`Error`] milik crate ini.
pub type Result<T> = core::result::Result<T, Error>;
