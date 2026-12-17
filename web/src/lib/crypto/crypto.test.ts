import { readFile } from 'node:fs/promises';
import { describe, expect, it } from 'vitest';
import {
	initSync,
	createAccount,
	LoginSession,
	generatePassword,
	generatePassphrase,
	version,
	totpNow,
	exportSeal,
	exportOpen,
	recoverVault,
	recoveryAuthKey
} from './pkg/zp_crypto_wasm.js';

const wasm = await readFile(new URL('./pkg/zp_crypto_wasm_bg.wasm', import.meta.url));
initSync({ module: wasm });

const ID = '0f8fad5b-d9cb-469f-a165-70867728950e';

describe('zp-crypto (WASM) dari TypeScript', () => {
	it('punya versi', () => {
		expect(version()).toMatch(/^\d+\.\d+\.\d+$/);
	});

	it('setup, enkripsi, login ulang, dekripsi', () => {
		const acc = createAccount('master-uji-ts', 65536, 2, 1);
		const salt = acc.salt;
		const wrapped = acc.vkWrappedMaster;
		const recovery = acc.recoveryKey;
		expect(recovery.split('-')).toHaveLength(11);
		const vault = acc.intoVault();
		const blob = vault.encryptItem(ID, JSON.stringify({ name: 'Gmail' }));
		vault.free();

		const login = LoginSession.derive('master-uji-ts', salt, 65536, 2, 1);
		const vault2 = login.openVault(wrapped);
		login.free();
		expect(JSON.parse(vault2.decryptItem(ID, blob))).toEqual({ name: 'Gmail' });
		vault2.free();
	});

	it('password salah ditolak', () => {
		const acc = createAccount('benar', 65536, 2, 1);
		const login = LoginSession.derive('salah', acc.salt, 65536, 2, 1);
		expect(() => login.openVault(acc.vkWrappedMaster)).toThrow();
	});

	it('generator', () => {
		expect(generatePassword(32, true, true, true, true, true)).toHaveLength(32);
	});

	it('passphrase memakai daftar kata EFF', () => {
		const p = generatePassphrase(5, '-', false, false);
		expect(p.split('-')).toHaveLength(5);
	});

	it('TOTP: vektor RFC 6238 (SHA-1, 8 digit, T=59)', () => {
		// Secret ASCII "12345678901234567890" dalam Base32.
		const uri = 'otpauth://totp/x?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&digits=8';
		const [code, left, period] = totpNow(uri, 59_000);
		expect(code).toBe('94287082');
		expect(Number(period)).toBe(30);
		expect(Number(left)).toBe(1);
		expect(() => totpNow('bukan base32!!', 0)).toThrow();
	});

	it('ekspor .zpx bolak-balik, password salah ditolak', () => {
		const data = new TextEncoder().encode('{"items":[]}');
		const sealed = exportSeal('password-ekspor', data);
		expect(new TextDecoder().decode(sealed.slice(0, 4))).toBe('ZPX1');
		expect(new TextDecoder().decode(exportOpen('password-ekspor', sealed))).toBe('{"items":[]}');
		expect(() => exportOpen('salah', sealed)).toThrow();
	});

	it('pemulihan dengan Recovery Key', () => {
		const acc = createAccount('lupa', 65536, 2, 1);
		const rk = acc.recoveryKey;
		const rak = acc.recoveryAuthKey;
		const wrapped = acc.vkWrappedRecovery;
		const blob = acc.intoVault().encryptItem(ID, '{"a":1}');
		expect(Array.from(recoveryAuthKey(rk.toLowerCase().replaceAll('-', ' ')))).toEqual(Array.from(rak));
		const v = recoverVault(rk, wrapped);
		expect(v.decryptItem(ID, blob)).toBe('{"a":1}');
		const bad = rk.slice(0, -1) + (rk.endsWith('A') ? 'B' : 'A');
		expect(() => recoverVault(bad, wrapped)).toThrow();
	});
});
