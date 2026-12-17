# Verifikasi silang (cross-check)

Test `golden_vector` di `src/kdf.rs` dan `src/aead.rs` mengunci hasil kripto.
Nilai-nilai itu **tidak** dihitung oleh kode ZeroPass sendiri saja, tetapi dicocokkan
dengan implementasi independen:

| Bagian | Implementasi pembanding |
|--------|-------------------------|
| Argon2id | `argon2-cffi` (implementasi referensi C) |
| HKDF-SHA256 | `cryptography` (OpenSSL) |
| XChaCha20-Poly1305 | `PyNaCl` (libsodium) |

Cara menjalankan:

```bash
python -m venv .venv
.venv/bin/pip install argon2-cffi cryptography pynacl   # Windows: .venv\Scripts\pip
.venv/bin/python -I xcheck.py
```

Keluaran `wrap`, `auth`, dan `blob` harus sama persis dengan konstanta `GOLDEN_*` di test.
Terakhir diverifikasi: 17 Desember 2026.
