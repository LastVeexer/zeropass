//! Uji pemulihan bencana (M6): "Optiplex rusak".
//!
//! 1. Komputer lama: setup, simpan entri, aktifkan 2FA, buat backup manual.
//! 2. Komputer baru: folder data kosong, `server.key` BERBEDA (DPAPI tidak bisa
//!    dibawa), backup dipulihkan dengan `backup::restore` (sama seperti
//!    `restore.ps1` → `zeropass.exe restore`).
//! 3. Master password saja tidak cukup karena 2FA tidak bisa diperiksa →
//!    server menjawab `totp_unavailable`, bukan error internal.
//! 4. Recovery Key membuka vault, memasang master password baru, mematikan 2FA.
//! 5. Entri lama terbaca utuh.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;
use zp_crypto::kdf::{KdfParams, LoginKeys};
use zp_crypto::keys;
use zp_crypto::secret::Key32;
use zp_server::config::Config;
use zp_server::{AppState, backup, db, routes};

const HOST: &str = "vault.example.ts.net";
const ID: &str = "0f8fad5b-d9cb-469f-a165-70867728950e";
const T0: i64 = 1_800_000_000_000;

fn b64(b: &[u8]) -> String {
    STANDARD.encode(b)
}

fn kdf_json() -> Value {
    let d = KdfParams::DEFAULT;
    json!({ "m_kib": d.m_kib, "t": d.t, "p": d.p })
}

fn machine(dir: &Path, server_key: u8) -> (Router, Config, Option<String>) {
    let cfg = Config { allowed_hosts: vec![HOST.into()], data_dir: dir.to_path_buf(), ..Config::default() };
    std::fs::create_dir_all(cfg.backup_dir()).unwrap();
    let conn = db::open(&cfg.db_path(), &cfg.backup_dir()).unwrap();
    let token = routes::auth::prepare_setup_token(&conn, &cfg.data_dir).unwrap();
    let state = AppState::new(conn, cfg.clone(), Key32::from_bytes([server_key; 32]), Arc::new(|| T0));
    (routes::router(state), cfg, token)
}

async fn call(
    app: &Router,
    method: &str,
    path: &str,
    cookie: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value, Option<String>) {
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
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let cookie = res
        .headers()
        .get(header::SET_COOKIE)
        .map(|v| v.to_str().unwrap().split(';').next().unwrap().to_string());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null), cookie)
}

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("zp-disaster-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[tokio::test]
async fn optiplex_broken_restore_on_new_machine() {
    // ---- 1. Komputer lama ----
    let old_dir = temp("old");
    let (old, old_cfg, token) = machine(&old_dir, 9);
    let lk = LoginKeys::from_master(&Key32::from_bytes([1; 32])).unwrap();
    let acc = keys::create_account_with(&lk, [3; 16], KdfParams::DEFAULT).unwrap();
    let setup = json!({
        "setup_token": token.unwrap(),
        "salt": b64(&acc.salt),
        "kdf": kdf_json(),
        "auth_key": b64(acc.auth_key.expose()),
        "recovery_auth_key": b64(acc.recovery_key.auth_key().unwrap().expose()),
        "vk_wrapped_master": b64(&acc.vk_wrapped_master),
        "vk_wrapped_recovery": b64(&acc.vk_wrapped_recovery),
        "hint": "",
    });
    let (s, _, cookie) = call(&old, "POST", "/api/setup", None, Some(setup)).await;
    assert_eq!(s, StatusCode::CREATED);
    let cookie = cookie.unwrap();

    let vk = keys::open_vault(&lk, &acc.vk_wrapped_master).unwrap();
    let blob =
        zp_crypto::item::encrypt_item_json(&vk, ID, br#"{"name":"Gmail","password":"rahasia"}"#).unwrap();
    let (s, _, _) = call(
        &old,
        "PUT",
        &format!("/api/items/{ID}"),
        Some(&cookie),
        Some(json!({ "revision": 0, "blob": b64(&blob) })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);

    // 2FA aktif.
    let reauth = json!({ "current_auth_key": b64(lk.auth_key.expose()) });
    let (_, r, _) = call(&old, "POST", "/api/account/totp/setup", Some(&cookie), Some(reauth)).await;
    let secret = data_encoding::BASE32_NOPAD.decode(r["secret"].as_str().unwrap().as_bytes()).unwrap();
    let code = format!("{:06}", zp_crypto::totp::code_at(&secret, T0 / 1000 / 30, 6));
    let (s, _, _) =
        call(&old, "POST", "/api/account/totp/enable", Some(&cookie), Some(json!({ "code": code }))).await;
    assert_eq!(s, StatusCode::OK);

    let (s, b, _) = call(&old, "POST", "/api/backups", Some(&cookie), None).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let backup_file = old_cfg.backup_dir().join(b["name"].as_str().unwrap());
    drop(old);

    // ---- 2. Komputer baru: hanya file backup yang terselamatkan ----
    let new_dir = temp("new");
    let new_cfg = Config { data_dir: new_dir.clone(), ..Config::default() };
    std::fs::create_dir_all(new_cfg.backup_dir()).unwrap();
    let copied = new_cfg.backup_dir().join(backup_file.file_name().unwrap());
    std::fs::copy(&backup_file, &copied).unwrap();
    // Komputer lama "hilang" (di Windows bisa gagal karena file masih terkunci; tidak penting).
    let _ = std::fs::remove_dir_all(&old_dir);
    backup::restore(&new_cfg.db_path(), &new_cfg.backup_dir(), &copied, T0).unwrap();
    let (new, _, token) = machine(&new_dir, 42);
    assert!(token.is_none(), "akun hasil restore tidak boleh minta setup lagi");

    // ---- 3. Master password + 2FA tidak bisa (server.key lain) ----
    let login = json!({ "auth_key": b64(lk.auth_key.expose()), "totp_code": "123456" });
    let (s, r, _) = call(&new, "POST", "/api/login", None, Some(login)).await;
    assert_eq!(s, StatusCode::CONFLICT, "{r}");
    assert_eq!(r["error"], "totp_unavailable");

    // ---- 4. Recovery Key ----
    let (_, r, _) = call(&new, "GET", "/api/recovery", None, None).await;
    let wrapped = STANDARD.decode(r["vk_wrapped_recovery"].as_str().unwrap()).unwrap();
    let rk = keys::RecoveryKey::parse(&acc.recovery_key.to_display()).unwrap();
    let vk2 = keys::recover_vault(&rk, &wrapped).unwrap();
    let new_lk = LoginKeys::from_master(&Key32::from_bytes([2; 32])).unwrap();
    let ch = keys::change_password_with(&vk2, &new_lk, [8; 16], KdfParams::DEFAULT).unwrap();
    let body = json!({
        "recovery_auth_key": b64(rk.auth_key().unwrap().expose()),
        "salt": b64(&ch.salt),
        "kdf": kdf_json(),
        "auth_key": b64(ch.auth_key.expose()),
        "vk_wrapped_master": b64(&ch.vk_wrapped_master),
    });
    let (s, r, _) = call(&new, "POST", "/api/recovery", None, Some(body)).await;
    assert_eq!(s, StatusCode::OK, "{r}");

    // 2FA mati, master password baru berlaku tanpa kode.
    let (s, _, cookie) =
        call(&new, "POST", "/api/login", None, Some(json!({ "auth_key": b64(new_lk.auth_key.expose()) })))
            .await;
    assert_eq!(s, StatusCode::OK);
    let cookie = cookie.unwrap();

    // ---- 5. Entri lama utuh ----
    let (_, v, _) = call(&new, "GET", "/api/vault", Some(&cookie), None).await;
    let wrapped = STANDARD.decode(v["vk_wrapped_master"].as_str().unwrap()).unwrap();
    let vk3 = keys::open_vault(&new_lk, &wrapped).unwrap();
    let items = v["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    let blob = STANDARD.decode(items[0]["blob"].as_str().unwrap()).unwrap();
    let item = zp_crypto::item::decrypt_item(&vk3, ID, &blob).unwrap();
    assert_eq!(item.name, "Gmail");
    assert_eq!(item.password, "rahasia");
    drop(new);
    let _ = std::fs::remove_dir_all(&new_dir);
}
