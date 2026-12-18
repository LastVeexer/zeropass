//! Entri vault: blob acak ditolak, dan JSON acak yang dienkripsi dengan
//! benar (seperti dari klien versi lain) tidak membuat `decrypt_item` panic.
#![no_main]
use std::sync::OnceLock;

use libfuzzer_sys::fuzz_target;
use zp_crypto::item;
use zp_crypto::keys::VaultKey;

const ID: &str = "0f8fad5b-d9cb-469f-a165-70867728950e";

fuzz_target!(|data: &[u8]| {
    static VK: OnceLock<VaultKey> = OnceLock::new();
    let vk = VK.get_or_init(|| VaultKey::generate().expect("vault key"));
    assert!(item::decrypt_item(vk, ID, data).is_err());
    if let Ok(blob) = item::encrypt_item_json(vk, ID, data) {
        let _ = item::decrypt_item(vk, ID, &blob);
        assert!(item::decrypt_item(vk, "1f8fad5b-d9cb-469f-a165-70867728950e", &blob).is_err());
    }
    if let Ok(id) = std::str::from_utf8(data) {
        let _ = item::validate_item_id(id);
    }
});
