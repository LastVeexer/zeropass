//! Titik masuk `zeropass.exe`.
//!
//! Pemakaian:
//! ```text
//! zeropass.exe [--config <path>]                  menjalankan server
//! zeropass.exe [--config <path>] backup [jenis]   backup manual (server boleh jalan)
//! zeropass.exe [--config <path>] backups          daftar backup
//! zeropass.exe [--config <path>] restore <file>   pulihkan (server harus berhenti)
//! zeropass.exe --version
//! ```
//! Tanpa `--config`, server mencari `C:\ProgramData\ZeroPass\config.toml`
//! (Windows) lalu memakai nilai default (folder `zeropass-data` di folder kerja).

use std::path::PathBuf;
use std::sync::Arc;

use zp_server::config::Config;
use zp_server::{AppState, backup, db, routes, state};

enum Command {
    Serve,
    Backup(String),
    ListBackups,
    Restore(PathBuf),
}

const USAGE: &str = "zeropass [--config <path>] [backup [jenis] | backups | restore <file>] [--version]";

fn parse_args() -> Result<(Option<PathBuf>, Command), String> {
    let mut args = std::env::args().skip(1).peekable();
    let mut config = None;
    let mut cmd = Command::Serve;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--config" => config = Some(PathBuf::from(args.next().ok_or("--config butuh path")?)),
            "--version" | "-V" => {
                println!("zeropass {}", zp_server::VERSION);
                std::process::exit(0);
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            "backup" => {
                // Jenis opsional, mis. `pre-update-0.1.0` (dipakai updater).
                let kind = match args.peek() {
                    Some(k) if !k.starts_with('-') => args.next().unwrap_or_default(),
                    _ => "manual".to_string(),
                };
                let ok = !kind.is_empty()
                    && kind.len() <= 40
                    && kind
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.');
                if !ok {
                    return Err(format!("jenis backup tidak valid: {kind}"));
                }
                cmd = Command::Backup(kind);
            }
            "backups" => cmd = Command::ListBackups,
            "restore" => cmd = Command::Restore(PathBuf::from(args.next().ok_or("restore butuh path file")?)),
            other => return Err(format!("argumen tidak dikenal: {other}\n{USAGE}")),
        }
    }
    if config.is_none() && cfg!(windows) {
        let p = PathBuf::from(r"C:\ProgramData\ZeroPass\config.toml");
        if p.exists() {
            config = Some(p);
        }
    }
    Ok((config, cmd))
}

/// Perintah baris-perintah selain menjalankan server.
fn run_tool(cfg: &Config, cmd: Command) -> Result<(), Box<dyn std::error::Error>> {
    let dir = cfg.backup_dir();
    let now = zp_server::util::now_ms();
    match cmd {
        Command::Serve => {}
        Command::Backup(kind) => {
            let conn = db::open(&cfg.db_path(), &dir)?;
            let b = backup::create(&conn, &dir, &kind, now)?;
            println!("{}", dir.join(&b.name).display());
        }
        Command::ListBackups => {
            for b in backup::list(&dir) {
                println!("{}\t{}\t{} KB", b.name, b.kind, b.size.div_ceil(1024));
            }
        }
        Command::Restore(file) => {
            // Server yang masih berjalan memegang database: tolak.
            if std::net::TcpListener::bind(cfg.listen).is_err() {
                return Err(format!(
                    "port {} sedang dipakai: hentikan server dulu (Stop-ScheduledTask ZeroPass)",
                    cfg.listen
                )
                .into());
            }
            let file = if file.is_absolute() || file.exists() { file } else { dir.join(file) };
            let pre = backup::restore(&cfg.db_path(), &dir, &file, now)?;
            if let Some(p) = pre {
                println!("Database lama disimpan sebagai {}", dir.join(p.name).display());
            }
            println!("Dipulihkan dari {}", file.display());
        }
    }
    Ok(())
}

/// Log ke konsol dan ke `<data_dir>\\logs\\zeropass.log.YYYY-MM-DD` (14 hari).
/// Saat dijalankan Task Scheduler tidak ada konsol, jadi file log yang dipakai.
fn init_logging(
    cfg: &Config,
) -> Result<tracing_appender::non_blocking::WorkerGuard, Box<dyn std::error::Error>> {
    use tracing_subscriber::Layer as _;
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;
    std::fs::create_dir_all(cfg.log_dir())?;
    let appender = tracing_appender::rolling::Builder::new()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .filename_prefix("zeropass")
        .filename_suffix("log")
        .max_log_files(14)
        .build(cfg.log_dir())?;
    let (file, guard) = tracing_appender::non_blocking(appender);
    let filter = tracing_subscriber::filter::LevelFilter::INFO;
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer().with_target(false).with_filter(filter))
        .with(
            tracing_subscriber::fmt::layer()
                .with_target(false)
                .with_ansi(false)
                .with_writer(file)
                .with_filter(filter),
        )
        .init();
    Ok(guard)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (cfg_path, cmd) = parse_args()?;
    let cfg = Config::load(cfg_path.as_deref())?;
    std::fs::create_dir_all(&cfg.data_dir)?;
    if !matches!(cmd, Command::Serve) {
        return run_tool(&cfg, cmd);
    }
    let _log_guard = init_logging(&cfg)?;
    let conn = db::open(&cfg.db_path(), &cfg.backup_dir())?;
    let key = state::load_or_create_server_key(&cfg.data_dir)?;
    if cfg.require_setup_token
        && let Some(token) =
            routes::auth::prepare_setup_token(&conn, &cfg.data_dir).map_err(|e| e.to_string())?
    {
        tracing::warn!(
            "Akun belum dibuat. Token setup: {token} (juga di {})",
            cfg.data_dir.join("setup-token.txt").display()
        );
    }
    let listen = cfg.listen;
    let mut state = AppState::new(conn, cfg, key, Arc::new(zp_server::util::now_ms));
    match zp_server::ui::index_html() {
        Some(html) => state = state.with_ui_index(&html),
        None => tracing::warn!("UI tidak ada di build ini (web/build belum dibuat); hanya API yang aktif"),
    }

    // Tugas berkala (saat start lalu setiap jam): tempat sampah, backup otomatis, cek update.
    let st = state.clone();
    tokio::spawn(async move {
        loop {
            hourly(&st).await;
            tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
        }
    });

    let app = routes::router(state);
    // Kunci port: instance kedua gagal di sini, bukan diam-diam berjalan ganda.
    let listener = tokio::net::TcpListener::bind(listen).await?;
    tracing::info!("ZeroPass {} mendengarkan di http://{listen}", zp_server::VERSION);
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
            tracing::info!("berhenti");
        })
        .await?;
    Ok(())
}

async fn hourly(st: &AppState) {
    let now = st.now();
    let retention = st.config.trash_retention_days;
    match st.with_db(move |c| routes::vault::purge_trash(c, now, retention)).await {
        Ok(n) if n > 0 => tracing::info!(n, "entri lama di tempat sampah dihapus"),
        Ok(_) => {}
        Err(e) => tracing::error!(%e, "gagal membersihkan tempat sampah"),
    }
    let dir = st.config.backup_dir();
    let keep_days = st.config.backup_retention_days;
    let res = st
        .with_db(move |c| {
            let made =
                if backup::auto_due(&dir, now) { Some(backup::create(c, &dir, "auto", now)?) } else { None };
            Ok((made, backup::prune(&dir, now, keep_days)))
        })
        .await;
    match res {
        Ok((Some(b), removed)) => {
            tracing::info!(name = %b.name, size = b.size, removed, "backup otomatis dibuat")
        }
        Ok((None, removed)) if removed > 0 => tracing::info!(removed, "backup lama dihapus"),
        Ok(_) => {}
        Err(e) => tracing::error!(%e, "backup otomatis GAGAL"),
    }
    // Update: bersihkan staging yang sudah diproses updater, lalu cek GitHub bila waktunya.
    let cfg = st.config.clone();
    let _ = tokio::task::spawn_blocking(move || zp_server::update::cleanup_stage(&cfg, now)).await;
    st.update.check_if_due(&st.config, now).await;
}
