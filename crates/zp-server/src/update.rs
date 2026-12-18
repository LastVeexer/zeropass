//! Cek dan persiapan update dari GitHub Releases (lihat `docs/UPDATE.md`).
//!
//! Server **tidak** mengganti exe-nya sendiri (akun `zeropass` tidak punya izin
//! menulis ke `Program Files`). Server hanya:
//! 1. mengunduh `manifest.json` + `manifest.sig` + zip dari rilis terbaru,
//! 2. memverifikasi tanda tangan hybrid, versi, dan SHA-256,
//! 3. membuat backup database pra-update,
//! 4. menaruh semuanya di `<data_dir>\update\` beserta `request.json`.
//!
//! Task `ZeroPass Updater` (berjalan sebagai SYSTEM tiap menit) lalu memverifikasi
//! ulang semuanya dengan kunci yang tertanam di updater, mengganti exe, dan
//! melakukan rollback otomatis jika versi baru gagal start.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use zp_release::job::{self, JobState, Request, Status};
use zp_release::{Manifest, PublicKey, Version};

use crate::config::Config;

/// Nama file token GitHub (terenkripsi DPAPI) di folder data.
pub const TOKEN_FILE: &str = "github-token.dpapi";

/// Rilis terbaru yang sudah terverifikasi.
#[derive(Debug, Clone)]
pub struct Release {
    /// Manifest terverifikasi.
    pub manifest: Manifest,
    manifest_bytes: Vec<u8>,
    sig_bytes: Vec<u8>,
    zip_url: String,
}

/// Ringkasan hasil cek terakhir (untuk UI).
#[derive(Debug, Clone, Default, Serialize)]
pub struct CheckInfo {
    /// Waktu cek terakhir (ms).
    pub checked_at: Option<i64>,
    /// Versi terbaru di GitHub (terverifikasi).
    pub latest_version: Option<String>,
    /// Tanggal rilis terbaru.
    pub released_at: Option<String>,
    /// Catatan rilis.
    pub notes: Option<String>,
    /// Ada versi lebih baru yang boleh dipasang.
    pub available: bool,
    /// Alasan versi terbaru tidak bisa dipasang langsung (mis. min_version).
    pub blocked: Option<String>,
    /// Pesan error cek terakhir.
    pub error: Option<String>,
}

/// State update bersama (di dalam `AppState`).
pub struct UpdateHub {
    client: reqwest::Client,
    key: Option<PublicKey>,
    info: tokio::sync::Mutex<(CheckInfo, Option<Release>)>,
    busy: tokio::sync::Mutex<()>,
}

impl std::fmt::Debug for UpdateHub {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdateHub").field("key", &self.key).finish_non_exhaustive()
    }
}

/// Kesalahan update (pesan untuk pengguna).
#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    /// Pesan biasa.
    #[error("{0}")]
    Msg(String),
}

fn err(m: impl Into<String>) -> UpdateError {
    UpdateError::Msg(m.into())
}

/// Versi exe ini.
pub fn current_version() -> Version {
    Version::parse(crate::VERSION).unwrap_or(Version(0, 0, 0))
}

impl UpdateHub {
    /// Membuat hub dengan kunci publik rilis (biasanya [`PublicKey::embedded`]).
    pub fn new(key: Option<PublicKey>) -> Self {
        // rustls butuh penyedia kripto; gagal jika sudah dipasang (abaikan).
        // Dipakai `ring` (bukan aws-lc-rs) supaya build Windows tidak butuh CMake/NASM.
        // Akibatnya TLS ke GitHub belum memakai ML-KEM; keaslian rilis tetap dijamin
        // tanda tangan hybrid Ed25519 + ML-DSA-65 pada manifest.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let client = reqwest::Client::builder()
            .user_agent(concat!("zeropass/", env!("CARGO_PKG_VERSION")))
            .timeout(std::time::Duration::from_secs(120))
            .connect_timeout(std::time::Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::limited(5))
            .https_only(false)
            .build()
            .unwrap_or_default();
        Self {
            client,
            key,
            info: tokio::sync::Mutex::new((CheckInfo::default(), None)),
            busy: tokio::sync::Mutex::new(()),
        }
    }

    /// Sidik jari kunci rilis yang tertanam.
    pub fn key_id(&self) -> Option<String> {
        self.key.as_ref().map(PublicKey::key_id)
    }

    /// Hasil cek terakhir.
    pub async fn info(&self) -> CheckInfo {
        self.info.lock().await.0.clone()
    }

    /// Mengecek rilis terbaru dan menyimpan hasilnya.
    pub async fn check(&self, cfg: &Config, now: i64) -> CheckInfo {
        let res = self.fetch_latest(cfg).await;
        let mut guard = self.info.lock().await;
        let mut info = CheckInfo { checked_at: Some(now), ..CheckInfo::default() };
        match res {
            Ok(rel) => {
                let m = &rel.manifest;
                info.latest_version = Some(m.version.clone());
                info.released_at = Some(m.released_at.clone());
                info.notes = Some(m.notes.clone());
                let newer = m.version().map(|v| v > current_version()).unwrap_or(false);
                match m.check_upgrade_from(current_version()) {
                    Ok(()) => info.available = true,
                    Err(e) if newer => info.blocked = Some(e.to_string()),
                    Err(_) => {}
                }
                *guard = (info.clone(), Some(rel));
            }
            Err(e) => {
                tracing::warn!(error = %e, "cek update gagal");
                info.error = Some(e.to_string());
                *guard = (info.clone(), None);
            }
        }
        info
    }

    /// Cek otomatis jika sudah waktunya.
    pub async fn check_if_due(&self, cfg: &Config, now: i64) {
        if !cfg.update.enabled() || self.key.is_none() || !token_path(cfg).exists() {
            return;
        }
        let last = self.info.lock().await.0.checked_at;
        let interval = i64::from(cfg.update.check_interval_hours) * 3_600_000;
        if last.is_none_or(|t| now - t >= interval) {
            self.check(cfg, now).await;
        }
    }

    async fn get(&self, url: &str, token: &str, accept: &str, limit: u64) -> Result<Vec<u8>, UpdateError> {
        let mut resp = self
            .client
            .get(url)
            .header("Accept", accept)
            .header("Authorization", format!("Bearer {token}"))
            .header("X-GitHub-Api-Version", "2022-11-28")
            .send()
            .await
            .map_err(|e| err(format!("tidak bisa menghubungi GitHub: {e}")))?;
        match resp.status().as_u16() {
            200 => {}
            401 => return Err(err("token GitHub ditolak (salah atau kedaluwarsa)")),
            403 | 429 => return Err(err("GitHub menolak permintaan (batas rate atau izin token)")),
            404 => return Err(err("rilis tidak ditemukan (cek nama repo dan izin token: Contents read)")),
            s => return Err(err(format!("GitHub membalas status {s}"))),
        }
        if resp.content_length().is_some_and(|n| n > limit) {
            return Err(err("file dari GitHub terlalu besar"));
        }
        let mut out = Vec::new();
        while let Some(chunk) = resp.chunk().await.map_err(|e| err(format!("unduhan terputus: {e}")))? {
            out.extend_from_slice(&chunk);
            if out.len() as u64 > limit {
                return Err(err("file dari GitHub terlalu besar"));
            }
        }
        Ok(out)
    }

    async fn fetch_latest(&self, cfg: &Config) -> Result<Release, UpdateError> {
        let key =
            self.key.as_ref().ok_or_else(|| err("build ini tidak punya kunci rilis (release.pub kosong)"))?;
        if !cfg.update.enabled() {
            return Err(err("repo update belum diatur di config.toml ([update] repo)"));
        }
        let token = read_token(cfg)?.ok_or_else(|| err("token GitHub belum diisi"))?;
        let url = format!("{}/repos/{}/releases/latest", cfg.update.api_base, cfg.update.repo);
        let body = self.get(&url, &token, "application/vnd.github+json", 2 * 1024 * 1024).await?;
        let rel: GhRelease =
            serde_json::from_slice(&body).map_err(|_| err("respons GitHub tidak dikenali"))?;
        let asset = |name: &str| rel.assets.iter().find(|a| a.name == name);
        let man = asset(job::MANIFEST_FILE).ok_or_else(|| err("rilis tidak punya manifest.json"))?;
        let sig = asset(job::SIG_FILE).ok_or_else(|| err("rilis tidak punya manifest.sig"))?;
        let octet = "application/octet-stream";
        let limit = zp_release::MAX_META_SIZE as u64;
        let manifest_bytes = self.get(&man.url, &token, octet, limit).await?;
        let sig_bytes = self.get(&sig.url, &token, octet, limit).await?;
        let manifest = zp_release::verify_release(key, &manifest_bytes, &sig_bytes)
            .map_err(|e| err(format!("rilis DITOLAK: {e}")))?;
        let zip =
            asset(&manifest.zip).ok_or_else(|| err("rilis tidak punya file zip yang disebut manifest"))?;
        Ok(Release { manifest, manifest_bytes, sig_bytes, zip_url: zip.url.clone() })
    }

    /// Mengunduh, memverifikasi, dan menaruh update untuk updater.
    /// `make_backup` membuat backup database dan mengembalikan nama filenya.
    pub async fn stage<F>(&self, cfg: &Config, now: i64, make_backup: F) -> Result<Request, UpdateError>
    where
        F: AsyncFnOnce(String) -> Result<String, UpdateError>,
    {
        let _busy = self.busy.try_lock().map_err(|_| err("update lain sedang disiapkan"))?;
        if job_pending(cfg) {
            return Err(err("update sebelumnya masih menunggu updater"));
        }
        // Ambil ulang dan verifikasi ulang (jangan percaya cache).
        let rel = self.fetch_latest(cfg).await?;
        rel.manifest.check_upgrade_from(current_version()).map_err(|e| err(e.to_string()))?;
        let token = read_token(cfg)?.ok_or_else(|| err("token GitHub belum diisi"))?;
        let zip =
            self.get(&rel.zip_url, &token, "application/octet-stream", zp_release::MAX_ZIP_SIZE).await?;
        if zip.len() as u64 != rel.manifest.size || zp_release::sha256_hex(&zip) != rel.manifest.sha256 {
            return Err(err("file zip tidak cocok dengan manifest (rusak atau dimodifikasi)"));
        }
        let backup = make_backup(format!("pre-update-{}", crate::VERSION)).await?;
        let req = Request {
            id: zp_crypto::random::array::<16>()
                .map(|b| crate::util::hex(&b))
                .map_err(|e| err(e.to_string()))?,
            version: rel.manifest.version.clone(),
            from_version: crate::VERSION.to_string(),
            backup: Some(backup),
            requested_at: now,
        };
        let dir = update_dir(cfg);
        let files = vec![
            (rel.manifest.zip.clone(), zip),
            (job::MANIFEST_FILE.to_string(), rel.manifest_bytes.clone()),
            (job::SIG_FILE.to_string(), rel.sig_bytes.clone()),
            (job::REQUEST_FILE.to_string(), serde_json::to_vec_pretty(&req).map_err(|e| err(e.to_string()))?),
        ];
        tokio::task::spawn_blocking(move || write_stage(&dir, &files))
            .await
            .map_err(|e| err(e.to_string()))?
            .map_err(|e| err(format!("gagal menulis file update: {e}")))?;
        tracing::info!(version = %req.version, id = %req.id, "update disiapkan untuk updater");
        Ok(req)
    }
}

/// Menulis file staging; `request.json` terakhir dan atomik (tmp + rename).
fn write_stage(dir: &Path, files: &[(String, Vec<u8>)]) -> std::io::Result<()> {
    clear_dir(dir)?;
    std::fs::create_dir_all(dir)?;
    for (name, data) in files {
        let tmp = dir.join(format!("{name}.tmp"));
        std::fs::write(&tmp, data)?;
        crate::util::retry_io(|| std::fs::rename(&tmp, dir.join(name)))?;
    }
    Ok(())
}

fn clear_dir(dir: &Path) -> std::io::Result<()> {
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            if e.file_type().is_ok_and(|t| t.is_file()) {
                let p = e.path();
                crate::util::retry_io(|| std::fs::remove_file(&p))?;
            }
        }
    }
    Ok(())
}

#[derive(Deserialize)]
struct GhRelease {
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    url: String,
}

/// Folder staging update.
pub fn update_dir(cfg: &Config) -> PathBuf {
    cfg.data_dir.join(job::UPDATE_DIR)
}

/// Path token GitHub.
pub fn token_path(cfg: &Config) -> PathBuf {
    cfg.data_dir.join(TOKEN_FILE)
}

/// Memeriksa format token GitHub (fine-grained `github_pat_...` atau klasik).
pub fn valid_token(t: &str) -> bool {
    (20..=255).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Membaca token (None jika belum diisi).
pub fn read_token(cfg: &Config) -> Result<Option<String>, UpdateError> {
    let p = token_path(cfg);
    if !p.exists() {
        return Ok(None);
    }
    let raw = crate::dpapi::read_secret_file(&p).map_err(|e| err(format!("token tidak bisa dibaca: {e}")))?;
    let t = String::from_utf8(raw).map_err(|_| err("token rusak"))?;
    Ok(valid_token(&t).then_some(t))
}

/// Status pekerjaan terakhir dari updater.
pub fn job_status(cfg: &Config) -> Option<Status> {
    let p = cfg.data_dir.join(job::UPDATER_DIR).join(job::STATUS_FILE);
    serde_json::from_slice(&std::fs::read(p).ok()?).ok()
}

/// Permintaan yang sedang menunggu.
pub fn pending_request(cfg: &Config) -> Option<Request> {
    let p = update_dir(cfg).join(job::REQUEST_FILE);
    serde_json::from_slice(&std::fs::read(p).ok()?).ok()
}

/// `true` jika ada permintaan yang belum selesai diproses updater.
pub fn job_pending(cfg: &Config) -> bool {
    match (pending_request(cfg), job_status(cfg)) {
        (None, _) => false,
        (Some(r), Some(s)) if s.id == r.id => s.state == JobState::Running,
        (Some(_), _) => true,
    }
}

/// Membersihkan staging setelah updater selesai (dipanggil saat start dan tiap jam).
/// Permintaan yang tidak diambil updater dalam 24 jam juga dibuang.
pub fn cleanup_stage(cfg: &Config, now: i64) {
    let Some(req) = pending_request(cfg) else { return };
    let finished = job_status(cfg).is_some_and(|s| s.id == req.id && s.state != JobState::Running);
    let stale = now - req.requested_at > 24 * 3_600_000 && !finished;
    if finished || stale {
        if stale {
            tracing::warn!(id = %req.id, "permintaan update tidak diproses updater dalam 24 jam; dibuang");
        }
        if let Err(e) = clear_dir(&update_dir(cfg)) {
            tracing::warn!(%e, "gagal membersihkan folder update");
        }
    }
}

/// Bungkus `Arc` agar mudah dibagi.
pub type SharedHub = Arc<UpdateHub>;
