//! Sumber angka acak kriptografis.
//!
//! Native: CSPRNG sistem operasi (`BCryptGenRandom` di Windows).
//! Browser: `crypto.getRandomValues` (diaktifkan oleh crate `zp-crypto-wasm`).

use crate::{Error, Result};

/// Mengisi `buf` dengan byte acak yang aman secara kriptografis.
pub fn fill(buf: &mut [u8]) -> Result<()> {
    getrandom::fill(buf).map_err(|_| Error::Random)
}

/// Mengembalikan array acak berukuran `N`.
pub fn array<const N: usize>() -> Result<[u8; N]> {
    let mut out = [0u8; N];
    fill(&mut out)?;
    Ok(out)
}

/// Angka acak seragam di rentang `0..bound` tanpa bias modulo
/// (rejection sampling). `bound` harus > 0.
pub fn below(bound: u32) -> Result<u32> {
    if bound == 0 {
        return Err(Error::InvalidGeneratorOptions);
    }
    // Nilai terbesar yang merupakan kelipatan `bound`; nilai di atasnya dibuang.
    let zone = u32::MAX - (u32::MAX % bound);
    loop {
        let v = u32::from_le_bytes(array::<4>()?);
        if v < zone {
            return Ok(v % bound);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn below_stays_in_range() -> Result<()> {
        for bound in [1u32, 2, 3, 7, 26, 94, 7776] {
            for _ in 0..200 {
                assert!(below(bound)? < bound);
            }
        }
        Ok(())
    }

    #[test]
    fn below_zero_is_error() {
        assert_eq!(below(0), Err(Error::InvalidGeneratorOptions));
    }
}
