# Deployment di Windows (Dell Optiplex)

> Skrip yang disebut di sini dibuat di milestone M4. Dokumen ini menjelaskan rancangannya.

## Prasyarat

| Mesin | Perlu |
|-------|-------|
| Optiplex | Windows 10/11, **Tailscale** (login ke tailnet), PowerShell 5.1+ |
| Laptop (development & rilis) | Rust (`rustup`), Node.js LTS, Git, Tailscale, akses ke repo GitHub private |

Di tailnet: aktifkan **MagicDNS** dan **HTTPS Certificates** di admin console Tailscale (DNS → HTTPS Certificates).

## Lokasi file

| Path | Isi |
|------|-----|
| `C:\Program Files\ZeroPass\zeropass.exe` | Versi aktif |
| `C:\Program Files\ZeroPass\zeropass-updater.exe` | Updater |
| `C:\Program Files\ZeroPass\previous\` | Versi sebelumnya untuk rollback |
| `C:\ProgramData\ZeroPass\zeropass.db` | Database vault (terenkripsi) |
| `C:\ProgramData\ZeroPass\config.toml` | Konfigurasi |
| `C:\ProgramData\ZeroPass\backups\` | Backup harian, disimpan 30 hari |
| `C:\ProgramData\ZeroPass\logs\` | Log aplikasi (rotasi harian) |

## Instalasi (`install.ps1`, dijalankan sebagai Administrator)

1. Membuat akun lokal khusus `zeropass` (tanpa hak admin) dan memberinya izin tulis hanya ke folder di atas.
2. Menyalin exe dan membuat `config.toml` dengan nama host tailnet Optiplex.
3. Mendaftarkan Task Scheduler:
   - Nama: `ZeroPass`
   - Trigger: **At startup** (+ jeda 30 detik agar Tailscale siap)
   - Jalankan sebagai `zeropass`, "Run whether user is logged on or not"
   - Jika gagal: restart setiap 1 menit, maksimal 3 kali
4. Mendaftarkan task kedua `ZeroPass Backup` (harian jam 03.00).
5. Menjalankan `tailscale serve --bg --https=443 http://127.0.0.1:8743`.
6. Membuka `https://<nama-optiplex>.<tailnet>.ts.net/api/health` untuk memastikan berjalan.

Tidak ada aturan firewall yang dibuka, karena server hanya mendengarkan di `127.0.0.1`. Perangkat lain, termasuk yang ada di LAN rumah, mengakses lewat Tailscale.

## Akses dari perangkat

1. Pasang Tailscale di laptop/ponsel dan login ke tailnet yang sama.
2. Buka `https://<nama-optiplex>.<tailnet>.ts.net`.
3. (Opsional) Gunakan **Tailscale ACL** agar hanya perangkat tertentu yang boleh mengakses port 443 Optiplex.

## Backup dan restore

- Backup harian memakai SQLite `VACUUM INTO` sehingga aman saat aplikasi berjalan. Isinya tetap terenkripsi.
- Sebelum setiap update, backup tambahan dibuat otomatis.
- **Disarankan:** salin folder `backups\` secara berkala ke tempat kedua (flashdisk/cloud). Aman karena isinya ciphertext.
- Restore: `restore.ps1 -File <backup>` menghentikan task, mengganti DB, lalu menyalakan lagi.

## Pemecahan masalah

| Gejala | Periksa |
|--------|---------|
| Halaman tidak terbuka | `tailscale status`, `tailscale serve status`, Task Scheduler → riwayat task `ZeroPass` |
| "Host tidak diizinkan" | Nama di `allowed_hosts` di `config.toml` harus sama persis dengan alamat yang dibuka |
| Login selalu gagal | Lihat `/api/audit` atau `logs\`; tunggu jika terkena penguncian bertahap |
