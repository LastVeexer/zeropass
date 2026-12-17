<script lang="ts">
	// Layar buka kunci (DESIGN.md layar 03 / 03b): master password, lalu kode 2FA bila aktif.
	import Lock from '@lucide/svelte/icons/lock';
	import LockOpen from '@lucide/svelte/icons/lock-open';
	import Smartphone from '@lucide/svelte/icons/smartphone';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import Info from '@lucide/svelte/icons/info';
	import { page } from '$app/state';
	import { onMount } from 'svelte';
	import SecretField from '#lib/components/SecretField.svelte';
	import { session } from '#lib/vault/session.svelte.js';
	import { ApiError } from '#lib/api.js';
	import { fmtCountdown } from '#lib/format.js';

	let password = $state('');
	let digits: string[] = $state(['', '', '', '', '', '']);
	let step: 'password' | 'totp' = $state('password');
	let busy = $state(false);
	let error = $state('');
	let hint = $state('');
	let waitUntil = $state(0);
	let now = $state(Date.now());
	let boxes: HTMLInputElement[] = $state([]);

	const reason = $derived(page.url.searchParams.get('reason'));
	const waiting = $derived(Math.max(0, Math.ceil((waitUntil - now) / 1000)));
	const code = $derived(digits.join(''));
	const host = typeof location === 'undefined' ? '' : location.host;

	onMount(() => {
		session
			.prelogin()
			.then((p) => (hint = p.hint))
			.catch(() => {});
		const t = setInterval(() => (now = Date.now()), 500);
		return () => clearInterval(t);
	});

	function explain(e: unknown) {
		if (!(e instanceof ApiError)) return e instanceof Error ? e.message : String(e);
		if (e.code === 'too_many_attempts') {
			waitUntil = Date.now() + (e.retryAfter ?? 30) * 1000;
			return 'Terlalu banyak percobaan gagal. Tunggu sebentar sebelum mencoba lagi.';
		}
		if (e.code === 'login_failed') {
			const n = e.remainingAttempts;
			const base = step === 'totp' ? 'Kode 2FA atau master password salah.' : 'Master password salah.';
			if (n === undefined) return base;
			return n > 0 ? `${base} ${n} percobaan lagi sebelum jeda.` : `${base} Percobaan berikutnya akan dijeda.`;
		}
		return e.message;
	}

	async function submit() {
		if (busy || waiting > 0 || !password) return;
		if (step === 'totp' && code.length !== 6) return;
		busy = true;
		error = '';
		try {
			await session.unlock(password, step === 'totp' ? code : undefined);
			password = '';
		} catch (e) {
			if (e instanceof ApiError && e.code === 'totp_required') {
				step = 'totp';
				setTimeout(() => boxes[0]?.focus(), 0);
			} else {
				error = explain(e);
				if (step === 'totp') {
					digits = ['', '', '', '', '', ''];
					setTimeout(() => boxes[0]?.focus(), 0);
				}
			}
		} finally {
			busy = false;
		}
	}

	function onDigit(i: number, e: Event) {
		const input = e.currentTarget as HTMLInputElement;
		const v = input.value.replace(/\D/g, '');
		if (v.length > 1) {
			// Tempel seluruh kode sekaligus.
			const all = v.slice(0, 6).split('');
			digits = [...all, ...Array(6 - all.length).fill('')];
			boxes[Math.min(all.length, 5)]?.focus();
		} else {
			digits[i] = v;
			input.value = v;
			if (v && i < 5) boxes[i + 1]?.focus();
		}
		if (digits.join('').length === 6) submit();
	}

	function onDigitKey(i: number, e: KeyboardEvent) {
		if (e.key === 'Backspace' && !digits[i] && i > 0) {
			digits[i - 1] = '';
			boxes[i - 1]?.focus();
			e.preventDefault();
		} else if (e.key === 'ArrowLeft' && i > 0) boxes[i - 1]?.focus();
		else if (e.key === 'ArrowRight' && i < 5) boxes[i + 1]?.focus();
	}
</script>

<div class="auth">
	<form class="card card-pad stack" onsubmit={(e) => { e.preventDefault(); submit(); }}>
		{#if step === 'password'}
			<div class="head">
				<span class="logo big" class:danger={!!error}><Lock size={26} /></span>
				<h1>Vault terkunci</h1>
				<p class="muted mono small">{host}{session.status ? ` · v${session.status.version}` : ''}</p>
			</div>
			{#if reason === 'idle'}
				<div class="banner info"><Info size={18} /><p>Vault dikunci otomatis karena tidak ada aktivitas.</p></div>
			{:else if reason === 'expired'}
				<div class="banner info"><Info size={18} /><p>Sesi berakhir. Buka vault lagi untuk melanjutkan.</p></div>
			{/if}
			<div class="stack" style="gap: 6px">
				<SecretField id="pw" label="Master password" bind:value={password} autocomplete="current-password" size="lg" autofocus invalid={!!error} describedby="pw-err" disabled={busy} />
				{#if error}<span id="pw-err" class="hint error" role="alert">{error}</span>{/if}
				{#if waiting > 0}<span class="hint">Coba lagi dalam <b class="mono">{fmtCountdown(waiting)}</b></span>{/if}
				{#if hint}<span class="hint">Petunjuk: {hint}</span>{/if}
			</div>
			<button class="btn btn-primary lg block" disabled={busy || waiting > 0 || !password}>
				{#if busy}<LoaderCircle class="spin" size={18} /> Membuka…{:else}<LockOpen size={18} /> Buka vault{/if}
			</button>
			<a class="small center" href="/recover">Lupa master password? Pakai Recovery Key</a>
		{:else}
			<div class="head">
				<span class="logo big"><Smartphone size={26} /></span>
				<h1>Verifikasi 2 langkah</h1>
				<p class="muted small">Masukkan kode 6 digit dari aplikasi authenticator.</p>
			</div>
			<div class="otp" role="group" aria-label="Kode 2FA">
				{#each digits as d, i (i)}
					<input
						bind:this={boxes[i]}
						class="input lg"
						value={d}
						inputmode="numeric"
						autocomplete={i === 0 ? 'one-time-code' : 'off'}
						maxlength={i === 0 ? 6 : 1}
						aria-label={`Digit ${i + 1}`}
						disabled={busy}
						oninput={(e) => onDigit(i, e)}
						onkeydown={(e) => onDigitKey(i, e)}
					/>
				{/each}
			</div>
			{#if error}<span class="hint error" role="alert">{error}</span>{/if}
			{#if waiting > 0}<span class="hint">Coba lagi dalam <b class="mono">{fmtCountdown(waiting)}</b></span>{/if}
			<button class="btn btn-primary lg block" disabled={busy || waiting > 0 || code.length !== 6}>
				{#if busy}<LoaderCircle class="spin" size={18} /> Memeriksa…{:else}Verifikasi{/if}
			</button>
			<button type="button" class="btn btn-ghost block" disabled={busy} onclick={() => { step = 'password'; error = ''; digits = ['', '', '', '', '', '']; }}>Kembali</button>
		{/if}
	</form>
	<p class="auth-foot"><Lock size={14} /> Zero-knowledge · server tidak pernah melihat password Anda</p>
</div>

<style>
	.head {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 10px;
		text-align: center;
		padding-top: 8px;
	}
	.logo.big {
		width: 56px;
		height: 56px;
		border-radius: 16px;
	}
	.logo.danger {
		background: var(--zp-danger);
	}
	.small {
		font-size: var(--zp-text-sm);
	}
	.center {
		text-align: center;
	}
	.otp {
		display: grid;
		grid-template-columns: repeat(6, 1fr);
		gap: 8px;
	}
	.otp input {
		text-align: center;
		padding: 0;
		font: 600 22px var(--zp-font-mono);
		color: var(--zp-text);
		width: 100%;
		min-width: 0;
	}
	.otp input:focus {
		outline: none;
		border-color: var(--zp-accent);
		box-shadow: 0 0 0 3px var(--zp-accent-soft);
	}
</style>
