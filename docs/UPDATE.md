# Sistem Rilis dan Update

## Ringkasan

```
Laptop pemilik                    GitHub (repo private)        Optiplex
──────────────                    ─────────────────────        ────────
release.ps1                                                    zeropass.exe (akun zeropass)
 ├─ build.ps1 (semua test)                                      ├─ cek rilis tiap 6 jam / "Cek sekarang"
 ├─ zp-release package                                          ├─ tombol Update + master password
 │   ├─ zip (zeropass.exe + updater)                            ├─ unduh + verifikasi + backup DB
 │   ├─ manifest.json                                           └─ taruh di ProgramData\ZeroPass\update\
 │   └─ manifest.sig (Ed25519 + ML-DSA-65)                     
 └─ commit, tag, push ──────────────► Release vX.Y.Z ───────►  ZeroPass Updater (SYSTEM, tiap menit)
                                                                 ├─ verifikasi ULANG dengan kuncinya sendiri
                                                                 ├─ stop → ganti exe → start
                                                                 ├─ health check versi baru (90 dtk)
                                                                 └─ gagal? exe lama + database dipulihkan
```

GitHub Actions **hanya menjalankan test**. Build rilis dan tanda tangan dilakukan di laptop, sehingga kunci privat tidak pernah ada di GitHub. Akun GitHub yang dibobol tidak cukup untuk mendorong update jahat: tanpa kunci privat, rilis palsu ditolak.

## Kunci tanda tangan

- Dibuat **sekali** dengan `scripts\release.ps1 -Keygen` (memanggil `zp-release keygen`).
- Kunci privat: dua seed 32 byte (Ed25519 dan ML-DSA-65), dienkripsi passphrase (Argon2id 256 MiB, t=4 + XChaCha20-Poly1305) di `%USERPROFILE%\.zeropass-release\release.zpkey`. **Wajib dicadangkan offline** bersama passphrase-nya. Jika hilang, update in-app tidak bisa lagi dibuat; perlu instalasi manual dengan kunci baru.
- Kunci publik ditulis ke `crates/zp-release/release.pub` (di-commit) dan **ditanam** ke `zeropass.exe` dan `zeropass-updater.exe` saat build. Selama file itu kosong, update in-app mati.
- `key_id` = 8 byte pertama SHA-256 dari kedua kunci publik (16 hex), ditampilkan di Pengaturan.
- Rotasi kunci (belum diimplementasikan): rilis terakhir dengan kunci lama membawa `release.pub` baru.

## Isi rilis

| File | Fungsi |
|------|--------|
| `zeropass-X.Y.Z-windows-x64.zip` | tepat dua file: `zeropass.exe` dan `zeropass-updater.exe` |
| `manifest.json` | `product`, `version`, `released_at`, `zip`, `sha256`, `size`, `min_version`, `notes` |
| `manifest.sig` | JSON `{ key_id, ed25519, ml_dsa_65 }` atas byte `manifest.json` persis |

Tanda tangan memakai konteks `zeropass-release-v1`: ML-DSA-65 lewat parameter konteks FIPS 204, Ed25519 atas `konteks || 0x00 || manifest` (diverifikasi `verify_strict`). **Keduanya** harus valid. Kode: `crates/zp-release/src/lib.rs`.

## Membuat rilis

```powershell
cd D:\Development\zeropass
powershell -ExecutionPolicy Bypass -File .\scripts\release.ps1 -Version 0.2.1
```

1. Cek: branch `main`, tidak ada perubahan belum di-commit, tag belum ada, kunci ada.
2. Mengubah `version` di `Cargo.toml` (workspace).
3. `build.ps1`: semua test + build `zeropass.exe` dan `zeropass-updater.exe`.
4. Notepad terbuka untuk catatan rilis (baris pertama = ringkasan di banner).
5. `zp-release package`: zip + manifest + tanda tangan (minta passphrase), lalu diverifikasi ulang.
6. Commit "Rilis vX.Y.Z", tag `vX.Y.Z`, push.
7. GitHub Release lewat `gh` (GitHub CLI) jika terpasang; jika tidak, browser dibuka ke halaman rilis baru dan file yang harus diunggah ditampilkan. Hasil ada di `dist\release-X.Y.Z\`.

`-MinVersion A.B.C` membuat versi lebih lama dari A.B.C menolak update langsung (wajib versi perantara). `-NoPublish` untuk uji lokal.

## Alur tombol Update

1. `zeropass.exe` mengecek `GET /repos/<repo>/releases/latest` memakai **token fine-grained read-only** (hanya repo ZeroPass, izin *Contents: Read*). Token diisi di Pengaturan → Tentang → Token GitHub dan disimpan terenkripsi DPAPI (`github-token.dpapi`). Repo diatur di `config.toml` bagian `[update]`.
2. `manifest.json` + `manifest.sig` diunduh dan diverifikasi. Banner "Update tersedia" hanya muncul jika tanda tangan valid **dan** versinya lebih baru.
3. Pemilik menekan **Update sekarang** dan memasukkan master password (Auth Key diverifikasi ulang server, ikut aturan penguncian).
4. Server mengunduh ulang manifest (tidak memakai cache), memverifikasi lagi, mengunduh zip, mencocokkan ukuran + SHA-256, membuat backup `zeropass-…-pre-update-<versi lama>.db`, lalu menulis ke `ProgramData\ZeroPass\update\`: zip, manifest, tanda tangan, dan terakhir `request.json` (atomik).
5. Vault di browser dikunci dan halaman `/updating` memantau `/api/health`.
6. Dalam ≤ 1 menit task **ZeroPass Updater** (SYSTEM) berjalan:
   1. menolak folder/file yang berupa symlink/junction;
   2. memverifikasi ulang tanda tangan dengan **kunci yang tertanam di updater**, versi = permintaan, lebih baru dari exe terpasang (anti-downgrade), `min_version`, SHA-256;
   3. mengekstrak tepat dua exe (harus diawali `MZ`) ke `ProgramData\ZeroPass\updater\new\`, dan exe baru harus melaporkan versi yang sama dengan manifest;
   4. menghentikan task `ZeroPass`, memindah exe lama ke `previous\`, memasang exe baru;
   5. menyalakan task dan menunggu `/api/health` melaporkan versi baru (maks. 90 detik);
   6. berhasil: updater mengganti dirinya sendiri; gagal: exe lama dikembalikan, database dipulihkan dari backup pra-update (`zeropass.exe restore`), server dinyalakan lagi.
7. Status ditulis ke `ProgramData\ZeroPass\updater\status.json` (+ `updater.log`). Folder itu hanya bisa ditulis SYSTEM/Administrators; server hanya membaca. Pengaturan menampilkan hasilnya.
8. Migrasi database berjalan otomatis saat versi baru pertama kali start (dengan backup pra-migrasi).

Mengapa server tidak mengganti exe-nya sendiri: akun `zeropass` sengaja tidak bisa menulis ke `Program Files`. Mengapa updater tidak mempercayai server: jika proses server disusupi, ia hanya bisa meminta pemasangan rilis **asli bertanda tangan** yang lebih baru, tidak lebih.

## Update manual (cadangan)

Jika aplikasi tidak bisa start atau tidak bisa menghubungi GitHub, salin folder `dist\release-X.Y.Z` ke Optiplex lalu (PowerShell Administrator):

```powershell
powershell -ExecutionPolicy Bypass -File "C:\Program Files\ZeroPass\update.ps1" -Release C:\Users\<nama>\Downloads\release-X.Y.Z
```

Pemeriksaan dan rollback-nya sama dengan tombol Update.

## Rollback manual

```powershell
powershell -ExecutionPolicy Bypass -File "C:\Program Files\ZeroPass\update.ps1" -Rollback
```

Mengembalikan exe dari `previous\` dan database dari backup pra-update terakhir.

## Penomoran versi

Semantic Versioning `MAJOR.MINOR.PATCH` (tanpa akhiran pre-release). Rilis pertama yang dipakai nyata adalah `1.0.0`; versi `0.x` untuk uji internal sebelum M6.
