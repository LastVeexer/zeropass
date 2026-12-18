# Dokumentasi ZeroPass

ZeroPass adalah password manager **zero-knowledge** yang di-host sendiri di Windows (Dell Optiplex) dan hanya bisa diakses dari perangkat di tailnet Tailscale milik pemilik. Server hanya menyimpan data terenkripsi; semua enkripsi dan dekripsi terjadi di browser.

## Urutan membaca

| No | Dokumen | Isi |
|----|---------|-----|
| 0 | [PANDUAN.md](PANDUAN.md) | **Panduan pengguna**: memakai ZeroPass sehari-hari, cadangan, dan jika terjadi masalah |
| 1 | [ROADMAP.md](ROADMAP.md) | Rencana kerja dari nol sampai v1.0, milestone, dan kriteria "selesai" |
| 2 | [SECURITY.md](SECURITY.md) | Model ancaman: apa yang dilindungi, dari siapa, dan batasannya |
| 3 | [CRYPTO.md](CRYPTO.md) | Spesifikasi kriptografi: hierarki kunci, algoritma, parameter, PQC |
| 4 | [ARCHITECTURE.md](ARCHITECTURE.md) | Komponen, struktur repo, API, skema database |
| 5 | [DEPLOYMENT.md](DEPLOYMENT.md) | Instalasi di Windows, Task Scheduler, Tailscale, backup |
| 6 | [UPDATE.md](UPDATE.md) | Rilis bertanda tangan, tombol update, rollback |
| 7 | [design/DESIGN.md](design/DESIGN.md) | Desain antarmuka: layar, alur, token warna, mockup |
| 8 | [DEVELOPMENT.md](DEVELOPMENT.md) | Tools yang dibutuhkan dan perintah sehari-hari |
| 9 | [CODE_INDEX.md](CODE_INDEX.md) | Peta setiap file kode dan alurnya |
| 10 | [GLOSSARY.md](GLOSSARY.md) | Daftar istilah untuk belajar mandiri |

## Konvensi

- Dokumentasi ditulis dalam Bahasa Indonesia. Nama file, fungsi, dan variabel dalam kode memakai Bahasa Inggris.
- Setiap keputusan desain penting dicatat di [decisions/](decisions/) (Architecture Decision Record, ADR).
- Dokumen ini adalah sumber kebenaran. Jika kode berbeda dari dokumen, salah satunya harus diperbaiki di commit yang sama.
