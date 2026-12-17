from argon2.low_level import hash_secret_raw, Type
from cryptography.hazmat.primitives.kdf.hkdf import HKDFExpand
from cryptography.hazmat.primitives.kdf.hkdf import HKDF
from cryptography.hazmat.primitives import hashes
from nacl.bindings import crypto_aead_xchacha20poly1305_ietf_encrypt as xenc
m = hash_secret_raw(b"ZeroPass-golden-vector", b"\x11"*16, time_cost=3, memory_cost=131072, parallelism=1, hash_len=32, type=Type.ID)
def hk(info): return HKDF(algorithm=hashes.SHA256(), length=32, salt=None, info=info).derive(m)
print("wrap", hk(b"zp1/wrap").hex()); print("auth", hk(b"zp1/auth").hex())
ct = xenc(b"ZeroPass", b"\x01"+b"zp1/test", b"\x24"*24, b"\x42"*32)
print("blob", (b"\x01"+b"\x24"*24+ct).hex())
