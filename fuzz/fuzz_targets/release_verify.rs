//! Data dari GitHub Releases (bisa dikendalikan penyerang): kunci publik,
//! file tanda tangan, manifest, dan versi.
#![no_main]
use std::sync::OnceLock;

use libfuzzer_sys::fuzz_target;
use zp_release::job::Request;
use zp_release::{Manifest, PublicKey, SigningKeys, Version, verify_release, verify_signature};

fuzz_target!(|data: &[u8]| {
    static PK: OnceLock<PublicKey> = OnceLock::new();
    let pk = PK.get_or_init(|| SigningKeys::from_seeds([1; 32], [2; 32]).public());
    let cut = data.first().copied().unwrap_or(0) as usize;
    let (manifest, sig) = data.split_at(cut.min(data.len()));
    assert!(verify_signature(pk, manifest, sig).is_err(), "tanda tangan palsu lolos");
    assert!(verify_release(pk, manifest, sig).is_err());
    if let Ok(m) = serde_json::from_slice::<Manifest>(data) {
        if m.validate().is_ok() {
            let _ = m.check_upgrade_from(Version(0, 2, 0));
        }
    }
    if let Ok(r) = serde_json::from_slice::<Request>(data) {
        let _ = r.validate();
    }
    if let Ok(s) = std::str::from_utf8(data) {
        let _ = PublicKey::parse(s);
        if let Ok(v) = Version::parse(s) {
            assert_eq!(Version::parse(&format!("{}.{}.{}", v.0, v.1, v.2)).ok(), Some(v));
        }
        let _ = zp_release::job::is_backup_name(s);
    }
});
