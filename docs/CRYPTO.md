# Spesifikasi Kriptografi ZeroPass

Versi format: **ZP1**. Setiap perubahan algoritma atau parameter menaikkan versi format, dan data lama tetap bisa dibaca lalu dimigrasi.

## Ringkasan algoritma

| Kebutuhan | Algoritma | Crate Rust |
|-----------|-----------|------------|
| Master password → kunci | **Argon2id** (RFC 9106) | `argon2` (RustCrypto) |
| Turunan kunci | **HKDF-SHA256** (RFC 5869) | `hkdf`, `sha2` |
| Enkripsi data | **XChaCha20-Poly1305** (AEAD, nonce 192-bit) | `chacha20poly1305` |
| Angka acak | CSPRNG sistem operasi / `crypto.getRandomValues` di browser | `rand_core::OsRng`, `getrandom` (fitur `js`) |
| Hapus kunci dari memori | — | `zeroize` |
| Tanda tangan rilis | **Ed25519 + ML-DSA-65** (hybrid, FIPS 204) | `ed25519-dalek` + `aws-lc-rs` atau `ml-dsa` (dipilih di M5) |
| Hash Auth Key di server | Argon2id (parameter ringan) | `argon2` |

Semua kode kripto ada di satu crate, `zp-crypto`, yang di-compile ke native (server, alat rilis) dan ke WebAssembly (browser). Satu implementasi, satu set test.

## Hierarki kunci

```
master password ─┐
salt (16 byte) ──┴─► Argon2id ─► Master Key (32 byte, tidak pernah disimpan)
                                     │
                         HKDF-SHA256 │
                  ┌──────────────────┴───────────────────┐
           info="zp1/wrap"                         info="zp1/auth"
                  ▼                                       ▼
         Wrapping Key (KEK)                         Auth Key ──► dikirim ke server saat login
                  │                                              (server simpan Argon2id(Auth Key))
                  ▼
   XChaCha20-Poly1305 membungkus ──► Vault Key (32 byte acak)
                                          │
                                          ▼
                     XChaCha20-Poly1305 setiap entri vault

Recovery Key (32 byte acak, ditampilkan sekali) ─► HKDF info="zp1/recovery-wrap" ─► membungkus Vault Key (salinan kedua)
                                                 └─► HKDF info="zp1/recovery-auth" ─► Recovery Auth Key (server simpan Argon2id-nya)
```

**Kenapa ada Vault Key terpisah?** Supaya ganti master password cukup membungkus ulang satu kunci, bukan mengenkripsi ulang seluruh vault. Recovery Key juga cukup membungkus kunci yang sama.

## Parameter Argon2id

| Parameter | Nilai awal ZP1 | Catatan |
|-----------|----------------|---------|
| Memori (m) | 128 MiB | Dikalibrasi di M1 agar unlock di ponsel < 3 detik |
| Iterasi (t) | 3 | |
| Paralelisme (p) | 1 | WebAssembly berjalan satu thread |
| Panjang output | 32 byte | |
| Salt | 16 byte acak, dibuat saat setup | Disimpan di server, dikirim lewat `/api/prelogin` |

Parameter disimpan bersama akun. Jika default dinaikkan di versi berikutnya, kunci diturunkan ulang otomatis saat unlock berikutnya.

## Format ciphertext

Setiap blob terenkripsi disimpan sebagai:

```
byte 0      : versi format (0x01 = ZP1)
byte 1..24  : nonce (24 byte acak)
byte 25..   : ciphertext + tag Poly1305 (16 byte)
```

**AAD (additional authenticated data)** mengikat blob ke konteksnya, sehingga blob tidak bisa ditukar antar entri:

| Blob | AAD |
|------|-----|
| Vault Key dibungkus master password | `"zp1/vk/master"` |
| Vault Key dibungkus Recovery Key | `"zp1/vk/recovery"` |
| Entri vault | `"zp1/item/" + item_id (UUID)` |
| Rahasia TOTP akun (2FA login) | dienkripsi server dengan kunci lokal server, lihat ARCHITECTURE |

Isi entri sebelum dienkripsi adalah JSON: `{ "type": "login", "name", "username", "password", "urls": [], "notes", "totp", "fields": [], "favorite", "created", "modified", "password_changed" }`. Seluruh JSON dienkripsi, termasuk nama dan URL. Sebelum dienkripsi, JSON diberi padding spasi sampai kelipatan 256 byte supaya ukuran ciphertext tidak membocorkan panjang password.

**Ekspor `.zpx`:** isi vault (JSON `{ "format": "zeropass-export", "version": 1, "exported_at", "items": [...] }`) dienkripsi dengan *password ekspor* terpisah, bukan Vault Key, supaya berkas bisa dibuka tanpa server. Susunan berkas:

```
byte 0..3   : "ZPX1"
byte 4..15  : m_kib, t, p Argon2id (u32 little-endian)
byte 16..31 : salt (16 byte acak)
byte 32..   : blob ZP1, kunci = Argon2id(password ekspor, salt), AAD = "zp1/export" + 32 byte header
```

Header ikut di AAD, jadi parameter KDF tidak bisa diubah tanpa terdeteksi. Parameter dibatasi sama seperti master password.

**TOTP entri:** kode 2FA untuk akun di dalam vault dihitung di browser (`zp-crypto/src/totp.rs` lewat WASM), dari secret Base32 atau URI `otpauth://` (SHA-1/256/512, 6–8 digit, periode 15–120 detik). Rahasianya tidak pernah keluar dari entri terenkripsi.

**Validasi parameter KDF di klien:** browser menolak parameter dari server di bawah 64 MiB / 2 iterasi atau di atas 1 GiB / 20 iterasi. Server yang disusupi tidak bisa diam-diam melemahkan Argon2id.

**Normalisasi:** master password dinormalkan ke Unicode NFKC sebelum Argon2id, supaya ketikan dari ponsel dan laptop menghasilkan kunci yang sama.

## Alur utama

**Setup (pertama kali)**
1. Browser membuat salt, Vault Key, dan Recovery Key secara acak.
2. Browser menurunkan Master Key → KEK dan Auth Key.
3. Browser mengirim: salt, parameter KDF, Vault Key terbungkus (dua salinan), dan Auth Key.
4. Server menyimpan semuanya, Auth Key disimpan sebagai hash Argon2id.
5. Recovery Key ditampilkan sekali: 32 byte acak + 2 byte checksum SHA-256, dikodekan Base32 menjadi 11 grup 5 karakter (`ABCDE-FGHIJ-…`). Checksum mendeteksi salah ketik. Pengguna wajib mengetik ulang sebagian untuk konfirmasi.

**Login dan unlock**
1. `GET /api/prelogin` → salt dan parameter KDF.
2. Browser menurunkan Master Key → KEK dan Auth Key.
3. `POST /api/login` dengan Auth Key (+ kode TOTP bila aktif) → cookie sesi.
4. `GET /api/vault` → Vault Key terbungkus dan semua entri terenkripsi.
5. Browser membuka Vault Key dengan KEK, lalu mendekripsi entri di memori WASM.

**Ganti master password:** turunkan Master Key baru, bungkus ulang Vault Key, kirim Auth Key lama + baru. Semua sesi lain dicabut.

**Pemulihan:** `GET /api/recovery` memberi Vault Key terbungkus Recovery Key (aman dibuka publik). Browser membukanya dengan Recovery Key, menetapkan master password baru, lalu mengirim Recovery Auth Key sebagai bukti ke `POST /api/recovery`. Server mencabut semua sesi dan mematikan 2FA.

## Post-quantum

| Lapisan | Jenis kripto | Status kuantum |
|---------|--------------|----------------|
| Isi vault, Vault Key, backup | Simetris 256-bit (XChaCha20-Poly1305) | **Aman.** Grover hanya menurunkan ke ~128-bit efektif. |
| Argon2id | Fungsi hash memori-keras | Aman (serangan kuantum tidak efektif untuk fungsi seperti ini). |
| Tanda tangan rilis | **Hybrid Ed25519 + ML-DSA-65** | **Aman.** Rilis hanya diterima jika kedua tanda tangan valid. |
| Terowongan Tailscale (WireGuard) | Curve25519 | Belum PQ. Isi lalu lintas tetap hanya ciphertext vault. |
| HTTPS dari `tailscale serve` | TLS 1.3 | Hybrid X25519MLKEM768 tergantung versi Tailscale; diperiksa di M4. |

Kesimpulan: walaupun lalu lintas jaringan direkam dan suatu saat dipecahkan, penyerang hanya mendapat ciphertext vault dan Auth Key. Auth Key tidak bisa membuka vault, dan sesi serta rate limit membatasi penggunaannya. Karena itu ZeroPass tidak memakai ML-KEM di v1.0. ML-KEM-768 hybrid baru relevan jika nanti ada fitur berbagi password atau pendaftaran perangkat.

## Pemilihan library PQC

Pilihan ML-DSA di Rust (dicek Desember 2026):
- [`ml-dsa`](https://docs.rs/crate/ml-dsa/latest) (RustCrypto, murni Rust, mudah di-compile ke WASM, belum diaudit pihak ketiga).
- [`fips204`](https://docs.rs/crate/fips204/latest) (murni Rust).
- `aws-lc-rs` (berbasis AWS-LC yang tervalidasi FIPS; build lebih berat di Windows).

Karena verifikasi rilis berjalan di `zeropass.exe` (native, bukan browser), pilihan utama adalah `aws-lc-rs` jika build-nya stabil di Windows, dengan `ml-dsa` sebagai cadangan. Ed25519 tetap menjadi lapisan kedua sehingga bug di satu library tidak cukup untuk meloloskan rilis palsu.
