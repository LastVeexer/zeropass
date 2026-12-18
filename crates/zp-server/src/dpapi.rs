//! Penyimpanan rahasia lokal server (`server.key`, nanti token GitHub di M5).
//!
//! Di **Windows**, isi file dilindungi DPAPI dengan cakupan mesin
//! (`CRYPTPROTECT_LOCAL_MACHINE`): file yang disalin ke komputer lain tidak
//! bisa dibuka. Akses di komputer yang sama dibatasi ACL folder data
//! (diatur `install.ps1`). Di sistem lain (development), data disimpan apa
//! adanya dengan izin file 0600.
//!
//! Ini satu-satunya modul yang memakai `unsafe` (panggilan FFI ke `crypt32.dll`).

/// Entropi tambahan: mengikat blob ke ZeroPass (bukan rahasia).
#[cfg(windows)]
const ENTROPY: &[u8] = b"ZeroPass/server-secret/v1";

/// Melindungi data sebelum ditulis ke disk.
pub fn protect(plain: &[u8]) -> std::io::Result<Vec<u8>> {
    imp::protect(plain)
}

/// Membuka data hasil [`protect`].
pub fn unprotect(blob: &[u8]) -> std::io::Result<Vec<u8>> {
    imp::unprotect(blob)
}

/// `true` jika [`protect`] benar-benar mengenkripsi (Windows).
pub const fn is_protected() -> bool {
    cfg!(windows)
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod imp {
    use super::ENTROPY;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_LOCAL_MACHINE, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData,
        CryptUnprotectData,
    };

    fn blob(data: &[u8]) -> std::io::Result<CRYPT_INTEGER_BLOB> {
        let len = u32::try_from(data.len()).map_err(|_| std::io::Error::other("data terlalu besar"))?;
        // DPAPI tidak menulis ke buffer input; cast ke *mut hanya karena tipe struct-nya.
        Ok(CRYPT_INTEGER_BLOB { cbData: len, pbData: data.as_ptr().cast_mut() })
    }

    /// Menyalin hasil DPAPI lalu membebaskan buffer-nya dengan `LocalFree`.
    fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        if out.pbData.is_null() {
            return Vec::new();
        }
        // SAFETY: DPAPI mengembalikan buffer valid sepanjang `cbData` byte yang
        // dialokasikan dengan LocalAlloc; kita menyalinnya sebelum membebaskan.
        let v = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize) }.to_vec();
        // SAFETY: pointer berasal dari DPAPI dan belum dibebaskan.
        unsafe { LocalFree(out.pbData.cast()) };
        v
    }

    pub fn protect(plain: &[u8]) -> std::io::Result<Vec<u8>> {
        let input = blob(plain)?;
        let entropy = blob(ENTROPY)?;
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        // SAFETY: semua pointer menunjuk ke data yang hidup selama panggilan;
        // `out` diisi DPAPI dan dibebaskan di `take`.
        let ok = unsafe {
            CryptProtectData(
                &input,
                std::ptr::null(),
                &entropy,
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_LOCAL_MACHINE | CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(take(out))
    }

    pub fn unprotect(data: &[u8]) -> std::io::Result<Vec<u8>> {
        let input = blob(data)?;
        let entropy = blob(ENTROPY)?;
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        // SAFETY: sama seperti `protect`.
        let ok = unsafe {
            CryptUnprotectData(
                &input,
                std::ptr::null_mut(),
                &entropy,
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(take(out))
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn protect(plain: &[u8]) -> std::io::Result<Vec<u8>> {
        Ok(plain.to_vec())
    }

    pub fn unprotect(blob: &[u8]) -> std::io::Result<Vec<u8>> {
        Ok(blob.to_vec())
    }
}

/// Menulis file rahasia: dilindungi DPAPI (Windows) atau izin 0600 (Unix).
pub fn write_secret_file(path: &std::path::Path, plain: &[u8]) -> std::io::Result<()> {
    let data = protect(plain)?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, &data)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
    }
    crate::util::retry_io(|| std::fs::rename(&tmp, path))
}

/// Membaca file rahasia yang ditulis [`write_secret_file`].
pub fn read_secret_file(path: &std::path::Path) -> std::io::Result<Vec<u8>> {
    unprotect(&std::fs::read(path)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() -> std::io::Result<()> {
        let dir = std::env::temp_dir().join(format!("zp-dpapi-{}", crate::util::now_ms()));
        std::fs::create_dir_all(&dir)?;
        let p = dir.join("s.key");
        write_secret_file(&p, b"rahasia")?;
        assert_eq!(read_secret_file(&p)?, b"rahasia");
        if is_protected() {
            assert_ne!(std::fs::read(&p)?, b"rahasia");
        }
        crate::util::retry_io(|| std::fs::remove_dir_all(&dir))
    }
}
