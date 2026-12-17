# ADR 0001: Stack Rust + WebAssembly + SvelteKit

- **Status:** Diterima (17 Desember 2026)
- **Konteks:** Password manager zero-knowledge, satu pengguna, di-host di Windows tanpa Docker, dikembangkan sepenuhnya oleh Claude dan dipelajari pemilik secara mandiri.
- **Keputusan:** Kripto di Rust (`zp-crypto`) yang di-compile ke native dan WASM; server Axum + SQLite sebagai satu `zeropass.exe` dengan UI tertanam; UI SvelteKit (TypeScript).
- **Alasan:** Keamanan memori Rust, satu implementasi kripto untuk browser dan server, satu file exe yang mudah dijalankan lewat Task Scheduler, UI cepat dibuat dengan SvelteKit.
- **Konsekuensi:** Build butuh Rust + Node.js di laptop; Optiplex hanya perlu exe dan Tailscale.
