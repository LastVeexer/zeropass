# Panduan Pengguna ZeroPass

Panduan ini untuk **memakai** ZeroPass sehari-hari. Cara memasang ada di [DEPLOYMENT.md](DEPLOYMENT.md), cara update ada di [UPDATE.md](UPDATE.md).

## Membuka ZeroPass

| Perangkat | Cara |
|-----------|------|
| Laptop / PC | Pastikan Tailscale aktif, lalu buka `https://desktop-6k3a4bl.tail3fb26a.ts.net` |
| iPhone / Android | Aktifkan Tailscale di aplikasinya, lalu buka alamat yang sama di Safari/Chrome |

Tips: simpan alamat itu sebagai bookmark. Di iPhone, pilih **Bagikan → Tambahkan ke Layar Utama** supaya terasa seperti aplikasi.

Jika halaman tidak terbuka: cek Tailscale aktif di perangkat itu **dan** Optiplex menyala.

## Membuka dan mengunci vault

- **Buka:** ketik master password. Jika 2FA aktif, masukkan juga kode 6 digit dari aplikasi authenticator.
- **Kunci:** tombol **Kunci** di samping, atau `Ctrl L`.
- **Kunci otomatis:** setelah tidak dipakai beberapa menit (default 5 menit), dan saat tab/aplikasi lama di latar belakang. Atur di **Pengaturan → Auto-lock & clipboard**.
- Setelah 5 kali salah, percobaan berikutnya dijeda (30 detik, lalu makin lama sampai 1 jam).

## Entri

- **Tambah:** tombol **Baru** (`Ctrl N`) di halaman Vault. Pilih jenis *Login* (username, password, URL, 2FA, kolom tambahan) atau *Catatan aman*.
- **Cari:** ketik di kotak pencarian (`/`). Pencarian terjadi di browser, server tidak tahu apa yang dicari.
- **Salin:** klik ikon salin. Clipboard dibersihkan otomatis setelah 30 detik (bisa diubah di Pengaturan).
- **Kode 2FA situs lain:** tempel rahasia TOTP atau URI `otpauth://` di kolom *2FA* saat mengedit entri; kodenya tampil dan bisa disalin.
- **Hapus:** entri masuk tempat sampah dan bisa dipulihkan selama 30 hari.

## Generator password

Menu **Generator**: password acak (panjang dan jenis karakter bisa diatur) atau *passphrase* dari daftar kata EFF (mudah diketik, tetap kuat). Saat membuat entri baru, generator juga ada di kolom password.

## Pindah dari browser atau password manager lain

1. Ekspor dari aplikasi lama ke CSV:
   - **Chrome / Edge:** Setelan → Sandi → Ekspor sandi.
   - **Bitwarden:** Alat → Ekspor brankas → format `.csv`.
2. Di ZeroPass: **Backup & ekspor → Impor → Pilih berkas**.
3. Periksa beberapa entri, lalu **hapus file CSV itu** (isinya tidak terenkripsi) dan kosongkan Recycle Bin.
4. Setelah yakin semuanya ada di ZeroPass, hapus sandi tersimpan di browser lama.

## Keamanan akun

| Pengaturan | Saran |
|------------|-------|
| **Master password** | Panjang dan unik, tidak dipakai di tempat lain. Passphrase 5–6 kata dari Generator adalah pilihan bagus. |
| **Recovery Key** | Ditampilkan sekali saat setup. Tulis di kertas, simpan di tempat aman (bukan di laptop/HP). Bisa dibuat ulang di **Pengaturan → Keamanan → Recovery Key** (yang lama otomatis tidak berlaku). |
| **Verifikasi 2 langkah (TOTP)** | Disarankan. Aktifkan di **Pengaturan → Keamanan**, pindai QR dengan aplikasi authenticator (Google Authenticator, Aegis, 2FAS, dsb.). |
| **Sesi aktif** | Periksa sesekali di **Pengaturan → Keamanan → Sesi aktif**. Keluarkan perangkat yang tidak dikenal. |
| **Log keamanan** | **Pengaturan → Aktivitas → Log keamanan** mencatat login, login gagal, perubahan akun, dan update. |

## Cadangan

ZeroPass membuat **backup otomatis harian** di Optiplex (terlihat di **Backup & ekspor**). Itu melindungi dari salah hapus atau update gagal, tetapi tidak dari Optiplex yang rusak atau hilang. Karena itu, lakukan juga:

1. **Ekspor terenkripsi** (`.zpx`) sebulan sekali: **Backup & ekspor → Ekspor**. Pilih password ekspor yang kuat dan catat.
2. Simpan file `.zpx` di tempat **terpisah** dari Optiplex (flashdisk, cloud pribadi). Isinya terenkripsi, jadi aman disimpan di cloud.
3. Simpan juga salinan Recovery Key (kertas).

Ekspor CSV (tidak terenkripsi) hanya untuk pindah ke aplikasi lain. Jangan disimpan.

## Update

Saat ada versi baru, **Pengaturan** menampilkan banner *Update tersedia* dengan catatan rilis. Klik **Update sekarang**, masukkan master password, lalu tunggu sekitar 1 menit. Database otomatis di-backup sebelum update, dan jika versi baru gagal jalan, ZeroPass kembali ke versi lama sendiri. Detail: [UPDATE.md](UPDATE.md).

## Jika terjadi masalah

| Kejadian | Yang dilakukan |
|----------|----------------|
| **Lupa master password** | Di layar unlock pilih **Pakai Recovery Key**, ketik Recovery Key, lalu buat master password baru. 2FA otomatis dimatikan; aktifkan lagi setelahnya. |
| **Lupa master password dan Recovery Key hilang** | Data **tidak bisa** dipulihkan oleh siapa pun (ini konsekuensi zero-knowledge). Satu-satunya jalan: file ekspor `.zpx` + password ekspornya. |
| **HP dengan aplikasi authenticator hilang** | Pakai Recovery Key (mematikan 2FA), lalu aktifkan 2FA lagi di HP baru. Keluarkan sesi HP lama di **Pengaturan → Keamanan → Sesi aktif**. |
| **Laptop/HP dicuri** | Dari perangkat lain: **Pengaturan → Keamanan → Sesi aktif → Keluarkan** perangkat itu, lalu ganti master password (semua sesi lain ikut dicabut). Hapus juga perangkat itu dari Tailscale admin console. |
| **Optiplex mati** | Nyalakan lagi; ZeroPass jalan sendiri saat Windows menyala (tidak perlu login). |
| **Optiplex rusak / diganti** | Pasang ZeroPass di komputer baru ([DEPLOYMENT.md](DEPLOYMENT.md)), salin file backup terbaru ke `C:\ProgramData\ZeroPass\backups\`, jalankan `restore.ps1`. Jika 2FA aktif, ZeroPass akan meminta **Recovery Key** (2FA terikat ke komputer lama). Tanpa backup: buat akun baru lalu **Impor** file `.zpx`. |
| **Update gagal** | ZeroPass otomatis kembali ke versi lama. Pesan penyebabnya tampil di Pengaturan. Cara manual: [UPDATE.md](UPDATE.md). |
| **Muncul "Host tidak diizinkan"** | Buka lewat alamat Tailscale di atas, bukan lewat IP. |

## Daftar periksa sebelum memindahkan semua password

- [ ] Recovery Key sudah dicoba sekali (layar unlock → *Pakai Recovery Key*) dan tersimpan di kertas.
- [ ] 2FA aktif dan sudah dicoba login dengan kode.
- [ ] Bisa dibuka dari laptop **dan** HP lewat Tailscale.
- [ ] Update lewat tombol sudah pernah berhasil.
- [ ] Ekspor `.zpx` pertama sudah dibuat dan disimpan di luar Optiplex.
