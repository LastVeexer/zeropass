# ADR 0002: Akses hanya lewat Tailscale

- **Status:** Diterima (17 Desember 2026)
- **Konteks:** Pemilik ingin akses dari LAN dan dari luar via Tailscale.
- **Keputusan:** Server bind `127.0.0.1`; dibuka hanya lewat `tailscale serve` (HTTPS). Perangkat di LAN juga memakai Tailscale.
- **Alasan:** Akses LAN langsung tidak punya HTTPS yang valid sehingga rawan disadap, dan memerlukan port terbuka di firewall. Satu jalur akses lebih sederhana dan aman.
- **Konsekuensi:** Setiap perangkat klien wajib memasang Tailscale.
