// Bentuk entri vault setelah didekripsi (sama dengan VaultItem di zp-crypto/src/item.rs).

export type ItemType = 'login' | 'secure_note';

export interface CustomField {
	name: string;
	value: string;
	hidden: boolean;
}

export interface VaultItem {
	type: ItemType;
	name: string;
	username: string;
	password: string;
	urls: string[];
	notes: string;
	totp: string;
	fields: CustomField[];
	favorite: boolean;
	created: number;
	modified: number;
	/** Waktu password terakhir diganti (ms); 0 jika tidak diketahui. */
	password_changed?: number;
}

export interface Entry {
	id: string;
	revision: number;
	item: VaultItem;
	createdAt: number;
	updatedAt: number;
	deletedAt: number | null;
}

export function emptyItem(type: ItemType = 'login'): VaultItem {
	const now = Date.now();
	return {
		type,
		name: '',
		username: '',
		password: '',
		urls: [],
		notes: '',
		totp: '',
		fields: [],
		favorite: false,
		created: now,
		modified: now,
		password_changed: now
	};
}

export function normalizeItem(raw: Partial<VaultItem>): VaultItem {
	return { ...emptyItem(raw.type ?? 'login'), ...raw, urls: raw.urls ?? [], fields: raw.fields ?? [] };
}
