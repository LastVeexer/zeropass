// Membangun crate zp-crypto-wasm dan menghasilkan binding JS ke src/lib/crypto/pkg.
// Butuh: Rust (target wasm32-unknown-unknown) dan wasm-bindgen-cli dengan versi
// yang sama seperti di Cargo.lock. Lihat docs/DEVELOPMENT.md.
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const out = path.join(root, 'web', 'src', 'lib', 'crypto', 'pkg');
const run = (cmd, args) => execFileSync(cmd, args, { cwd: root, stdio: 'inherit' });

run('cargo', ['build', '-p', 'zp-crypto-wasm', '--target', 'wasm32-unknown-unknown', '--release']);
run('wasm-bindgen', [
	path.join(root, 'target', 'wasm32-unknown-unknown', 'release', 'zp_crypto_wasm.wasm'),
	'--target', 'web',
	'--out-dir', out
]);

// Kode JS hasil generate tidak perlu diperiksa TypeScript (tipe ada di file .d.ts).
import { readFileSync, writeFileSync } from 'node:fs';
const js = path.join(out, 'zp_crypto_wasm.js');
const src = readFileSync(js, 'utf8');
if (!src.startsWith('// @ts-nocheck')) writeFileSync(js, '// @ts-nocheck\n' + src);
