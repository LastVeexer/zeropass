// Preferensi per perangkat (BUKAN rahasia), disimpan di localStorage.
// Tidak ada data vault, kunci, atau password di sini.

export type Theme = 'dark' | 'light' | 'system';

export interface Prefs {
	theme: Theme;
	autoLockMinutes: number;
	lockOnHiddenMinutes: number;
	clipboardSeconds: number; // 0 = tidak pernah dibersihkan
	sort: 'name' | 'updated';
}

const KEY = 'zeropass.prefs.v1';
const DEFAULTS: Prefs = {
	theme: 'dark',
	autoLockMinutes: 5,
	lockOnHiddenMinutes: 1,
	clipboardSeconds: 30,
	sort: 'name'
};

function load(): Prefs {
	try {
		const raw = typeof localStorage === 'undefined' ? null : localStorage.getItem(KEY);
		return { ...DEFAULTS, ...(raw ? JSON.parse(raw) : {}) };
	} catch {
		return { ...DEFAULTS };
	}
}

export const prefs: Prefs = $state(load());

export function savePrefs() {
	try {
		localStorage.setItem(KEY, JSON.stringify(prefs));
	} catch {
		/* mode privat: abaikan */
	}
}

export function applyTheme() {
	const t =
		prefs.theme === 'system'
			? matchMedia('(prefers-color-scheme: light)').matches
				? 'light'
				: 'dark'
			: prefs.theme;
	document.documentElement.dataset.theme = t;
}
