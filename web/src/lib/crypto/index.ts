// Pembungkus tipis modul WebAssembly zp-crypto.
// Semua kunci tetap di memori WASM; lihat crates/zp-crypto-wasm/src/lib.rs.
import init, * as zp from './pkg/zp_crypto_wasm.js';

let ready: Promise<typeof zp> | null = null;

/** Memuat modul WASM sekali, lalu mengembalikan fungsinya. */
export function loadCrypto(): Promise<typeof zp> {
	ready ??= init().then(() => zp);
	return ready;
}
