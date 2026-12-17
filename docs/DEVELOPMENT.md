# Panduan Development

## Tools di laptop (Windows)

| Tool | Cara pasang | Cek |
|------|-------------|-----|
| Rust | https://rustup.rs (pilih default, butuh "Desktop development with C++" dari Visual Studio Build Tools) | `cargo --version` |
| Target WASM | `rustup target add wasm32-unknown-unknown` | |
| wasm-bindgen-cli | `cargo install wasm-bindgen-cli --version <versi di Cargo.lock> --locked` | `wasm-bindgen --version` |
| Node.js LTS (22+) | https://nodejs.org | `node --version` |
| Git | https://git-scm.com | `git --version` |

Versi `wasm-bindgen-cli` **harus sama** dengan versi crate `wasm-bindgen` di `Cargo.lock` (saat ini `0.2.130`).

## Perintah sehari-hari

```powershell
# Test Rust (native)
cargo test --workspace

# Test kripto di WebAssembly (Node.js)
cargo test -p zp-crypto-wasm --target wasm32-unknown-unknown --release

# Lint dan format
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo deny check            # butuh: cargo install cargo-deny

# Server (dev): buat config-dev.toml berisi
#   listen = "127.0.0.1:8743"
#   data_dir = "zeropass-dev-data"
cargo run -p zp-server --bin zeropass -- --config config-dev.toml
# Token setup muncul di log dan di zeropass-dev-data/setup-token.txt

# UI (server dev di atas harus jalan; /api diteruskan ke 127.0.0.1:8743)
cd web
npm install
npm run dev                 # build WASM lalu buka http://localhost:5173
npm test                    # build WASM lalu vitest
npm run check               # cek tipe TypeScript/Svelte
npm run build               # hasil di web/build (nanti di-embed ke zeropass.exe)
```

Catatan: reload halaman = vault terkunci (kunci hanya ada di memori). Itu disengaja.

### Mencoba UI hasil build lewat server

Tambahkan ke `config-dev.toml`:

```toml
allowed_hosts = ["localhost:8743", "127.0.0.1:8743"]
web_dir = "web/build"
```

lalu `npm run build` dan buka http://localhost:8743. Ini paling mirip kondisi produksi (CSP aktif).

### Tes end-to-end (Playwright)

Butuh server **dengan database kosong** (hapus `zeropass-dev-data`) dan `web_dir` seperti di atas.

```powershell
cd web
npx playwright install chromium        # sekali saja
$env:ZP_SETUP_TOKEN = Get-Content ..\zeropass-dev-data\setup-token.txt
npm run test:e2e
```

Tes `e2e/vault.spec.ts` menjalankan alur lengkap: setup, tambah entri, cari, kunci/buka, 2FA, ekspor/impor `.zpx`, impor CSV Bitwarden, tempat sampah, dan pemulihan dengan Recovery Key. Pakai `$env:CHROME_PATH` untuk memakai Chrome yang sudah terpasang.

## Alur kerja Git

- `main` selalu hijau di CI.
- Setiap milestone dikerjakan di branch `mN-nama` lalu digabung ke `main`.
- Pesan commit dalam Bahasa Inggris, singkat: `crypto: add recovery key rotation`.
