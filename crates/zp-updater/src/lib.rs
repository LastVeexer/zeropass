//! # zp-updater
//!
//! `zeropass-updater.exe` dijalankan task **ZeroPass Updater** (akun SYSTEM)
//! setiap menit. Jika server menaruh `request.json` di `<data_dir>\update\`,
//! updater:
//!
//! 1. memverifikasi ulang tanda tangan hybrid, versi (anti-downgrade), dan SHA-256
//!    memakai kunci publik yang tertanam di **updater ini** (bukan di server);
//! 2. mengekstrak `zeropass.exe` + `zeropass-updater.exe` ke folder miliknya;
//! 3. menghentikan task ZeroPass, menyimpan exe lama di `previous\`, memasang exe baru;
//! 4. menyalakan task dan menunggu `/api/health` melaporkan versi baru;
//! 5. jika gagal: mengembalikan exe lama **dan** database dari backup pra-update.
//!
//! Semua operasi sistem (task, proses, HTTP) ada di balik trait [`Sys`] supaya
//! alurnya bisa diuji di Linux dengan sistem palsu.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use zp_release::job::{self, JobState, Request, Status};
use zp_release::{EXE_NAME, PublicKey, UPDATER_NAME, Version};

/// Hasil fungsi updater (pesan dalam Bahasa Indonesia).
pub type Res<T> = Result<T, String>;

/// Batas waktu menunggu versi baru sehat.
pub const HEALTH_TIMEOUT: Duration = Duration::from_secs(90);
/// Kunci (lock) dianggap basi setelah 30 menit.
pub const LOCK_STALE: Duration = Duration::from_secs(30 * 60);

/// Operasi sistem yang dipakai updater.
pub trait Sys {
    /// Menghentikan task server dan menunggu prosesnya benar-benar berhenti.
    fn stop_server(&self) -> Res<()>;
    /// Menyalakan task server.
    fn start_server(&self) -> Res<()>;
    /// Versi exe di path tersebut (`zeropass.exe --version`).
    fn exe_version(&self, exe: &Path) -> Res<Version>;
    /// Versi yang dilaporkan `/api/health`, atau `None` jika belum menjawab.
    fn health_version(&self) -> Option<String>;
    /// Memulihkan database dengan `<exe> --config <cfg> restore <nama backup>`.
    fn restore_db(&self, exe: &Path, backup_name: &str) -> Res<()>;
    /// Tidur (dipalsukan di test).
    fn sleep(&self, d: Duration);
    /// Waktu sekarang (ms Unix).
    fn now_ms(&self) -> i64;
}

/// Lokasi yang dipakai updater (semuanya dari argumen task, bukan dari config).
#[derive(Debug, Clone)]
pub struct Paths {
    /// `C:\Program Files\ZeroPass`
    pub install_dir: PathBuf,
    /// `C:\ProgramData\ZeroPass`
    pub data_dir: PathBuf,
}

impl Paths {
    /// Folder staging dari server.
    pub fn stage(&self) -> PathBuf {
        self.data_dir.join(job::UPDATE_DIR)
    }
    /// Folder milik updater.
    pub fn own(&self) -> PathBuf {
        self.data_dir.join(job::UPDATER_DIR)
    }
    /// `zeropass.exe` terpasang.
    pub fn exe(&self) -> PathBuf {
        self.install_dir.join(EXE_NAME)
    }
    /// Folder versi sebelumnya.
    pub fn previous(&self) -> PathBuf {
        self.install_dir.join("previous")
    }
}

// ---------------------------------------------------------------------------
// File

/// `true` jika path adalah symlink/junction (reparse point). Updater berjalan
/// sebagai SYSTEM, jadi tidak boleh mengikuti tautan yang dibuat akun lain.
pub fn is_link(p: &Path) -> bool {
    let Ok(m) = std::fs::symlink_metadata(p) else { return false };
    if m.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt as _;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    false
}

fn refuse_links(paths: &[&Path]) -> Res<()> {
    for p in paths {
        if is_link(p) {
            return Err(format!("{} adalah tautan (symlink/junction); ditolak demi keamanan", p.display()));
        }
    }
    Ok(())
}

/// Membaca file biasa dengan batas ukuran.
pub fn read_limited(p: &Path, limit: u64) -> Res<Vec<u8>> {
    refuse_links(&[p])?;
    let f = std::fs::File::open(p).map_err(|e| format!("tidak bisa membuka {}: {e}", p.display()))?;
    let mut out = Vec::new();
    f.take(limit + 1)
        .read_to_end(&mut out)
        .map_err(|e| format!("tidak bisa membaca {}: {e}", p.display()))?;
    if out.len() as u64 > limit {
        return Err(format!("{} terlalu besar", p.display()));
    }
    Ok(out)
}

/// Mengulang operasi file sebentar jika file masih terkunci (antivirus, proses yang baru berhenti).
pub fn retry<T>(sys: &dyn Sys, mut op: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    let mut n = 0;
    loop {
        match op() {
            Err(e) if n < 20 && matches!(e.raw_os_error(), Some(5 | 32 | 33)) => {
                n += 1;
                sys.sleep(Duration::from_millis(250));
            }
            other => return other,
        }
    }
}

/// Mengekstrak tepat dua exe dari zip rilis ke `dest`.
pub fn extract(zip_bytes: &[u8], dest: &Path) -> Res<()> {
    let mut z =
        zip::ZipArchive::new(std::io::Cursor::new(zip_bytes)).map_err(|e| format!("zip rusak: {e}"))?;
    let mut names: Vec<String> = (0..z.len())
        .filter_map(|i| z.by_index(i).ok().and_then(|f| f.name().ok().map(|n| n.to_string())))
        .collect();
    names.sort();
    let mut expected = vec![EXE_NAME.to_string(), UPDATER_NAME.to_string()];
    expected.sort();
    if names != expected {
        return Err(format!("isi zip tidak sesuai (harus tepat {EXE_NAME} dan {UPDATER_NAME})"));
    }
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    for name in [EXE_NAME, UPDATER_NAME] {
        let mut f = z.by_name(name).map_err(|e| e.to_string())?;
        let mut data = Vec::new();
        (&mut f)
            .take(zp_release::MAX_ZIP_SIZE * 4 + 1)
            .read_to_end(&mut data)
            .map_err(|e| format!("zip rusak: {e}"))?;
        if data.len() as u64 > zp_release::MAX_ZIP_SIZE * 4 || !data.starts_with(b"MZ") {
            return Err(format!("{name} di zip bukan program Windows yang valid"));
        }
        std::fs::write(dest.join(name), &data).map_err(|e| e.to_string())?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Status dan log

/// Pencatat status + log di folder milik updater.
pub struct Journal<'a> {
    own: PathBuf,
    sys: &'a dyn Sys,
    id: String,
    version: String,
}

impl<'a> Journal<'a> {
    /// Membuat journal untuk satu permintaan.
    pub fn new(paths: &Paths, sys: &'a dyn Sys, id: &str, version: &str) -> Self {
        Self { own: paths.own(), sys, id: id.into(), version: version.into() }
    }

    /// Menulis status (atomik) dan satu baris log.
    pub fn set(&self, state: JobState, message: &str) {
        log(&self.own, self.sys, &format!("[{}] {:?}: {message}", self.id, state));
        let st = Status {
            id: self.id.clone(),
            state,
            version: self.version.clone(),
            message: message.into(),
            updated_at: self.sys.now_ms(),
        };
        if let Ok(data) = serde_json::to_vec_pretty(&st) {
            let tmp = self.own.join("status.json.tmp");
            if std::fs::write(&tmp, data).is_ok() {
                let _ = retry(self.sys, || std::fs::rename(&tmp, self.own.join(job::STATUS_FILE)));
            }
        }
    }
}

/// Menambah satu baris ke `updater.log`.
pub fn log(own: &Path, sys: &dyn Sys, line: &str) {
    use std::io::Write as _;
    let _ = std::fs::create_dir_all(own);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(own.join("updater.log")) {
        let _ = writeln!(f, "{} {line}", sys.now_ms());
    }
}

/// Status terakhir yang ditulis updater.
pub fn last_status(paths: &Paths) -> Option<Status> {
    let data = read_limited(&paths.own().join(job::STATUS_FILE), 64 * 1024).ok()?;
    serde_json::from_slice(&data).ok()
}

// ---------------------------------------------------------------------------
// Alur utama

/// Hasil satu kali jalan.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Tidak ada permintaan.
    Idle,
    /// Permintaan ini sudah pernah diproses.
    AlreadyDone,
    /// Ditolak sebelum ada yang diubah.
    Rejected(String),
    /// Update berhasil.
    Updated(String),
    /// Versi baru gagal; versi lama dipulihkan.
    RolledBack(String),
}

/// Memeriksa folder staging dan memproses permintaan jika ada.
pub fn run_once(paths: &Paths, key: Option<&PublicKey>, sys: &dyn Sys) -> Outcome {
    let stage = paths.stage();
    let req_path = stage.join(job::REQUEST_FILE);
    if !req_path.exists() {
        return Outcome::Idle;
    }
    let req = match read_request(paths) {
        Ok(r) => r,
        Err(e) => {
            log(&paths.own(), sys, &format!("permintaan diabaikan: {e}"));
            return Outcome::Rejected(e);
        }
    };
    let j = Journal::new(paths, sys, &req.id, &req.version);
    match last_status(paths) {
        Some(s) if s.id == req.id && s.state != JobState::Running => return Outcome::AlreadyDone,
        Some(s) if s.id == req.id => return recover_interrupted(paths, &req, &j, sys),
        _ => {}
    }
    process(paths, key, &req, &paths.stage(), &j, sys)
}

/// Memproses satu permintaan dari folder `src` (staging server atau folder rilis manual).
pub fn process(
    paths: &Paths,
    key: Option<&PublicKey>,
    req: &Request,
    src: &Path,
    j: &Journal<'_>,
    sys: &dyn Sys,
) -> Outcome {
    j.set(JobState::Running, "Memverifikasi rilis…");
    if let Ok(data) = serde_json::to_vec_pretty(req) {
        let _ = std::fs::write(paths.own().join(LAST_REQUEST), data);
    }
    let new_dir = paths.own().join("new");
    if let Err(e) = verify_and_extract(key, req, src, &paths.exe(), &new_dir, sys) {
        j.set(JobState::Failed, &format!("Update dibatalkan: {e}. Tidak ada yang diubah."));
        return Outcome::Rejected(e);
    }
    install(paths, req, &new_dir, j, sys)
}

/// Salinan permintaan terakhir (untuk `rollback` manual).
pub const LAST_REQUEST: &str = "last-request.json";

fn read_request(paths: &Paths) -> Res<Request> {
    let stage = paths.stage();
    refuse_links(&[&paths.data_dir, &stage])?;
    let data = read_limited(&stage.join(job::REQUEST_FILE), 4096)?;
    let req: Request = serde_json::from_slice(&data).map_err(|_| "request.json tidak valid".to_string())?;
    req.validate().map_err(str::to_string)?;
    Ok(req)
}

/// Verifikasi lengkap dengan kunci updater, lalu ekstrak ke `new_dir`.
pub fn verify_and_extract(
    key: Option<&PublicKey>,
    req: &Request,
    stage: &Path,
    installed_exe: &Path,
    new_dir: &Path,
    sys: &dyn Sys,
) -> Res<()> {
    let key = key.ok_or("updater ini tidak punya kunci rilis")?;
    refuse_links(&[stage])?;
    let manifest = read_limited(&stage.join(job::MANIFEST_FILE), zp_release::MAX_META_SIZE as u64)?;
    let sig = read_limited(&stage.join(job::SIG_FILE), zp_release::MAX_META_SIZE as u64)?;
    let m = zp_release::verify_release(key, &manifest, &sig).map_err(|e| format!("rilis ditolak: {e}"))?;
    if m.version != req.version {
        return Err("versi di permintaan tidak sama dengan manifest".into());
    }
    let installed = sys.exe_version(installed_exe)?;
    m.check_upgrade_from(installed).map_err(|e| e.to_string())?;
    let zip = read_limited(&stage.join(&m.zip), zp_release::MAX_ZIP_SIZE)?;
    if zip.len() as u64 != m.size || zp_release::sha256_hex(&zip) != m.sha256 {
        return Err("zip tidak cocok dengan manifest".into());
    }
    let _ = std::fs::remove_dir_all(new_dir);
    extract(&zip, new_dir)?;
    // Exe baru harus melaporkan versi yang sama dengan manifest.
    let v = sys.exe_version(&new_dir.join(EXE_NAME))?;
    if v.to_string() != m.version {
        return Err(format!("exe baru melaporkan versi {v}, manifest {}", m.version));
    }
    Ok(())
}

fn wait_health(sys: &dyn Sys, version: &str) -> bool {
    let step = Duration::from_secs(2);
    let mut waited = Duration::ZERO;
    while waited < HEALTH_TIMEOUT {
        if sys.health_version().as_deref() == Some(version) {
            return true;
        }
        sys.sleep(step);
        waited += step;
    }
    false
}

fn install(paths: &Paths, req: &Request, new_dir: &Path, j: &Journal<'_>, sys: &dyn Sys) -> Outcome {
    j.set(JobState::Running, "Menghentikan ZeroPass…");
    if let Err(e) = sys.stop_server() {
        let _ = sys.start_server();
        j.set(JobState::Failed, &format!("Tidak bisa menghentikan ZeroPass: {e}. Tidak ada yang diubah."));
        return Outcome::Rejected(e);
    }
    let exe = paths.exe();
    let prev = paths.previous();
    let prev_exe = prev.join(EXE_NAME);
    let swap = || -> std::io::Result<()> {
        std::fs::create_dir_all(&prev)?;
        if prev_exe.exists() {
            retry(sys, || std::fs::remove_file(&prev_exe))?;
        }
        retry(sys, || std::fs::rename(&exe, &prev_exe))?;
        if let Err(e) = retry(sys, || std::fs::copy(new_dir.join(EXE_NAME), &exe)) {
            let _ = retry(sys, || std::fs::rename(&prev_exe, &exe));
            return Err(e);
        }
        Ok(())
    };
    if let Err(e) = swap() {
        let _ = sys.start_server();
        let msg = format!("Gagal memasang exe baru: {e}. Versi lama tetap dipakai.");
        j.set(JobState::Failed, &msg);
        return Outcome::Rejected(msg);
    }
    j.set(JobState::Running, &format!("Menyalakan ZeroPass {}…", req.version));
    let started = sys.start_server().is_ok() && wait_health(sys, &req.version);
    if started {
        update_self(paths, new_dir, sys);
        let _ = std::fs::remove_dir_all(new_dir);
        let msg = format!("ZeroPass diperbarui ke {}.", req.version);
        j.set(JobState::Done, &msg);
        return Outcome::Updated(msg);
    }
    rollback(paths, req, j, sys, "versi baru tidak merespons dalam 90 detik")
}

/// Mengganti updater itu sendiri. Exe yang sedang berjalan boleh di-rename di Windows.
fn update_self(paths: &Paths, new_dir: &Path, sys: &dyn Sys) {
    let me = paths.install_dir.join(UPDATER_NAME);
    let old = paths.previous().join(UPDATER_NAME);
    let res = (|| -> std::io::Result<()> {
        if old.exists() {
            retry(sys, || std::fs::remove_file(&old))?;
        }
        if me.exists() {
            retry(sys, || std::fs::rename(&me, &old))?;
        }
        retry(sys, || std::fs::copy(new_dir.join(UPDATER_NAME), &me)).map(|_| ())
    })();
    if let Err(e) = res {
        log(&paths.own(), sys, &format!("updater tidak diperbarui: {e}"));
        if !me.exists() {
            let _ = std::fs::copy(&old, &me);
        }
    }
}

/// Mengembalikan exe lama dan database pra-update.
pub fn rollback(paths: &Paths, req: &Request, j: &Journal<'_>, sys: &dyn Sys, why: &str) -> Outcome {
    j.set(JobState::Running, &format!("Rollback: {why}"));
    let _ = sys.stop_server();
    let exe = paths.exe();
    let prev_exe = paths.previous().join(EXE_NAME);
    let mut notes = Vec::new();
    if prev_exe.exists() {
        let r = (|| {
            if exe.exists() {
                retry(sys, || std::fs::remove_file(&exe))?;
            }
            retry(sys, || std::fs::copy(&prev_exe, &exe)).map(|_| ())
        })();
        if let Err(e) = r {
            notes.push(format!("exe lama gagal dikembalikan: {e}"));
        }
    } else {
        notes.push("tidak ada exe lama di previous\\".into());
    }
    if let Some(b) = &req.backup
        && let Err(e) = sys.restore_db(&exe, b)
    {
        notes.push(format!("database gagal dipulihkan dari {b}: {e}"));
    }
    let healthy = sys.start_server().is_ok() && wait_health(sys, &req.from_version);
    let msg = if healthy && notes.is_empty() {
        format!(
            "Update ke {} gagal ({why}). Versi {} dan database dipulihkan.",
            req.version, req.from_version
        )
    } else {
        format!(
            "Update ke {} gagal ({why}). Rollback bermasalah: {}. Jalankan update.ps1 -Rollback.",
            req.version,
            if notes.is_empty() { "server lama belum merespons".to_string() } else { notes.join("; ") }
        )
    };
    j.set(JobState::RolledBack, &msg);
    Outcome::RolledBack(msg)
}

/// Updater sebelumnya terputus di tengah jalan (mis. listrik mati).
fn recover_interrupted(paths: &Paths, req: &Request, j: &Journal<'_>, sys: &dyn Sys) -> Outcome {
    let _ = sys.start_server();
    let v = (0..15).find_map(|_| {
        let v = sys.health_version();
        if v.is_none() {
            sys.sleep(Duration::from_secs(2));
        }
        v
    });
    match v.as_deref() {
        Some(v) if v == req.version => {
            let msg = format!("ZeroPass diperbarui ke {} (dipulihkan setelah terputus).", req.version);
            j.set(JobState::Done, &msg);
            Outcome::Updated(msg)
        }
        Some(v) if v == req.from_version => {
            let msg = format!("Update ke {} terputus; versi {v} tetap berjalan.", req.version);
            j.set(JobState::Failed, &msg);
            Outcome::Rejected(msg)
        }
        _ => rollback(paths, req, j, sys, "update sebelumnya terputus"),
    }
}

/// Lock sederhana: file `lock` dibuat eksklusif; dianggap basi setelah [`LOCK_STALE`].
pub struct Lock(PathBuf);

impl Lock {
    /// Mengambil lock, atau `None` jika updater lain sedang berjalan.
    pub fn acquire(own: &Path) -> Option<Self> {
        let p = own.join("lock");
        std::fs::create_dir_all(own).ok()?;
        if is_link(&p) {
            return None;
        }
        if let Ok(m) = std::fs::metadata(&p)
            && m.modified().ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > LOCK_STALE)
        {
            let _ = std::fs::remove_file(&p);
        }
        std::fs::OpenOptions::new().write(true).create_new(true).open(&p).ok()?;
        Some(Self(p))
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod tests;
