// Klien HTTP untuk API zeropass.exe. Semua request same-origin dengan cookie sesi.
// Data biner dikirim sebagai Base64 (lihat docs/ARCHITECTURE.md bagian API).

export class ApiError extends Error {
	constructor(
		public status: number,
		public code: string,
		message: string,
		public retryAfter?: number,
		public remainingAttempts?: number
	) {
		super(message);
	}
}

type Method = 'GET' | 'POST' | 'PUT' | 'DELETE';

/** Dipanggil saat server menjawab 401 untuk request yang butuh sesi. */
let onUnauthorized: (() => void) | null = null;
export function setUnauthorizedHandler(fn: () => void) {
	onUnauthorized = fn;
}

export async function api<T = unknown>(method: Method, path: string, body?: unknown): Promise<T> {
	let res: Response;
	try {
		res = await fetch(`/api${path}`, {
			method,
			credentials: 'same-origin',
			cache: 'no-store',
			headers: body === undefined ? {} : { 'content-type': 'application/json' },
			body: body === undefined ? undefined : JSON.stringify(body)
		});
	} catch {
		throw new ApiError(0, 'network', 'Tidak bisa terhubung ke server ZeroPass.');
	}
	const data = await res.json().catch(() => ({}));
	if (!res.ok) {
		const err = new ApiError(
			res.status,
			data.error ?? 'unknown',
			messageFor(data.error, data.message),
			data.retry_after,
			data.remaining_attempts
		);
		if (res.status === 401 && data.error === 'unauthorized') onUnauthorized?.();
		throw err;
	}
	return data as T;
}

function messageFor(code: string | undefined, fallback: string | undefined): string {
	switch (code) {
		case 'login_failed':
			return 'Master password atau kode salah.';
		case 'totp_required':
			return 'Masukkan kode 2FA.';
		case 'too_many_attempts':
			return 'Terlalu banyak percobaan.';
		case 'totp_unavailable':
			return '2FA tidak bisa diperiksa di komputer ini (misalnya setelah pindah ke komputer baru). Pakai Recovery Key di bawah, lalu aktifkan 2FA lagi.';
		case 'conflict':
			return fallback ?? 'Data sudah berubah di perangkat lain. Muat ulang lalu coba lagi.';
		case 'unauthorized':
			return 'Sesi berakhir. Silakan buka vault lagi.';
		default:
			return fallback ?? 'Terjadi kesalahan.';
	}
}

export interface Kdf {
	m_kib: number;
	t: number;
	p: number;
}

export interface Status {
	setup: boolean;
	setup_token_required: boolean;
	version: string;
}

export interface Prelogin {
	salt: string;
	kdf: Kdf;
	hint: string;
}

export interface ItemRow {
	id: string;
	revision: number;
	blob: string;
	created_at: number;
	updated_at: number;
	deleted_at: number | null;
}

export interface VaultRes {
	vk_wrapped_master: string;
	items: ItemRow[];
}

export interface AccountInfo {
	totp_enabled: boolean;
	created_at: number;
	updated_at: number;
	kdf: Kdf;
}

export interface SessionInfo {
	id: number;
	created_at: number;
	last_seen_at: number;
	expires_at: number;
	user_agent: string;
	current: boolean;
}

export interface AuditEntry {
	ts: number;
	event: string;
	detail: string;
}

export interface BackupInfo {
	name: string;
	kind: string;
	size: number;
	created_at: number;
}

export interface BackupList {
	dir: string;
	retention_days: number;
	items: BackupInfo[];
}

export interface UpdateCheck {
	checked_at: number | null;
	latest_version: string | null;
	released_at: string | null;
	notes: string | null;
	available: boolean;
	blocked: string | null;
	error: string | null;
}

export interface UpdateJob {
	id: string;
	state: 'running' | 'done' | 'failed' | 'rolled_back';
	version: string;
	message: string;
	updated_at: number;
}

export interface UpdateSummary {
	current: string;
	repo: string;
	key_id: string | null;
	token_set: boolean;
	check: UpdateCheck;
	pending: boolean;
	job: UpdateJob | null;
}
