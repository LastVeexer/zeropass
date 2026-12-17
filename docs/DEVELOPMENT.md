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

# UI
cd web
npm install
npm run dev                 # build WASM lalu buka http://localhost:5173
npm test                    # build WASM lalu vitest
npm run check               # cek tipe TypeScript/Svelte
npm run build               # hasil di web/build (nanti di-embed ke zeropass.exe)
```

## Alur kerja Git

- `main` selalu hijau di CI.
- Setiap milestone dikerjakan di branch `mN-nama` lalu digabung ke `main`.
- Pesan commit dalam Bahasa Inggris, singkat: `crypto: add recovery key rotation`.
