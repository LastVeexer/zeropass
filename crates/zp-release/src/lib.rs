//! # zp-release
//!
//! Format rilis ZeroPass dan verifikasinya (lihat `docs/UPDATE.md`).
//!
//! Setiap rilis membawa `manifest.json` dan `manifest.sig`. Tanda tangannya
//! **hybrid**: Ed25519 *dan* ML-DSA-65 (FIPS 204) harus sama-sama valid.
//! Jika salah satu algoritma suatu hari dipatahkan (misalnya Ed25519 oleh
//! komputer kuantum), yang lain tetap melindungi.
//!
//! Kunci publik ditanam ke `zeropass.exe` dan `zeropass-updater.exe` lewat
//! file `release.pub` di crate ini. Selama file itu kosong, update dimatikan.

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use ml_dsa::{EncodedVerifyingKey, MlDsa65};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Konteks domain-separation untuk tanda tangan rilis.
pub const CONTEXT: &[u8] = b"zeropass-release-v1";
/// Baris pertama file kunci publik.
pub const PUBKEY_HEADER: &str = "zeropass-release-pubkey-v1";
/// Nama produk di manifest.
pub const PRODUCT: &str = "zeropass";
/// Nama file exe utama di dalam zip rilis.
pub const EXE_NAME: &str = "zeropass.exe";
/// Nama file updater di dalam zip rilis.
pub const UPDATER_NAME: &str = "zeropass-updater.exe";
/// Ukuran zip maksimum yang diterima (64 MiB).
pub const MAX_ZIP_SIZE: u64 = 64 * 1024 * 1024;
/// Ukuran manifest/tanda tangan maksimum yang diterima.
pub const MAX_META_SIZE: usize = 64 * 1024;

/// Kunci publik rilis yang ditanam saat build (kosong = update dimatikan).
pub const EMBEDDED_PUBKEY: &str = include_str!("../release.pub");

/// Kesalahan verifikasi rilis.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    /// Kunci publik tidak valid.
    #[error("kunci publik rilis tidak valid")]
    BadPublicKey,
    /// File tanda tangan tidak valid.
    #[error("file tanda tangan tidak valid")]
    BadSignatureFile,
    /// Tanda tangan dibuat dengan kunci lain.
    #[error("rilis ditandatangani kunci lain ({0})")]
    WrongKey(String),
    /// Tanda tangan Ed25519 tidak valid.
    #[error("tanda tangan Ed25519 tidak valid")]
    Ed25519,
    /// Tanda tangan ML-DSA-65 tidak valid.
    #[error("tanda tangan ML-DSA-65 tidak valid")]
    MlDsa,
    /// Manifest tidak valid.
    #[error("manifest tidak valid: {0}")]
    BadManifest(&'static str),
    /// Versi tidak valid.
    #[error("versi tidak valid: {0}")]
    BadVersion(String),
}

/// Hasil fungsi crate ini.
pub type Result<T> = std::result::Result<T, Error>;

// ---------------------------------------------------------------------------
// Versi

/// Versi `MAJOR.MINOR.PATCH` (tanpa prerelease).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u64, pub u64, pub u64);

impl Version {
    /// Mengurai `1.2.3` (awalan `v` diterima).
    pub fn parse(s: &str) -> Result<Self> {
        let t = s.trim();
        let t = t.strip_prefix('v').unwrap_or(t);
        let parts: Vec<&str> = t.split('.').collect();
        let num = |p: &str| -> Result<u64> {
            if p.is_empty()
                || p.len() > 9
                || !p.bytes().all(|b| b.is_ascii_digit())
                || (p.len() > 1 && p.starts_with('0'))
            {
                return Err(Error::BadVersion(s.to_string()));
            }
            p.parse().map_err(|_| Error::BadVersion(s.to_string()))
        };
        match parts.as_slice() {
            [a, b, c] => Ok(Self(num(a)?, num(b)?, num(c)?)),
            _ => Err(Error::BadVersion(s.to_string())),
        }
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

// ---------------------------------------------------------------------------
// Kunci publik

/// Kunci publik rilis (Ed25519 + ML-DSA-65).
#[derive(Clone, PartialEq, Eq)]
pub struct PublicKey {
    ed25519: [u8; 32],
    ml_dsa: Vec<u8>,
}

impl std::fmt::Debug for PublicKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PublicKey({})", self.key_id())
    }
}

impl PublicKey {
    /// Membuat dari byte mentah (memeriksa keduanya bisa di-decode).
    pub fn from_parts(ed25519: [u8; 32], ml_dsa: Vec<u8>) -> Result<Self> {
        ed25519_dalek::VerifyingKey::from_bytes(&ed25519).map_err(|_| Error::BadPublicKey)?;
        EncodedVerifyingKey::<MlDsa65>::try_from(ml_dsa.as_slice()).map_err(|_| Error::BadPublicKey)?;
        Ok(Self { ed25519, ml_dsa })
    }

    /// Mengurai format teks `release.pub`.
    pub fn parse(text: &str) -> Result<Self> {
        let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
        if lines.next() != Some(PUBKEY_HEADER) {
            return Err(Error::BadPublicKey);
        }
        let mut ed = None;
        let mut ml = None;
        for l in lines {
            let (k, v) = l.split_once(' ').ok_or(Error::BadPublicKey)?;
            let bytes = B64.decode(v.trim()).map_err(|_| Error::BadPublicKey)?;
            match k {
                "ed25519" => {
                    ed = Some(<[u8; 32]>::try_from(bytes.as_slice()).map_err(|_| Error::BadPublicKey)?)
                }
                "ml-dsa-65" => ml = Some(bytes),
                _ => return Err(Error::BadPublicKey),
            }
        }
        Self::from_parts(ed.ok_or(Error::BadPublicKey)?, ml.ok_or(Error::BadPublicKey)?)
    }

    /// Kunci yang ditanam di exe ini, jika ada.
    pub fn embedded() -> Option<Self> {
        if EMBEDDED_PUBKEY.trim().is_empty() { None } else { Self::parse(EMBEDDED_PUBKEY).ok() }
    }

    /// Format teks untuk `release.pub`.
    pub fn to_text(&self) -> String {
        format!(
            "{PUBKEY_HEADER}\n# key_id {}\ned25519 {}\nml-dsa-65 {}\n",
            self.key_id(),
            B64.encode(self.ed25519),
            B64.encode(&self.ml_dsa)
        )
    }

    /// Sidik jari pendek (16 hex) untuk ditampilkan dan dicocokkan.
    pub fn key_id(&self) -> String {
        let mut h = Sha256::new();
        h.update(self.ed25519);
        h.update(&self.ml_dsa);
        h.finalize().iter().take(8).map(|b| format!("{b:02x}")).collect()
    }
}

// ---------------------------------------------------------------------------
// Tanda tangan

/// Isi `manifest.sig` (JSON).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct SignatureFile {
    /// Sidik jari kunci penanda tangan.
    pub key_id: String,
    /// Tanda tangan Ed25519 (base64).
    pub ed25519: String,
    /// Tanda tangan ML-DSA-65 (base64).
    pub ml_dsa_65: String,
}

/// Pesan yang ditandatangani Ed25519 (Ed25519 murni tidak punya parameter konteks).
pub fn ed25519_message(manifest: &[u8]) -> Vec<u8> {
    let mut m = Vec::with_capacity(CONTEXT.len() + 1 + manifest.len());
    m.extend_from_slice(CONTEXT);
    m.push(0);
    m.extend_from_slice(manifest);
    m
}

/// Memeriksa kedua tanda tangan atas byte `manifest.json` persis seperti diunduh.
pub fn verify_signature(pk: &PublicKey, manifest: &[u8], sig_json: &[u8]) -> Result<()> {
    if sig_json.len() > MAX_META_SIZE || manifest.len() > MAX_META_SIZE {
        return Err(Error::BadSignatureFile);
    }
    let sig: SignatureFile = serde_json::from_slice(sig_json).map_err(|_| Error::BadSignatureFile)?;
    let id = pk.key_id();
    if sig.key_id != id {
        return Err(Error::WrongKey(sig.key_id));
    }
    // Ed25519 (verify_strict: tolak tanda tangan yang malleable).
    let ed_sig = B64.decode(&sig.ed25519).map_err(|_| Error::BadSignatureFile)?;
    let ed_sig = ed25519_dalek::Signature::from_slice(&ed_sig).map_err(|_| Error::BadSignatureFile)?;
    let ed_pk = ed25519_dalek::VerifyingKey::from_bytes(&pk.ed25519).map_err(|_| Error::BadPublicKey)?;
    ed_pk.verify_strict(&ed25519_message(manifest), &ed_sig).map_err(|_| Error::Ed25519)?;
    // ML-DSA-65 dengan konteks FIPS 204.
    let ml_sig = B64.decode(&sig.ml_dsa_65).map_err(|_| Error::BadSignatureFile)?;
    let ml_sig =
        ml_dsa::Signature::<MlDsa65>::try_from(ml_sig.as_slice()).map_err(|_| Error::BadSignatureFile)?;
    let enc =
        EncodedVerifyingKey::<MlDsa65>::try_from(pk.ml_dsa.as_slice()).map_err(|_| Error::BadPublicKey)?;
    let ml_pk = ml_dsa::VerifyingKey::<MlDsa65>::decode(&enc);
    if !ml_pk.verify_with_context(manifest, CONTEXT, &ml_sig) {
        return Err(Error::MlDsa);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Manifest

/// Isi `manifest.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// Selalu `"zeropass"`.
    pub product: String,
    /// Versi rilis, mis. `"1.0.0"`.
    pub version: String,
    /// Tanggal rilis (UTC, `YYYY-MM-DD`).
    pub released_at: String,
    /// Nama file zip di GitHub Release.
    pub zip: String,
    /// SHA-256 zip (hex huruf kecil).
    pub sha256: String,
    /// Ukuran zip (byte).
    pub size: u64,
    /// Versi terendah yang boleh langsung update ke rilis ini.
    pub min_version: String,
    /// Catatan rilis (teks biasa).
    pub notes: String,
}

impl Manifest {
    /// Versi rilis.
    pub fn version(&self) -> Result<Version> {
        Version::parse(&self.version)
    }

    /// Validasi isi manifest.
    pub fn validate(&self) -> Result<()> {
        if self.product != PRODUCT {
            return Err(Error::BadManifest("produk bukan zeropass"));
        }
        let v = self.version()?;
        let min = Version::parse(&self.min_version)?;
        if min > v {
            return Err(Error::BadManifest("min_version lebih tinggi dari versi"));
        }
        if self.zip != zip_name(&self.version) {
            return Err(Error::BadManifest("nama zip tidak sesuai versi"));
        }
        if self.sha256.len() != 64 || !self.sha256.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(Error::BadManifest("sha256 tidak valid"));
        }
        if self.size == 0 || self.size > MAX_ZIP_SIZE {
            return Err(Error::BadManifest("ukuran zip tidak wajar"));
        }
        if self.notes.len() > 16 * 1024 || self.released_at.len() > 32 {
            return Err(Error::BadManifest("teks terlalu panjang"));
        }
        Ok(())
    }

    /// Apakah rilis ini boleh dipasang di atas versi `current`.
    pub fn check_upgrade_from(&self, current: Version) -> Result<()> {
        let v = self.version()?;
        if v <= current {
            return Err(Error::BadManifest("versi rilis tidak lebih baru (anti-downgrade)"));
        }
        if current < Version::parse(&self.min_version)? {
            return Err(Error::BadManifest("versi saat ini terlalu lama; pasang versi perantara dulu"));
        }
        Ok(())
    }
}

/// Nama zip rilis untuk suatu versi.
pub fn zip_name(version: &str) -> String {
    format!("zeropass-{version}-windows-x64.zip")
}

/// Verifikasi lengkap: tanda tangan lalu isi manifest.
pub fn verify_release(pk: &PublicKey, manifest: &[u8], sig_json: &[u8]) -> Result<Manifest> {
    verify_signature(pk, manifest, sig_json)?;
    let m: Manifest = serde_json::from_slice(manifest).map_err(|_| Error::BadManifest("JSON tidak valid"))?;
    m.validate()?;
    Ok(m)
}

/// SHA-256 hex huruf kecil.
pub fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

// ---------------------------------------------------------------------------
// Penanda tangan (dipakai alat `zp-release` dan test)

/// Kunci privat rilis: dua seed 32 byte. Dibuang dari memori saat di-drop.
pub struct SigningKeys {
    ed_seed: [u8; 32],
    ml_seed: [u8; 32],
}

impl Drop for SigningKeys {
    fn drop(&mut self) {
        // Hapus seed dari memori; black_box mencegah penulisan nol dioptimasi hilang.
        self.ed_seed.fill(0);
        self.ml_seed.fill(0);
        std::hint::black_box(&self.ed_seed);
        std::hint::black_box(&self.ml_seed);
    }
}

impl SigningKeys {
    /// Dari 64 byte seed (32 Ed25519 + 32 ML-DSA).
    pub fn from_seeds(ed_seed: [u8; 32], ml_seed: [u8; 32]) -> Self {
        Self { ed_seed, ml_seed }
    }

    /// 64 byte seed untuk disimpan terenkripsi.
    pub fn to_bytes(&self) -> [u8; 64] {
        let mut out = [0u8; 64];
        out[..32].copy_from_slice(&self.ed_seed);
        out[32..].copy_from_slice(&self.ml_seed);
        out
    }

    /// Kunci publik pasangannya.
    pub fn public(&self) -> PublicKey {
        let ed = ed25519_dalek::SigningKey::from_bytes(&self.ed_seed).verifying_key().to_bytes();
        let ml =
            ml_dsa::ExpandedSigningKey::<MlDsa65>::from_seed(&self.ml_seed.into()).verifying_key().encode();
        PublicKey { ed25519: ed, ml_dsa: ml.to_vec() }
    }

    /// Menandatangani byte `manifest.json`, menghasilkan isi `manifest.sig`.
    pub fn sign(&self, manifest: &[u8]) -> Result<Vec<u8>> {
        use ed25519_dalek::Signer as _;
        let ed = ed25519_dalek::SigningKey::from_bytes(&self.ed_seed).sign(&ed25519_message(manifest));
        let ml = ml_dsa::ExpandedSigningKey::<MlDsa65>::from_seed(&self.ml_seed.into())
            .sign_deterministic(manifest, CONTEXT)
            .map_err(|_| Error::MlDsa)?;
        let sig = SignatureFile {
            key_id: self.public().key_id(),
            ed25519: B64.encode(ed.to_bytes()),
            ml_dsa_65: B64.encode(ml.encode()),
        };
        serde_json::to_vec_pretty(&sig).map_err(|_| Error::BadSignatureFile)
    }
}

pub mod job;

#[cfg(test)]
mod tests;
