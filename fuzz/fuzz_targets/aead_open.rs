//! Blob ZP1 acak ke `aead::open`: tidak boleh panic, dan hanya blob yang
//! benar-benar dibuat dengan kunci yang sama boleh terbuka.
#![no_main]
use libfuzzer_sys::fuzz_target;
use zp_crypto::aead;
use zp_crypto::secret::Key32;

fuzz_target!(|data: &[u8]| {
    let key = Key32::from_bytes([7; 32]);
    let (aad, blob) = data.split_at(data.len().min(data.first().copied().unwrap_or(0) as usize % 32));
    assert!(aead::open(&key, blob, aad).is_err(), "blob acak tidak boleh lolos autentikasi");
    // Roundtrip: apa pun plaintext-nya harus kembali utuh.
    let sealed = aead::seal(&key, blob, aad).expect("seal");
    assert_eq!(&*aead::open(&key, &sealed, aad).expect("open"), blob);
});
