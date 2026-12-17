import { readFile } from 'node:fs/promises';
import { describe, expect, it } from 'vitest';
import { initSync, createAccount, LoginSession, generatePassword, version } from './pkg/zp_crypto_wasm.js';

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
});
