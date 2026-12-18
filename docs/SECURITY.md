# Model Keamanan ZeroPass

## Apa yang dilindungi

| Aset | Contoh | Perlindungan utama |
|------|--------|--------------------|
| Isi vault | Username, password, URL, catatan, kode TOTP | Dienkripsi di browser dengan Vault Key (256-bit) |
| Master password | Hanya ada di kepala pemilik | Tidak pernah dikirim, tidak pernah disimpan |
| Vault Key | Kunci yang mengenkripsi semua entri | Hanya tersimpan dalam bentuk terbungkus (wrapped) |
| Recovery Key | Cadangan untuk membuka vault | Ditampilkan sekali, disimpan pemilik di kertas/tempat aman |
| Kunci tanda tangan rilis | Untuk memvalidasi update | Hanya ada di laptop pemilik |

## Prinsip zero-knowledge

Server (dan siapa pun yang mencuri file database atau Optiplex) **tidak bisa** membaca isi vault, karena:
1. Master password diubah menjadi kunci di browser dengan Argon2id.
2. Yang dikirim ke server hanya **Auth Key**, turunan terpisah yang tidak bisa dipakai untuk mendekripsi.
3. Semua entri dienkripsi sebelum meninggalkan browser, termasuk nama dan URL entri.
4. Pencarian dilakukan di browser setelah vault dibuka.

## Penyerang yang dipertimbangkan

| Penyerang | Bisa melakukan | Hasil yang diharapkan |
|-----------|----------------|-----------------------|
| Pencuri file database / backup | Membaca seluruh SQLite | Hanya ciphertext. Harus brute force master password melalui Argon2id (mahal). Rahasia 2FA login terenkripsi dengan `server.key` yang terikat DPAPI ke Optiplex. |
| Program lain / pengguna lain di Optiplex | Membaca folder data | Folder `C:\ProgramData\ZeroPass` hanya bisa dibaca Administrators, SYSTEM, dan akun `zeropass` (tanpa hak admin, tanpa login interaktif). |
| Orang di jaringan yang sama (Wi-Fi kafe, LAN) | Menyadap lalu lintas | Tidak bisa: server tidak terbuka ke LAN, hanya lewat Tailscale (WireGuard) + HTTPS. |
| Orang di internet | Memindai port | Tidak ada port terbuka. Server hanya di `127.0.0.1`. |
| Perangkat lain di tailnet yang disusupi | Mengakses halaman login | Dihadang master password, rate limit, dan TOTP opsional. |
| Orang di tailnet yang lebih dulu membuka ZeroPass baru | "Merebut" setup pertama | Ditolak: setup wajib token sekali pakai dari `setup-token.txt` di Optiplex. |
| Pembobol akun GitHub | Mengunggah rilis palsu | Ditolak: rilis wajib tanda tangan Ed25519 **dan** ML-DSA-65 dari kunci yang hanya ada di laptop. Versi lama (downgrade) juga ditolak. |
| Proses server yang disusupi | Meminta updater (SYSTEM) memasang sesuatu | Updater memverifikasi ulang dengan kuncinya sendiri, menolak symlink/junction, hanya membaca `config.toml` yang tidak bisa diubah akun `zeropass`, dan menulis status di folder yang tidak bisa ditulis server. Paling jauh: memasang rilis **asli** yang lebih baru. |
| Penyerang yang mengambil alih repo GitHub | Mengunggah rilis palsu | Ditolak: tanda tangan tidak cocok dengan kunci publik yang tertanam di exe. |
| Penyerang "rekam sekarang, dekripsi nanti" dengan komputer kuantum | Menyimpan lalu lintas jaringan | Data vault memakai kripto simetris 256-bit (tahan kuantum). Lihat [CRYPTO.md](CRYPTO.md#post-quantum). |

## Di luar perlindungan (batasan yang harus diketahui)

- **Perangkat klien yang terinfeksi malware/keylogger** saat vault dibuka. Tidak ada password manager yang bisa melindungi dari ini.
- **Server yang disusupi lalu menyajikan JavaScript jahat.** Ini kelemahan semua password manager berbasis web. Dikurangi dengan: exe bertanda tangan, UI tertanam di dalam exe (tidak bisa diubah tanpa mengganti exe), dan akses admin Optiplex yang dijaga.
- **Lupa master password dan kehilangan Recovery Key.** Data tidak bisa dipulihkan oleh siapa pun. Ini konsekuensi zero-knowledge.
- **Master password lemah.** Argon2id memperlambat, tetapi tidak menyelamatkan password seperti `password123`. UI menolak master password yang terlalu lemah.

## Aturan keamanan untuk kode (checklist review M6)

Direview 18 Des 2026 (M6). Semua butir terpenuhi; catatan temuan ada di bawah checklist.

**Kripto**
- [x] Tidak ada implementasi kripto buatan sendiri; hanya crate yang sudah teraudit/dipakai luas.
- [x] Setiap nonce dibuat acak 192-bit dari CSPRNG; tidak pernah dipakai ulang.
- [x] AAD selalu mengikat ciphertext ke ID entri dan versi format.
- [x] Kunci di memori dibungkus tipe yang di-`zeroize` saat di-drop.
- [x] Perbandingan nilai rahasia memakai waktu konstan.

**Server**
- [x] Bind hanya `127.0.0.1`; menolak header `Host` selain nama tailnet yang dikonfigurasi (mencegah DNS rebinding).
- [x] Cookie sesi `HttpOnly; Secure; SameSite=Strict`; token acak 256-bit, disimpan di DB sebagai hash.
- [x] Rate limit login dan penguncian bertahap; semua percobaan dicatat di log audit.
- [x] Request yang mengubah data ditolak bila `Origin` dari host lain atau `Sec-Fetch-Site` bukan `same-origin`/`none` (cookie juga `SameSite=Strict`).
- [x] CSP: `default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; object-src 'none'; frame-ancestors 'none'; base-uri 'none'`.
- [x] Tidak ada log yang memuat Auth Key, token, atau ciphertext.
- [x] Batas ukuran body request.

**Browser**
- [x] Tidak ada kunci atau plaintext di `localStorage`, `sessionStorage`, IndexedDB, atau URL.
- [x] Tidak ada script, font, atau analitik dari pihak ketiga.
- [x] Auto-lock menghapus kunci dari memori WASM.
- [x] Clipboard dibersihkan otomatis.

**Rantai pasok**
- [x] `Cargo.lock` dan `package-lock.json` di-commit; `cargo deny` dan `npm audit` di CI.
- [x] Rilis hanya dari laptop pemilik, ditandatangani hybrid Ed25519 + ML-DSA-65.

**Catatan review M6**
- Ditambahkan: cek `Sec-Fetch-Site` sebagai lapis anti-CSRF kedua.
- Ditambahkan: jika 2FA tidak bisa diperiksa karena `server.key` berbeda (restore di komputer baru), server menjawab `totp_unavailable` dan UI mengarahkan ke Recovery Key (sebelumnya error internal).
- Fuzzing (`fuzz/`): blob ZP1, entri vault, Recovery Key/TOTP, manifest + tanda tangan rilis, zip rilis di updater, `config.toml`, dan request HTTP acak ke semua endpoint. Tidak ada crash atau jawaban 5xx.
- Diterima (risiko kecil): file `.zpx` boleh meminta Argon2id sampai batas maksimum (1 GiB) sehingga impor file jahat bisa lambat; pengguna sendiri yang memilih filenya.

## Melaporkan masalah

Repo bersifat private. Catat temuan keamanan sebagai GitHub Issue berlabel `security`.
