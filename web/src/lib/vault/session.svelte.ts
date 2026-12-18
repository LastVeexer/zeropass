// State utama aplikasi: status akun, vault yang terbuka, dan daftar entri.
//
// Aturan keamanan (docs/SECURITY.md, DESIGN.md §5):
// - Vault Key hanya ada di dalam objek WASM `Vault`; JS tidak pernah memegang byte kuncinya.
// - Entri yang sudah didekripsi hanya ada di memori ($state) dan dibuang saat lock.
// - Tidak ada yang ditulis ke localStorage/sessionStorage/IndexedDB.
import { goto } from '$app/navigation';
import { api, ApiError, setUnauthorizedHandler } from '../api';
import type { AccountInfo, ItemRow, Prelogin, Status, VaultRes } from '../api';
import { fromB64, toB64 } from '../b64';
import { loadCrypto } from '../crypto';
import type { Vault } from '../crypto/pkg/zp_crypto_wasm';
import { flushClipboard } from '../clipboard.svelte';
import type { Entry, VaultItem } from './types';
import { normalizeItem } from './types';

type Zp = Awaited<ReturnType<typeof loadCrypto>>;
type VaultHandle = Vault;

export type Phase = 'boot' | 'error' | 'setup' | 'locked' | 'unlocked';

/** Beri browser kesempatan menggambar spinner sebelum Argon2id (≈1 dtk) memblokir thread. */
const paint = () => new Promise((r) => setTimeout(r, 40));

class Session {
	phase: Phase = $state('boot');
	status: Status | null = $state(null);
	entries: Entry[] = $state([]);
	account: AccountInfo | null = $state(null);
	bootError = $state('');
	/** Entri yang gagal didekripsi (data rusak) — ditampilkan sebagai peringatan. */
	broken: string[] = $state([]);

	#zp: Zp | null = null;
	#vault: VaultHandle | null = null;

	async crypto(): Promise<Zp> {
		this.#zp ??= await loadCrypto();
		return this.#zp;
	}

	async init() {
		setUnauthorizedHandler(() => {
			if (this.phase === 'unlocked') this.lock('expired');
		});
		try {
			await this.crypto();
			this.status = await api<Status>('GET', '/status');
			this.phase = this.status.setup ? 'locked' : 'setup';
		} catch (e) {
			this.bootError = e instanceof Error ? e.message : String(e);
			this.phase = 'error';
		}
	}

	// ---------- setup ----------

	/** Langkah 1 setup: buat kunci di browser. Belum ada yang dikirim ke server. */
	async prepareAccount(password: string) {
		const zp = await this.crypto();
		await paint();
		const [m, t, p] = zp.defaultKdfParams();
		return { acc: zp.createAccount(password, m, t, p), kdf: { m_kib: m, t, p } };
	}

	/** Langkah 2 setup: kirim ke server dan buka vault. */
	async finishSetup(
		prepared: Awaited<ReturnType<Session['prepareAccount']>>,
		setupToken: string,
		hint: string,
		activate = true
	) {
		const { acc, kdf } = prepared;
		await api('POST', '/setup', {
			setup_token: setupToken,
			salt: toB64(acc.salt),
			kdf,
			auth_key: toB64(acc.authKey),
			recovery_auth_key: toB64(acc.recoveryAuthKey),
			vk_wrapped_master: toB64(acc.vkWrappedMaster),
			vk_wrapped_recovery: toB64(acc.vkWrappedRecovery),
			hint
		});
		this.#vault = acc.intoVault();
		this.status = { ...(this.status as Status), setup: true, setup_token_required: false };
		await this.reload();
		if (activate) this.phase = 'unlocked';
	}

	/** Dipakai layar "Selesai" setelah setup. */
	activate() {
		if (this.#vault) this.phase = 'unlocked';
	}

	// ---------- unlock / lock ----------

	async prelogin() {
		return api<Prelogin>('GET', '/prelogin');
	}

	/** Membuka vault. Melempar ApiError (login_failed / totp_required / too_many_attempts). */
	async unlock(password: string, totpCode?: string) {
		const zp = await this.crypto();
		const pre = await this.prelogin();
		await paint();
		const login = zp.LoginSession.derive(password, fromB64(pre.salt), pre.kdf.m_kib, pre.kdf.t, pre.kdf.p);
		try {
			await api('POST', '/login', { auth_key: toB64(login.authKey), totp_code: totpCode || undefined });
			const v = await api<VaultRes>('GET', '/vault');
			this.#vault = login.openVault(fromB64(v.vk_wrapped_master));
			this.#applyRows(v.items);
			this.phase = 'unlocked';
			this.account = await api<AccountInfo>('GET', '/account').catch(() => null);
		} finally {
			login.free();
		}
	}

	/** Mengunci: hapus kunci dari WASM, kosongkan entri, akhiri sesi server. */
	async lock(reason: 'manual' | 'idle' | 'expired' = 'manual', navigate = true) {
		const wasUnlocked = this.phase === 'unlocked';
		this.#vault?.free();
		this.#vault = null;
		this.entries = [];
		this.broken = [];
		this.account = null;
		if (this.phase === 'unlocked') this.phase = 'locked';
		await flushClipboard();
		if (reason !== 'expired') await api('POST', '/logout').catch(() => {});
		if (wasUnlocked && navigate) goto(`/unlock${reason === 'manual' ? '' : `?reason=${reason}`}`);
	}

	/** Memastikan master password benar tanpa login ulang (untuk ekspor CSV, update). */
	async verifyMasterPassword(password: string): Promise<Uint8Array | null> {
		const zp = await this.crypto();
		const pre = await this.prelogin();
		await paint();
		const login = zp.LoginSession.derive(password, fromB64(pre.salt), pre.kdf.m_kib, pre.kdf.t, pre.kdf.p);
		try {
			const v = await api<VaultRes>('GET', '/vault');
			login.openVault(fromB64(v.vk_wrapped_master)).free();
			return login.authKey;
		} catch {
			return null;
		} finally {
			login.free();
		}
	}

	// ---------- recovery ----------

	async recover(recoveryKey: string, newPassword: string) {
		const zp = await this.crypto();
		const { vk_wrapped_recovery } = await api<{ vk_wrapped_recovery: string }>('GET', '/recovery');
		const rak = zp.recoveryAuthKey(recoveryKey);
		const vault = zp.recoverVault(recoveryKey, fromB64(vk_wrapped_recovery));
		await paint();
		const [m, t, p] = zp.defaultKdfParams();
		const ch = vault.changePassword(newPassword, m, t, p);
		try {
			await api('POST', '/recovery', {
				recovery_auth_key: toB64(rak),
				salt: toB64(ch.salt),
				kdf: { m_kib: m, t, p },
				auth_key: toB64(ch.authKey),
				vk_wrapped_master: toB64(ch.vkWrappedMaster)
			});
		} catch (e) {
			vault.free();
			throw e;
		} finally {
			ch.free();
		}
		this.#vault = vault;
		await this.reload();
		this.phase = 'unlocked';
	}

	// ---------- vault data ----------

	#decrypt(row: ItemRow): Entry | null {
		if (!this.#vault) return null;
		try {
			const json = this.#vault.decryptItem(row.id, fromB64(row.blob));
			return {
				id: row.id,
				revision: row.revision,
				item: normalizeItem(JSON.parse(json)),
				createdAt: row.created_at,
				updatedAt: row.updated_at,
				deletedAt: row.deleted_at
			};
		} catch {
			return null;
		}
	}

	#applyRows(rows: ItemRow[]) {
		const out: Entry[] = [];
		const broken: string[] = [];
		for (const r of rows) {
			const e = this.#decrypt(r);
			if (e) out.push(e);
			else broken.push(r.id);
		}
		this.entries = out;
		this.broken = broken;
	}

	async reload() {
		const v = await api<VaultRes>('GET', '/vault');
		this.#applyRows(v.items);
	}

	get(id: string): Entry | undefined {
		return this.entries.find((e) => e.id === id);
	}

	/** Simpan entri baru (`id` null) atau perubahan. Mengembalikan ID. */
	async save(id: string | null, item: VaultItem): Promise<string> {
		if (!this.#vault) throw new ApiError(401, 'unauthorized', 'Vault terkunci.');
		const existing = id ? this.get(id) : undefined;
		const entryId = id ?? crypto.randomUUID();
		const toSave: VaultItem = { ...$state.snapshot(item), modified: Date.now() };
		if (existing && existing.item.password !== toSave.password) toSave.password_changed = Date.now();
		const blob = this.#vault.encryptItem(entryId, JSON.stringify(toSave));
		const res = await api<{ revision: number }>('PUT', `/items/${entryId}`, {
			revision: existing?.revision ?? 0,
			blob: toB64(blob)
		});
		const now = Date.now();
		const entry: Entry = {
			id: entryId,
			revision: res.revision,
			item: toSave,
			createdAt: existing?.createdAt ?? now,
			updatedAt: now,
			deletedAt: existing?.deletedAt ?? null
		};
		this.entries = existing
			? this.entries.map((e) => (e.id === entryId ? entry : e))
			: [...this.entries, entry];
		return entryId;
	}

	async trash(id: string) {
		const r = await api<{ revision: number }>('DELETE', `/items/${id}`);
		this.entries = this.entries.map((e) =>
			e.id === id ? { ...e, revision: r.revision, deletedAt: Date.now() } : e
		);
	}

	async restore(id: string) {
		const r = await api<{ revision: number }>('POST', `/items/${id}/restore`);
		this.entries = this.entries.map((e) => (e.id === id ? { ...e, revision: r.revision, deletedAt: null } : e));
	}

	async purge(id: string) {
		await api('DELETE', `/items/${id}?permanent=true`);
		this.entries = this.entries.filter((e) => e.id !== id);
	}

	// ---------- akun ----------

	async refreshAccount() {
		this.account = await api<AccountInfo>('GET', '/account');
	}

	async changePassword(currentPassword: string, newPassword: string) {
		const currentAuth = await this.verifyMasterPassword(currentPassword);
		if (!currentAuth || !this.#vault) throw new ApiError(401, 'login_failed', 'Master password saat ini salah.');
		const zp = await this.crypto();
		const [m, t, p] = zp.defaultKdfParams();
		await paint();
		const ch = this.#vault.changePassword(newPassword, m, t, p);
		try {
			await api('POST', '/account/password', {
				current_auth_key: toB64(currentAuth),
				salt: toB64(ch.salt),
				kdf: { m_kib: m, t, p },
				auth_key: toB64(ch.authKey),
				vk_wrapped_master: toB64(ch.vkWrappedMaster)
			});
		} finally {
			ch.free();
		}
	}

	/** Membuat Recovery Key baru; mengembalikan teks untuk ditampilkan sekali. */
	async rotateRecoveryKey(currentPassword: string): Promise<string> {
		const currentAuth = await this.verifyMasterPassword(currentPassword);
		if (!currentAuth || !this.#vault) throw new ApiError(401, 'login_failed', 'Master password salah.');
		const rot = this.#vault.rotateRecoveryKey();
		try {
			await api('POST', '/account/recovery-key', {
				current_auth_key: toB64(currentAuth),
				recovery_auth_key: toB64(rot.recoveryAuthKey),
				vk_wrapped_recovery: toB64(rot.vkWrappedRecovery)
			});
			return rot.recoveryKey;
		} finally {
			rot.free();
		}
	}

	async authKeyFor(password: string): Promise<string> {
		const k = await this.verifyMasterPassword(password);
		if (!k) throw new ApiError(401, 'login_failed', 'Master password salah.');
		return toB64(k);
	}
}

export const session = new Session();
