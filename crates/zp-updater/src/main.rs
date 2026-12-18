//! `zeropass-updater.exe`
//!
//! ```text
//! zeropass-updater run      --install-dir <dir> --data-dir <dir> --config <file> [--task ZeroPass] [--port 8743]
//! zeropass-updater apply    --release-dir <dir> (opsi lain sama)   ← dipakai update.ps1 -Release
//! zeropass-updater rollback (opsi sama)                            ← dipakai update.ps1 -Rollback
//! ```
//!
//! `run` dipanggil task "ZeroPass Updater" (SYSTEM) setiap menit dan langsung
//! keluar jika tidak ada permintaan update.

use std::collections::HashMap;
use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use zp_release::job::{JobState, Request};
use zp_release::{PublicKey, Version};
use zp_updater::{Journal, Lock, Outcome, Paths, Res, Sys};

struct WinSys {
    task: String,
    port: u16,
    config: PathBuf,
    install_dir: PathBuf,
}

/// Menjalankan perintah tanpa jendela konsol dan mengembalikan (berhasil, output).
fn exec(cmd: &mut Command) -> Res<String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd.output().map_err(|e| format!("{cmd:?}: {e}"))?;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if out.status.success() {
        Ok(text)
    } else {
        Err(format!("{:?} gagal: {}", cmd.get_program(), text.trim()))
    }
}

impl WinSys {
    fn port_free(&self) -> bool {
        std::net::TcpListener::bind(("127.0.0.1", self.port)).is_ok()
    }

    fn exe_unlocked(&self) -> bool {
        let exe = self.install_dir.join(zp_release::EXE_NAME);
        std::fs::OpenOptions::new().append(true).open(exe).is_ok()
    }
}

impl Sys for WinSys {
    fn stop_server(&self) -> Res<()> {
        let _ = exec(Command::new("schtasks").args(["/End", "/TN", &self.task]));
        for i in 0..60 {
            if self.port_free() && self.exe_unlocked() {
                return Ok(());
            }
            if i == 30 {
                // Masih berjalan setelah 30 detik: paksa berhenti (hanya proses zeropass.exe).
                let _ = exec(Command::new("taskkill").args(["/F", "/IM", zp_release::EXE_NAME]));
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        Err("zeropass.exe tidak berhenti dalam 60 detik".into())
    }

    fn start_server(&self) -> Res<()> {
        exec(Command::new("schtasks").args(["/Run", "/TN", &self.task])).map(|_| ())
    }

    fn exe_version(&self, exe: &Path) -> Res<Version> {
        let out = exec(Command::new(exe).arg("--version"))?;
        let v = out.trim().strip_prefix("zeropass ").unwrap_or(out.trim());
        Version::parse(v).map_err(|e| e.to_string())
    }

    fn health_version(&self) -> Option<String> {
        let addr = SocketAddr::from(([127, 0, 0, 1], self.port));
        let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).ok()?;
        s.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
        let req = format!(
            "GET /api/health HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\nAccept: application/json\r\n\r\n",
            self.port
        );
        s.write_all(req.as_bytes()).ok()?;
        let mut buf = Vec::new();
        s.take(64 * 1024).read_to_end(&mut buf).ok()?;
        let text = String::from_utf8_lossy(&buf);
        let (head, body) = text.split_once("\r\n\r\n")?;
        if !head.starts_with("HTTP/1.1 200") {
            return None;
        }
        let v: serde_json::Value = serde_json::from_str(body.trim()).ok()?;
        v["version"].as_str().map(str::to_string)
    }

    fn restore_db(&self, exe: &Path, backup_name: &str) -> Res<()> {
        exec(
            Command::new(exe)
                .arg("--config")
                .arg(&self.config)
                .arg("restore")
                .arg(backup_name)
                .current_dir(&self.install_dir),
        )
        .map(|_| ())
    }

    fn sleep(&self, d: Duration) {
        std::thread::sleep(d);
    }

    fn now_ms(&self) -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
    }
}

fn main() {
    match run() {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("GAGAL: {e}");
            std::process::exit(1);
        }
    }
}

fn run() -> Res<i32> {
    let mut args = std::env::args().skip(1);
    let cmd = args.next().unwrap_or_default();
    if cmd == "--version" {
        println!("zeropass-updater {}", env!("CARGO_PKG_VERSION"));
        return Ok(0);
    }
    let mut opts = HashMap::new();
    while let Some(a) = args.next() {
        let k = a.strip_prefix("--").ok_or_else(|| format!("argumen tidak dikenal: {a}"))?.to_string();
        opts.insert(k.clone(), args.next().ok_or_else(|| format!("--{k} butuh nilai"))?);
    }
    let need = |k: &str| opts.get(k).cloned().ok_or_else(|| format!("--{k} wajib diisi"));
    let paths = Paths {
        install_dir: PathBuf::from(need("install-dir")?),
        data_dir: PathBuf::from(need("data-dir")?),
    };
    let sys = WinSys {
        task: opts.get("task").cloned().unwrap_or_else(|| "ZeroPass".into()),
        port: opts.get("port").map_or(Ok(8743), |p| p.parse()).map_err(|_| "--port tidak valid")?,
        config: PathBuf::from(need("config")?),
        install_dir: paths.install_dir.clone(),
    };
    let key = PublicKey::embedded();
    let Some(_lock) = Lock::acquire(&paths.own()) else {
        return Ok(0); // updater lain sedang berjalan
    };
    let outcome = match cmd.as_str() {
        "run" => zp_updater::run_once(&paths, key.as_ref(), &sys),
        "apply" => manual_apply(&paths, key.as_ref(), &sys, Path::new(&need("release-dir")?))?,
        "rollback" => manual_rollback(&paths, &sys),
        _ => return Err("perintah: run | apply | rollback".into()),
    };
    match outcome {
        Outcome::Idle | Outcome::AlreadyDone => Ok(0),
        Outcome::Updated(m) => {
            println!("{m}");
            Ok(0)
        }
        Outcome::Rejected(m) | Outcome::RolledBack(m) => Err(m),
    }
}

/// `update.ps1 -Release <folder>`: memasang rilis dari folder berisi zip + manifest.
fn manual_apply(paths: &Paths, key: Option<&PublicKey>, sys: &WinSys, dir: &Path) -> Res<Outcome> {
    let manifest = zp_updater::read_limited(&dir.join("manifest.json"), zp_release::MAX_META_SIZE as u64)?;
    let m: zp_release::Manifest =
        serde_json::from_slice(&manifest).map_err(|_| "manifest.json tidak valid")?;
    let from = sys.exe_version(&paths.exe())?;
    // Backup database dulu (server boleh masih berjalan: VACUUM INTO konsisten).
    let out = zp_updater_backup(sys, &format!("pre-update-{from}"))?;
    let backup = Path::new(out.trim()).file_name().map(|n| n.to_string_lossy().into_owned());
    let now = sys.now_ms();
    let req = Request {
        id: format!("{:032x}", u128::try_from(now).unwrap_or(0)),
        version: m.version.clone(),
        from_version: from.to_string(),
        backup,
        requested_at: now,
    };
    req.validate().map_err(str::to_string)?;
    let j = Journal::new(paths, sys, &req.id, &req.version);
    Ok(zp_updater::process(paths, key, &req, dir, &j, sys))
}

fn zp_updater_backup(sys: &WinSys, kind: &str) -> Res<String> {
    let exe = sys.install_dir.join(zp_release::EXE_NAME);
    exec(Command::new(exe).arg("--config").arg(&sys.config).arg("backup").arg(kind))
}

/// `update.ps1 -Rollback`: kembali ke exe di `previous\` dan database pra-update terakhir.
fn manual_rollback(paths: &Paths, sys: &WinSys) -> Outcome {
    let req = zp_updater::read_limited(&paths.own().join(zp_updater::LAST_REQUEST), 4096)
        .ok()
        .and_then(|d| serde_json::from_slice::<Request>(&d).ok())
        .filter(|r| r.validate().is_ok());
    let req = req.unwrap_or_else(|| Request {
        id: "0".repeat(32),
        version: "0.0.0".into(),
        from_version: sys
            .exe_version(&paths.previous().join(zp_release::EXE_NAME))
            .map_or_else(|_| "0.0.0".into(), |v| v.to_string()),
        backup: None,
        requested_at: 0,
    });
    let j = Journal::new(paths, sys, &req.id, &req.version);
    j.set(JobState::Running, "Rollback manual dimulai");
    zp_updater::rollback(paths, &req, &j, sys, "rollback manual")
}
