//! Backup database otomatis dan manual.
//!
//! - Dibuat dengan `VACUUM INTO` (aman saat server berjalan). Isinya tetap
//!   ciphertext, sama seperti database aslinya.
//! - Setiap backup **diverifikasi** (dibuka ulang + `PRAGMA quick_check` + versi
//!   skema) sebelum diberi nama akhir. Backup yang gagal verifikasi dihapus.
//! - Backup otomatis dibuat jika backup otomatis terakhir berumur > 24 jam
//!   (dicek saat start lalu tiap jam), jadi tidak perlu task terjadwal kedua.
//! - Backup lebih tua dari `backup_retention_days` dihapus, tetapi 7 backup
//!   terbaru selalu disimpan.
//! - Pemulihan hanya lewat `scripts/restore.ps1` di Optiplex (bukan dari browser).
//!
//! Nama file: `zeropass-YYYYMMDD-HHMMSS-<jenis>.db` (waktu UTC).

use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Jumlah backup terbaru yang tidak pernah dihapus otomatis.
pub const KEEP_MIN: usize = 7;
/// Jarak minimum antar backup otomatis.
pub const AUTO_INTERVAL_MS: i64 = 24 * 3600 * 1000;

/// Satu file backup.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct BackupInfo {
    /// Nama file.
    pub name: String,
    /// Jenis: `auto`, `manual`, `pre-migrate-vN`, `pre-restore`, `pre-update`.
    pub kind: String,
    /// Ukuran (byte).
    pub size: u64,
    /// Waktu dibuat (ms Unix, dari nama file).
    pub created_at: i64,
}

fn io(e: std::io::Error) -> rusqlite::Error {
    rusqlite::Error::ToSqlConversionFailure(Box::new(e))
}

/// Membuat backup terverifikasi di `dir`.
pub fn create(conn: &Connection, dir: &Path, kind: &str, now_ms: i64) -> rusqlite::Result<BackupInfo> {
    std::fs::create_dir_all(dir).map_err(io)?;
    let name = format!("zeropass-{}-{kind}.db", crate::util::utc_stamp(now_ms));
    let final_path = dir.join(&name);
    let partial = dir.join(format!("{name}.partial"));
    let _ = std::fs::remove_file(&partial);
    crate::db::backup_to(conn, &partial)?;
    if let Err(e) = verify(&partial) {
        let _ = std::fs::remove_file(&partial);
        return Err(e);
    }
    crate::util::retry_io(|| std::fs::rename(&partial, &final_path)).map_err(io)?;
    let size = std::fs::metadata(&final_path).map_err(io)?.len();
    Ok(BackupInfo { name, kind: kind.to_string(), size, created_at: now_ms })
}

/// Memeriksa bahwa file backup bisa dibuka dan utuh.
pub fn verify(path: &Path) -> rusqlite::Result<()> {
    let c = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let check: String = c.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    if check != "ok" {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let version: i64 = c.query_row("SELECT MAX(version) FROM _migrations", [], |r| r.get(0))?;
    if version < 1 {
        return Err(rusqlite::Error::InvalidQuery);
    }
    Ok(())
}

/// Mengurai `zeropass-YYYYMMDD-HHMMSS-<jenis>.db` → (waktu ms, jenis).
fn parse_name(name: &str) -> Option<(i64, String)> {
    let rest = name.strip_prefix("zeropass-")?.strip_suffix(".db")?;
    let kind = rest.get(16..)?;
    if rest.as_bytes().get(15) != Some(&b'-') || kind.is_empty() {
        return None;
    }
    Some((crate::util::parse_utc_stamp(rest.get(..15)?)?, kind.to_string()))
}

/// Daftar backup, terbaru dulu.
pub fn list(dir: &Path) -> Vec<BackupInfo> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<BackupInfo> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let (created_at, kind) = parse_name(&name)?;
            let meta = e.metadata().ok()?;
            meta.is_file().then_some(BackupInfo { name, kind, size: meta.len(), created_at })
        })
        .collect();
    // Nama berisi waktu UTC, jadi urutan nama = urutan waktu.
    out.sort_by(|a, b| b.name.cmp(&a.name));
    out
}

/// Apakah backup otomatis berikutnya sudah waktunya.
pub fn auto_due(dir: &Path, now_ms: i64) -> bool {
    list(dir).iter().find(|b| b.kind == "auto").is_none_or(|b| now_ms - b.created_at >= AUTO_INTERVAL_MS)
}

/// Menghapus backup lama. Mengembalikan jumlah file yang dihapus.
pub fn prune(dir: &Path, now_ms: i64, retention_days: i64) -> usize {
    let cutoff = now_ms - retention_days * 86_400_000;
    let mut removed = 0;
    for b in list(dir).into_iter().skip(KEEP_MIN) {
        let path = dir.join(&b.name);
        if b.created_at < cutoff && crate::util::retry_io(|| std::fs::remove_file(&path)).is_ok() {
            removed += 1;
        }
    }
    // Sisa file setengah jadi dari backup yang terputus.
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().ends_with(".partial") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    removed
}

/// Mengganti database dengan file backup (dipanggil `zeropass.exe restore`,
/// hanya saat server **tidak** berjalan).
///
/// 1. Verifikasi file backup.
/// 2. Buat backup `pre-restore` dari database sekarang (bisa dibatalkan).
/// 3. Ganti file database, hapus file WAL/SHM lama.
/// 4. Buka hasilnya (migrasi otomatis jika backup dari versi lama) lalu verifikasi.
///
/// Mengembalikan backup `pre-restore` yang dibuat.
pub fn restore(
    db_path: &Path,
    backup_dir: &Path,
    file: &Path,
    now_ms: i64,
) -> rusqlite::Result<Option<BackupInfo>> {
    verify(file)?;
    // Catatan Windows: semua koneksi ke `db_path` harus sudah ditutup sebelum
    // file diganti. Koneksi di bawah ditutup eksplisit; `zeropass.exe restore`
    // menolak berjalan selama server masih aktif.
    let pre = if db_path.exists() {
        let conn = crate::db::open(db_path, backup_dir)?;
        let b = create(&conn, backup_dir, "pre-restore", now_ms)?;
        // Menutup koneksi terakhir membuat SQLite menulis WAL ke file utama.
        conn.close().map_err(|(_, e)| e)?;
        Some(b)
    } else {
        None
    };
    let mut side = db_path.as_os_str().to_owned();
    side.push("-wal");
    let wal = PathBuf::from(&side);
    let shm = PathBuf::from(side.to_string_lossy().replace("-wal", "-shm"));
    for p in [&wal, &shm] {
        if p.exists() {
            crate::util::retry_io(|| std::fs::remove_file(p)).map_err(io)?;
        }
    }
    let tmp = db_path.with_extension("db.restoring");
    crate::util::retry_io(|| std::fs::copy(file, &tmp)).map_err(io)?;
    crate::util::retry_io(|| std::fs::rename(&tmp, db_path)).map_err(io)?;
    let conn = crate::db::open(db_path, backup_dir)?;
    let check: String = conn.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    conn.close().map_err(|(_, e)| e)?;
    if check != "ok" {
        return Err(rusqlite::Error::InvalidQuery);
    }
    Ok(pre)
}

/// Folder backup default.
pub fn default_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("backups")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_parsing() {
        assert_eq!(parse_name("zeropass-20261217-163620-auto.db"), Some((1_797_525_380_000, "auto".into())));
        assert_eq!(
            parse_name("zeropass-20261217-163620-pre-migrate-v1.db").map(|x| x.1).as_deref(),
            Some("pre-migrate-v1")
        );
        assert_eq!(parse_name("zeropass.db"), None);
        assert_eq!(parse_name("zeropass-20261217-163620-auto.db.partial"), None);
        assert_eq!(parse_name("zeropass-2026121x-163620-auto.db"), None);
    }

    #[test]
    fn create_list_prune() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("zp-backup-test-{}", crate::util::now_ms()));
        std::fs::create_dir_all(&dir)?;
        let conn = crate::db::open(&dir.join("zeropass.db"), &dir.join("backups"))?;
        let bdir = dir.join("backups");
        let day = 86_400_000;
        let base = 1_797_525_380_000;
        assert!(auto_due(&bdir, base));
        for i in 0..10 {
            create(&conn, &bdir, "auto", base + i * day)?;
        }
        let all = list(&bdir);
        assert_eq!(all.len(), 10);
        assert!(all[0].name > all[9].name);
        assert_eq!(all[0].created_at, base + 9 * day);
        // Hari ke-9: belum ada yang lebih tua dari 30 hari.
        assert_eq!(prune(&bdir, base + 9 * day, 30), 0);
        assert!(!auto_due(&bdir, base + 9 * day + 3_600_000));
        assert!(auto_due(&bdir, base + 10 * day));
        // 100 hari kemudian: semua lama, tetapi 7 terbaru disimpan.
        assert_eq!(prune(&bdir, base + 100 * day, 30), 3);
        assert_eq!(list(&bdir).len(), KEEP_MIN);
        verify(&bdir.join(&list(&bdir)[0].name))?;
        drop(conn);
        crate::util::retry_io(|| std::fs::remove_dir_all(&dir))?;
        Ok(())
    }

    #[test]
    fn restore_replaces_database() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("zp-restore-test-{}", crate::util::now_ms()));
        std::fs::create_dir_all(&dir)?;
        let db = dir.join("zeropass.db");
        let bdir = dir.join("backups");
        let conn = crate::db::open(&db, &bdir)?;
        conn.execute("INSERT INTO settings (key, value) VALUES ('penanda', 'lama')", [])?;
        let old = create(&conn, &bdir, "manual", 1_797_525_380_000)?;
        conn.execute("UPDATE settings SET value = 'baru' WHERE key = 'penanda'", [])?;
        drop(conn);

        let pre = restore(&db, &bdir, &bdir.join(&old.name), 1_797_525_440_000)?;
        assert_eq!(pre.map(|b| b.kind).as_deref(), Some("pre-restore"));
        let conn = crate::db::open(&db, &bdir)?;
        let v: String =
            conn.query_row("SELECT value FROM settings WHERE key = 'penanda'", [], |r| r.get(0))?;
        assert_eq!(v, "lama");
        conn.close().map_err(|(_, e)| e)?;
        // Backup pre-restore masih berisi data "baru" (restore bisa dibatalkan).
        let pre_name =
            list(&bdir).into_iter().find(|b| b.kind == "pre-restore").ok_or("tidak ada pre-restore")?.name;
        let pre_file = bdir.join(pre_name);
        let c = Connection::open(pre_file)?;
        let v: String = c.query_row("SELECT value FROM settings WHERE key = 'penanda'", [], |r| r.get(0))?;
        assert_eq!(v, "baru");
        // Windows tidak bisa menghapus file yang masih dibuka.
        drop(c);
        // File rusak ditolak tanpa menyentuh database.
        std::fs::write(dir.join("rusak.db"), b"x")?;
        assert!(restore(&db, &bdir, &dir.join("rusak.db"), 1_797_525_500_000).is_err());
        crate::util::retry_io(|| std::fs::remove_dir_all(&dir))?;
        Ok(())
    }

    #[test]
    fn corrupt_backup_rejected() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("zp-backup-bad-{}", crate::util::now_ms()));
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join("x.db"), b"bukan database")?;
        assert!(verify(&dir.join("x.db")).is_err());
        crate::util::retry_io(|| std::fs::remove_dir_all(&dir))?;
        Ok(())
    }
}
