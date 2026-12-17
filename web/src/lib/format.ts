// Format tanggal dan waktu dalam Bahasa Indonesia.
const dateFmt = new Intl.DateTimeFormat('id-ID', { day: 'numeric', month: 'short', year: 'numeric' });
const dateTimeFmt = new Intl.DateTimeFormat('id-ID', { dateStyle: 'medium', timeStyle: 'short' });
const rtf = new Intl.RelativeTimeFormat('id-ID', { numeric: 'auto' });

export const fmtDate = (ms: number) => dateFmt.format(ms);
export const fmtDateTime = (ms: number) => dateTimeFmt.format(ms);

export function fmtRelative(ms: number, now = Date.now()): string {
	const diff = (ms - now) / 1000;
	const abs = Math.abs(diff);
	if (abs < 60) return rtf.format(Math.round(diff), 'second');
	if (abs < 3600) return rtf.format(Math.round(diff / 60), 'minute');
	if (abs < 86400) return rtf.format(Math.round(diff / 3600), 'hour');
	if (abs < 30 * 86400) return rtf.format(Math.round(diff / 86400), 'day');
	return fmtDate(ms);
}

export function fmtCountdown(seconds: number): string {
	const m = Math.floor(seconds / 60);
	const s = seconds % 60;
	return `${m}:${String(s).padStart(2, '0')}`;
}

export function hostLabel(url: string): string {
	try {
		return new URL(url.includes('://') ? url : `https://${url}`).hostname;
	} catch {
		return url;
	}
}
