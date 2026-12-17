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
- [x] Generator password (passphrase menyusul di M3, butuh daftar kata EFF)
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
- [ ] Verifikasi perilaku header `Host` dari `tailscale serve` di Optiplex (M4)

**Selesai jika:** test integrasi lulus, server hanya mendengarkan di `127.0.0.1`.

### M3 · Antarmuka web

Mengikuti [design/DESIGN.md](design/DESIGN.md). Keputusan dari desain: master password ditolak jika skor zxcvbn < 3, generator tidak menyimpan riwayat, export CSV wajib master password + konfirmasi ketik, font di-host sendiri, restore tetap lewat skrip (`restore.ps1`), bukan dari UI.

- [ ] Wizard setup: master password (dengan pengukur kekuatan), Recovery Key ditampilkan sekali dan wajib dikonfirmasi
- [ ] Unlock, lock manual, auto-lock saat idle (default 5 menit) dan saat tab disembunyikan lama
- [ ] Daftar, pencarian lokal, tambah, edit, hapus (dengan tempat sampah 30 hari)
- [ ] Tipe entri: login (username, password, URL, catatan, TOTP), catatan aman
- [ ] Generator password (UI) dan passphrase (daftar kata EFF)
- [ ] Salin ke clipboard dengan pembersihan otomatis setelah 30 detik
- [ ] Pengaturan: ganti master password, aktifkan TOTP, atur auto-lock, Recovery Key baru
- [ ] Import CSV (Bitwarden, Chrome) dan export terenkripsi (`.zpx`) serta CSV (wajib master password + konfirmasi ketik)
- [ ] Tampilan responsif untuk ponsel
- [ ] Test komponen dan test end-to-end (Playwright)

**Selesai jika:** semua alur di atas lulus test end-to-end di Chromium dan WebKit.

### M4 · Operasional Windows
- [ ] UI di-embed ke dalam `zeropass.exe` (satu file)
- [ ] `install.ps1`: membuat folder, akun lokal khusus, Task Scheduler, `tailscale serve`
- [ ] Backup harian otomatis (simpan 30 hari) dan `restore.ps1`
- [ ] `uninstall.ps1`
- [ ] Uji instalasi bersih di Optiplex

**Selesai jika:** setelah restart Optiplex, ZeroPass hidup sendiri dan bisa dibuka dari ponsel via Tailscale.

### M5 · Sistem update
- [ ] `zp-release keygen`: membuat kunci tanda tangan hybrid (Ed25519 + ML-DSA-65) di laptop
- [ ] `release.ps1`: test, build, tanda tangan, upload ke GitHub Releases
- [ ] Cek update di aplikasi, tombol update dengan konfirmasi master password
- [ ] `zeropass-updater.exe`: verifikasi, backup DB, ganti exe, health check, rollback otomatis
- [ ] `update.ps1` manual sebagai cadangan
- [ ] Uji: tanda tangan salah ditolak, versi lebih lama ditolak, versi rusak di-rollback

**Selesai jika:** update dari v0.9.x ke versi uji berhasil dan rollback teruji.

### M6 · Hardening dan rilis 1.0
- [ ] Review keamanan internal mengikuti checklist di [SECURITY.md](SECURITY.md)
- [ ] `cargo audit`, `cargo deny`, `npm audit` bersih; dependensi dikunci (lockfile)
- [ ] Fuzzing parser input server dan dekripsi
- [ ] Uji pemulihan: lupa master password → Recovery Key; Optiplex rusak → restore backup
- [ ] `CODE_INDEX.md`, `README.md`, panduan pengguna lengkap
- [ ] Tag `v1.0.0`, rilis bertanda tangan, instal di Optiplex

**Selesai jika:** semua checklist lulus dan pemilik sudah memindahkan password nyata.

## Di luar cakupan v1.0

Ekstensi browser (autofill), aplikasi mobile native, multi-pengguna, berbagi password, passkey/WebAuthn, sinkronisasi offline. Bisa direncanakan setelah v1.0.

## Catatan jujur

ZeroPass tidak akan mendapat audit keamanan pihak ketiga sebelum v1.0. Risiko ini dikurangi dengan memakai library kripto yang sudah teraudit, akses hanya lewat tailnet pribadi, dan test yang ketat. Simpan export terenkripsi di tempat terpisah sebagai cadangan terakhir.
