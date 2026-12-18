# Roadmap ZeroPass sampai v1.0

Target: **v1.0.0 siap pakai sehari-hari**, langsung tanpa tahap beta publik. Karena tidak ada beta, setiap milestone punya kriteria selesai yang ketat dan test otomatis, dan v1.0 baru dirilis setelah milestone 6 (hardening) lulus.

## Pembagian peran

| Siapa | Tugas |
|-------|-------|
| Claude | Desain, seluruh kode, test, skrip, dokumentasi, `CODE_INDEX.md` |
| Pemilik | Membuat repo GitHub private, memasang tools di laptop dan Optiplex, menjalankan skrip instalasi dan rilis, menguji di perangkat sendiri |

## Ringkasan milestone

| # | Milestone | Hasil utama |
|---|-----------|-------------|
| M0 | Fondasi | Folder `docs/`, struktur repo, CI GitHub Actions |
| M1 | Inti kripto (`zp-crypto`) | Library Rust + build WebAssembly, test vector |
| M2 | Server (`zp-server`) | API Axum + SQLite, sesi, rate limit, migrasi |
| M3 | Antarmuka web (`web/`) | SvelteKit: setup, unlock, vault, generator, pengaturan |
| M4 | Operasional Windows | `zeropass.exe` tunggal, Task Scheduler, `tailscale serve`, backup |
| M5 | Sistem update | Rilis bertanda tangan, `zeropass-updater.exe`, tombol update, rollback |
| M6 | Hardening dan rilis 1.0 | Review keamanan, audit dependensi, uji end-to-end, tag `v1.0.0` |

## Detail milestone

### M0 · Fondasi
- [x] Dokumentasi desain (`docs/`)
- [x] Workspace Cargo (`crates/`), proyek SvelteKit (`web/`), `.gitignore`, `deny.toml`
- [x] CI: `cargo fmt`, `cargo clippy`, `cargo test` (Linux + Windows), test WASM, `cargo deny`, `npm run check`, `vitest`, `npm audit`
- [ ] Push pertama ke repo GitHub private

**Selesai jika:** CI hijau pada commit kosong yang sudah berisi struktur.

### M1 · Inti kripto
- [x] Argon2id dengan parameter tersimpan, batas minimum/maksimum divalidasi di klien
- [x] Turunan kunci HKDF-SHA256 (kunci pembungkus dan kunci autentikasi)
- [x] Enkripsi XChaCha20-Poly1305 dengan AAD terikat ke ID entri, padding 256 byte
- [x] Vault Key acak, dibungkus oleh master password dan Recovery Key (dengan checksum salah ketik)
- [x] Penghapusan kunci dari memori (`zeroize`)
- [x] Binding WebAssembly (`wasm-bindgen`) untuk dipakai browser
- [x] Golden vector diverifikasi silang dengan libsodium, argon2 referensi, dan OpenSSL; property test bit-flip
- [x] Generator password dan passphrase (EFF Large Wordlist)
- [ ] Ukur cakupan test (`cargo llvm-cov`) dan kalibrasi waktu Argon2id di ponsel (dilakukan di M3 saat UI bisa dibuka di ponsel)

**Selesai jika:** semua test lulus di native dan WASM, cakupan test modul kripto ≥ 95%.

### M2 · Server
- [x] Skema SQLite + migrasi otomatis bernomor (backup otomatis sebelum migrasi)
- [x] Endpoint setup (dengan token sekali pakai), prelogin, login, logout, vault, item CRUD, ganti master password, pemulihan
- [x] Sesi cookie `__Host-` `HttpOnly; Secure; SameSite=Strict`, timeout idle dan absolut
- [x] Rate limit dan penguncian bertahap pada login gagal (5 gratis, lalu 30 dtk berlipat sampai 1 jam)
- [x] TOTP (2FA) opsional, anti-replay, lulus vektor RFC 6238
- [x] Header keamanan (CSP ketat, HSTS, `frame-ancestors 'none'`), validasi `Host`/`X-Forwarded-Host`, cek `Origin`
- [x] Log audit (login, gagal login, perubahan akun) tanpa data rahasia
- [x] Test integrasi untuk setiap endpoint (13 skenario)
- [ ] Verifikasi perilaku header `Host` dari `tailscale serve` di Optiplex (dicek otomatis oleh `install.ps1`)

**Selesai jika:** test integrasi lulus, server hanya mendengarkan di `127.0.0.1`.

### M3 · Antarmuka web

Mengikuti [design/DESIGN.md](design/DESIGN.md). Keputusan dari desain: master password ditolak jika skor zxcvbn < 3, generator tidak menyimpan riwayat, export CSV wajib master password + konfirmasi ketik, font di-host sendiri, restore tetap lewat skrip (`restore.ps1`), bukan dari UI.

- [x] Wizard setup: master password (dengan pengukur kekuatan), Recovery Key ditampilkan sekali dan wajib dikonfirmasi
- [x] Unlock (dengan 2FA dan info sisa percobaan), lock manual (`Ctrl L`), auto-lock saat idle (default 5 menit) dan saat tab disembunyikan lama
- [x] Daftar, pencarian lokal dengan sorotan, tambah, edit, hapus (dengan tempat sampah 30 hari), pintasan keyboard
- [x] Tipe entri: login (username, password, URL, catatan, TOTP, field tambahan), catatan aman
- [x] Generator password (UI) dan passphrase (daftar kata EFF)
- [x] Salin ke clipboard dengan pembersihan otomatis setelah 30 detik
- [x] Pengaturan: ganti master password, aktifkan/matikan TOTP (QR), atur auto-lock dan clipboard, Recovery Key baru, sesi aktif, log keamanan, tema
- [x] Import CSV (Bitwarden, Chrome) dan .zpx, export terenkripsi (`.zpx`) serta CSV (wajib master password + ketik `EKSPOR`)
- [x] Pemulihan dengan Recovery Key dari layar unlock
- [x] Tampilan responsif untuk ponsel (sidebar ringkas < 1100 px, tab bar < 768 px)
- [x] Test unit (`vitest`: WASM + CSV) dan test end-to-end Playwright di Chrome (`web/e2e/vault.spec.ts`)
- [ ] Test end-to-end di WebKit/Safari iPhone dan kalibrasi waktu Argon2id di ponsel (dicoba di Optiplex saat M4)

**Selesai jika:** semua alur di atas lulus test end-to-end di Chromium (lulus 17 Des 2026); WebKit diuji ulang di M4/M6.

### M4 · Operasional Windows
- [x] UI di-embed ke dalam `zeropass.exe` (satu file, `rust-embed`)
- [x] `build.ps1` (laptop): build UI + exe release, paket `dist\ZeroPass-<versi>\` dengan SHA-256
- [x] `install.ps1`: folder + izin, akun lokal khusus (password acak di Task Scheduler, tanpa login interaktif), Task Scheduler, `tailscale serve`, cek Host/Origin
- [x] Backup otomatis harian di dalam exe (terverifikasi, simpan 30 hari, 7 terbaru selalu ada), tombol "Backup sekarang" + daftar di UI
- [x] `restore.ps1` + `zeropass.exe restore` (backup pre-restore otomatis, tolak jika server jalan)
- [x] `uninstall.ps1` (data tetap disimpan kecuali `-RemoveData`)
- [x] `server.key` dilindungi DPAPI; log harian ke file (14 hari)
- [ ] Uji instalasi bersih di Optiplex (oleh pemilik), termasuk perilaku header `Host` dari `tailscale serve`, Safari/iPhone, dan waktu Argon2id di ponsel

**Selesai jika:** setelah restart Optiplex, ZeroPass hidup sendiri dan bisa dibuka dari ponsel via Tailscale.

### M5 · Sistem update
- [x] `zp-release keygen`: membuat kunci tanda tangan hybrid (Ed25519 + ML-DSA-65) di laptop (`release.ps1 -Keygen`)
- [x] `release.ps1`: test, build, tanda tangan, upload ke GitHub Releases
- [x] Cek update di aplikasi, tombol update dengan konfirmasi master password
- [x] `zeropass-updater.exe`: verifikasi, ganti exe, health check, rollback otomatis (exe + database)
- [x] `update.ps1` manual sebagai cadangan (`-Release`, `-Rollback`)
- [x] Uji otomatis: tanda tangan salah ditolak, versi lebih lama ditolak, zip dimodifikasi ditolak, versi rusak di-rollback
- [ ] Uji nyata di Optiplex: update 0.2.0 → 0.2.1 lewat tombol, dan rollback

**Selesai jika:** update dari v0.2.x ke versi uji berhasil dan rollback teruji.

### M6 · Hardening dan rilis 1.0
- [x] Review keamanan internal mengikuti checklist di [SECURITY.md](SECURITY.md) (ditambah cek `Sec-Fetch-Site`)
- [x] `cargo audit`, `cargo deny`, `npm audit` bersih (18 Des 2026); dependensi dikunci (lockfile)
- [x] Fuzzing parser input server dan dekripsi: 7 target `cargo-fuzz` (`fuzz/`), ±16,8 juta input tanpa crash; 30 detik per target di CI
- [x] Uji pemulihan otomatis: lupa master password → Recovery Key (`web/e2e`), Optiplex rusak → restore backup di komputer baru (`tests/disaster.rs`)
- [ ] Uji pemulihan nyata oleh pemilik (Recovery Key dari layar unlock)
- [x] `CODE_INDEX.md`, `README.md`, panduan pengguna ([PANDUAN.md](PANDUAN.md))
- [ ] Tag `v1.0.0`, rilis bertanda tangan, instal di Optiplex

**Selesai jika:** semua checklist lulus dan pemilik sudah memindahkan password nyata.

## Di luar cakupan v1.0

Ekstensi browser (autofill), aplikasi mobile native, multi-pengguna, berbagi password, passkey/WebAuthn, sinkronisasi offline. Bisa direncanakan setelah v1.0.

## Catatan jujur

ZeroPass tidak akan mendapat audit keamanan pihak ketiga sebelum v1.0. Risiko ini dikurangi dengan memakai library kripto yang sudah teraudit, akses hanya lewat tailnet pribadi, dan test yang ketat. Simpan export terenkripsi di tempat terpisah sebagai cadangan terakhir.
