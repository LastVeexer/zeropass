use super::*;
use std::cell::RefCell;
use std::io::Write as _;
use zp_release::{Manifest, SigningKeys};

/// "Windows" palsu: exe adalah file teks `MZ<versi> <sehat|rusak>`.
struct Fake {
    paths: Paths,
    running: RefCell<bool>,
    calls: RefCell<Vec<String>>,
}

impl Fake {
    fn read_exe(p: &Path) -> Option<(String, bool)> {
        let s = String::from_utf8(std::fs::read(p).ok()?).ok()?;
        let rest = s.strip_prefix("MZ")?;
        let (v, h) = rest.split_once(' ')?;
        Some((v.to_string(), h == "sehat"))
    }
}

impl Sys for Fake {
    fn stop_server(&self) -> Res<()> {
        self.calls.borrow_mut().push("stop".into());
        *self.running.borrow_mut() = false;
        Ok(())
    }
    fn start_server(&self) -> Res<()> {
        self.calls.borrow_mut().push("start".into());
        *self.running.borrow_mut() = true;
        Ok(())
    }
    fn exe_version(&self, exe: &Path) -> Res<Version> {
        let (v, _) = Self::read_exe(exe).ok_or("bukan exe")?;
        Version::parse(&v).map_err(|e| e.to_string())
    }
    fn health_version(&self) -> Option<String> {
        if !*self.running.borrow() {
            return None;
        }
        let (v, healthy) = Self::read_exe(&self.paths.exe())?;
        healthy.then_some(v)
    }
    fn restore_db(&self, _exe: &Path, backup_name: &str) -> Res<()> {
        self.calls.borrow_mut().push(format!("restore {backup_name}"));
        Ok(())
    }
    fn sleep(&self, _d: Duration) {}
    fn now_ms(&self) -> i64 {
        1
    }
}

fn signer() -> SigningKeys {
    SigningKeys::from_seeds([7; 32], [8; 32])
}

fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (n, d) in files {
        w.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap_or_else(|_| unreachable!());
        w.write_all(d).unwrap_or_else(|_| unreachable!());
    }
    w.finish().unwrap_or_else(|_| unreachable!()).into_inner()
}

struct Env {
    fake: Fake,
    root: PathBuf,
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn env(tag: &str) -> Env {
    let root = std::env::temp_dir().join(format!("zp-updater-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let paths = Paths { install_dir: root.join("pf"), data_dir: root.join("pd") };
    std::fs::create_dir_all(&paths.install_dir).unwrap_or_default();
    std::fs::create_dir_all(paths.stage()).unwrap_or_default();
    std::fs::write(paths.exe(), "MZ0.1.0 sehat").unwrap_or_default();
    std::fs::write(paths.install_dir.join(UPDATER_NAME), "MZupdater-lama").unwrap_or_default();
    Env { fake: Fake { paths, running: RefCell::new(true), calls: RefCell::new(Vec::new()) }, root }
}

/// Menaruh rilis bertanda tangan + request di staging, seperti server.
fn stage(e: &Env, version: &str, exe: &str, keys: &SigningKeys, zip: Option<Vec<u8>>) -> Request {
    let zip = zip.unwrap_or_else(|| zip_of(&[(EXE_NAME, exe.as_bytes()), (UPDATER_NAME, b"MZupdater-baru")]));
    let m = Manifest {
        product: "zeropass".into(),
        version: version.into(),
        released_at: "2026-12-18".into(),
        zip: zp_release::zip_name(version),
        sha256: zp_release::sha256_hex(&zip),
        size: zip.len() as u64,
        min_version: "0.1.0".into(),
        notes: String::new(),
    };
    let mb = serde_json::to_vec(&m).unwrap_or_default();
    let st = e.fake.paths.stage();
    std::fs::write(st.join(job::MANIFEST_FILE), &mb).unwrap_or_default();
    std::fs::write(st.join(job::SIG_FILE), keys.sign(&mb).unwrap_or_default()).unwrap_or_default();
    std::fs::write(st.join(&m.zip), &zip).unwrap_or_default();
    let req = Request {
        id: "ab".repeat(16),
        version: version.into(),
        from_version: "0.1.0".into(),
        backup: Some("zeropass-20261218-010203-pre-update-0.1.0.db".into()),
        requested_at: 1,
    };
    std::fs::write(st.join(job::REQUEST_FILE), serde_json::to_vec(&req).unwrap_or_default())
        .unwrap_or_default();
    req
}

fn installed(e: &Env) -> String {
    std::fs::read_to_string(e.fake.paths.exe()).unwrap_or_default()
}

fn state(e: &Env) -> Option<JobState> {
    last_status(&e.fake.paths).map(|s| s.state)
}

#[test]
fn idle_without_request() {
    let e = env("idle");
    std::fs::remove_dir_all(e.fake.paths.stage()).unwrap_or_default();
    assert_eq!(run_once(&e.fake.paths, Some(&signer().public()), &e.fake), Outcome::Idle);
}

#[test]
fn happy_path_and_runs_once() {
    let e = env("ok");
    stage(&e, "0.2.0", "MZ0.2.0 sehat", &signer(), None);
    let out = run_once(&e.fake.paths, Some(&signer().public()), &e.fake);
    assert!(matches!(out, Outcome::Updated(_)), "{out:?}");
    assert_eq!(installed(&e), "MZ0.2.0 sehat");
    assert_eq!(
        std::fs::read_to_string(e.fake.paths.previous().join(EXE_NAME)).unwrap_or_default(),
        "MZ0.1.0 sehat"
    );
    assert_eq!(
        std::fs::read_to_string(e.fake.paths.install_dir.join(UPDATER_NAME)).unwrap_or_default(),
        "MZupdater-baru"
    );
    assert_eq!(state(&e), Some(JobState::Done));
    assert_eq!(*e.fake.calls.borrow(), vec!["stop", "start"]);
    // Permintaan yang sama tidak diproses dua kali.
    assert_eq!(run_once(&e.fake.paths, Some(&signer().public()), &e.fake), Outcome::AlreadyDone);
}

#[test]
fn foreign_signature_changes_nothing() {
    let e = env("sig");
    stage(&e, "0.2.0", "MZ0.2.0 sehat", &SigningKeys::from_seeds([1; 32], [2; 32]), None);
    let out = run_once(&e.fake.paths, Some(&signer().public()), &e.fake);
    assert!(matches!(&out, Outcome::Rejected(m) if m.contains("ditolak")), "{out:?}");
    assert_eq!(installed(&e), "MZ0.1.0 sehat");
    assert_eq!(state(&e), Some(JobState::Failed));
    assert!(e.fake.calls.borrow().is_empty(), "server tidak boleh dihentikan");
}

#[test]
fn no_embedded_key_refuses() {
    let e = env("nokey");
    stage(&e, "0.2.0", "MZ0.2.0 sehat", &signer(), None);
    assert!(matches!(run_once(&e.fake.paths, None, &e.fake), Outcome::Rejected(_)));
    assert_eq!(installed(&e), "MZ0.1.0 sehat");
}

#[test]
fn downgrade_refused() {
    let e = env("down");
    std::fs::write(e.fake.paths.exe(), "MZ0.3.0 sehat").unwrap_or_default();
    stage(&e, "0.2.0", "MZ0.2.0 sehat", &signer(), None);
    let out = run_once(&e.fake.paths, Some(&signer().public()), &e.fake);
    assert!(matches!(&out, Outcome::Rejected(m) if m.contains("downgrade")), "{out:?}");
    assert_eq!(installed(&e), "MZ0.3.0 sehat");
}

#[test]
fn version_mismatch_inside_zip_refused() {
    let e = env("mismatch");
    stage(&e, "0.2.0", "MZ0.9.0 sehat", &signer(), None);
    assert!(matches!(run_once(&e.fake.paths, Some(&signer().public()), &e.fake), Outcome::Rejected(_)));
    assert_eq!(installed(&e), "MZ0.1.0 sehat");
}

#[test]
fn extra_file_in_zip_refused() {
    let e = env("extra");
    let zip = zip_of(&[(EXE_NAME, b"MZ0.2.0 sehat"), (UPDATER_NAME, b"MZu"), ("..\\evil.dll", b"MZ")]);
    stage(&e, "0.2.0", "", &signer(), Some(zip));
    let out = run_once(&e.fake.paths, Some(&signer().public()), &e.fake);
    assert!(matches!(&out, Outcome::Rejected(m) if m.contains("isi zip")), "{out:?}");
}

#[test]
fn broken_new_version_rolls_back_exe_and_db() {
    let e = env("rollback");
    stage(&e, "0.2.0", "MZ0.2.0 rusak", &signer(), None);
    let out = run_once(&e.fake.paths, Some(&signer().public()), &e.fake);
    assert!(matches!(&out, Outcome::RolledBack(m) if m.contains("dipulihkan")), "{out:?}");
    assert_eq!(installed(&e), "MZ0.1.0 sehat");
    assert_eq!(state(&e), Some(JobState::RolledBack));
    let calls = e.fake.calls.borrow();
    assert!(calls.iter().any(|c| c == "restore zeropass-20261218-010203-pre-update-0.1.0.db"), "{calls:?}");
    // Updater lama tetap (tidak diganti saat gagal).
    assert_eq!(
        std::fs::read_to_string(e.fake.paths.install_dir.join(UPDATER_NAME)).unwrap_or_default(),
        "MZupdater-lama"
    );
}

#[test]
fn interrupted_job_is_resolved() {
    let e = env("interrupt");
    let req = stage(&e, "0.2.0", "MZ0.2.0 sehat", &signer(), None);
    // Seolah updater sebelumnya mati setelah exe baru terpasang.
    std::fs::write(e.fake.paths.exe(), "MZ0.2.0 sehat").unwrap_or_default();
    Journal::new(&e.fake.paths, &e.fake, &req.id, &req.version).set(JobState::Running, "…");
    let out = run_once(&e.fake.paths, Some(&signer().public()), &e.fake);
    assert!(matches!(out, Outcome::Updated(_)), "{out:?}");
    assert_eq!(state(&e), Some(JobState::Done));
}

#[cfg(unix)]
#[test]
fn symlinked_stage_refused() {
    let e = env("link");
    let real = e.root.join("elsewhere");
    std::fs::rename(e.fake.paths.stage(), &real).unwrap_or_default();
    stage_into_real(&e, &real);
    std::os::unix::fs::symlink(&real, e.fake.paths.stage()).unwrap_or_default();
    let out = run_once(&e.fake.paths, Some(&signer().public()), &e.fake);
    assert!(matches!(&out, Outcome::Rejected(m) if m.contains("tautan")), "{out:?}");
    assert_eq!(installed(&e), "MZ0.1.0 sehat");
}

#[cfg(unix)]
fn stage_into_real(e: &Env, real: &Path) {
    std::fs::create_dir_all(e.fake.paths.stage()).unwrap_or_default();
    stage(e, "0.2.0", "MZ0.2.0 sehat", &signer(), None);
    for f in std::fs::read_dir(e.fake.paths.stage()).into_iter().flatten().flatten() {
        let _ = std::fs::rename(f.path(), real.join(f.file_name()));
    }
    let _ = std::fs::remove_dir_all(e.fake.paths.stage());
}

#[test]
fn lock_is_exclusive() {
    let e = env("lock");
    let own = e.fake.paths.own();
    let a = Lock::acquire(&own);
    assert!(a.is_some());
    assert!(Lock::acquire(&own).is_none());
    drop(a);
    assert!(Lock::acquire(&own).is_some());
}
