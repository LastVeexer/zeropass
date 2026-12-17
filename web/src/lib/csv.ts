// Impor/ekspor CSV. Semua diproses di browser; file tidak pernah dikirim ke server
// dalam bentuk plaintext (DESIGN.md layar 09).
import type { VaultItem } from './vault/types';
import { emptyItem } from './vault/types';

/** Parser CSV RFC 4180 (tanda kutip, koma/baris baru di dalam kutip, CRLF). */
export function parseCsv(text: string): string[][] {
	const rows: string[][] = [];
	let row: string[] = [];
	let field = '';
	let quoted = false;
	const s = text.replace(/^\uFEFF/, '');
	for (let i = 0; i < s.length; i++) {
		const c = s[i];
		if (quoted) {
			if (c === '"') {
				if (s[i + 1] === '"') {
					field += '"';
					i++;
				} else quoted = false;
			} else field += c;
		} else if (c === '"') quoted = true;
		else if (c === ',') {
			row.push(field);
			field = '';
		} else if (c === '\n' || c === '\r') {
			if (c === '\r' && s[i + 1] === '\n') i++;
			row.push(field);
			rows.push(row);
			row = [];
			field = '';
		} else field += c;
	}
	if (field !== '' || row.length) {
		row.push(field);
		rows.push(row);
	}
	return rows.filter((r) => r.some((f) => f.trim() !== ''));
}

function esc(v: string): string {
	return /[",\r\n]/.test(v) || /^\s|\s$/.test(v) ? `"${v.replace(/"/g, '""')}"` : v;
}

/** Mencegah formula spreadsheet berjalan saat CSV dibuka di Excel (CSV injection). */
function safeCell(v: string): string {
	return /^[=+\-@\t\r]/.test(v) ? `'${v}` : v;
}

export function toCsv(rows: string[][]): string {
	return rows.map((r) => r.map((v) => esc(safeCell(v))).join(',')).join('\r\n') + '\r\n';
}

export type CsvFormat = 'bitwarden' | 'chrome' | 'zeropass' | 'unknown';

export function detectFormat(header: string[]): CsvFormat {
	const h = header.map((x) => x.trim().toLowerCase());
	if (h.includes('login_password') && h.includes('login_username')) return 'bitwarden';
	if (h.includes('zp_type')) return 'zeropass';
	if (h.includes('url') && h.includes('password') && h.includes('username')) return 'chrome';
	return 'unknown';
}

export interface ImportResult {
	format: CsvFormat;
	items: VaultItem[];
	skipped: number;
}

export function importCsv(text: string): ImportResult {
	const rows = parseCsv(text);
	if (rows.length === 0) return { format: 'unknown', items: [], skipped: 0 };
	const header = rows[0].map((x) => x.trim().toLowerCase());
	const format = detectFormat(rows[0]);
	const col = (r: string[], name: string) => {
		const i = header.indexOf(name);
		const v = i >= 0 ? (r[i] ?? '') : '';
		// Ekspor ZeroPass menambah kutip pengaman formula; kembalikan nilai aslinya.
		if (format === 'zeropass' && /^'[=+\-@\t\r]/.test(v)) return v.slice(1);
		return name === 'password' || name === 'login_password' ? v : v.trim();
	};
	const items: VaultItem[] = [];
	let skipped = 0;
	for (const r of rows.slice(1)) {
		let it: VaultItem | null = null;
		if (format === 'bitwarden') {
			const type = col(r, 'type');
			it = emptyItem(type === 'note' ? 'secure_note' : 'login');
			it.name = col(r, 'name');
			it.notes = col(r, 'notes');
			it.favorite = col(r, 'favorite') === '1';
			it.username = col(r, 'login_username');
			it.password = col(r, 'login_password');
			it.totp = col(r, 'login_totp');
			it.urls = col(r, 'login_uri').split(',').map((u) => u.trim()).filter(Boolean);
			const fields = col(r, 'fields');
			if (fields) {
				it.fields = fields
					.split('\n')
					.map((line) => line.split(': '))
					.filter((p) => p.length >= 2)
					.map(([name, ...rest]) => ({ name, value: rest.join(': '), hidden: false }));
			}
			if (type && type !== 'login' && type !== 'note') it = null;
		} else if (format === 'chrome') {
			it = emptyItem('login');
			it.name = col(r, 'name');
			it.urls = col(r, 'url') ? [col(r, 'url')] : [];
			it.username = col(r, 'username');
			it.password = col(r, 'password');
			it.notes = col(r, 'note') || col(r, 'notes');
		} else if (format === 'zeropass') {
			it = emptyItem(col(r, 'zp_type') === 'secure_note' ? 'secure_note' : 'login');
			it.name = col(r, 'name');
			it.username = col(r, 'username');
			it.password = col(r, 'password');
			it.urls = col(r, 'urls').split(' ').filter(Boolean);
			it.notes = col(r, 'notes');
			it.totp = col(r, 'totp');
			it.favorite = col(r, 'favorite') === '1';
		}
		if (it && (it.name || it.username || it.password || it.notes)) {
			if (!it.name) it.name = it.urls[0] ?? it.username ?? 'Tanpa nama';
			items.push(it);
		} else skipped++;
	}
	return { format, items, skipped };
}

export function exportCsv(items: VaultItem[]): string {
	const rows = [['zp_type', 'name', 'username', 'password', 'urls', 'totp', 'notes', 'favorite']];
	for (const it of items) {
		rows.push([
			it.type,
			it.name,
			it.username,
			it.password,
			it.urls.join(' '),
			it.totp,
			it.notes,
			it.favorite ? '1' : '0'
		]);
	}
	return toCsv(rows);
}
