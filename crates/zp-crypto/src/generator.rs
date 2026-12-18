//! Generator password acak.
//!
//! Setiap karakter dipilih secara seragam dari himpunan karakter yang
//! diaktifkan (tanpa bias modulo, lihat [`crate::random::below`]). Jika
//! hasil tidak memuat setidaknya satu karakter dari tiap kelompok yang
//! diaktifkan, password dibuat ulang (bukan "ditambal"), sehingga
//! distribusinya tetap seragam di antara semua password yang valid.
//!
//! Generator passphrase memakai EFF Large Wordlist (7776 kata, ≈12,9 bit per
//! kata). Lihat `data/README.md` untuk sumber dan lisensinya.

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
            s.chars().filter(|c| !(self.avoid_ambiguous && AMBIGUOUS.contains(*c))).collect()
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
        if n == 0 { 0.0 } else { self.length as f64 * (n as f64).log2() }
    }
}

/// Membuat password acak sesuai pengaturan.
pub fn generate_password(opts: &PasswordOptions) -> Result<Zeroizing<String>> {
    let classes = opts.classes();
    if classes.is_empty() || !(MIN_LENGTH..=MAX_LENGTH).contains(&opts.length) || opts.length < classes.len()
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
        if classes.iter().all(|cls| pw.chars().any(|c| cls.contains(&c))) {
            return Ok(pw);
        }
    }
}

const EFF_WORDLIST: &str = include_str!("../data/eff_large_wordlist.txt");

/// Daftar kata EFF (kolom kedua file).
pub fn wordlist() -> impl Iterator<Item = &'static str> {
    // `lines()` juga membuang `\r` di akhir baris (aman untuk checkout CRLF).
    EFF_WORDLIST.lines().filter_map(|l| l.split('\t').nth(1)).map(str::trim_end)
}

/// Pengaturan generator passphrase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PassphraseOptions {
    /// Jumlah kata (3–20).
    pub words: usize,
    /// Pemisah antar kata.
    pub separator: String,
    /// Huruf besar di awal setiap kata.
    pub capitalize: bool,
    /// Tambahkan satu angka acak di akhir salah satu kata.
    pub include_number: bool,
}

impl Default for PassphraseOptions {
    fn default() -> Self {
        Self { words: 5, separator: "-".into(), capitalize: true, include_number: true }
    }
}

impl PassphraseOptions {
    /// Perkiraan entropi (bit).
    pub fn entropy_bits(&self) -> f64 {
        let n = wordlist().count() as f64;
        let mut bits = self.words as f64 * n.log2();
        if self.include_number {
            bits += (10f64).log2() + (self.words as f64).log2();
        }
        bits
    }
}

/// Membuat passphrase acak.
pub fn generate_passphrase(opts: &PassphraseOptions) -> Result<Zeroizing<String>> {
    if !(3..=20).contains(&opts.words) || opts.separator.chars().count() > 3 {
        return Err(Error::InvalidGeneratorOptions);
    }
    let words: Vec<&str> = wordlist().collect();
    let n = u32::try_from(words.len()).map_err(|_| Error::InvalidGeneratorOptions)?;
    let words_n = u32::try_from(opts.words).map_err(|_| Error::InvalidGeneratorOptions)?;
    let number_at = if opts.include_number { Some(random::below(words_n)? as usize) } else { None };
    let mut out = Zeroizing::new(String::new());
    for i in 0..opts.words {
        if i > 0 {
            out.push_str(&opts.separator);
        }
        let w = words[random::below(n)? as usize];
        if opts.capitalize {
            let mut cs = w.chars();
            if let Some(first) = cs.next() {
                out.extend(first.to_uppercase());
                out.push_str(cs.as_str());
            }
        } else {
            out.push_str(w);
        }
        if number_at == Some(i) {
            out.push(char::from(b'0' + u8::try_from(random::below(10)?).unwrap_or(0)));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wordlist_integrity() {
        use sha2::{Digest, Sha256};
        // Abaikan CR agar hasil sama walau Git di Windows mengubah file ke CRLF.
        let normalized: Vec<u8> = EFF_WORDLIST.bytes().filter(|&b| b != b'\r').collect();
        let digest = Sha256::digest(&normalized);
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, "addd35536511597a02fa0a9ff1e5284677b8883b83e986e43f15a3db996b903e");
        assert_eq!(wordlist().count(), 7776);
    }

    #[test]
    fn passphrase_shape() -> Result<()> {
        let o = PassphraseOptions::default();
        let p = generate_passphrase(&o)?;
        let parts: Vec<&str> = p.split('-').collect();
        assert_eq!(parts.len(), 5);
        assert!(parts.iter().all(|w| w.chars().next().is_some_and(char::is_uppercase)));
        assert_eq!(p.chars().filter(char::is_ascii_digit).count(), 1);
        assert!(o.entropy_bits() > 64.0);
        let plain =
            PassphraseOptions { capitalize: false, include_number: false, separator: " ".into(), words: 4 };
        let p = generate_passphrase(&plain)?;
        assert_eq!(p.split(' ').count(), 4);
        assert!(generate_passphrase(&PassphraseOptions { words: 2, ..Default::default() }).is_err());
        Ok(())
    }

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
        let o = PasswordOptions { avoid_ambiguous: true, length: 128, ..Default::default() };
        for _ in 0..20 {
            assert!(!generate_password(&o)?.chars().any(|c| AMBIGUOUS.contains(c)));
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
        assert!(generate_password(&PasswordOptions { length: 4, ..Default::default() }).is_err());
        assert!(generate_password(&PasswordOptions { length: 500, ..Default::default() }).is_err());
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
        assert!(counts.iter().all(|&n| (1700..2300).contains(&n)), "{counts:?}");
        Ok(())
    }
}
