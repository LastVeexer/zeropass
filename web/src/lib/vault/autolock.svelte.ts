// Auto-lock: kunci vault setelah idle, dan setelah tab tersembunyi beberapa saat.
import { prefs } from '../prefs.svelte';
import { session } from './session.svelte';

export const lockTimer = $state({ secondsLeft: 0 });

let lastActivity = Date.now();
let hiddenSince: number | null = null;
let interval: ReturnType<typeof setInterval> | null = null;

function activity() {
	lastActivity = Date.now();
}

function visibility() {
	hiddenSince = document.hidden ? Date.now() : null;
	if (!document.hidden) check();
}

function check() {
	if (session.phase !== 'unlocked') return;
	const now = Date.now();
	const idleLimit = prefs.autoLockMinutes * 60_000;
	lockTimer.secondsLeft = Math.max(0, Math.ceil((lastActivity + idleLimit - now) / 1000));
	const hiddenTooLong = hiddenSince !== null && now - hiddenSince >= prefs.lockOnHiddenMinutes * 60_000;
	if (now - lastActivity >= idleLimit || hiddenTooLong) session.lock('idle');
}

export function startAutoLock() {
	stopAutoLock();
	lastActivity = Date.now();
	// Penting: status "tersembunyi" lama harus dibuang. Listener visibilitychange
	// dilepas saat vault terkunci, jadi kalau tab sempat tersembunyi sebelum
	// terkunci, hiddenSince bisa tertinggal dan langsung mengunci ulang vault
	// setelah unlock (bug: tidak bisa masuk lagi setelah auto-lock).
	hiddenSince = document.hidden ? Date.now() : null;
	for (const ev of ['pointerdown', 'keydown', 'wheel', 'touchstart']) {
		window.addEventListener(ev, activity, { passive: true });
	}
	document.addEventListener('visibilitychange', visibility);
	interval = setInterval(check, 1000);
	check();
}

export function stopAutoLock() {
	for (const ev of ['pointerdown', 'keydown', 'wheel', 'touchstart']) {
		window.removeEventListener(ev, activity);
	}
	document.removeEventListener('visibilitychange', visibility);
	if (interval) clearInterval(interval);
	interval = null;
	hiddenSince = null;
}
