# ADR 0003: Rilis ditandatangani hybrid di laptop

- **Status:** Diterima (17 Desember 2026)
- **Konteks:** Pemilik ingin tombol update yang mengambil rilis dari GitHub.
- **Keputusan:** Build dan tanda tangan (Ed25519 + ML-DSA-65) dilakukan di laptop via `release.ps1`; GitHub Actions hanya test. Aplikasi menolak rilis tanpa dua tanda tangan valid atau dengan versi lebih rendah.
- **Alasan:** Kunci privat tidak pernah ada di GitHub, jadi akun GitHub yang dibobol tidak cukup untuk mendorong update jahat. ML-DSA membuat rantai update tahan kuantum.
- **Konsekuensi:** Rilis hanya bisa dibuat dari laptop pemilik; kunci privat wajib dibackup offline.
