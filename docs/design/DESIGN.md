# Spesifikasi Desain UI ZeroPass v1.0

Dokumen ini adalah acuan wajib untuk antarmuka `web/` (SvelteKit) di milestone M3. Jika implementasi berbeda dari dokumen ini, perbaiki salah satunya di commit yang sama (aturan yang sama seperti docs lain).

Isi folder `docs/design/`:

| File | Isi |
|------|-----|
| `DESIGN.md` | Dokumen ini: prinsip, token, komponen, aturan per layar |
| `tokens/zeropass.css` | Sumber kebenaran token + gaya komponen dasar. Disalin ke `web/src/lib/styles/` |
| `mockups/*.html` | Mockup statis (buka di browser) |
| `snapshots/*.png` | Gambar mockup @2x |
| `tools/build.py`, `tools/render.sh` | Generator mockup dan renderer PNG (Chrome headless) |

## 1. Prinsip

1. **Tenang dan tepercaya.** Tema gelap default, satu warna aksen (mint), tanpa dekorasi berlebihan. Status keamanan selalu terlihat (auto-lock, tanda tangan update, enkripsi).
2. **Zero-knowledge terlihat di UI.** Tidak ada favicon dari internet, font dari CDN, atau analitik. Ikon entri berupa *tile* huruf berwarna. Semua aset ada di dalam exe.
3. **Rahasia disembunyikan secara default.** Password, Recovery Key, dan kunci TOTP disamarkan (`•••`) sampai pengguna menekan ikon mata. Salin ke clipboard selalu disertai toast hitung mundur.
4. **Tindakan berisiko butuh konfirmasi eksplisit.** Update, ekspor CSV, hapus permanen, Recovery Key baru, dan ganti master password meminta master password atau konfirmasi ketik.
5. **Keyboard-first di desktop, jempol-first di ponsel.**
6. **Bahasa UI: Bahasa Indonesia**, sapaan "Anda". Istilah teknis yang lazim tetap Inggris: *master password*, *Recovery Key*, *vault*, *backup*, *update*.

## 2. Token

Semua nilai ada di `tokens/zeropass.css` sebagai CSS custom properties berawalan `--zp-`. Komponen **tidak boleh** memakai warna hex langsung, kecuali warna tile entri.

### 2.1 Warna (tema gelap = default)

| Token | Gelap | Terang | Pemakaian |
|-------|-------|--------|-----------|
| `--zp-bg` | `#0A0E13` | `#F4F6F9` | Latar halaman |
| `--zp-surface-1` | `#10161E` | `#FFFFFF` | Sidebar, card, modal |
| `--zp-surface-2` | `#161E28` | `#F7F9FB` | Input, item terpilih |
| `--zp-surface-3` | `#1D2733` | `#EDF1F5` | Tombol secondary, hover, track |
| `--zp-border` | `#222D3A` | `#DDE3EA` | Garis pemisah, border card |
| `--zp-text` | `#E7EDF4` | `#0F1720` | Teks utama |
| `--zp-text-muted` | `#9BA9B9` | `#4E5D6E` | Label, teks sekunder |
| `--zp-text-subtle` | `#6A7A8D` | `#7B8898` | Hint, metadata, placeholder |
| `--zp-accent` | `#3DDC97` | `#129E66` | Tombol utama, fokus, status aman |
| `--zp-danger` | `#F2555A` | `#D93036` | Error, hapus, ekspor tak terenkripsi |
| `--zp-warning` | `#F4B740` | `#B7791F` | Peringatan, password dipakai ulang |
| `--zp-info` | `#5CA8FF` | `#2B72D6` | Info netral |
| `--zp-pw-digit` / `--zp-pw-symbol` | `#7CB8FF` / `#F4B740` | `#2B72D6` / `#B7791F` | Pewarnaan angka/simbol di password |

Setiap warna status punya varian `-soft` (latar transparan 8–12%) untuk badge dan banner. Tema dipilih lewat atribut `data-theme="dark|light"` di `<html>`; opsi "Sistem" mengikuti `prefers-color-scheme`.

### 2.2 Tipografi

- Sans: **Inter** (self-hosted, `woff2` di dalam exe). Mono: **JetBrains Mono** (self-hosted). Keduanya lisensi SIL OFL.
- Semua password, Recovery Key, kode TOTP, path, dan nama file memakai mono.

| Token | Ukuran / line-height | Berat | Pemakaian |
|-------|----------------------|-------|-----------|
| `3xl` | 32/40 | 600 | Jarang, angka besar |
| `2xl` (h1) | 24/32 | 600 | Judul halaman, judul kartu auth |
| `xl` (h2) | 20/28 | 600 | Judul entri, judul modal |
| `lg` (h3) | 16/24 | 600 | Judul kolom |
| `md` (body) | 14/22 | 400 | Teks dasar |
| `sm` | 13/20 | 400 | Deskripsi baris, tombol kecil |
| `xs` (h4/label) | 12/16 | 500–600 | Label field, judul seksi huruf besar |

### 2.3 Spasi, radius, ukuran

- Spasi basis 4 px: `--zp-space-1` (4) … `--zp-space-16` (64).
- Radius: `sm` 6 (tombol kecil, icon button), `md` 10 (input, tombol, banner), `lg` 14 (card, modal).
- Tinggi kontrol: `sm` 32, default 40, `lg` 48 (layar auth dan ponsel).
- Layout desktop: sidebar 240, kolom daftar 360, modal 480. Isi halaman maks 880.
- Animasi: 120 ms (hover), 200 ms (panel, modal), `cubic-bezier(.2,.8,.2,1)`. Hormati `prefers-reduced-motion`.

## 3. Komponen

Nama komponen Svelte ada di kurung; letakkan di `web/src/lib/components/`.

| Komponen | Varian / state | Aturan |
|----------|----------------|--------|
| Tombol (`Button`) | primary, secondary, ghost, danger, danger-solid · sm/md/lg · hover, focus, disabled, loading | Satu primary per area. `danger-solid` hanya untuk hapus permanen. Fokus = cincin 2 px aksen. |
| Tombol ikon (`IconButton`) | default, hover, active | Wajib `aria-label` dan tooltip. Area klik minimal 32 px (44 px di ponsel). |
| Input (`TextField`) | default, focus, error, disabled · md/lg | Label di atas, hint/error di bawah. Error memakai teks, bukan warna saja. |
| Input rahasia (`SecretField`) | tersamar / terlihat | `autocomplete="off"` kecuali master password (`current-password` / `new-password`). Ikon mata + salin. Mono + pewarnaan glyph saat terlihat. |
| Pengukur kekuatan (`StrengthMeter`) | skor 0–4 | 4 segmen: merah, kuning, biru, mint. Pakai `zxcvbn-ts` (dibundel). Master password **ditolak jika skor < 3**. |
| Select, Switch, Checkbox, Segmented, Slider | — | Native element di baliknya demi aksesibilitas. |
| Badge | netral, accent, warning, danger, info | Untuk status singkat ("Kuat", "Aktif", "Terverifikasi"). |
| Banner | accent (update), info, warning, danger | Ikon + teks tebal di awal. Update = accent. |
| Toast (`ClipboardToast`) | — | Muncul kanan bawah (desktop) / atas tab bar (ponsel). Cincin hitung mundur sesuai pengaturan (default 30 dtk). Saat habis: clipboard ditimpa string kosong. |
| Item daftar (`VaultListItem`) | default, hover, selected | Tile 36 px + judul + subjudul (username). Terpilih = surface-2 + garis aksen kiri 2 px. Bintang untuk favorit. |
| Tile entri (`EntryTile`) | login, catatan | Huruf pertama nama, warna dari hash nama ke palet tetap 12 warna. **Tidak mengambil favicon.** |
| Baris field (`FieldRow`) | teks, rahasia, TOTP, URL, catatan | Label kecil di atas nilai, aksi di kanan. Klik baris = salin. |
| TOTP (`TotpCode`) | — | Kode 6 digit dipisah spasi, warna aksen, cincin sisa waktu; jadi kuning saat < 5 dtk. |
| Modal (`Dialog`) | — | Fokus terjebak di dalam, `Esc` menutup (kecuali saat proses). Footer: ghost "Batal" + primary. |
| Sidebar, Stepper, Card, Table, Dropzone | — | Lihat mockup. |

Ikon: gaya Lucide (stroke 1.75, ujung bulat), ukuran 16/18/22/28. Pakai paket `lucide-svelte` yang dibundel, bukan CDN.

## 4. Layar

Desktop dirancang pada 1440×900, ponsel pada 390×844. Breakpoint: `< 768 px` = tata letak ponsel (satu kolom, tab bar bawah); `768–1100 px` = sidebar disembunyikan jadi ikon 64 px; `> 1100 px` = tiga kolom penuh.

| # | Snapshot | Layar | Aturan penting |
|---|----------|-------|----------------|
| 00 | `00-design-system.png` | Design system | Referensi token dan komponen |
| 01 | `01-setup-master-password.png` | Setup langkah 1 | Stepper 3 langkah. Tombol lanjut aktif hanya jika skor ≥ 3 dan konfirmasi cocok. Petunjuk opsional, disimpan tanpa enkripsi (diberi tahu). Banner "Tidak ada reset password" wajib. |
| 02 | `02-setup-recovery-key.png` | Setup langkah 2 | Recovery Key 11 grup × 5 karakter Base32, mono (256 bit + checksum; revisi dari 8×4 saat implementasi). Salin/unduh/cetak. "Buat vault" aktif hanya jika grup ke-*n* (acak) diketik benar **dan** checkbox dicentang. |
| 03 | `03-unlock.png` | Unlock | Fokus otomatis ke master password; `Enter` membuka. Tampilkan host tailnet dan versi. Tautan ke alur Recovery Key. |
| 03b | `03b-unlock-error-2fa.png` | Unlock gagal + 2FA | Pesan sisa percobaan sebelum jeda. Kode TOTP 6 kotak, tempel otomatis terpecah. |
| 04 | `04-vault-list-detail.png` | Vault | Tiga kolom: sidebar, daftar (Favorit lalu A–Z), detail. Timer auto-lock dan tombol "Kunci vault" (`Ctrl L`) selalu terlihat di sidebar. |
| 04b | `04b-vault-search.png` | Pencarian | `/` fokus ke pencarian, `Esc` keluar. Pencarian lokal (setelah dekripsi) di nama, username, URL; hasil disorot. |
| 04c | `04c-vault-empty.png` | Vault kosong | Ajakan tambah login atau impor CSV. |
| 04d | `04d-vault-light.png` | Vault, tema terang | Contoh token tema terang |
| 05 | `05-entry-edit.png` | Edit entri | Header berisi Batal + Simpan (`Ctrl S`). Tombol "Generate" di samping password. Hapus = pindah ke tempat sampah (30 hari), bukan hapus permanen. |
| 06 | `06-generator.png` | Generator | Mode Password / Passphrase. Default 24 karakter, semua jenis aktif. **Tidak ada riwayat generator** (menghindari plaintext tersimpan). |
| 06b | `06b-generator-popover.png` | Generator dari form | Popover di bawah tombol Generate; "Pakai …" mengisi field password. |
| 07 | `07-settings-update-banner.png` | Pengaturan | Banner update di paling atas hanya saat ada versi lebih baru **dengan tanda tangan valid**. Seksi: Keamanan, Auto-lock & clipboard, Tampilan, Tentang. |
| 08 | `08-update-confirm.png` | Konfirmasi update | Checklist verifikasi (tanda tangan hybrid, versi lebih baru, backup DB), ringkasan perubahan, info downtime + rollback, wajib master password. |
| 08b | `08b-update-progress.png` | Proses update | 4 langkah; halaman polling `/api/health` lalu memuat ulang ke layar unlock. Jika gagal: banner danger "Update gagal. Versi lama sudah dipulihkan." |
| 09 | `09-backups.png` | Backup & ekspor | Daftar backup harian (status diverifikasi), "Backup sekarang". Restore **tidak** dari browser, hanya `restore.ps1` di Optiplex. Ekspor `.zpx` (primary) dan CSV (danger, minta master password + ketik "EKSPOR"). Impor via dropzone, diproses di browser. |
| 10a | `10a-mobile-vault.png` | Ponsel: vault | Judul besar, cari, chip filter, FAB tambah, tab bar (Vault, Generator, Pengaturan, Kunci). Backup ada di dalam Pengaturan. |
| 10b | `10b-mobile-entry.png` | Ponsel: detail | Tombol "Salin password" besar. Toast di atas tab bar. |

## 5. Perilaku keamanan di UI

- **Auto-lock** default 5 menit idle; juga 1 menit setelah tab tersembunyi. Saat terkunci: hapus kunci di WASM, kosongkan state Svelte, arahkan ke `/unlock`.
- **Clipboard** dibersihkan setelah 30 dtk (bisa diatur 10–90 dtk atau "tidak pernah" dengan peringatan).
- **Tidak ada** rahasia di URL, `localStorage`, `sessionStorage`, IndexedDB, atau judul tab.
- Field rahasia memakai `spellcheck="false"`, `autocapitalize="off"`, dan tidak dikirim ke service worker cache.
- Teks error tidak membedakan "user tidak ada" vs "password salah" (hanya satu pengguna, tetapi tetap konsisten).

## 6. Aksesibilitas

- Kontras teks ≥ 4.5:1 terhadap latarnya (sudah dipenuhi token `text` dan `text-muted`; `text-subtle` hanya untuk teks ≥ 12 px non-esensial).
- Semua aksi bisa dengan keyboard; urutan tab mengikuti urutan visual. Fokus selalu terlihat.
- Status tidak hanya lewat warna (pengukur kekuatan selalu punya label teks).
- Pembaca layar: toast memakai `role="status"`, error field `aria-describedby`.

## 7. Pintasan keyboard

| Tombol | Aksi |
|--------|------|
| `/` | Fokus pencarian |
| `Esc` | Keluar dari pencarian / tutup modal |
| `↑` `↓` | Pindah item di daftar |
| `Ctrl C` (item terpilih) | Salin password |
| `Ctrl B` | Salin username |
| `Ctrl N` | Entri baru |
| `Ctrl S` | Simpan saat edit |
| `Ctrl L` | Kunci vault |

## 8. Cara memperbarui mockup

```bash
python3 docs/design/tools/build.py          # menulis mockups/*.html
bash docs/design/tools/render.sh docs/design/mockups   # PNG @2x ke snapshots/
```

Ubah token di `tokens/zeropass.css`, bukan di mockup.
