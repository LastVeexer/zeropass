//! Test integrasi API: setiap endpoint dijalankan lewat router lengkap
//! (termasuk middleware keamanan) dengan database di memori.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;
use zp_crypto::kdf::{KdfParams, LoginKeys};
use zp_crypto::keys::{self, NewAccount};
use zp_crypto::secret::Key32;
use zp_server::config::Config;
use zp_server::{AppState, db, routes};

const HOST: &str = "vault.example.ts.net";
const ID: &str = "0f8fad5b-d9cb-469f-a165-70867728950e";
const T0: i64 = 1_800_000_000_000;
static NEXT_APP: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn b64(b: &[u8]) -> String {
    STANDARD.encode(b)
}

struct App {
    router: Router,
    clock: Arc<AtomicI64>,
    setup_token: String,
}

struct Resp {
    status: StatusCode,
    headers: axum::http::HeaderMap,
    json: Value,
}

impl Resp {
    fn cookie(&self) -> String {
        let sc = self.headers.get(header::SET_COOKIE).expect("set-cookie").to_str().unwrap();
        sc.split(';').next().unwrap().to_string()
    }
}

impl App {
    fn new() -> Self {
        let cfg = Config {
            allowed_hosts: vec![HOST.into()],
            data_dir: std::env::temp_dir().join(format!(
                "zp-api-test-{}-{}",
                std::process::id(),
                NEXT_APP.fetch_add(1, Ordering::SeqCst)
            )),
            ..Config::default()
        };
        std::fs::create_dir_all(&cfg.data_dir).unwrap();
        let conn = db::open_in_memory().unwrap();
        let setup_token = routes::auth::prepare_setup_token(&conn, &cfg.data_dir).unwrap().unwrap();
        let clock = Arc::new(AtomicI64::new(T0));
        let c2 = clock.clone();
        let state =
            AppState::new(conn, cfg, Key32::from_bytes([9; 32]), Arc::new(move || c2.load(Ordering::SeqCst)));
        Self { router: routes::router(state), clock, setup_token }
    }

    fn advance(&self, ms: i64) {
        self.clock.fetch_add(ms, Ordering::SeqCst);
    }

    async fn send(&self, req: Request<Body>) -> Resp {
        let res = self.router.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let headers = res.headers().clone();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        Resp { status, headers, json }
    }

    async fn call(&self, method: &str, path: &str, cookie: Option<&str>, body: Option<Value>) -> Resp {
        let mut b = Request::builder().method(method).uri(path).header(header::HOST, HOST);
        if let Some(c) = cookie {
            b = b.header(header::COOKIE, c);
        }
        let req = match body {
            Some(v) => {
                b.header(header::CONTENT_TYPE, "application/json").body(Body::from(v.to_string())).unwrap()
            }
            None => b.body(Body::empty()).unwrap(),
        };
        self.send(req).await
    }
}

/// Kunci "browser" tanpa Argon2 (Master Key langsung) agar test cepat.
fn login_keys(seed: u8) -> LoginKeys {
    LoginKeys::from_master(&Key32::from_bytes([seed; 32])).unwrap()
}

fn kdf_json() -> Value {
    let d = KdfParams::DEFAULT;
    json!({ "m_kib": d.m_kib, "t": d.t, "p": d.p })
}

fn setup_body(acc: &NewAccount, token: &str) -> Value {
    json!({
        "setup_token": token,
        "salt": b64(&acc.salt),
        "kdf": kdf_json(),
        "auth_key": b64(acc.auth_key.expose()),
        "recovery_auth_key": b64(acc.recovery_key.auth_key().unwrap().expose()),
        "vk_wrapped_master": b64(&acc.vk_wrapped_master),
        "vk_wrapped_recovery": b64(&acc.vk_wrapped_recovery),
        "hint": "kopi pagi",
    })
}

async fn setup_account(app: &App) -> (NewAccount, LoginKeys, String) {
    let lk = login_keys(1);
    let acc = keys::create_account_with(&lk, [3; 16], KdfParams::DEFAULT).unwrap();
    let r = app.call("POST", "/api/setup", None, Some(setup_body(&acc, &app.setup_token))).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json);
    let cookie = r.cookie();
    (acc, lk, cookie)
}

async fn login(app: &App, lk: &LoginKeys, totp: Option<&str>) -> Resp {
    let mut body = json!({ "auth_key": b64(lk.auth_key.expose()) });
    if let Some(c) = totp {
        body["totp_code"] = json!(c);
    }
    app.call("POST", "/api/login", None, Some(body)).await
}

#[tokio::test]
async fn setup_requires_token_and_happens_once() {
    let app = App::new();
    let r = app.call("GET", "/api/status", None, None).await;
    assert_eq!(r.json["setup"], false);
    assert_eq!(r.json["setup_token_required"], true);

    let lk = login_keys(1);
    let acc = keys::create_account_with(&lk, [3; 16], KdfParams::DEFAULT).unwrap();
    let r = app.call("POST", "/api/setup", None, Some(setup_body(&acc, "SALAH"))).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);

    // Token boleh diketik huruf kecil.
    let r =
        app.call("POST", "/api/setup", None, Some(setup_body(&acc, &app.setup_token.to_lowercase()))).await;
    assert_eq!(r.status, StatusCode::CREATED);
    assert!(
        r.headers
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .contains("HttpOnly; Secure; SameSite=Strict")
    );

    let r = app.call("POST", "/api/setup", None, Some(setup_body(&acc, &app.setup_token))).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(app.call("GET", "/api/status", None, None).await.json["setup"], true);
}

#[tokio::test]
async fn setup_rejects_weak_kdf_and_bad_lengths() {
    let app = App::new();
    let lk = login_keys(1);
    let acc = keys::create_account_with(&lk, [3; 16], KdfParams::DEFAULT).unwrap();
    let mut body = setup_body(&acc, &app.setup_token);
    body["kdf"] = json!({ "m_kib": 1024, "t": 1, "p": 1 });
    assert_eq!(app.call("POST", "/api/setup", None, Some(body)).await.status, StatusCode::BAD_REQUEST);
    let mut body = setup_body(&acc, &app.setup_token);
    body["auth_key"] = json!(b64(&[1; 16]));
    assert_eq!(app.call("POST", "/api/setup", None, Some(body)).await.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn login_vault_items_logout() {
    let app = App::new();
    let (acc, lk, _) = setup_account(&app).await;

    let r = app.call("GET", "/api/prelogin", None, None).await;
    assert_eq!(r.json["salt"], b64(&acc.salt));
    assert_eq!(r.json["hint"], "kopi pagi");
    assert_eq!(r.json["hint"], "kopi pagi");

    assert_eq!(login(&app, &login_keys(2), None).await.json["error"], "login_failed");
    let r = login(&app, &lk, None).await;
    assert_eq!(r.status, StatusCode::OK);
    let cookie = r.cookie();

    // Vault: kunci terbungkus bisa dibuka oleh "browser".
    let r = app.call("GET", "/api/vault", Some(&cookie), None).await;
    let wrapped = STANDARD.decode(r.json["vk_wrapped_master"].as_str().unwrap()).unwrap();
    let vk = keys::open_vault(&lk, &wrapped).unwrap();

    // Buat entri.
    let blob = zp_crypto::item::encrypt_item_json(&vk, ID, br#"{"name":"Gmail"}"#).unwrap();
    let put = |rev: i64, blob: &[u8]| json!({ "revision": rev, "blob": b64(blob) });
    let r = app.call("PUT", &format!("/api/items/{ID}"), Some(&cookie), Some(put(0, &blob))).await;
    assert_eq!(r.json["revision"], 1);
    // Revisi basi → konflik.
    let r = app.call("PUT", &format!("/api/items/{ID}"), Some(&cookie), Some(put(0, &blob))).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = app.call("PUT", &format!("/api/items/{ID}"), Some(&cookie), Some(put(1, &blob))).await;
    assert_eq!(r.json["revision"], 2);

    // Blob palsu / ID aneh ditolak.
    let r = app.call("PUT", "/api/items/not-a-uuid", Some(&cookie), Some(put(0, &blob))).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let r = app.call("PUT", &format!("/api/items/{ID}"), Some(&cookie), Some(put(2, b"short"))).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);

    // Hapus permanen harus lewat tempat sampah dulu.
    let r = app.call("DELETE", &format!("/api/items/{ID}?permanent=true"), Some(&cookie), None).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let r = app.call("DELETE", &format!("/api/items/{ID}"), Some(&cookie), None).await;
    assert_eq!(r.json["revision"], 3);
    let r = app.call("GET", "/api/vault", Some(&cookie), None).await;
    assert!(r.json["items"][0]["deleted_at"].is_i64());
    let r = app.call("POST", &format!("/api/items/{ID}/restore"), Some(&cookie), None).await;
    assert_eq!(r.json["revision"], 4);
    let r = app.call("GET", "/api/vault", Some(&cookie), None).await;
    let item = &r.json["items"][0];
    assert!(item["deleted_at"].is_null());
    let blob = STANDARD.decode(item["blob"].as_str().unwrap()).unwrap();
    assert_eq!(&*zp_crypto::item::decrypt_item_json(&vk, ID, &blob).unwrap(), br#"{"name":"Gmail"}"#);

    // Logout mencabut sesi.
    assert_eq!(app.call("POST", "/api/logout", Some(&cookie), None).await.status, StatusCode::OK);
    assert_eq!(app.call("GET", "/api/vault", Some(&cookie), None).await.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn unauthenticated_and_bogus_cookie_rejected() {
    let app = App::new();
    setup_account(&app).await;
    assert_eq!(app.call("GET", "/api/vault", None, None).await.status, StatusCode::UNAUTHORIZED);
    let r = app.call("GET", "/api/vault", Some("__Host-zp_session=palsu"), None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn session_idle_and_absolute_expiry() {
    let app = App::new();
    let (_, lk, _) = setup_account(&app).await;
    let cookie = login(&app, &lk, None).await.cookie();
    app.advance(29 * 60_000);
    assert_eq!(app.call("GET", "/api/vault", Some(&cookie), None).await.status, StatusCode::OK);
    app.advance(31 * 60_000);
    assert_eq!(app.call("GET", "/api/vault", Some(&cookie), None).await.status, StatusCode::UNAUTHORIZED);

    // Batas absolut 12 jam walaupun aktif terus.
    let cookie = login(&app, &lk, None).await.cookie();
    for _ in 0..25 {
        app.advance(29 * 60_000);
        app.call("GET", "/api/vault", Some(&cookie), None).await;
    }
    assert_eq!(app.call("GET", "/api/vault", Some(&cookie), None).await.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn lockout_after_repeated_failures() {
    let app = App::new();
    let (_, lk, _) = setup_account(&app).await;
    for _ in 0..5 {
        assert_eq!(login(&app, &login_keys(7), None).await.status, StatusCode::UNAUTHORIZED);
    }
    // Password benar pun ditolak selama terkunci.
    let r = login(&app, &lk, None).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(r.json["retry_after"], 30);
    app.advance(30_000);
    assert_eq!(login(&app, &lk, None).await.status, StatusCode::OK);
}

#[tokio::test]
async fn host_and_origin_checks() {
    let app = App::new();
    let req = |host: &str| {
        Request::builder().uri("/api/health").header(header::HOST, host).body(Body::empty()).unwrap()
    };
    assert_eq!(app.send(req("evil.com")).await.status, StatusCode::FORBIDDEN);
    assert_eq!(app.send(req(HOST)).await.status, StatusCode::OK);
    assert_eq!(app.send(req("127.0.0.1:8743")).await.status, StatusCode::OK);

    let fwd = Request::builder()
        .uri("/api/health")
        .header(header::HOST, "127.0.0.1:8743")
        .header("x-forwarded-host", "evil.com")
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.send(fwd).await.status, StatusCode::FORBIDDEN);

    let post = |origin: &str| {
        Request::builder()
            .method("POST")
            .uri("/api/logout")
            .header(header::HOST, HOST)
            .header(header::ORIGIN, origin)
            .body(Body::empty())
            .unwrap()
    };
    assert_eq!(app.send(post("https://evil.com")).await.status, StatusCode::FORBIDDEN);
    // Origin benar lolos guard (lalu 401 karena belum login).
    assert_eq!(app.send(post(&format!("https://{HOST}"))).await.status, StatusCode::UNAUTHORIZED);

    // Tanpa Origin, tapi browser menandai request lintas situs.
    let fetch_site = |site: &str| {
        Request::builder()
            .method("POST")
            .uri("/api/logout")
            .header(header::HOST, HOST)
            .header("sec-fetch-site", site)
            .body(Body::empty())
            .unwrap()
    };
    assert_eq!(app.send(fetch_site("cross-site")).await.status, StatusCode::FORBIDDEN);
    assert_eq!(app.send(fetch_site("same-site")).await.status, StatusCode::FORBIDDEN);
    assert_eq!(app.send(fetch_site("same-origin")).await.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn security_headers_present() {
    let app = App::new();
    let r = app.call("GET", "/api/health", None, None).await;
    let h = |k: &str| r.headers.get(k).map(|v| v.to_str().unwrap().to_string()).unwrap_or_default();
    assert!(h("content-security-policy").contains("frame-ancestors 'none'"));
    assert_eq!(h("x-frame-options"), "DENY");
    assert_eq!(h("cache-control"), "no-store");
    assert_eq!(h("referrer-policy"), "no-referrer");
    assert_eq!(app.call("GET", "/api/tidak-ada", None, None).await.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn change_password_revokes_other_sessions() {
    let app = App::new();
    let (_, lk, setup_cookie) = setup_account(&app).await;
    let cookie = login(&app, &lk, None).await.cookie();
    let r = app.call("GET", "/api/vault", Some(&cookie), None).await;
    let vk = keys::open_vault(&lk, &STANDARD.decode(r.json["vk_wrapped_master"].as_str().unwrap()).unwrap())
        .unwrap();

    let new_lk = login_keys(5);
    let ch = keys::change_password_with(&vk, &new_lk, [4; 16], KdfParams::DEFAULT).unwrap();
    let body = |current: &LoginKeys| {
        json!({
            "current_auth_key": b64(current.auth_key.expose()),
            "salt": b64(&ch.salt),
            "kdf": kdf_json(),
            "auth_key": b64(ch.auth_key.expose()),
            "vk_wrapped_master": b64(&ch.vk_wrapped_master),
        })
    };
    // Re-auth salah ditolak.
    let r = app.call("POST", "/api/account/password", Some(&cookie), Some(body(&login_keys(9)))).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = app.call("POST", "/api/account/password", Some(&cookie), Some(body(&lk))).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);

    assert_eq!(app.call("GET", "/api/vault", Some(&cookie), None).await.status, StatusCode::OK);
    assert_eq!(
        app.call("GET", "/api/vault", Some(&setup_cookie), None).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(login(&app, &lk, None).await.status, StatusCode::UNAUTHORIZED);
    let r = login(&app, &new_lk, None).await;
    assert_eq!(r.status, StatusCode::OK);
    let c2 = r.cookie();
    let r = app.call("GET", "/api/vault", Some(&c2), None).await;
    let wrapped = STANDARD.decode(r.json["vk_wrapped_master"].as_str().unwrap()).unwrap();
    assert_eq!(keys::open_vault(&new_lk, &wrapped).unwrap(), vk);
}

#[tokio::test]
async fn recovery_flow() {
    let app = App::new();
    let (acc, _lk, cookie) = setup_account(&app).await;

    let r = app.call("GET", "/api/recovery", None, None).await;
    let wrapped_rec = STANDARD.decode(r.json["vk_wrapped_recovery"].as_str().unwrap()).unwrap();
    let rk = keys::RecoveryKey::parse(&acc.recovery_key.to_display()).unwrap();
    let vk = keys::recover_vault(&rk, &wrapped_rec).unwrap();

    let new_lk = login_keys(6);
    let ch = keys::change_password_with(&vk, &new_lk, [8; 16], KdfParams::DEFAULT).unwrap();
    let body = |rak: &[u8]| {
        json!({
            "recovery_auth_key": b64(rak),
            "salt": b64(&ch.salt),
            "kdf": kdf_json(),
            "auth_key": b64(ch.auth_key.expose()),
            "vk_wrapped_master": b64(&ch.vk_wrapped_master),
        })
    };
    assert_eq!(
        app.call("POST", "/api/recovery", None, Some(body(&[1; 32]))).await.status,
        StatusCode::UNAUTHORIZED
    );
    let r = app.call("POST", "/api/recovery", None, Some(body(rk.auth_key().unwrap().expose()))).await;
    assert_eq!(r.status, StatusCode::OK);
    // Sesi lama dicabut, password baru berlaku.
    assert_eq!(app.call("GET", "/api/vault", Some(&cookie), None).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(login(&app, &new_lk, None).await.status, StatusCode::OK);
}

#[tokio::test]
async fn totp_enable_login_and_replay() {
    let app = App::new();
    let (_, lk, cookie) = setup_account(&app).await;
    let reauth = json!({ "current_auth_key": b64(lk.auth_key.expose()) });
    let r = app.call("POST", "/api/account/totp/setup", Some(&cookie), Some(reauth)).await;
    assert!(r.json["otpauth_uri"].as_str().unwrap().starts_with("otpauth://totp/ZeroPass:"));
    let secret = data_encoding::BASE32_NOPAD.decode(r.json["secret"].as_str().unwrap().as_bytes()).unwrap();
    let code_now = |app: &App| {
        let now = app.clock.load(Ordering::SeqCst);
        format!("{:06}", zp_crypto::totp::code_at(&secret, now / 1000 / 30, 6))
    };

    let r =
        app.call("POST", "/api/account/totp/enable", Some(&cookie), Some(json!({ "code": "000000" }))).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let r = app
        .call("POST", "/api/account/totp/enable", Some(&cookie), Some(json!({ "code": code_now(&app) })))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(app.call("GET", "/api/account", Some(&cookie), None).await.json["totp_enabled"], true);

    // Tanpa kode → totp_required; kode yang sama tidak boleh dipakai ulang.
    assert_eq!(login(&app, &lk, None).await.json["error"], "totp_required");
    let same = code_now(&app);
    assert_eq!(login(&app, &lk, Some(&same)).await.status, StatusCode::UNAUTHORIZED);
    app.advance(30_000);
    assert_eq!(login(&app, &lk, Some(&code_now(&app))).await.status, StatusCode::OK);
}

#[tokio::test]
async fn sessions_list_and_revoke_and_audit() {
    let app = App::new();
    let (_, lk, cookie) = setup_account(&app).await;
    let other = login(&app, &lk, None).await.cookie();
    let r = app.call("GET", "/api/sessions", Some(&cookie), None).await;
    let list = r.json.as_array().unwrap();
    assert_eq!(list.len(), 2);
    let other_id = list.iter().find(|s| s["current"] == false).unwrap()["id"].as_i64().unwrap();
    let r = app.call("DELETE", &format!("/api/sessions/{other_id}"), Some(&cookie), None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(app.call("GET", "/api/vault", Some(&other), None).await.status, StatusCode::UNAUTHORIZED);

    let r = app.call("GET", "/api/audit", Some(&cookie), None).await;
    let events: Vec<&str> = r.json.as_array().unwrap().iter().map(|e| e["event"].as_str().unwrap()).collect();
    assert!(events.contains(&"setup"));
    assert!(events.contains(&"login"));
    assert!(events.contains(&"session_revoked"));
}

#[tokio::test]
async fn trash_purge() {
    let app = App::new();
    let conn = db::open_in_memory().unwrap();
    conn.execute(
        "INSERT INTO items (id, revision, blob, created_at, updated_at, deleted_at) VALUES ('a', 1, x'00', 0, 0, 0)",
        [],
    )
    .unwrap();
    assert_eq!(routes::vault::purge_trash(&conn, 31 * 86_400_000, 30).unwrap(), 1);
    drop(app);
}

#[tokio::test]
async fn backups_list_and_manual_cooldown() {
    let app = App::new();
    assert_eq!(app.call("GET", "/api/backups", None, None).await.status, StatusCode::UNAUTHORIZED);
    let (_, _, cookie) = setup_account(&app).await;
    let r = app.call("GET", "/api/backups", Some(&cookie), None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["items"].as_array().unwrap().len(), 0);
    assert_eq!(r.json["retention_days"], 30);

    let r = app.call("POST", "/api/backups", Some(&cookie), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    assert_eq!(r.json["kind"], "manual");
    assert!(r.json["name"].as_str().unwrap().starts_with("zeropass-20270115-"));
    // Backup kedua dalam 1 menit ditolak.
    let r = app.call("POST", "/api/backups", Some(&cookie), None).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(r.json["retry_after"].as_i64().unwrap() > 0);

    let r = app.call("GET", "/api/backups", Some(&cookie), None).await;
    assert_eq!(r.json["items"].as_array().unwrap().len(), 1);
    // Tidak ada endpoint restore dari browser.
    let r = app.call("POST", "/api/backups/restore", Some(&cookie), Some(json!({}))).await;
    assert!(r.status == StatusCode::NOT_FOUND || r.status == StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn spa_routes_and_api_404() {
    let app = App::new();
    // Rute SPA dilayani index.html (atau 503 jika build tanpa UI), bukan 404.
    let r = app.call("GET", "/vault", None, None).await;
    assert!(r.status == StatusCode::OK || r.status == StatusCode::SERVICE_UNAVAILABLE, "{}", r.status);
    // File yang tidak ada → 404; API yang tidak ada → 404 JSON.
    assert_eq!(app.call("GET", "/tidak-ada.js", None, None).await.status, StatusCode::NOT_FOUND);
    let r = app.call("GET", "/api/tidak-ada", None, None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(r.json["error"], "not_found");
    assert_ne!(app.call("GET", "/../etc/passwd", None, None).await.status, StatusCode::OK);
}
