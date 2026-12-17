# Sistem Rilis dan Update

## Ringkasan

```
Laptop pemilik                         GitHub (repo private)          Optiplex
──────────────                         ─────────────────────          ────────
release.ps1                                                         
 ├─ test lengkap                                                    
 ├─ build zeropass.exe + updater                                    
 ├─ buat manifest.json                                              
 ├─ tanda tangan (Ed25519 + ML-DSA-65)                              
 └─ upload ──────────────────────────► Release vX.Y.Z ──────────► Cek update (6 jam sekali)
                                                                    Tombol "Update" di UI
                                                                     └─ zeropass-updater.exe
```

GitHub Actions **hanya menjalankan test**. Build rilis dan tanda tangan dilakukan di laptop, sehingga kunci privat tidak pernah ada di GitHub.

## Kunci tanda tangan

- Dibuat sekali dengan `zp-release keygen` di laptop.
- Kunci privat disimpan terenkripsi passphrase di `%USERPROFILE%\.zeropass-release\` dan **wajib dibackup** ke tempat offline.
- Kunci publik (Ed25519 + ML-DSA-65) **ditanam di dalam `zeropass.exe`** saat build.
- Rotasi kunci: rilis baru ditandatangani kunci lama dan membawa kunci publik baru.

## Isi rilis

| File | Fungsi |
|------|--------|
| `zeropass-X.Y.Z-windows-x64.zip` | `zeropass.exe` + `zeropass-updater.exe` |
| `manifest.json` | versi, tanggal, SHA-256 zip, versi minimum yang boleh update langsung, catatan rilis |
| `manifest.sig` | tanda tangan Ed25519 dan ML-DSA-65 atas `manifest.json` |

## Alur tombol Update

1. `zeropass.exe` mengecek GitHub Releases memakai **token fine-grained read-only** (hanya izin *Contents: Read* untuk repo ZeroPass). Token disimpan terenkripsi DPAPI di Optiplex, bukan login GitHub Anda.
2. UI menampilkan "Versi X.Y.Z tersedia" beserta catatan rilis.
3. Pemilik menekan **Update** dan memasukkan master password (Auth Key diverifikasi ulang).
4. Server mengunduh `manifest.json`, `manifest.sig`, dan zip, lalu memeriksa:
   - kedua tanda tangan valid terhadap kunci publik yang tertanam,
   - SHA-256 zip sama dengan manifest,
   - versi **lebih tinggi** dari versi saat ini (anti-downgrade).
5. Server menjalankan `zeropass-updater.exe` dan berhenti.
6. Updater:
   1. memverifikasi ulang tanda tangan (tidak mempercayai proses yang memanggilnya),
   2. backup database ke `backups\pre-update-<versi>.db`,
   3. memindahkan exe lama ke `previous\`, memasang exe baru,
   4. menyalakan task `ZeroPass`,
   5. menunggu `/api/health` melaporkan versi baru dalam 60 detik,
   6. jika gagal: mengembalikan exe lama dan database dari backup, lalu menyalakan lagi.
7. Migrasi database berjalan otomatis saat versi baru pertama kali start.

## Update manual (cadangan)

`update.ps1 -Zip <file>` melakukan langkah 6 yang sama tanpa melalui UI, untuk kasus aplikasi tidak bisa start.

## Rollback manual

`update.ps1 -Rollback` mengembalikan exe dari `previous\` dan database dari backup pra-update terakhir.

## Penomoran versi

Semantic Versioning: `MAJOR.MINOR.PATCH`. Rilis pertama yang dipakai nyata adalah `1.0.0`. Versi `0.x` hanya untuk uji internal sebelum M6.
