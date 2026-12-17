//! Generator password acak.
//!
//! Setiap karakter dipilih secara seragam dari himpunan karakter yang
//! diaktifkan (tanpa bias modulo, lihat [`crate::random::below`]). Jika
//! hasil tidak memuat setidaknya satu karakter dari tiap kelompok yang
//! diaktifkan, password dibuat ulang (bukan "ditambal"), sehingga
//! distribusinya tetap seragam di antara semua password yang valid.
//!
//! Generator passphrase (daftar kata EFF) menyusul di milestone M3.

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::{Error, Result, random};

const LOWER: &str = "abcdefghijklmnopqrstuvwxyz";
const UPPER: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &str = "0123456789";
const SYMBOLS: &str = "!@#$%^&*()-_=+[]{};:,.?/~";
/// Karakter yang mudah tertukar saat dibaca/diketik.
const AMBIGUOUS: &str = "Il1O0o";

/// Panjang minimum password yang boleh dibuat.
pub const MIN_LENGTH: usize = 8;
/// Panjang maksimum password yang boleh dibuat.
pub const MAX_LENGTH: usize = 128;

/// Pengaturan generator password.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PasswordOptions {
    /// Panjang password.
    pub length: usize,
    /// Huruf kecil a–z.
    pub lowercase: bool,
    /// Huruf besar A–Z.
    pub uppercase: bool,
    /// Angka 0–9.
    pub digits: bool,
    /// Simbol.
    pub symbols: bool,
    /// Buang karakter yang mirip (I, l, 1, O, 0, o).
    pub avoid_ambiguous: bool,
}

impl Default for PasswordOptions {
    fn default() -> Self {
        Self {
            length: 20,
            lowercase: true,
            uppercase: true,
            digits: true,
            symbols: true,
            avoid_ambiguous: false,
        }
    }
}

impl PasswordOptions {
    fn classes(&self) -> Vec<Vec<char>> {
        let filter = |s: &str| -> Vec<char> {
            s.chars()
                .filter(|c| !(self.avoid_ambiguous && AMBIGUOUS.contains(*c)))
                .collect()
        };
        let mut out = Vec::new();
        if self.lowercase {
            out.push(filter(LOWER));
        }
        if self.uppercase {
            out.push(filter(UPPER));
        }
        if self.digits {
            out.push(filter(DIGITS));
        }
        if self.symbols {
            out.push(filter(SYMBOLS));
        }
        out
    }

    /// Perkiraan entropi dalam bit (`panjang × log2(jumlah karakter)`).
    pub fn entropy_bits(&self) -> f64 {
        let n: usize = self.classes().iter().map(Vec::len).sum();
        if n == 0 {
            0.0
        } else {
            self.length as f64 * (n as f64).log2()
        }
    }
}

/// Membuat password acak sesuai pengaturan.
pub fn generate_password(opts: &PasswordOptions) -> Result<Zeroizing<String>> {
    let classes = opts.classes();
    if classes.is_empty()
        || !(MIN_LENGTH..=MAX_LENGTH).contains(&opts.length)
        || opts.length < classes.len()
    {
        return Err(Error::InvalidGeneratorOptions);
    }
    let alphabet: Vec<char> = classes.iter().flatten().copied().collect();
    let n = u32::try_from(alphabet.len()).map_err(|_| Error::InvalidGeneratorOptions)?;
    loop {
        let mut pw = Zeroizing::new(String::with_capacity(opts.length));
        for _ in 0..opts.length {
            pw.push(alphabet[random::below(n)? as usize]);
        }
        if classes
            .iter()
            .all(|cls| pw.chars().any(|c| cls.contains(&c)))
        {
            return Ok(pw);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_contains_every_class() -> Result<()> {
        for _ in 0..100 {
            let pw = generate_password(&PasswordOptions::default())?;
            assert_eq!(pw.chars().count(), 20);
            assert!(pw.chars().any(|c| c.is_ascii_lowercase()));
            assert!(pw.chars().any(|c| c.is_ascii_uppercase()));
            assert!(pw.chars().any(|c| c.is_ascii_digit()));
            assert!(pw.chars().any(|c| SYMBOLS.contains(c)));
        }
        Ok(())
    }

    #[test]
    fn avoid_ambiguous_works() -> Result<()> {
        let o = PasswordOptions {
            avoid_ambiguous: true,
            length: 128,
            ..Default::default()
        };
        for _ in 0..20 {
            assert!(
                !generate_password(&o)?
                    .chars()
                    .any(|c| AMBIGUOUS.contains(c))
            );
        }
        Ok(())
    }

    #[test]
    fn invalid_options_rejected() {
        let none = PasswordOptions {
            lowercase: false,
            uppercase: false,
            digits: false,
            symbols: false,
            ..Default::default()
        };
        assert!(generate_password(&none).is_err());
        assert!(
            generate_password(&PasswordOptions {
                length: 4,
                ..Default::default()
            })
            .is_err()
        );
        assert!(
            generate_password(&PasswordOptions {
                length: 500,
                ..Default::default()
            })
            .is_err()
        );
    }

    #[test]
    fn entropy_estimate() {
        let o = PasswordOptions {
            length: 10,
            lowercase: true,
            uppercase: false,
            digits: false,
            symbols: false,
            avoid_ambiguous: false,
        };
        assert!((o.entropy_bits() - 10.0 * 26f64.log2()).abs() < 1e-9);
    }

    /// Uji kasar keseragaman: setiap karakter digit muncul mendekati 10%.
    #[test]
    fn roughly_uniform() -> Result<()> {
        let o = PasswordOptions {
            length: 100,
            lowercase: false,
            uppercase: false,
            digits: true,
            symbols: false,
            avoid_ambiguous: false,
        };
        let mut counts = [0u32; 10];
        for _ in 0..200 {
            for c in generate_password(&o)?.chars() {
                counts[c as usize - '0' as usize] += 1;
            }
        }
        // 20000 sampel, harapan 2000 per digit; toleransi lebar agar tidak flaky.
        assert!(
            counts.iter().all(|&n| (1700..2300).contains(&n)),
            "{counts:?}"
        );
        Ok(())
    }
}
