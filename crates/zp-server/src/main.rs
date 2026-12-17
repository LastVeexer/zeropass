//! Titik masuk `zeropass.exe`.
//!
//! Pemakaian:
//! ```text
//! zeropass.exe [--config <path>]
//! zeropass.exe --version
//! ```
//! Tanpa `--config`, server mencari `C:\ProgramData\ZeroPass\config.toml`
//! (Windows) lalu memakai nilai default (folder `zeropass-data` di folder kerja).

use std::path::PathBuf;
use std::sync::Arc;

use zp_server::config::Config;
use zp_server::{AppState, db, routes, state};

fn parse_args() -> Result<Option<PathBuf>, String> {
    let mut args = std::env::args().skip(1);
    let mut config = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--config" => config = Some(PathBuf::from(args.next().ok_or("--config butuh path")?)),
            "--version" | "-V" => {
                println!("zeropass {}", zp_server::VERSION);
                std::process::exit(0);
            }
            "--help" | "-h" => {
                println!("zeropass [--config <path>] [--version]");
                std::process::exit(0);
            }
            other => return Err(format!("argumen tidak dikenal: {other}")),
        }
    }
    if config.is_none() && cfg!(windows) {
        let p = PathBuf::from(r"C:\ProgramData\ZeroPass\config.toml");
        if p.exists() {
            config = Some(p);
        }
    }
    Ok(config)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt().with_target(false).init();
    let cfg_path = parse_args()?;
    let cfg = Config::load(cfg_path.as_deref())?;
    std::fs::create_dir_all(&cfg.data_dir)?;
    let conn = db::open(&cfg.db_path(), &cfg.data_dir.join("backups"))?;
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
    let retention = cfg.trash_retention_days;
    let web_index =
        cfg.web_dir.as_ref().map(|d| std::fs::read_to_string(d.join("index.html"))).transpose()?;
    let mut state = AppState::new(conn, cfg, key, Arc::new(zp_server::util::now_ms));
    if let Some(html) = web_index {
        state = state.with_ui_index(&html);
    }

    // Bersihkan tempat sampah saat start lalu setiap jam.
    let st = state.clone();
    tokio::spawn(async move {
        loop {
            let now = st.now();
            match st.with_db(move |c| routes::vault::purge_trash(c, now, retention)).await {
                Ok(n) if n > 0 => tracing::info!(n, "entri lama di tempat sampah dihapus"),
                Ok(_) => {}
                Err(e) => tracing::error!(%e, "gagal membersihkan tempat sampah"),
            }
            tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
        }
    });

    let app = routes::router(state);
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
