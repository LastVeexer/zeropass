//! Database SQLite: membuka koneksi, menjalankan migrasi, dan backup.
//!
//! Migrasi ditanam ke dalam exe (`migrations/*.sql`) dan dijalankan otomatis
//! saat start. Sebelum migrasi pada database yang sudah berisi data, server
//! membuat backup dengan `VACUUM INTO` (lihat `docs/UPDATE.md`).

use rusqlite::{Connection, OptionalExtension};
use std::path::Path;

/// Daftar migrasi berurutan. Jangan pernah mengubah migrasi yang sudah dirilis;
/// tambahkan file baru.
pub const MIGRATIONS: &[(i64, &str)] =
    &[(1, include_str!("../migrations/0001_init.sql")), (2, include_str!("../migrations/0002_hint.sql"))];

/// Versi skema terbaru.
pub fn latest_version() -> i64 {
    MIGRATIONS.last().map_or(0, |m| m.0)
}

fn configure(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = FULL;
         PRAGMA foreign_keys = ON;
         PRAGMA busy_timeout = 5000;
         PRAGMA secure_delete = ON;",
    )
}

/// Membuka (atau membuat) database di disk lalu menjalankan migrasi.
/// `backup_dir` dipakai untuk backup pra-migrasi.
pub fn open(path: &Path, backup_dir: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    configure(&conn)?;
    let current = current_version(&conn)?;
    if current > 0 && current < latest_version() {
        let kind = format!("pre-migrate-v{current}");
        crate::backup::create(&conn, backup_dir, &kind, crate::util::now_ms())?;
    }
    migrate(&conn)?;
    Ok(conn)
}

/// Database di memori untuk test.
pub fn open_in_memory() -> rusqlite::Result<Connection> {
    let conn = Connection::open_in_memory()?;
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    migrate(&conn)?;
    Ok(conn)
}

/// Versi skema saat ini (0 jika database baru).
pub fn current_version(conn: &Connection) -> rusqlite::Result<i64> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS _migrations (version INTEGER PRIMARY KEY, applied_at INTEGER NOT NULL);",
    )?;
    Ok(conn
        .query_row("SELECT MAX(version) FROM _migrations", [], |r| r.get::<_, Option<i64>>(0))
        .optional()?
        .flatten()
        .unwrap_or(0))
}

/// Menjalankan semua migrasi yang belum diterapkan, masing-masing dalam satu transaksi.
pub fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    let current = current_version(conn)?;
    for (version, sql) in MIGRATIONS.iter().filter(|(v, _)| *v > current) {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(sql)?;
        tx.execute(
            "INSERT INTO _migrations (version, applied_at) VALUES (?1, ?2)",
            (version, crate::util::now_ms()),
        )?;
        tx.commit()?;
        tracing::info!(version, "migrasi diterapkan");
    }
    Ok(())
}

/// Backup konsisten saat aplikasi berjalan (isi tetap terenkripsi).
pub fn backup_to(conn: &Connection, target: &Path) -> rusqlite::Result<()> {
    let target = target.to_string_lossy().to_string();
    conn.execute("VACUUM INTO ?1", [target])?;
    Ok(())
}

/// Menulis entri log audit. `detail` tidak boleh berisi data rahasia.
pub fn audit(conn: &Connection, ts: i64, event: &str, detail: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO audit_log (ts, event, detail) VALUES (?1, ?2, ?3)",
        (ts, event, crate::util::truncate(detail, 300)),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_apply_once() -> rusqlite::Result<()> {
        let conn = open_in_memory()?;
        assert_eq!(current_version(&conn)?, latest_version());
        migrate(&conn)?; // idempoten
        assert_eq!(current_version(&conn)?, latest_version());
        Ok(())
    }

    #[test]
    fn single_account_enforced() -> rusqlite::Result<()> {
        let conn = open_in_memory()?;
        let insert = |id: i64| {
            conn.execute(
                "INSERT INTO account (id, kdf_m_kib, kdf_t, kdf_p, salt, auth_hash, recovery_auth_hash,
                 vk_wrapped_master, vk_wrapped_recovery, created_at, updated_at)
                 VALUES (?1, 1, 1, 1, x'00', '', '', x'00', x'00', 0, 0)",
                [id],
            )
        };
        assert!(insert(1).is_ok());
        assert!(insert(2).is_err());
        Ok(())
    }

    #[test]
    fn backup_on_disk() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("zp-db-test-{}", crate::util::now_ms()));
        std::fs::create_dir_all(&dir)?;
        let conn = open(&dir.join("a.db"), &dir.join("backups"))?;
        backup_to(&conn, &dir.join("copy.db"))?;
        let copy = Connection::open(dir.join("copy.db"))?;
        assert_eq!(current_version(&copy)?, latest_version());
        // Windows tidak bisa menghapus file yang masih dibuka: tutup semua koneksi dulu.
        drop(copy);
        drop(conn);
        crate::util::retry_io(|| std::fs::remove_dir_all(&dir))?;
        Ok(())
    }
}
