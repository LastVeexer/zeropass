//! `zp-release`: alat rilis yang hanya dijalankan di laptop pemilik.
//!
//! ```text
//! zp-release keygen  [--dir <folder>]
//! zp-release package --version X.Y.Z --exe <zeropass.exe> --updater <zeropass-updater.exe>
//!                    --notes <file.txt> --out <folder> [--min-version A.B.C] [--dir <folder>]
//! zp-release verify  --out <folder>
//! ```
//!
//! Kunci privat disimpan terenkripsi passphrase (Argon2id + XChaCha20-Poly1305)
//! di `%USERPROFILE%\.zeropass-release\release.zpkey`. File itu **jangan pernah**
//! di-commit atau diunggah; simpan cadangannya offline.

use std::collections::HashMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use zp_crypto::kdf::KdfParams;
use zp_release::{Manifest, PublicKey, SigningKeys, Version};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// Parameter Argon2id untuk file kunci privat (lebih berat dari login: 256 MiB, 4 iterasi).
const KEY_KDF: KdfParams = KdfParams { m_kib: 256 * 1024, t: 4, p: 1 };
const KEY_FILE: &str = "release.zpkey";
const PUB_FILE: &str = "release.pub";
const MIN_PASSPHRASE: usize = 12;

fn main() {
    if let Err(e) = run() {
        eprintln!("GAGAL: {e}");
        std::process::exit(1);
    }
}

fn run() -> Res<()> {
    let mut args = std::env::args().skip(1);
    let cmd = args.next().unwrap_or_default();
    let mut opts = HashMap::new();
    while let Some(a) = args.next() {
        let key = a.strip_prefix("--").ok_or_else(|| format!("argumen tidak dikenal: {a}"))?.to_string();
        let val = args.next().ok_or_else(|| format!("--{key} butuh nilai"))?;
        opts.insert(key, val);
    }
    let key_dir = opts.get("dir").map(PathBuf::from).unwrap_or_else(default_key_dir);
    match cmd.as_str() {
        "keygen" => keygen(&key_dir),
        "package" => package(&key_dir, &opts),
        "verify" => verify(Path::new(need(&opts, "out")?)),
        _ => Err("pemakaian: zp-release keygen | package | verify (lihat docs/UPDATE.md)".into()),
    }
}

fn need<'a>(opts: &'a HashMap<String, String>, k: &str) -> Res<&'a str> {
    opts.get(k).map(String::as_str).ok_or_else(|| format!("--{k} wajib diisi").into())
}

fn default_key_dir() -> PathBuf {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).unwrap_or_default();
    PathBuf::from(home).join(".zeropass-release")
}

fn keygen(dir: &Path) -> Res<()> {
    let key_path = dir.join(KEY_FILE);
    if key_path.exists() {
        return Err(format!(
            "{} sudah ada. Kunci rilis hanya dibuat sekali; jangan ditimpa.",
            key_path.display()
        )
        .into());
    }
    let pass = rpassword::prompt_password("Passphrase baru untuk kunci rilis (min. 12 karakter): ")?;
    if pass.chars().count() < MIN_PASSPHRASE {
        return Err("passphrase terlalu pendek".into());
    }
    if rpassword::prompt_password("Ulangi passphrase: ")? != pass {
        return Err("passphrase tidak sama".into());
    }
    let keys = SigningKeys::from_seeds(zp_crypto::random::array()?, zp_crypto::random::array()?);
    let sealed = zp_crypto::export::seal(&pass, &keys.to_bytes(), &KEY_KDF)?;
    std::fs::create_dir_all(dir)?;
    std::fs::write(&key_path, sealed)?;
    let pk = keys.public();
    std::fs::write(dir.join(PUB_FILE), pk.to_text())?;
    println!("Kunci rilis dibuat. key_id: {}", pk.key_id());
    println!("  Privat : {}  (CADANGKAN OFFLINE, jangan di-commit)", key_path.display());
    println!("  Publik : {}", dir.join(PUB_FILE).display());
    println!("Salin isi file publik ke crates/zp-release/release.pub agar tertanam di zeropass.exe.");
    Ok(())
}

fn load_keys(dir: &Path) -> Res<SigningKeys> {
    let data = std::fs::read(dir.join(KEY_FILE))
        .map_err(|e| format!("tidak bisa membaca {}: {e}", dir.join(KEY_FILE).display()))?;
    let pass = rpassword::prompt_password("Passphrase kunci rilis: ")?;
    let plain =
        zp_crypto::export::open(&pass, &data).map_err(|_| "passphrase salah atau file kunci rusak")?;
    if plain.len() != 64 {
        return Err("file kunci rusak".into());
    }
    let mut ed = [0u8; 32];
    let mut ml = [0u8; 32];
    ed.copy_from_slice(&plain[..32]);
    ml.copy_from_slice(&plain[32..]);
    let keys = SigningKeys::from_seeds(ed, ml);
    ed.fill(0);
    ml.fill(0);
    Ok(keys)
}

fn package(key_dir: &Path, opts: &HashMap<String, String>) -> Res<()> {
    let version = Version::parse(need(opts, "version")?)?.to_string();
    let min_version = Version::parse(opts.get("min-version").map_or("0.1.0", String::as_str))?.to_string();
    let exe = std::fs::read(need(opts, "exe")?)?;
    let updater = std::fs::read(need(opts, "updater")?)?;
    let notes = std::fs::read_to_string(need(opts, "notes")?)?.trim().replace("\r\n", "\n");
    let out = PathBuf::from(need(opts, "out")?);

    // Kunci yang tertanam di build ini harus sama dengan kunci penanda tangan,
    // jika tidak, exe hasil rilis akan menolak update berikutnya.
    let embedded = PublicKey::embedded()
        .ok_or("crates/zp-release/release.pub kosong: jalankan keygen dan isi file itu dulu")?;
    let keys = load_keys(key_dir)?;
    if keys.public() != embedded {
        return Err(format!(
            "kunci privat ({}) tidak cocok dengan release.pub yang tertanam ({})",
            keys.public().key_id(),
            embedded.key_id()
        )
        .into());
    }

    std::fs::create_dir_all(&out)?;
    let zip_name = zp_release::zip_name(&version);
    let zip_bytes = make_zip(&[(zp_release::EXE_NAME, &exe), (zp_release::UPDATER_NAME, &updater)])?;
    std::fs::write(out.join(&zip_name), &zip_bytes)?;
    let manifest = Manifest {
        product: zp_release::PRODUCT.into(),
        version: version.clone(),
        released_at: today_utc(),
        zip: zip_name.clone(),
        sha256: zp_release::sha256_hex(&zip_bytes),
        size: u64::try_from(zip_bytes.len())?,
        min_version,
        notes,
    };
    manifest.validate()?;
    let manifest_bytes = serde_json::to_vec_pretty(&manifest)?;
    let sig = keys.sign(&manifest_bytes)?;
    std::fs::write(out.join("manifest.json"), &manifest_bytes)?;
    std::fs::write(out.join("manifest.sig"), &sig)?;
    verify(&out)?;
    println!("Rilis {version} siap di {}", out.display());
    Ok(())
}

fn verify(out: &Path) -> Res<()> {
    let pk = PublicKey::embedded().ok_or("release.pub kosong")?;
    let m = std::fs::read(out.join("manifest.json"))?;
    let s = std::fs::read(out.join("manifest.sig"))?;
    let manifest = zp_release::verify_release(&pk, &m, &s)?;
    let zip = std::fs::read(out.join(&manifest.zip))?;
    if zp_release::sha256_hex(&zip) != manifest.sha256 {
        return Err("SHA-256 zip tidak cocok dengan manifest".into());
    }
    println!(
        "OK  {} v{} (key_id {}, Ed25519 + ML-DSA-65 valid)",
        manifest.zip,
        manifest.version,
        pk.key_id()
    );
    Ok(())
}

fn make_zip(files: &[(&str, &[u8])]) -> Res<Vec<u8>> {
    use zip::write::SimpleFileOptions;
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, data) in files {
        w.start_file(*name, opts)?;
        w.write_all(data)?;
    }
    Ok(w.finish()?.into_inner())
}

/// Tanggal UTC hari ini (YYYY-MM-DD) tanpa dependensi tanggal.
fn today_utc() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    // Algoritme civil_from_days (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}
