# Deployment di Windows (Dell Optiplex)

Semua langkah memakai skrip di folder `scripts/`. Ringkasnya: **build di laptop → salin folder → `install.ps1` di Optiplex.**

## Prasyarat

| Mesin | Perlu |
|-------|-------|
| Optiplex | Windows 10/11, **Tailscale** (login ke tailnet), PowerShell 5.1 (bawaan Windows) |
| Laptop (development & build) | Rust (`rustup`, toolchain MSVC), Node.js LTS, Git, akses ke repo GitHub private |

Di admin console Tailscale (DNS): aktifkan **MagicDNS** dan **HTTPS Certificates**. Tanpa keduanya `tailscale serve` tidak bisa memberi alamat `https://<nama>.<tailnet>.ts.net`.

## 1. Build paket di laptop

Dari root repo (PowerShell biasa, bukan Administrator):

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\build.ps1
```

Skrip ini menjalankan `npm ci`, build UI, test, lalu `cargo build --release`. UI ikut **tertanam di dalam `zeropass.exe`**, jadi tidak ada folder web terpisah. Hasilnya:

```
dist\ZeroPass-<versi>\
  zeropass.exe        (± 9 MB, satu-satunya program)
  install.ps1
  restore.ps1
  uninstall.ps1
  SHA256SUMS.txt
```

Salin folder itu ke Optiplex (flashdisk, Taildrop `tailscale file cp`, atau folder berbagi).

## 2. Pasang di Optiplex

Buka **PowerShell sebagai Administrator**, masuk ke folder tadi, lalu:

```powershell
powershell -ExecutionPolicy Bypass -File .\install.ps1
```

Yang dilakukan `install.ps1` (aman dijalankan ulang untuk upgrade):

1. Memeriksa Tailscale dan membaca nama host tailnet Optiplex (mis. `optiplex.tail1234.ts.net`).
2. Membuat akun Windows lokal **`zeropass`**: bukan admin, disembunyikan dari layar login, dilarang login interaktif/RDP, hanya boleh berjalan sebagai *batch job*. Password-nya acak (dibuat ulang setiap `install.ps1` dijalankan) dan hanya disimpan oleh Task Scheduler, terenkripsi oleh Windows. Mode S4U (tanpa password) tidak bisa dipakai karena Windows menolak ("Access is denied") bila admin mendaftarkan task S4U untuk akun lain.
3. Menyalin `zeropass.exe` ke `C:\Program Files\ZeroPass\` (versi lama disimpan di `previous\`).
4. Membuat `C:\ProgramData\ZeroPass\` dengan izin hanya untuk Administrators, SYSTEM, dan akun `zeropass`.
5. Membuat `config.toml` jika belum ada (tidak menimpa config yang sudah ada).
6. Mendaftarkan Task Scheduler **`ZeroPass`**: mulai saat startup (+30 detik menunggu Tailscale), tanpa batas waktu, restart otomatis maksimal 3× tiap 1 menit jika berhenti karena error.
7. Menjalankan `tailscale serve --bg --yes --https=443 http://127.0.0.1:8743` (tersimpan oleh Tailscale, tetap aktif setelah reboot).
8. Memeriksa `http://127.0.0.1:8743/api/health`, `https://<host>/api/health`, dan pengecekan Host/Origin lewat `tailscale serve` (POST tanpa sesi harus dijawab 401, bukan 403).
9. Menampilkan **token setup**. Buka `https://<host>` dari perangkat mana pun di tailnet, lalu buat akun.

Tidak ada aturan firewall yang dibuka: server hanya mendengarkan di `127.0.0.1`. Perangkat lain, termasuk yang ada di LAN rumah, masuk lewat Tailscale.

## Lokasi file

| Path | Isi |
|------|-----|
| `C:\Program Files\ZeroPass\zeropass.exe` | Program (server + UI) |
| `C:\Program Files\ZeroPass\previous\zeropass.exe` | Versi sebelumnya (untuk kembali manual) |
| `C:\Program Files\ZeroPass\restore.ps1`, `uninstall.ps1` | Skrip perawatan |
| `C:\ProgramData\ZeroPass\config.toml` | Konfigurasi |
| `C:\ProgramData\ZeroPass\zeropass.db` (+ `-wal`, `-shm`) | Database vault (isi terenkripsi) |
| `C:\ProgramData\ZeroPass\server.key` | Kunci lokal server (mengenkripsi rahasia 2FA login), dilindungi **DPAPI** |
| `C:\ProgramData\ZeroPass\backups\` | Backup otomatis harian + manual |
| `C:\ProgramData\ZeroPass\logs\` | Log harian `zeropass.YYYY-MM-DD.log`, disimpan 14 hari |

`server.key` dilindungi DPAPI cakupan mesin: salinannya tidak bisa dibuka di komputer lain. Ini hanya melindungi 2FA login; isi vault tetap dilindungi master password.

## Akses dari perangkat

1. Pasang Tailscale di laptop/ponsel dan login ke tailnet yang sama.
2. Buka `https://<nama-optiplex>.<tailnet>.ts.net` (bisa disimpan ke layar utama ponsel).
3. (Opsional) Pakai **Tailscale ACL** supaya hanya perangkat tertentu yang boleh mengakses port 443 Optiplex.

## Backup

- `zeropass.exe` membuat **backup otomatis** saat start dan setiap kali backup otomatis terakhir berumur lebih dari 24 jam (dicek tiap jam). Tidak perlu task kedua.
- Tombol **Backup sekarang** di halaman *Backup & ekspor* membuat backup manual (maksimal 1 per menit).
- Setiap backup dibuat dengan `VACUUM INTO` lalu **diverifikasi** (dibuka ulang, `PRAGMA quick_check`). Backup yang gagal verifikasi dihapus dan dicatat di log.
- Disimpan `backup_retention_days` hari (default 30); 7 backup terbaru selalu disimpan.
- Sebelum migrasi database dan sebelum restore, backup tambahan dibuat otomatis.
- Nama file: `zeropass-YYYYMMDD-HHMMSS-<jenis>.db` (waktu UTC).
- **Disarankan:** salin folder `backups\` berkala ke tempat kedua (flashdisk/cloud), atau atur `backup_dir` di `config.toml` ke disk lain. Aman karena isinya ciphertext.

Dari baris perintah (Administrator):

```powershell
& "C:\Program Files\ZeroPass\zeropass.exe" --config C:\ProgramData\ZeroPass\config.toml backups   # daftar
& "C:\Program Files\ZeroPass\zeropass.exe" --config C:\ProgramData\ZeroPass\config.toml backup    # buat sekarang
```

## Restore

Hanya dari Optiplex, sengaja tidak bisa dari browser:

```powershell
powershell -ExecutionPolicy Bypass -File "C:\Program Files\ZeroPass\restore.ps1"
```

Skrip menampilkan daftar backup, minta konfirmasi (ketik `PULIHKAN`), menghentikan task, lalu `zeropass.exe restore <file>`:

1. memverifikasi file backup,
2. menyimpan database sekarang sebagai backup `pre-restore` (restore bisa dibatalkan dengan me-restore file itu),
3. mengganti database dan menjalankan migrasi jika backup dari versi lama,
4. menyalakan task lagi dan memeriksa server.

`zeropass.exe restore` menolak berjalan jika server masih aktif (port dipakai). Setelah restore, buka vault dengan master password yang berlaku **saat backup itu dibuat**.

**Pindah ke komputer baru** (Optiplex rusak): pasang ZeroPass di komputer baru, salin file backup ke `C:\ProgramData\ZeroPass\backups\`, lalu jalankan `restore.ps1`. Karena `server.key` terikat ke komputer lama, 2FA login tidak bisa dipakai: di layar unlock pilih *Pakai Recovery Key*, lalu aktifkan 2FA lagi.

## Update

Mulai versi 0.2.0 (M5), update dipasang lewat tombol **Update** di Pengaturan. Penjelasan lengkap: [UPDATE.md](UPDATE.md).

Persiapan sekali saja setelah `install.ps1` versi M5:

1. Di GitHub: Settings → Developer settings → Personal access tokens → **Fine-grained tokens** → Generate new token. Repository access: *Only select repositories* → `zeropass`. Permissions → Repository → **Contents: Read-only**. Pilih masa berlaku (mis. 1 tahun).
2. Di ZeroPass: Pengaturan → Tentang → Token GitHub → **Isi token**. Token disimpan terenkripsi DPAPI di Optiplex.
3. Klik **Cek sekarang**. Selanjutnya ZeroPass mengecek sendiri setiap 6 jam.

`install.ps1` mendaftarkan task kedua, **ZeroPass Updater** (akun SYSTEM, tiap menit). Task ini langsung selesai jika tidak ada permintaan update, dan hanya memasang rilis yang tanda tangannya valid.

Cadangan tanpa tombol: `update.ps1 -Release <folder>` dan `update.ps1 -Rollback` (lihat UPDATE.md). Menjalankan `install.ps1` dari paket baru juga tetap bisa: data dan config tidak disentuh; exe lama disimpan di `previous\`; migrasi database berjalan otomatis (dengan backup pra-migrasi).

## Uninstall

```powershell
powershell -ExecutionPolicy Bypass -File "C:\Program Files\ZeroPass\uninstall.ps1"             # data tetap disimpan
powershell -ExecutionPolicy Bypass -File "C:\Program Files\ZeroPass\uninstall.ps1" -RemoveData # hapus semua (ketik HAPUS)
```

## Pemecahan masalah

| Gejala | Periksa |
|--------|---------|
| Halaman tidak terbuka | `tailscale status`, `tailscale serve status`, Task Scheduler → task `ZeroPass` → History, log di `C:\ProgramData\ZeroPass\logs\` |
| Task berhenti dengan `0x80070569` | Akun `zeropass` tidak punya hak *Log on as a batch job*. Jalankan `install.ps1` lagi. |
| "Host tidak diizinkan" / 403 | Nama di `allowed_hosts` di `config.toml` harus sama persis dengan alamat yang dibuka. Setelah mengubah config: `Stop-ScheduledTask ZeroPass; Start-ScheduledTask ZeroPass` |
| `server.key rusak atau dibuat di komputer lain` | File `server.key` disalin dari komputer lain. Hapus file itu (server membuat yang baru). Jika 2FA login aktif, buka vault lewat **Recovery Key** (ini mematikan 2FA), lalu aktifkan 2FA lagi. Isi vault tidak terpengaruh. |
| Unlock: `2FA tidak bisa diperiksa di komputer ini` | Database dipulihkan di komputer lain (atau `server.key` diganti), jadi rahasia 2FA tidak bisa dibuka. Pilih **Pakai Recovery Key** di layar unlock, lalu aktifkan 2FA lagi. |
| Login selalu gagal | Lihat Pengaturan → Log keamanan; tunggu jika terkena penguncian bertahap |
| UI kosong: "UI ZeroPass tidak ada di build ini" | Exe dibangun tanpa `web\build`. Pakai `build.ps1`. |
| Update: "token GitHub ditolak" / "rilis tidak ditemukan" | Token kedaluwarsa atau tidak punya izin *Contents: Read* untuk repo ini; buat token baru dan isi lagi di Pengaturan |
| Update tertahan "Mengganti program dan restart" | Task Scheduler → `ZeroPass Updater` → History; log di `C:\ProgramData\ZeroPass\updater\updater.log`. Jalankan `install.ps1` lagi jika task tidak ada. |
| Update gagal dan versi lama dipulihkan | Pesan ada di Pengaturan → Tentang dan di `updater.log`. Data aman (backup `pre-update-…` di folder backups). |
