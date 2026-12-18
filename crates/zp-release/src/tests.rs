use super::*;

fn keys(n: u8) -> SigningKeys {
    SigningKeys::from_seeds([n; 32], [n.wrapping_add(100); 32])
}

fn manifest(version: &str, min: &str) -> Vec<u8> {
    serde_json::to_vec_pretty(&Manifest {
        product: PRODUCT.into(),
        version: version.into(),
        released_at: "2026-12-18".into(),
        zip: zip_name(version),
        sha256: sha256_hex(b"zip"),
        size: 3,
        min_version: min.into(),
        notes: "Uji".into(),
    })
    .unwrap_or_default()
}

#[test]
fn version_parse_and_order() -> Result<()> {
    assert_eq!(Version::parse("v1.2.3")?, Version(1, 2, 3));
    assert!(Version::parse("1.10.0")? > Version::parse("1.9.9")?);
    for bad in ["1.2", "1.2.3.4", "01.2.3", "1.x.3", "", "1.2.-3", "1.2.3-beta"] {
        assert!(Version::parse(bad).is_err(), "{bad}");
    }
    Ok(())
}

#[test]
fn pubkey_text_roundtrip() -> Result<()> {
    let pk = keys(1).public();
    let parsed = PublicKey::parse(&pk.to_text())?;
    assert_eq!(parsed, pk);
    assert_eq!(pk.key_id().len(), 16);
    assert!(PublicKey::parse("bukan kunci").is_err());
    Ok(())
}

#[test]
fn sign_and_verify() -> Result<()> {
    let k = keys(2);
    let m = manifest("0.2.0", "0.1.0");
    let sig = k.sign(&m)?;
    let got = verify_release(&k.public(), &m, &sig)?;
    assert_eq!(got.version()?, Version(0, 2, 0));
    Ok(())
}

#[test]
fn tampered_manifest_rejected() -> Result<()> {
    let k = keys(3);
    let m = manifest("0.2.0", "0.1.0");
    let sig = k.sign(&m)?;
    let mut bad = m.clone();
    if let Some(b) = bad.iter_mut().find(|b| **b == b'2') {
        *b = b'9';
    }
    assert_eq!(verify_release(&k.public(), &bad, &sig).err(), Some(Error::Ed25519));
    Ok(())
}

#[test]
fn wrong_key_rejected() -> Result<()> {
    let m = manifest("0.2.0", "0.1.0");
    let sig = keys(4).sign(&m)?;
    assert!(matches!(verify_release(&keys(5).public(), &m, &sig), Err(Error::WrongKey(_))));
    Ok(())
}

#[test]
fn each_signature_is_required() -> Result<()> {
    let k = keys(6);
    let m = manifest("0.2.0", "0.1.0");
    let good: SignatureFile = serde_json::from_slice(&k.sign(&m)?).map_err(|_| Error::BadSignatureFile)?;
    let other: SignatureFile =
        serde_json::from_slice(&k.sign(&manifest("0.3.0", "0.1.0"))?).map_err(|_| Error::BadSignatureFile)?;
    // Ed25519 benar, ML-DSA dari manifest lain → ditolak.
    let mixed = SignatureFile { ml_dsa_65: other.ml_dsa_65.clone(), ..good.clone() };
    let mixed = serde_json::to_vec(&mixed).map_err(|_| Error::BadSignatureFile)?;
    assert_eq!(verify_release(&k.public(), &m, &mixed).err(), Some(Error::MlDsa));
    // ML-DSA benar, Ed25519 dari manifest lain → ditolak.
    let mixed = SignatureFile { ed25519: other.ed25519, ..good };
    let mixed = serde_json::to_vec(&mixed).map_err(|_| Error::BadSignatureFile)?;
    assert_eq!(verify_release(&k.public(), &m, &mixed).err(), Some(Error::Ed25519));
    Ok(())
}

#[test]
fn downgrade_and_min_version() -> Result<()> {
    let m: Manifest =
        serde_json::from_slice(&manifest("0.3.0", "0.2.0")).map_err(|_| Error::BadSignatureFile)?;
    assert!(m.check_upgrade_from(Version(0, 2, 5)).is_ok());
    assert!(m.check_upgrade_from(Version(0, 3, 0)).is_err());
    assert!(m.check_upgrade_from(Version(0, 4, 0)).is_err());
    assert!(m.check_upgrade_from(Version(0, 1, 9)).is_err());
    Ok(())
}

#[test]
fn manifest_validation() {
    let base: Manifest =
        serde_json::from_slice(&manifest("1.0.0", "0.1.0")).unwrap_or_else(|_| unreachable!());
    assert!(base.validate().is_ok());
    assert!(Manifest { product: "lain".into(), ..base.clone() }.validate().is_err());
    assert!(Manifest { zip: "../x.zip".into(), ..base.clone() }.validate().is_err());
    assert!(Manifest { sha256: "XYZ".into(), ..base.clone() }.validate().is_err());
    assert!(Manifest { size: MAX_ZIP_SIZE + 1, ..base.clone() }.validate().is_err());
    assert!(Manifest { min_version: "2.0.0".into(), ..base }.validate().is_err());
}

#[test]
fn embedded_key_is_valid_or_empty() {
    assert!(EMBEDDED_PUBKEY.trim().is_empty() || PublicKey::embedded().is_some());
}
