// Warna tile entri dari hash nama (palet tetap 12 warna; tidak mengambil favicon).
const PALETTE = [
	'#E5484D', '#F76B15', '#D6A100', '#2F9E44', '#12A594', '#0090FF',
	'#3E63DD', '#6E56CF', '#AB4ABA', '#D6409F', '#8D6E63', '#5B6B7C'
];

export function tileColor(name: string): string {
	let h = 2166136261;
	for (const ch of name.toLowerCase()) {
		h ^= ch.codePointAt(0) ?? 0;
		h = Math.imul(h, 16777619);
	}
	return PALETTE[(h >>> 0) % PALETTE.length];
}

export function tileLetter(name: string): string {
	const c = name.trim().charAt(0);
	return c ? c.toLocaleUpperCase('id-ID') : '?';
}
