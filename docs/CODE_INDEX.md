# Indeks Kode ZeroPass

Peta setiap file kode: apa fungsinya, siapa yang memanggilnya, dan urutan membaca yang disarankan. Diperbarui di setiap milestone.

## Urutan belajar yang disarankan

1. `crates/zp-crypto` — semua konsep keamanan ada di sini. Baca modul dengan urutan: `secret` → `random` → `kdf` → `aead` → `keys` → `item` → `generator`.
2. `crates/zp-crypto-wasm` — bagaimana Rust dipanggil dari browser tanpa mengeluarkan kunci.
3. `web/src/lib/crypto` — pemanggilan dari TypeScript.
4. `crates/zp-server` — bagaimana server menyimpan data tanpa bisa membacanya.
5. (M3) `web/src/routes`, (M4–M5) `scripts/`, `crates/zp-updater`.

Setiap file Rust dibuka dengan komentar `//!` berbahasa Indonesia yang menjelaskan isinya. Jalankan `cargo doc --open` untuk membaca semuanya sebagai halaman web.

## File yang sudah ada

### Root

| File | Fungsi |
|------|--------|
| `Cargo.toml` | Workspace Rust: daftar crate, lint bersama, profil build (Argon2 dioptimasi bahkan saat test) |
| `.cargo/config.toml` | Menjalankan test WASM lewat `wasm-bindgen-test-runner` (Node.js) |
| `deny.toml` | Kebijakan dependensi: lisensi yang diizinkan, tolak kerentanan dan sumber tak dikenal |
| `.github/workflows/ci.yml` | CI: format, clippy, test Linux + Windows, test WASM, UI, `cargo deny` |

### `crates/zp-crypto` (M1)

| File | Fungsi | Dipakai oleh |
|------|--------|--------------|
| `src/lib.rs` | Daftar modul, `FORMAT_VERSION` | semua |
| `src/error.rs` | Enum `Error` tunggal, pesan tanpa data rahasia | semua |
| `src/secret.rs` | `Key32`: kunci 256-bit yang di-zeroize, perbandingan waktu-konstan, `Debug` tidak bocor | semua |
| `src/random.rs` | Angka acak OS/browser; `below()` tanpa bias modulo | `secret`, `aead`, `generator` |
| `src/kdf.rs` | `KdfParams` (+ validasi min/maks), Argon2id + NFKC, HKDF, `LoginKeys` (wrap_key + auth_key) | `keys`, WASM |
| `src/aead.rs` | `seal`/`open` XChaCha20-Poly1305, format blob ZP1 | `keys`, `item` |
| `src/keys.rs` | `VaultKey`, `RecoveryKey` (Base32 + checksum, `auth_key()` untuk server), `create_account`, `open_vault`, `recover_vault`, `change_password`, `rotate_recovery_key` | WASM |
| `src/item.rs` | `VaultItem` (JSON), validasi UUID, enkripsi dengan AAD + padding 256 byte | WASM |
| `src/generator.rs` | Generator password seragam, estimasi entropi | WASM |
| `crosscheck/` | Skrip Python yang memverifikasi golden vector dengan implementasi independen | manual |

### `crates/zp-crypto-wasm` (M1)

| File | Fungsi |
|------|--------|
| `src/lib.rs` | Kelas JS: `NewAccount`, `LoginSession`, `Vault`, `PasswordChange`, `RecoveryRotation`; fungsi `createAccount`, `recoverVault`, `generatePassword`. Kunci tetap di memori WASM, dihapus saat `free()` |
| `tests/wasm.rs` | Test end-to-end di WebAssembly |

### `crates/zp-server` (M2) → `zeropass.exe`

Baca dengan urutan: `config` → `db` → `state` → `error` → `security` → `auth` → `totp` → `routes`.

| File | Fungsi |
|------|--------|
| `migrations/0001_init.sql` | Skema database (akun tunggal, items, sesi, percobaan login, audit) |
| `src/main.rs` | Start: baca argumen/config, buka DB + migrasi, `server.key`, token setup, bersih-bersih tempat sampah tiap jam |
| `src/lib.rs` | Daftar modul (dipakai juga oleh test) |
| `src/config.rs` | Struktur `config.toml` + aturan (wajib loopback, batas sesi) |
| `src/db.rs` | Buka SQLite (WAL, `secure_delete`), migrasi bertransaksi, backup `VACUUM INTO`, log audit |
| `src/state.rs` | `AppState`: koneksi DB, config, jam (bisa dipalsukan di test), kunci server |
| `src/error.rs` | `ApiError` → JSON `{error, message}` dengan kode HTTP |
| `src/security.rs` | Middleware cek Host/X-Forwarded-Host/Origin dan header keamanan (CSP dll.) |
| `src/auth.rs` | Hash Auth Key (Argon2id), token & cookie sesi, extractor `Session`, penguncian bertahap |
| `src/totp.rs` | TOTP RFC 6238 + anti-replay |
| `src/util.rs` | Base64 untuk JSON, waktu, potong string |
| `src/routes/mod.rs` | Daftar semua endpoint dan urutan middleware |
| `src/routes/auth.rs` | status, setup (+ token), prelogin, login, logout, pemulihan |
| `src/routes/vault.rs` | ambil vault, simpan entri (revisi), tempat sampah, purge |
| `src/routes/account.rs` | ganti password, Recovery Key baru, 2FA, sesi, audit (re-auth untuk aksi sensitif) |
| `tests/api.rs` | 13 skenario integrasi lewat router lengkap |

### `web/` (M0, kerangka)

| File | Fungsi |
|------|--------|
| `scripts/build-wasm.mjs` | Build crate WASM dan generate binding ke `src/lib/crypto/pkg/` (tidak di-commit) |
| `src/lib/crypto/index.ts` | `loadCrypto()`: memuat modul WASM sekali |
| `src/lib/crypto/crypto.test.ts` | Test vitest: setup, login ulang, password salah, generator |
| `src/routes/+layout.ts` | Mematikan SSR: semua kripto hanya di browser |
| `src/routes/+page.svelte` | Halaman sementara yang memuat modul kripto |
| `vite.config.ts` | `adapter-static` (SPA) untuk di-embed ke exe; konfigurasi vitest |

## Direncanakan

| Path | Milestone |
|------|-----------|
| `web/src/routes/*`, `web/src/lib/vault/` | M3 |
| `scripts/*.ps1` | M4–M5 |
| `crates/zp-updater/`, `crates/zp-release/`, `zp-crypto/src/signing.rs` | M5 |
