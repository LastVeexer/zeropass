//! Test integrasi update: server ZeroPass berbicara dengan "GitHub" palsu
//! di 127.0.0.1 yang menyajikan rilis bertanda tangan kunci uji.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, Request, StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::get;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;
use zp_crypto::kdf::{KdfParams, LoginKeys};
use zp_crypto::keys;
use zp_crypto::secret::Key32;
use zp_release::{Manifest, SigningKeys, job};
use zp_server::config::{Config, UpdateConfig};
use zp_server::{AppState, db, routes};

const HOST: &str = "vault.example.ts.net";
const TOKEN: &str = "github_pat_UJI1234567890abcdefghij";

fn b64(b: &[u8]) -> String {
    STANDARD.encode(b)
}

type Files = Vec<(String, Vec<u8>)>;

#[derive(Clone)]
struct Mock {
    files: Arc<Mutex<Files>>,
}

fn signer() -> SigningKeys {
    SigningKeys::from_seeds([7; 32], [8; 32])
}

/// Membuat rilis uji: (manifest, sig, zip name, zip bytes).
fn release(version: &str, min: &str, keys: &SigningKeys, zip: &[u8]) -> Vec<(String, Vec<u8>)> {
    let m = Manifest {
        product: "zeropass".into(),
        version: version.into(),
        released_at: "2026-12-18".into(),
        zip: zp_release::zip_name(version),
        sha256: zp_release::sha256_hex(zip),
        size: zip.len() as u64,
        min_version: min.into(),
        notes: format!("Rilis uji {version}"),
    };
    let mb = serde_json::to_vec_pretty(&m).unwrap();
    let sig = keys.sign(&mb).unwrap();
    vec![("manifest.json".into(), mb), ("manifest.sig".into(), sig), (m.zip, zip.to_vec())]
}

async fn latest(State(mock): State<Mock>, headers: HeaderMap) -> impl IntoResponse {
    if headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) != Some(&format!("Bearer {TOKEN}")) {
        return (StatusCode::UNAUTHORIZED, "no").into_response();
    }
    let host = headers.get(header::HOST).unwrap().to_str().unwrap().to_string();
    let assets: Vec<Value> = mock
        .files
        .lock()
        .unwrap()
        .iter()
        .map(|(n, _)| json!({ "name": n, "url": format!("http://{host}/assets/{n}") }))
        .collect();
    axum::Json(json!({ "tag_name": "v", "assets": assets })).into_response()
}

async fn asset(State(mock): State<Mock>, Path(name): Path<String>, headers: HeaderMap) -> impl IntoResponse {
    if headers.get(header::ACCEPT).and_then(|v| v.to_str().ok()) != Some("application/octet-stream") {
        return (StatusCode::BAD_REQUEST, Vec::new()).into_response();
    }
    match mock.files.lock().unwrap().iter().find(|(n, _)| *n == name) {
        Some((_, d)) => (StatusCode::OK, d.clone()).into_response(),
        None => (StatusCode::NOT_FOUND, Vec::new()).into_response(),
    }
}

async fn start_mock(files: Vec<(String, Vec<u8>)>) -> (Mock, String) {
    let mock = Mock { files: Arc::new(Mutex::new(files)) };
    let app = Router::new()
        .route("/repos/o/r/releases/latest", get(latest))
        .route("/assets/{name}", get(asset))
        .with_state(mock.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (mock, format!("http://{addr}"))
}

struct App {
    router: Router,
    cfg: Config,
    cookie: String,
    lk: LoginKeys,
}

impl App {
    async fn new(api_base: String) -> Self {
        let cfg = Config {
            allowed_hosts: vec![HOST.into()],
            data_dir: std::env::temp_dir().join(format!("zp-update-test-{}", zp_crypto_rand())),
            update: UpdateConfig { repo: "o/r".into(), api_base, ..UpdateConfig::default() },
            ..Config::default()
        };
        cfg.validate().unwrap();
        std::fs::create_dir_all(&cfg.data_dir).unwrap();
        let conn = db::open_in_memory().unwrap();
        let token = routes::auth::prepare_setup_token(&conn, &cfg.data_dir).unwrap().unwrap();
        let state =
            AppState::new(conn, cfg.clone(), Key32::from_bytes([9; 32]), Arc::new(|| 1_800_000_000_000))
                .with_release_key(Some(signer().public()));
        let lk = LoginKeys::from_master(&Key32::from_bytes([1; 32])).unwrap();
        let acc = keys::create_account_with(&lk, [3; 16], KdfParams::DEFAULT).unwrap();
        let d = KdfParams::DEFAULT;
        let mut app = Self { router: routes::router(state), cfg, cookie: String::new(), lk };
        let body = json!({
            "setup_token": token,
            "salt": b64(&acc.salt),
            "kdf": { "m_kib": d.m_kib, "t": d.t, "p": d.p },
            "auth_key": b64(acc.auth_key.expose()),
            "recovery_auth_key": b64(acc.recovery_key.auth_key().unwrap().expose()),
            "vk_wrapped_master": b64(&acc.vk_wrapped_master),
            "vk_wrapped_recovery": b64(&acc.vk_wrapped_recovery),
            "hint": "",
        });
        let (status, headers, _) = app.call_raw("POST", "/api/setup", Some(body)).await;
        assert_eq!(status, StatusCode::CREATED);
        let sc = headers.get(header::SET_COOKIE).unwrap().to_str().unwrap();
        app.cookie = sc.split(';').next().unwrap().to_string();
        app
    }

    async fn call_raw(
        &self,
        method: &str,
        path: &str,
        body: Option<Value>,
    ) -> (StatusCode, HeaderMap, Value) {
        let mut b = Request::builder().method(method).uri(path).header(header::HOST, HOST);
        if !self.cookie.is_empty() {
            b = b.header(header::COOKIE, &self.cookie);
        }
        let req = match body {
            Some(v) => {
                b.header(header::CONTENT_TYPE, "application/json").body(Body::from(v.to_string())).unwrap()
            }
            None => b.body(Body::empty()).unwrap(),
        };
        let res = self.router.clone().oneshot(req).await.unwrap();
        let (status, headers) = (res.status(), res.headers().clone());
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (status, headers, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    async fn call(&self, method: &str, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        let (s, _, j) = self.call_raw(method, path, body).await;
        (s, j)
    }

    fn stage_dir(&self) -> std::path::PathBuf {
        self.cfg.data_dir.join(job::UPDATE_DIR)
    }
}

/// Versi "lebih baru" dari versi yang sedang dibangun (tidak bergantung pada
/// isi Cargo.toml, supaya test tetap lulus saat release.ps1 menaikkan versi).
fn newer() -> String {
    let v = zp_release::Version::parse(zp_server::VERSION).unwrap();
    format!("{}.1.0", v.0 + 1)
}

/// `min_version` yang lebih tinggi dari versi sekarang (tetap ≤ [`newer`]).
fn newer_min() -> String {
    let v = zp_release::Version::parse(zp_server::VERSION).unwrap();
    format!("{}.0.0", v.0 + 1)
}

fn zp_crypto_rand() -> String {
    zp_crypto::random::array::<8>().unwrap().iter().map(|b| format!("{b:02x}")).collect()
}

#[tokio::test]
async fn full_update_flow() {
    let zip = b"PK-isi-zip-uji".to_vec();
    let (_mock, base) = start_mock(release(&newer(), "0.1.0", &signer(), &zip)).await;
    let app = App::new(base).await;

    let (s, j) = app.call("GET", "/api/update", None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(j["token_set"], false);
    assert_eq!(j["key_id"], signer().public().key_id());

    // Tanpa token: cek gagal dengan pesan jelas.
    let (_, j) = app.call("POST", "/api/update/check", None).await;
    assert!(j["check"]["error"].as_str().unwrap().contains("token"), "{j}");

    // Token tidak valid ditolak, token valid disimpan.
    let (s, _) = app.call("PUT", "/api/update/token", Some(json!({ "token": "a b" }))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, j) = app.call("PUT", "/api/update/token", Some(json!({ "token": TOKEN }))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(j["token_set"], true);

    let (_, j) = app.call("POST", "/api/update/check", None).await;
    assert_eq!(j["check"]["available"], true, "{j}");
    assert_eq!(j["check"]["latest_version"], newer());
    assert_eq!(j["check"]["notes"], format!("Rilis uji {}", newer()));

    // Master password salah → ditolak, tidak ada yang disiapkan.
    let wrong = LoginKeys::from_master(&Key32::from_bytes([2; 32])).unwrap();
    let (s, _) = app
        .call("POST", "/api/update/apply", Some(json!({ "auth_key": b64(wrong.auth_key.expose()) })))
        .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    assert!(!app.stage_dir().join(job::REQUEST_FILE).exists());

    // Benar → file staging + backup pra-update.
    let body = json!({ "auth_key": b64(app.lk.auth_key.expose()) });
    let (s, j) = app.call("POST", "/api/update/apply", Some(body.clone())).await;
    assert_eq!(s, StatusCode::OK, "{j}");
    let req: job::Request =
        serde_json::from_slice(&std::fs::read(app.stage_dir().join(job::REQUEST_FILE)).unwrap()).unwrap();
    req.validate().unwrap();
    assert_eq!(req.version, newer());
    assert_eq!(std::fs::read(app.stage_dir().join(zp_release::zip_name(&newer()))).unwrap(), zip);
    let backup = req.backup.unwrap();
    assert!(backup.contains("pre-update-"));
    assert!(app.cfg.backup_dir().join(&backup).exists());

    // Selama updater belum memproses, permintaan kedua ditolak.
    let (_, j) = app.call("GET", "/api/update", None).await;
    assert_eq!(j["pending"], true);
    let (s, j) = app.call("POST", "/api/update/apply", Some(body)).await;
    assert_eq!(s, StatusCode::BAD_GATEWAY, "{j}");

    // Updater menulis status selesai → staging dibersihkan.
    let st = job::Status {
        id: req.id,
        state: job::JobState::Done,
        version: newer(),
        message: "ok".into(),
        updated_at: 1,
    };
    let udir = app.cfg.data_dir.join(job::UPDATER_DIR);
    std::fs::create_dir_all(&udir).unwrap();
    std::fs::write(udir.join(job::STATUS_FILE), serde_json::to_vec(&st).unwrap()).unwrap();
    zp_server::update::cleanup_stage(&app.cfg, 1_800_000_000_000);
    assert!(!app.stage_dir().join(job::REQUEST_FILE).exists());
    let (_, j) = app.call("GET", "/api/update", None).await;
    assert_eq!(j["pending"], false);
    assert_eq!(j["job"]["state"], "done");
}

#[tokio::test]
async fn foreign_signature_rejected() {
    let other = SigningKeys::from_seeds([1; 32], [2; 32]);
    let (_mock, base) = start_mock(release(&newer(), "0.1.0", &other, b"zip")).await;
    let app = App::new(base).await;
    app.call("PUT", "/api/update/token", Some(json!({ "token": TOKEN }))).await;
    let (_, j) = app.call("POST", "/api/update/check", None).await;
    assert_eq!(j["check"]["available"], false);
    assert!(j["check"]["error"].as_str().unwrap().contains("DITOLAK"), "{j}");
    let (s, _) = app
        .call("POST", "/api/update/apply", Some(json!({ "auth_key": b64(app.lk.auth_key.expose()) })))
        .await;
    assert_eq!(s, StatusCode::BAD_GATEWAY);
    assert!(!app.stage_dir().join(job::REQUEST_FILE).exists());
}

#[tokio::test]
async fn tampered_zip_rejected() {
    let mut files = release(&newer(), "0.1.0", &signer(), b"zip asli");
    files[2].1 = b"zip palsu".to_vec();
    let (_mock, base) = start_mock(files).await;
    let app = App::new(base).await;
    app.call("PUT", "/api/update/token", Some(json!({ "token": TOKEN }))).await;
    let (_, j) = app.call("POST", "/api/update/check", None).await;
    assert_eq!(j["check"]["available"], true);
    let (s, j) = app
        .call("POST", "/api/update/apply", Some(json!({ "auth_key": b64(app.lk.auth_key.expose()) })))
        .await;
    assert_eq!(s, StatusCode::BAD_GATEWAY);
    assert!(j["message"].as_str().unwrap().contains("tidak cocok"), "{j}");
    assert!(!app.stage_dir().join(job::REQUEST_FILE).exists());
}

#[tokio::test]
async fn older_or_same_version_not_offered() {
    let (mock, base) = start_mock(release(zp_server::VERSION, "0.1.0", &signer(), b"zip")).await;
    let app = App::new(base).await;
    app.call("PUT", "/api/update/token", Some(json!({ "token": TOKEN }))).await;
    let (_, j) = app.call("POST", "/api/update/check", None).await;
    assert_eq!(j["check"]["available"], false, "{j}");
    assert!(j["check"]["error"].is_null());
    let (s, _) = app
        .call("POST", "/api/update/apply", Some(json!({ "auth_key": b64(app.lk.auth_key.expose()) })))
        .await;
    assert_eq!(s, StatusCode::BAD_GATEWAY);
    // min_version lebih tinggi dari versi sekarang → diblokir dengan alasan.
    *mock.files.lock().unwrap() = release(&newer(), &newer_min(), &signer(), b"zip");
    let (_, j) = app.call("POST", "/api/update/check", None).await;
    assert_eq!(j["check"]["available"], false);
    assert!(j["check"]["blocked"].as_str().unwrap().contains("perantara"), "{j}");
}
