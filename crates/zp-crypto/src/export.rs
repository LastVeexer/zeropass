//! File ekspor terenkripsi `.zpx`.
//!
//! Isinya dienkripsi dengan **password ekspor** yang dipilih saat ekspor
//! (bukan Vault Key), sehingga file tetap bisa dibuka walaupun server atau
//! akun ZeroPass hilang.
//!
//! Format biner:
//!
//! ```text
//! "ZPX1" (4 byte) | m_kib u32 LE | t u32 LE | p u32 LE | salt 16 byte | blob ZP1
//! ```
//! Blob ZP1 memakai AAD = `"zp1/export"` + header di atas, jadi parameter
//! tidak bisa diubah tanpa ketahuan.

use zeroize::Zeroizing;

use crate::kdf::{self, KdfParams, SALT_LEN};
use crate::{Error, Result, aead};

const MAGIC: &[u8; 4] = b"ZPX1";
const HEADER_LEN: usize = 4 + 12 + SALT_LEN;

fn aad(header: &[u8]) -> Vec<u8> {
    [b"zp1/export".as_slice(), header].concat()
}

/// Mengenkripsi data ekspor dengan password.
pub fn seal(password: &str, plaintext: &[u8], params: &KdfParams) -> Result<Vec<u8>> {
    let salt = kdf::generate_salt()?;
    let key = kdf::derive_master_key(password, &salt, params)?;
    let mut header = Vec::with_capacity(HEADER_LEN);
    header.extend_from_slice(MAGIC);
    header.extend_from_slice(&params.m_kib.to_le_bytes());
    header.extend_from_slice(&params.t.to_le_bytes());
    header.extend_from_slice(&params.p.to_le_bytes());
    header.extend_from_slice(&salt);
    let blob = aead::seal(&key, plaintext, &aad(&header))?;
    Ok([header, blob].concat())
}

/// Membuka file ekspor.
pub fn open(password: &str, data: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    if data.len() < HEADER_LEN + aead::OVERHEAD || &data[..4] != MAGIC {
        return Err(Error::InvalidFormat);
    }
    let u = |i: usize| -> Result<u32> {
        Ok(u32::from_le_bytes(data[i..i + 4].try_into().map_err(|_| Error::InvalidFormat)?))
    };
    let params = KdfParams { m_kib: u(4)?, t: u(8)?, p: u(12)? };
    let (header, blob) = data.split_at(HEADER_LEN);
    let key = kdf::derive_master_key(password, &header[16..], &params)?;
    aead::open(&key, blob, &aad(header))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_tamper() -> Result<()> {
        let p = KdfParams::MIN;
        let data = seal("ekspor-rahasia", b"{\"items\":[]}", &p)?;
        assert_eq!(&*open("ekspor-rahasia", &data)?, b"{\"items\":[]}");
        assert_eq!(open("salah", &data).map(|_| ()), Err(Error::Decrypt));
        // Mengubah parameter di header terdeteksi.
        let mut bad = data.clone();
        bad[8] ^= 1;
        assert!(open("ekspor-rahasia", &bad).is_err());
        assert_eq!(open("x", b"ZPX0aaaa").map(|_| ()), Err(Error::InvalidFormat));
        Ok(())
    }
}
