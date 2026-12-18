//! Request HTTP acak ke router lengkap (middleware keamanan + semua endpoint)
//! dengan database di memori. Server tidak boleh panic dan tidak boleh
//! menjawab 5xx untuk input apa pun.
#![no_main]
use std::sync::{Arc, OnceLock};

use axum::Router;
use axum::body::Body;
use axum::http::{Request, header};
use libfuzzer_sys::fuzz_target;
use tower::ServiceExt;
use zp_crypto::kdf::{KdfParams, LoginKeys};
use zp_crypto::keys;
use zp_crypto::secret::Key32;
use zp_server::config::Config;
use zp_server::util::b64;
use zp_server::{AppState, db, routes};

const HOST: &str = "vault.example.ts.net";
const METHODS: [&str; 5] = ["GET", "POST", "PUT", "DELETE", "PATCH"];
// `/api/logout` sengaja tidak ada supaya sesi fuzzing tetap hidup.
const PATHS: [&str; 22] = [
    "/api/status",
    "/api/setup",
    "/api/prelogin",
    "/api/login",
    "/api/recovery",
    "/api/health",
    "/api/vault",
    "/api/items/",
    "/api/items/0f8fad5b-d9cb-469f-a165-70867728950e",
    "/api/items/0f8fad5b-d9cb-469f-a165-70867728950e/restore",
    "/api/account",
    "/api/account/password",
    "/api/account/totp/setup",
    "/api/account/totp/enable",
    "/api/account/recovery-key",
    "/api/sessions/",
    "/api/audit",
    "/api/backups",
    "/api/update",
    "/api/update/token",
    "/api/update/apply",
    "/",
];
/// Endpoint yang memang menjawab 502 bila GitHub/updater tidak tersedia.
const MAY_502: [&str; 2] = ["/api/update/apply", "/api/update/check"];

struct App {
    rt: tokio::runtime::Runtime,
    router: Router,
    cookie: String,
}

fn app() -> &'static App {
    static APP: OnceLock<App> = OnceLock::new();
    APP.get_or_init(|| {
        let cfg = Config {
            allowed_hosts: vec![HOST.into()],
            data_dir: std::env::temp_dir().join(format!("zp-fuzz-http-{}", std::process::id())),
            ..Config::default()
        };
        std::fs::create_dir_all(&cfg.data_dir).expect("mkdir");
        let conn = db::open_in_memory().expect("db");
        let token = routes::auth::prepare_setup_token(&conn, &cfg.data_dir).expect("token").expect("baru");
        let state = AppState::new(conn, cfg, Key32::from_bytes([9; 32]), Arc::new(|| 1_800_000_000_000));
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("rt");
        let router = routes::router(state);
        // Akun + sesi asli supaya endpoint yang butuh login ikut teruji.
        let lk = LoginKeys::from_master(&Key32::from_bytes([1; 32])).expect("lk");
        let acc = keys::create_account_with(&lk, [3; 16], KdfParams::DEFAULT).expect("acc");
        let d = KdfParams::DEFAULT;
        let body = format!(
            r#"{{"setup_token":"{token}","salt":"{}","kdf":{{"m_kib":{},"t":{},"p":{}}},"auth_key":"{}","recovery_auth_key":"{}","vk_wrapped_master":"{}","vk_wrapped_recovery":"{}","hint":""}}"#,
            b64(&acc.salt), d.m_kib, d.t, d.p, b64(acc.auth_key.expose()),
            b64(acc.recovery_key.auth_key().expect("rk").expose()), b64(&acc.vk_wrapped_master),
            b64(&acc.vk_wrapped_recovery),
        );
        let req = Request::post("/api/setup")
            .header(header::HOST, HOST)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body))
            .expect("req");
        let res = rt.block_on(router.clone().oneshot(req)).expect("setup");
        assert_eq!(res.status(), 201, "setup gagal");
        let sc = res.headers().get(header::SET_COOKIE).expect("cookie").to_str().expect("str");
        let cookie = sc.split(';').next().expect("kv").to_string();
        App { rt, router, cookie }
    })
}

fuzz_target!(|data: &[u8]| {
    if data.len() < 3 {
        return;
    }
    let app = app();
    let method = METHODS[data[0] as usize % METHODS.len()];
    let mut path = PATHS[data[1] as usize % PATHS.len()].to_string();
    let flags = data[2];
    let rest = &data[3..];
    // Bit 0: pakai bagian awal input sebagai sufiks path.
    let (suffix, body) = if flags & 1 == 1 { rest.split_at(rest.len().min(16)) } else { (&[][..], rest) };
    if let Ok(s) = std::str::from_utf8(suffix) {
        path.push_str(s);
    }
    let mut b = Request::builder().method(method).uri(path.as_str()).header(header::HOST, HOST);
    if flags & 2 == 2 {
        b = b.header(header::CONTENT_TYPE, "application/json");
    }
    if flags & 4 == 4 {
        b = b.header(header::ORIGIN, format!("https://{HOST}"));
    }
    if flags & 8 == 8 {
        b = b.header(header::COOKIE, app.cookie.as_str());
    }
    let Ok(req) = b.body(Body::from(body.to_vec())) else { return };
    let res = app.rt.block_on(app.router.clone().oneshot(req)).expect("infallible");
    let ok_502 = res.status() == 502 && MAY_502.iter().any(|p| path.starts_with(p));
    assert!(ok_502 || !res.status().is_server_error(), "{method} {path} -> {}", res.status());
});
