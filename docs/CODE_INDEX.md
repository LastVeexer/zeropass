# Indeks Kode ZeroPass

Peta setiap file kode: apa fungsinya, siapa yang memanggilnya, dan urutan membaca yang disarankan. Diperbarui di setiap milestone.

## Urutan belajar yang disarankan

1. `crates/zp-crypto` — semua konsep keamanan ada di sini. Baca modul dengan urutan: `secret` → `random` → `kdf` → `aead` → `keys` → `item` → `generator`.
2. `crates/zp-crypto-wasm` — bagaimana Rust dipanggil dari browser tanpa mengeluarkan kunci.
3. `web/src/lib/crypto` — pemanggilan dari TypeScript.
4. `crates/zp-server` — bagaimana server menyimpan data tanpa bisa membacanya.
5. (M3) `web/src/routes`, (M4–M5) `scripts/`, (M5) `crates/zp-release` → `crates/zp-updater` → `zp-server/src/update.rs`.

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
| `src/generator.rs` | Generator password seragam dan passphrase (EFF Large Wordlist, `data/`), estimasi entropi | WASM |
| `src/totp.rs` | TOTP RFC 6238: `TotpSpec::parse` (Base32 / `otpauth://`), `code_at`, `verify` | WASM, server |
| `src/export.rs` | Berkas ekspor `.zpx`: `seal`/`open` dengan password ekspor (Argon2id + XChaCha20-Poly1305) | WASM |
| `crosscheck/` | Skrip Python yang memverifikasi golden vector dengan implementasi independen | manual |

### `crates/zp-crypto-wasm` (M1)

| File | Fungsi |
|------|--------|
| `src/lib.rs` | Kelas JS: `NewAccount`, `LoginSession`, `Vault`, `PasswordChange`, `RecoveryRotation`; fungsi `createAccount`, `recoverVault`, `recoveryAuthKey`, `generatePassword`, `generatePassphrase`, `totpNow`, `exportSeal`, `exportOpen`. Kunci tetap di memori WASM, dihapus saat `free()` |
| `tests/wasm.rs` | Test end-to-end di WebAssembly |

### `crates/zp-server` (M2) → `zeropass.exe`

Baca dengan urutan: `config` → `db` → `state` → `error` → `security` → `auth` → `totp` → `routes`.

| File | Fungsi |
|------|--------|
| `migrations/0001_init.sql` | Skema database (akun tunggal, items, sesi, percobaan login, audit) |
| `migrations/0002_hint.sql` | Kolom `hint` (petunjuk master password) |
| `src/ui.rs` | UI tertanam (`rust-embed`): file statis, fallback SPA ke `index.html`, ETag + cache |
| `src/backup.rs` | Backup terverifikasi (`VACUUM INTO` + `quick_check`), daftar, pembersihan, `restore()` |
| `src/dpapi.rs` | Simpan rahasia lokal dengan Windows DPAPI (satu-satunya `unsafe`); polos + 0600 di Linux |
| `src/routes/backups.rs` | `GET/POST /api/backups` (tanpa restore) |
| `src/main.rs` | Start: argumen/config, log ke file, DB + migrasi, `server.key`, token setup, tugas per jam (tempat sampah + backup otomatis); subperintah `backup`, `backups`, `restore` |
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
| `src/update.rs` | (M5) Cek rilis GitHub, verifikasi tanda tangan, unduh zip, backup pra-update, staging `update\` untuk updater, pembersihan |
| `src/routes/update.rs` | (M5) `GET /api/update`, `POST /check`, `PUT/DELETE /token`, `POST /apply` (re-auth) |
| `tests/api.rs` | 13 skenario integrasi lewat router lengkap |
| `tests/disaster.rs` | (M6) "Optiplex rusak": backup → restore di komputer baru (`server.key` lain) → `totp_unavailable` → Recovery Key → entri utuh |
| `tests/update.rs` | (M5) Update lawan "GitHub" palsu: alur penuh, tanda tangan asing, zip dimodifikasi, versi lama |

### `crates/zp-release` (M5) → format rilis + alat `zp-release`

| File | Fungsi |
|------|--------|
| `release.pub` | Kunci publik rilis yang ditanam ke exe (kosong = update mati) |
| `src/lib.rs` | `Version`, `PublicKey` (+ `key_id`), `Manifest`, `verify_release` (Ed25519 **dan** ML-DSA-65), `SigningKeys` |
| `src/job.rs` | Berkas bersama server ↔ updater: `Request` (`request.json`), `Status` (`status.json`), nama folder |
| `src/main.rs` | Alat laptop (`--features tool`): `keygen`, `package`, `verify` |
| `src/tests.rs` | Tanda tangan, manipulasi, kunci salah, tiap algoritma wajib, anti-downgrade |

### `crates/zp-updater` (M5) → `zeropass-updater.exe`

| File | Fungsi |
|------|--------|
| `src/lib.rs` | Alur update: tolak symlink/junction, verifikasi ulang, ekstrak, stop → ganti exe → start → health check, rollback exe + DB, pemulihan jika terputus, lock. Operasi sistem di balik trait `Sys` |
| `src/main.rs` | `WinSys` (schtasks, taskkill, HTTP ke `/api/health`, `zeropass.exe restore`); perintah `run`, `apply`, `rollback` |
| `src/tests.rs` | 11 skenario dengan "Windows" palsu (berhasil, tanda tangan asing, downgrade, zip aneh, rollback, terputus, symlink) |

### `web/` (M3) → antarmuka di browser

Semua kripto berjalan di browser lewat WASM. Svelte 5 (runes) + SvelteKit 3, dibangun menjadi file statis (SPA).
Import internal memakai alias `#lib/...` (SvelteKit 3 menghapus `$lib`).

| File | Fungsi |
|------|--------|
| `scripts/build-wasm.mjs` | Build crate WASM dan generate binding ke `src/lib/crypto/pkg/` (tidak di-commit) |
| `vite.config.ts` | `adapter-static` (SPA), proxy `/api` untuk `npm run dev`, aset tidak di-inline (CSP), vitest |
| `playwright.config.ts`, `e2e/vault.spec.ts` | Test end-to-end alur lengkap (lihat DEVELOPMENT.md) |
| `src/app.html` | Kerangka HTML: `lang="id"`, tema gelap default, tanpa referrer |
| **lib — inti** | |
| `src/lib/api.ts` | `api()`: fetch ke `/api`, `ApiError` (kode, `retryAfter`, `remainingAttempts`), tipe respons |
| `src/lib/b64.ts` | Base64 ↔ `Uint8Array` |
| `src/lib/crypto/index.ts` | `loadCrypto()`: memuat modul WASM sekali |
| `src/lib/vault/session.svelte.ts` | **Pusat state**: fase (setup/locked/unlocked), setup, unlock, lock, pemulihan, simpan/hapus entri, ganti password, Recovery Key baru. Vault Key hanya di objek WASM |
| `src/lib/vault/types.ts` | Bentuk `VaultItem`/`Entry` (sama dengan `zp-crypto/src/item.rs`) |
| `src/lib/vault/autolock.svelte.ts` | Auto-lock idle dan saat tab tersembunyi; hitung mundur untuk sidebar |
| `src/lib/prefs.svelte.ts` | Preferensi non-rahasia di `localStorage` (tema, auto-lock, clipboard, urutan) |
| `src/lib/clipboard.svelte.ts` | `copySecret()` + pembersihan clipboard, `showToast()` |
| `src/lib/strength.ts` | Pengukur kekuatan zxcvbn-ts (dimuat saat dibutuhkan), `quickScore()` |
| `src/lib/csv.ts` (+ `csv.test.ts`) | Parser CSV, impor Bitwarden/Chrome/ZeroPass, ekspor CSV dengan pengaman formula |
| `src/lib/format.ts`, `src/lib/tile.ts` | Format tanggal Indonesia; warna/huruf tile entri |
| `src/lib/styles/zeropass.css` | Token desain (salinan `docs/design/tokens/zeropass.css`) |
| `src/lib/styles/app.css` | Status interaktif, input asli, area gulir, responsif |
| **lib — komponen** | |
| `components/SecretField.svelte` | Input rahasia dengan tombol mata |
| `components/StrengthMeter.svelte` | Bar 4 segmen + label + perkiraan waktu tebak |
| `components/Generator.svelte` | Generator password/passphrase (tanpa riwayat) |
| `components/EntryDetail.svelte` | Tampilan detail entri (salin, TOTP, badge kekuatan/dipakai ulang) |
| `components/EntryEditor.svelte` | Form tambah/edit (`Ctrl S`), popover generator, validasi TOTP |
| `components/TotpCode.svelte` | Kode TOTP berjalan + cincin hitung mundur |
| `components/Dialog.svelte` | Modal dengan fokus terjebak dan Esc |
| `components/RecoveryKeyBox.svelte` | Grid Recovery Key 11×5 + salin/unduh |
| `components/ClipboardToast.svelte`, `EntryTile.svelte`, `PwText.svelte` | Toast, tile entri, password berwarna |
| **routes** | |
| `routes/+layout.svelte` | Font/gaya, `session.init()`, pengalihan sesuai fase |
| `routes/setup/+page.svelte` | Setup 3 langkah: master password → Recovery Key → selesai |
| `routes/unlock/+page.svelte` | Buka vault + kode 2FA 6 kotak, info jeda/sisa percobaan |
| `routes/recover/+page.svelte` | Pemulihan dengan Recovery Key + master password baru |
| `routes/(app)/+layout.svelte` | Sidebar, tab bar ponsel, auto-lock, `Ctrl L` |
| `routes/(app)/vault/+page.svelte` | Daftar + detail/edit; status di URL (`?f=`, `?id=`, `&edit=1`, `&new=`) |
| `routes/(app)/generator/+page.svelte` | Generator mandiri |
| `routes/(app)/settings/+page.svelte` | Keamanan (password, 2FA, Recovery Key, sesi), auto-lock, tema, log, update (banner, token, konfirmasi) |
| `routes/updating/+page.svelte` | (M5) Layar proses update: memantau `/api/health` lalu memuat ulang ke unlock |
| `routes/(app)/backup/+page.svelte` | Ekspor .zpx/CSV, impor CSV/.zpx |

### `scripts/` (M4) → PowerShell 5.1, dijalankan di Windows

| File | Fungsi |
|------|--------|
| `build.ps1` | (Laptop) build UI + `zeropass.exe` release, paket `dist\ZeroPass-<versi>\` + SHA256SUMS |
| `install.ps1` | (Optiplex, Admin) akun `zeropass`, folder + ACL, config, Task Scheduler, `tailscale serve`, pemeriksaan |
| `restore.ps1` | (Optiplex, Admin) pilih backup → hentikan task → `zeropass.exe restore` → nyalakan |
| `uninstall.ps1` | (Optiplex, Admin) hapus task, serve, program, akun; data hanya dengan `-RemoveData` |
| `release.ps1` | (M5, laptop) `-Keygen` sekali; `-Version X.Y.Z`: versi, build + test, tanda tangan, tag, push, GitHub Release |
| `update.ps1` | (M5, Optiplex, Admin) cadangan: `-Release <folder>` atau `-Rollback` lewat `zeropass-updater.exe` |

### `fuzz/` (M6) → fuzzing `cargo-fuzz` (Rust nightly, di luar workspace)

| Target | Yang diuji |
|--------|-----------|
| `aead_open` | Blob ZP1 acak tidak pernah lolos autentikasi; roundtrip seal/open |
| `item_decrypt` | Blob entri acak ditolak; JSON entri acak tidak membuat `decrypt_item` panic; AAD mengikat ID |
| `user_input` | `RecoveryKey::parse` (roundtrip), `TotpSpec::parse`, `totp::verify` |
| `release_verify` | Tanda tangan/manifest/kunci publik/versi/`request.json` dari pihak luar |
| `updater_extract` | Zip rilis acak: tidak panic, tidak menulis di luar folder tujuan |
| `server_config` | `config.toml`, cookie sesi, CSP dari `index.html` |
| `server_http` | Request acak ke router lengkap (dengan akun + sesi asli): tidak panic, tidak ada 5xx |

## Direncanakan

Setelah v1.0 (lihat [ROADMAP.md](ROADMAP.md#di-luar-cakupan-v10)): ekstensi browser, berbagi, passkey.
