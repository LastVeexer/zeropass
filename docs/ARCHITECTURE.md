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
├─ scripts/                # install.ps1, update.ps1, release.ps1, backup.ps1, restore.ps1, uninstall.ps1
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
| GET | `/api/status` | *publik*, apakah sudah setup |
| POST | `/api/setup` | *publik, hanya sekali*: buat akun |
| GET | `/api/prelogin` | *publik*: salt + parameter KDF |
| POST | `/api/login` | *publik*: Auth Key (+ TOTP) → cookie sesi |
| POST | `/api/logout` | cabut sesi |
| GET | `/api/vault` | Vault Key terbungkus + semua entri |
| PUT | `/api/items/{id}` | buat/ubah entri; wajib `revision` (optimistic locking) |
| DELETE | `/api/items/{id}` | pindah ke tempat sampah |
| POST | `/api/items/{id}/restore` | pulihkan dari tempat sampah |
| POST | `/api/account/password` | ganti master password |
| POST | `/api/account/recovery` | pulihkan dengan Recovery Key |
| POST | `/api/account/totp` | aktif/nonaktifkan 2FA |
| GET | `/api/sessions` / DELETE `/api/sessions/{id}` | kelola sesi aktif |
| GET | `/api/audit` | log audit |
| GET | `/api/update/check` | cek rilis baru di GitHub |
| POST | `/api/update/apply` | wajib Auth Key ulang; jalankan updater |

## Skema database (SQLite)

```sql
account(
  id INTEGER PRIMARY KEY CHECK (id = 1),     -- satu pengguna
  kdf_params TEXT NOT NULL,                  -- JSON {alg, m, t, p, ver}
  salt BLOB NOT NULL,
  auth_hash TEXT NOT NULL,                   -- Argon2id(Auth Key), format PHC
  vk_wrapped_master BLOB NOT NULL,
  vk_wrapped_recovery BLOB NOT NULL,
  totp_secret_enc BLOB,                      -- null jika 2FA mati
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

`totp_secret_enc` dienkripsi dengan kunci server acak di `C:\ProgramData\ZeroPass\server.key` (dilindungi ACL Windows dan DPAPI). Ini bukan rahasia vault; fungsinya hanya mencegah TOTP terbaca dari salinan database saja.

## Konfigurasi

`C:\ProgramData\ZeroPass\config.toml`:

```toml
listen = "127.0.0.1:8743"
allowed_hosts = ["optiplex.nama-tailnet.ts.net"]
data_dir = "C:\\ProgramData\\ZeroPass"
session_idle_minutes = 30
session_absolute_hours = 12

[update]
repo = "pemilik/zeropass"
token_file = "C:\\ProgramData\\ZeroPass\\github-token.dpapi"   # token read-only, terenkripsi DPAPI
channel = "stable"
```

## Pengujian

| Lapisan | Alat |
|---------|------|
| Kripto | `cargo test`, `proptest`, test vector tetap, `wasm-bindgen-test` |
| Server | test integrasi Axum dengan SQLite sementara |
| UI | `vitest` untuk komponen, Playwright untuk end-to-end |
| Fuzzing | `cargo fuzz` pada parser blob dan request |
| Windows | uji manual terskrip di Optiplex (M4, M5) |
