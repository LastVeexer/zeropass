# Arsitektur ZeroPass

## Gambaran besar

```
 Laptop / ponsel (di tailnet)                  Dell Optiplex (Windows)
┌───────────────────────────────┐            ┌──────────────────────────────────────────┐
│ Browser                       │  HTTPS     │ tailscale serve (HTTPS, sertifikat auto) │
│  ├─ UI SvelteKit              │ ─────────► │            │ proxy ke 127.0.0.1:8743      │
│  └─ zp-crypto (WebAssembly)   │ WireGuard  │            ▼                              │
│     semua enkripsi/dekripsi   │            │ zeropass.exe (Axum)                       │
└───────────────────────────────┘            │  ├─ API JSON  /api/*                      │
                                             │  ├─ UI statis tertanam (rust-embed)       │
                                             │  └─ SQLite  C:\ProgramData\ZeroPass\       │
                                             │ zeropass-updater.exe (hanya saat update)  │
                                             │ Task Scheduler: start saat boot           │
                                             └──────────────────────────────────────────┘
```

## Struktur repo

```
zeropass/
├─ Cargo.toml              # workspace Rust
├─ crates/
│  ├─ zp-crypto/           # semua kripto; target native + wasm32
│  ├─ zp-server/           # binary zeropass.exe (Axum, SQLite, embed UI)
│  ├─ zp-updater/          # binary zeropass-updater.exe
│  └─ zp-release/          # alat CLI di laptop: keygen, sign, verify
├─ web/                    # SvelteKit (adapter-static), TypeScript
│  └─ src/lib/crypto/      # pembungkus tipis untuk modul WASM
├─ scripts/                # build.ps1, install.ps1, restore.ps1, uninstall.ps1 (M4); release.ps1, update.ps1 (M5)
├─ docs/                   # dokumentasi ini
└─ .github/workflows/      # CI (test saja, tidak membuat rilis)
```

## Komponen

| Komponen | Bahasa | Tanggung jawab |
|----------|--------|----------------|
| `zp-crypto` | Rust | KDF, AEAD, hierarki kunci, format blob, generator password, tanda tangan rilis |
| `zp-server` | Rust (Axum, sqlx, tokio) | Autentikasi, sesi, penyimpanan blob, migrasi, header keamanan, cek dan pemicu update, menyajikan UI |
| `zp-updater` | Rust | Verifikasi rilis, backup DB, ganti exe, health check, rollback |
| `zp-release` | Rust | `keygen`, `sign`, `verify` untuk rilis (hanya di laptop) |
| `web` | TypeScript (SvelteKit) | Tampilan, state vault di memori, pemanggilan WASM |

## API

Semua endpoint di bawah `/api`, JSON, wajib cookie sesi kecuali yang ditandai *publik*.

| Metode | Path | Fungsi |
|--------|------|--------|
| GET | `/api/health` | *publik*, status dan versi |
| GET | `/api/status` | *publik*: sudah setup?, perlu token setup? |
| POST | `/api/setup` | *publik, hanya sekali*: buat akun (wajib token dari `setup-token.txt`), langsung login |
| GET | `/api/prelogin` | *publik*: salt + parameter KDF + petunjuk password (`hint`, tidak terenkripsi, maks 100 karakter) |
| POST | `/api/login` | *publik*: Auth Key (+ `totp_code`) → cookie sesi |
| POST | `/api/logout` | cabut sesi |
| GET | `/api/recovery` | *publik*: Vault Key terbungkus Recovery Key |
| POST | `/api/recovery` | *publik*: Recovery Auth Key + master password baru; cabut semua sesi, matikan 2FA |
| GET | `/api/vault` | Vault Key terbungkus + semua entri (termasuk tempat sampah) |
| PUT | `/api/items/{id}` | buat/ubah entri; wajib `revision` (0 untuk baru), 409 jika basi |
| DELETE | `/api/items/{id}` | pindah ke tempat sampah; `?permanent=true` hapus permanen |
| POST | `/api/items/{id}/restore` | pulihkan dari tempat sampah |
| GET | `/api/account` | status 2FA, parameter KDF, tanggal |
| POST | `/api/account/password` | ganti master password (re-auth); sesi lain dicabut |
| POST | `/api/account/recovery-key` | Recovery Key baru (re-auth) |
| POST | `/api/account/totp/setup` · `/enable` · `/disable` | kelola 2FA TOTP |
| GET | `/api/sessions` / DELETE `/api/sessions/{id}` | kelola sesi aktif |
| GET | `/api/audit?limit=` | log audit |
| GET / POST | `/api/backups` | daftar backup / buat backup manual (maks 1 per menit). **Tidak ada** restore lewat API |

Semua data biner (salt, kunci, blob) dikirim sebagai Base64 di JSON. Error selalu berbentuk `{ "error": "<kode>", "message": "..." }` dengan kode: `bad_request`, `unauthorized`, `login_failed`, `totp_required`, `totp_unavailable` (409, 2FA tidak bisa diperiksa karena `server.key` berbeda; pakai Recovery Key), `forbidden`, `not_found`, `conflict`, `too_many_attempts` (+ `retry_after` detik); `login_failed` menyertakan `remaining_attempts` (sisa percobaan sebelum jeda), `too_large`, `update_failed` (502, pesan aman ditampilkan), `internal`.
| GET | `/api/update` | versi, repo, `key_id`, token terisi?, hasil cek terakhir, status updater |
| POST | `/api/update/check` | cek rilis terbaru di GitHub sekarang |
| PUT / DELETE | `/api/update/token` | simpan (DPAPI) / hapus token GitHub read-only |
| POST | `/api/update/apply` | wajib Auth Key ulang; unduh + verifikasi + backup, serahkan ke ZeroPass Updater |

## Skema database (SQLite)

```sql
account(
  id INTEGER PRIMARY KEY CHECK (id = 1),     -- satu pengguna
  kdf_params TEXT NOT NULL,                  -- JSON {alg, m, t, p, ver}
  salt BLOB NOT NULL,
  auth_hash TEXT NOT NULL,                   -- Argon2id(Auth Key), format PHC
  recovery_auth_hash TEXT NOT NULL,          -- Argon2id(Recovery Auth Key)
  vk_wrapped_master BLOB NOT NULL,
  vk_wrapped_recovery BLOB NOT NULL,
  totp_secret_enc BLOB,                      -- null jika 2FA mati
  totp_pending_enc BLOB, totp_last_step,     -- setup 2FA & anti-replay
  created_at, updated_at
)
items(
  id TEXT PRIMARY KEY,                       -- UUID v4 dari browser
  revision INTEGER NOT NULL,
  blob BLOB NOT NULL,                        -- ciphertext ZP1
  created_at, updated_at,
  deleted_at                                 -- tempat sampah; dibersihkan setelah 30 hari
)
sessions(id_hash BLOB PRIMARY KEY, created_at, last_seen_at, expires_at, user_agent)
login_attempts(ts, success, remote)          -- untuk rate limit
audit_log(id, ts, event, detail)             -- tanpa data rahasia
settings(key TEXT PRIMARY KEY, value TEXT)
_migrations(version INTEGER PRIMARY KEY, applied_at)
```

Skema lengkap: `crates/zp-server/migrations/` (`0001_init.sql`, lalu `0002_hint.sql`, dst.). `totp_secret_enc` dienkripsi dengan kunci server acak di `C:\ProgramData\ZeroPass\server.key` (dilindungi ACL folder dan DPAPI cakupan mesin, lihat `zp-server/src/dpapi.rs`). Ini bukan rahasia vault; fungsinya hanya mencegah TOTP terbaca dari salinan database saja.

## Konfigurasi

`C:\ProgramData\ZeroPass\config.toml`:

```toml
listen = "127.0.0.1:8743"
allowed_hosts = ["optiplex.nama-tailnet.ts.net"]
data_dir = "C:\\ProgramData\\ZeroPass"
session_idle_minutes = 30
session_absolute_hours = 12
require_setup_token = true
trash_retention_days = 30
backup_retention_days = 30
# backup_dir = 'D:\ZeroPass-Backup'   # opsional, default <data_dir>\backups

[update]
repo = "LastVeexer/zeropass"   # kosong = cek update mati
check_interval_hours = 6        # 1..168
# Token GitHub diisi lewat Pengaturan (disimpan di <data_dir>\github-token.dpapi), bukan di sini.
```

**UI tertanam:** file `web/build` ditanam ke exe dengan `rust-embed` (build release); build debug membacanya dari disk. Rute tanpa ekstensi (`/vault`, `/settings`) dilayani `index.html`; file di `/_app/immutable/` di-cache permanen, sisanya `no-cache` + ETag.

**CSP dan skrip inline:** SvelteKit menaruh skrip pemuat kecil di `index.html`. Saat start, server menghitung SHA-256 tiap `<script>` inline di `index.html` dan menambahkannya ke `script-src`, jadi CSP tetap tanpa `'unsafe-inline'`. Vite diatur `assetsInlineLimit: 0` supaya font tidak di-inline sebagai `data:` (CSP hanya mengizinkan `font-src 'self'`).

## Pengujian

| Lapisan | Alat |
|---------|------|
| Kripto | `cargo test`, `proptest`, test vector tetap, `wasm-bindgen-test` |
| Server | test integrasi Axum dengan SQLite sementara |
| UI | `vitest` untuk komponen, Playwright untuk end-to-end |
| Fuzzing | `cargo fuzz` pada parser blob dan request |
| Windows | uji manual terskrip di Optiplex (M4, M5) |
