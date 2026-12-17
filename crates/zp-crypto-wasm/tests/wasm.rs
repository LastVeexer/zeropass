//! Test end-to-end binding WASM. Dijalankan di Node.js:
//! `cargo test -p zp-crypto-wasm --target wasm32-unknown-unknown`
#![cfg(target_arch = "wasm32")]
#![allow(missing_docs, clippy::unwrap_used)]

use wasm_bindgen_test::*;
use zp_crypto_wasm::*;

const M: u32 = 64 * 1024;
const T: u32 = 2;
const P: u32 = 1;
const ID: &str = "0f8fad5b-d9cb-469f-a165-70867728950e";

#[wasm_bindgen_test]
fn setup_unlock_encrypt_recover() {
    let acc = create_account("master-password-uji", M, T, P).unwrap();
    let salt = acc.salt();
    let wrapped_master = acc.vk_wrapped_master();
    let wrapped_recovery = acc.vk_wrapped_recovery();
    let recovery = acc.recovery_key();
    let auth_setup = acc.auth_key();
    let vault = acc.into_vault();
    let blob = vault
        .encrypt_item(ID, r#"{"name":"Gmail","password":"abc"}"#)
        .unwrap();

    // Login ulang menghasilkan Auth Key yang sama dan membuka vault.
    let login = LoginSession::derive("master-password-uji", &salt, M, T, P).unwrap();
    assert_eq!(login.auth_key(), auth_setup);
    let vault2 = login.open_vault(&wrapped_master).unwrap();
    assert_eq!(
        vault2.decrypt_item(ID, &blob).unwrap(),
        r#"{"name":"Gmail","password":"abc"}"#
    );

    // Pemulihan.
    let vault3 = recover_vault(&recovery, &wrapped_recovery).unwrap();
    assert!(vault3.decrypt_item(ID, &blob).is_ok());
}

#[wasm_bindgen_test]
fn rejects_weak_params_from_server() {
    assert!(LoginSession::derive("x", &[0u8; 16], 1024, 1, 1).is_err());
}

#[wasm_bindgen_test]
fn generator_works() {
    let pw = generate_password(24, true, true, true, true, false).unwrap();
    assert_eq!(pw.chars().count(), 24);
}
