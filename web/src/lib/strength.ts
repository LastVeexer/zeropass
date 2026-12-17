// Pengukur kekuatan password memakai zxcvbn-ts (dibundel, dimuat saat dibutuhkan).
// Master password ditolak jika skor < 3 (DESIGN.md §3).
export interface Strength {
	score: 0 | 1 | 2 | 3 | 4;
	label: string;
	crackTime: string;
	warning: string;
}

const LABELS = ['Sangat lemah', 'Lemah', 'Cukup', 'Kuat', 'Sangat kuat'];

let checker: ((pw: string, inputs?: string[]) => { score: number; guessesLog10: number; feedback: { warning: string | null } }) | null = null;

async function load() {
	if (checker) return checker;
	const [{ ZxcvbnFactory }, common, en] = await Promise.all([
		import('@zxcvbn-ts/core'),
		import('@zxcvbn-ts/language-common'),
		import('@zxcvbn-ts/language-en')
	]);
	const z = new ZxcvbnFactory({
		translations: en.translations,
		graphs: common.adjacencyGraphs,
		dictionary: { ...common.dictionary, ...en.dictionary }
	});
	checker = (pw, inputs) => z.check(pw, inputs) as never;
	return checker;
}

/** Perkiraan waktu tebak offline (10^10 tebakan/detik) dalam Bahasa Indonesia. */
export function crackTimeText(guessesLog10: number): string {
	const seconds = Math.pow(10, guessesLog10) / 1e10;
	const units: [number, string][] = [
		[60, 'detik'],
		[60, 'menit'],
		[24, 'jam'],
		[30, 'hari'],
		[12, 'bulan'],
		[100, 'tahun']
	];
	if (seconds < 1) return 'seketika';
	let v = seconds;
	for (const [size, name] of units) {
		if (v < size) return `${Math.round(v)} ${name}`;
		v /= size;
	}
	return 'berabad-abad';
}

export async function measure(password: string, userInputs: string[] = []): Promise<Strength> {
	if (!password) return { score: 0, label: '', crackTime: '', warning: '' };
	const check = await load();
	const r = check(password, ['zeropass', ...userInputs]);
	const score = Math.max(0, Math.min(4, r.score)) as Strength['score'];
	return {
		score,
		label: LABELS[score],
		crackTime: crackTimeText(r.guessesLog10),
		warning: r.feedback.warning ?? ''
	};
}

/** Skor cepat tanpa kamus (untuk badge di detail entri). */
export function quickScore(pw: string): number {
	if (!pw) return 0;
	let pool = 0;
	if (/[a-z]/.test(pw)) pool += 26;
	if (/[A-Z]/.test(pw)) pool += 26;
	if (/[0-9]/.test(pw)) pool += 10;
	if (/[^a-zA-Z0-9]/.test(pw)) pool += 33;
	const bits = pw.length * Math.log2(Math.max(pool, 1));
	return bits >= 80 ? 4 : bits >= 60 ? 3 : bits >= 40 ? 2 : bits >= 28 ? 1 : 0;
}
