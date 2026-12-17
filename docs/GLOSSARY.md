# Glosarium

| Istilah | Arti |
|---------|------|
| **Zero-knowledge** | Server menyimpan data tetapi tidak punya cara untuk membacanya. |
| **Master password** | Satu-satunya password yang harus Anda ingat. Tidak pernah dikirim ke server. |
| **Argon2id** | Fungsi yang sengaja lambat dan memakan memori untuk mengubah password menjadi kunci, agar tebak-tebakan massal mahal. |
| **Salt** | Angka acak yang dicampur ke password supaya hasil Argon2id unik. |
| **HKDF** | Cara aman menurunkan beberapa kunci berbeda dari satu kunci induk. |
| **KEK (Key Encryption Key)** | Kunci yang tugasnya hanya membungkus kunci lain. |
| **Vault Key** | Kunci acak yang mengenkripsi semua entri. |
| **Auth Key** | Turunan master password untuk login; tidak bisa dipakai mendekripsi. |
| **Recovery Key** | Kunci cadangan untuk membuka vault jika master password lupa. |
| **AEAD** | Enkripsi yang sekaligus mendeteksi jika ciphertext diubah. |
| **XChaCha20-Poly1305** | Algoritma AEAD modern dengan nonce 192-bit yang aman dibuat acak. |
| **Nonce** | Angka sekali pakai untuk setiap enkripsi. |
| **AAD** | Data tambahan yang ikut diverifikasi tapi tidak dienkripsi, dipakai untuk mengikat konteks. |
| **PQC (Post-Quantum Cryptography)** | Kriptografi yang dirancang tahan terhadap komputer kuantum. |
| **ML-DSA (FIPS 204)** | Standar tanda tangan digital post-quantum dari NIST. |
| **ML-KEM (FIPS 203)** | Standar pertukaran kunci post-quantum dari NIST. |
| **Ed25519** | Tanda tangan digital klasik yang cepat dan banyak dipakai. |
| **Hybrid** | Memakai algoritma klasik dan PQC sekaligus; aman selama salah satunya aman. |
| **WebAssembly (WASM)** | Format agar kode Rust bisa berjalan di browser. |
| **Tailnet** | Jaringan privat Tailscale milik Anda. |
| **`tailscale serve`** | Fitur Tailscale yang membuka layanan lokal ke tailnet dengan HTTPS. |
| **DPAPI** | Fitur Windows untuk mengenkripsi data agar hanya bisa dibuka oleh akun/mesin tersebut. |
| **Rollback** | Kembali ke versi sebelumnya jika update gagal. |
