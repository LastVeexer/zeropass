// Salin ke clipboard + hitung mundur pembersihan (DESIGN.md §3 ClipboardToast).
import { prefs } from './prefs.svelte';

export const toast = $state({ visible: false, message: '', remaining: 0, total: 0 });

let timer: ReturnType<typeof setInterval> | null = null;
let hideTimer: ReturnType<typeof setTimeout> | null = null;

async function clear() {
	try {
		await navigator.clipboard.writeText('');
	} catch {
		/* tab tidak fokus: browser menolak. Dicoba lagi saat lock. */
	}
}

export async function copySecret(text: string, label: string) {
	try {
		await navigator.clipboard.writeText(text);
	} catch {
		showToast('Gagal menyalin. Izinkan akses clipboard di browser.', 0);
		return;
	}
	const total = prefs.clipboardSeconds;
	if (timer) clearInterval(timer);
	if (total <= 0) {
		showToast(`${label} disalin.`, 0);
		return;
	}
	toast.message = `${label} disalin. Clipboard dibersihkan dalam`;
	toast.total = total;
	toast.remaining = total;
	toast.visible = true;
	if (hideTimer) clearTimeout(hideTimer);
	timer = setInterval(async () => {
		toast.remaining -= 1;
		if (toast.remaining <= 0) {
			if (timer) clearInterval(timer);
			timer = null;
			await clear();
			toast.visible = false;
		}
	}, 1000);
}

export function showToast(message: string, seconds = 3) {
	if (timer) clearInterval(timer);
	timer = null;
	toast.message = message;
	toast.total = 0;
	toast.remaining = 0;
	toast.visible = true;
	if (hideTimer) clearTimeout(hideTimer);
	hideTimer = setTimeout(() => (toast.visible = false), Math.max(seconds, 2) * 1000);
}

/** Dipanggil saat vault dikunci: bersihkan clipboard yang masih menunggu. */
export async function flushClipboard() {
	if (timer) {
		clearInterval(timer);
		timer = null;
		toast.visible = false;
		await clear();
	}
}
