//! Teks yang diketik/ditempel pengguna: Recovery Key dan kode/URI TOTP.
#![no_main]
use libfuzzer_sys::fuzz_target;
use zp_crypto::keys::RecoveryKey;
use zp_crypto::totp::{self, TotpSpec};

fuzz_target!(|data: &[u8]| {
    let Ok(s) = std::str::from_utf8(data) else { return };
    if let Ok(k) = RecoveryKey::parse(s) {
        // Yang lolos parse harus tampil ulang ke kunci yang sama.
        let again = RecoveryKey::parse(&k.to_display()).expect("roundtrip");
        assert_eq!(again.auth_key().expect("a").expose(), k.auth_key().expect("b").expose());
    }
    if let Ok(spec) = TotpSpec::parse(s) {
        let _ = spec.now(1_800_000_000_000);
        let _ = totp::otpauth_uri(&spec.secret, s);
    }
    let _ = totp::verify(b"12345678901234567890", s, 1_800_000_000_000, 0);
});
