<script lang="ts">
	// Setup pertama (DESIGN.md layar 01–02): master password → Recovery Key → selesai.
	import Shield from '@lucide/svelte/icons/shield';
	import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import Lock from '@lucide/svelte/icons/lock';
	import Copy from '@lucide/svelte/icons/copy';
	import Download from '@lucide/svelte/icons/download';
	import Printer from '@lucide/svelte/icons/printer';
	import KeyRound from '@lucide/svelte/icons/key-round';
	import CircleCheck from '@lucide/svelte/icons/circle-check';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import SecretField from '#lib/components/SecretField.svelte';
	import StrengthMeter from '#lib/components/StrengthMeter.svelte';
	import { session } from '#lib/vault/session.svelte.js';
	import { copySecret } from '#lib/clipboard.svelte.js';
	import { ApiError } from '#lib/api.js';

	let step = $state(1);
	let token = $state('');
	let password = $state('');
	let confirm = $state('');
	let hint = $state('');
	let score = $state(0);
	let busy = $state(false);
	let error = $state('');
	let prepared: Awaited<ReturnType<typeof session.prepareAccount>> | null = null;
	let recoveryKey = $state('');
	let typed = $state('');
	let saved = $state(false);

	const needToken = $derived(session.status?.setup_token_required ?? false);
	const groups = $derived(recoveryKey ? recoveryKey.split('-') : []);
	// Grup acak yang wajib diketik ulang (bukti Recovery Key benar-benar dicatat).
	let checkIndex = $state(0);
	const match = $derived(confirm.length > 0 && confirm === password);
	const hintLeaks = $derived(hint.trim() !== '' && password !== '' && hint.toLowerCase().includes(password.toLowerCase()));
	const canNext = $derived(score >= 3 && match && !hintLeaks && (!needToken || token.trim().length >= 8) && !busy);
	const canCreate = $derived(
		saved && groups.length > 0 && typed.trim().toUpperCase() === groups[checkIndex] && !busy
	);

	async function next() {
		if (!canNext) return;
		busy = true;
		error = '';
		try {
			prepared?.acc.free();
			prepared = await session.prepareAccount(password);
			recoveryKey = prepared.acc.recoveryKey;
			checkIndex = Math.floor(Math.random() * recoveryKey.split('-').length);
			step = 2;
		} catch (e) {
			error = e instanceof Error ? e.message : String(e);
		} finally {
			busy = false;
		}
	}

	async function create() {
		if (!canCreate || !prepared) return;
		busy = true;
		error = '';
		try {
			await session.finishSetup(prepared, token.trim(), hint.trim(), false);
			prepared = null;
			password = confirm = recoveryKey = typed = '';
			step = 3;
		} catch (e) {
			if (e instanceof ApiError && e.code === 'forbidden') {
				error = 'Token setup salah. Periksa file setup-token.txt di folder data ZeroPass.';
				step = 1;
			} else error = e instanceof Error ? e.message : String(e);
		} finally {
			busy = false;
		}
	}

	function download() {
		const text = `ZeroPass Recovery Key\n\n${recoveryKey}\n\nSimpan di tempat aman dan terpisah dari perangkat Anda.\nSiapa pun yang memegang Recovery Key ini bisa membuka vault Anda.\n`;
		const url = URL.createObjectURL(new Blob([text], { type: 'text/plain' }));
		const a = document.createElement('a');
		a.href = url;
		a.download = 'ZeroPass-Recovery-Key.txt';
		a.click();
		setTimeout(() => URL.revokeObjectURL(url), 1000);
	}
</script>

<div class="auth">
	<ol class="stepper" aria-label="Langkah setup">
		<li class="st" class:on={step === 1} class:done={step > 1}><span class="n">1</span>Master password</li>
		<li class="line" aria-hidden="true"></li>
		<li class="st" class:on={step === 2} class:done={step > 2}><span class="n">2</span>Recovery Key</li>
		<li class="line" aria-hidden="true"></li>
		<li class="st" class:on={step === 3}><span class="n">3</span>Selesai</li>
	</ol>

	{#if step === 1}
		<form class="card card-pad stack" onsubmit={(e) => { e.preventDefault(); next(); }}>
			<span class="logo big"><Shield size={22} /></span>
			<div>
				<h1>Buat master password</h1>
				<p class="muted">Satu-satunya password yang perlu Anda ingat. Tidak pernah dikirim ke server.</p>
			</div>
			{#if needToken}
				<div class="field">
					<label for="token">Token setup</label>
					<div class="input mono"><input id="token" bind:value={token} autocomplete="off" spellcheck="false" autocapitalize="characters" placeholder="16 karakter dari setup-token.txt" /></div>
					<span class="hint">Ada di file <span class="mono">setup-token.txt</span> di folder data ZeroPass di Optiplex. Mencegah orang lain membuat akun lebih dulu.</span>
				</div>
			{/if}
			<div class="stack" style="gap: 8px">
				<SecretField id="pw" label="Master password" bind:value={password} autocomplete="new-password" size="lg" autofocus={!needToken} />
				<StrengthMeter {password} bind:score />
				{#if password && score < 3}<span class="hint">Minimal "Kuat". Coba 4–5 kata acak, misalnya dari generator passphrase.</span>{/if}
			</div>
			<SecretField id="pw2" label="Ulangi master password" bind:value={confirm} autocomplete="new-password" invalid={confirm.length > 0 && !match} describedby="pw2-hint" />
			{#if confirm.length > 0 && !match}<span id="pw2-hint" class="hint error">Belum sama dengan master password.</span>{/if}
			<div class="field">
				<label for="hint">Petunjuk (opsional)</label>
				<div class="input" class:invalid={hintLeaks}><input id="hint" bind:value={hint} maxlength="100" placeholder="Jangan tulis password-nya di sini" autocomplete="off" /></div>
				<span class="hint" class:error={hintLeaks}>{hintLeaks ? 'Petunjuk tidak boleh berisi master password.' : 'Petunjuk disimpan tanpa enkripsi dan terlihat di layar unlock.'}</span>
			</div>
			<div class="banner warning"><TriangleAlert size={18} /><p><b>Tidak ada reset password.</b> Jika master password lupa dan Recovery Key hilang, vault tidak bisa dibuka oleh siapa pun, termasuk Anda.</p></div>
			{#if error}<p class="err" role="alert">{error}</p>{/if}
			<button class="btn btn-primary lg block" disabled={!canNext}>
				{#if busy}<LoaderCircle class="spin" size={18} /> Membuat kunci…{:else}Lanjut ke Recovery Key <ChevronRight size={18} />{/if}
			</button>
		</form>
	{:else if step === 2}
		<form class="card card-pad stack print-area" onsubmit={(e) => { e.preventDefault(); create(); }}>
			<span class="logo big"><KeyRound size={22} /></span>
			<div>
				<h1>Simpan Recovery Key</h1>
				<p class="muted">Ini satu-satunya cara membuka vault jika master password lupa. Ditampilkan sekali ini saja.</p>
			</div>
			<div class="recovery-key" aria-label="Recovery Key">
				{#each groups as g, i (i)}<span>{g}</span>{/each}
			</div>
			<div class="row no-print">
				<button type="button" class="btn btn-secondary sm" onclick={() => copySecret(recoveryKey, 'Recovery Key')}><Copy size={16} /> Salin</button>
				<button type="button" class="btn btn-secondary sm" onclick={download}><Download size={16} /> Unduh .txt</button>
				<button type="button" class="btn btn-secondary sm" onclick={() => window.print()}><Printer size={16} /> Cetak</button>
			</div>
			<div class="field no-print">
				<label for="check">Ketik grup ke-{checkIndex + 1} untuk konfirmasi</label>
				<div class="input mono"><input id="check" bind:value={typed} maxlength="5" autocomplete="off" spellcheck="false" autocapitalize="characters" /></div>
			</div>
			<label class="checkbox no-print"><input type="checkbox" class="cb" bind:checked={saved} /> Saya sudah menyimpan Recovery Key di tempat aman, terpisah dari perangkat ini.</label>
			{#if error}<p class="err" role="alert">{error}</p>{/if}
			<div class="row no-print">
				<button type="button" class="btn btn-ghost" disabled={busy} onclick={() => { step = 1; typed = ''; saved = false; }}>Kembali</button>
				<button class="btn btn-primary lg grow" disabled={!canCreate}>
					{#if busy}<LoaderCircle class="spin" size={18} /> Membuat vault…{:else}Buat vault{/if}
				</button>
			</div>
		</form>
	{:else}
		<div class="card card-pad stack">
			<span class="logo big"><CircleCheck size={22} /></span>
			<h1>Vault siap</h1>
			<p class="muted">Vault terenkripsi Anda sudah dibuat. Mulai dengan menambahkan login pertama atau impor dari CSV.</p>
			<button class="btn btn-primary lg block" onclick={() => session.activate()}>Buka vault</button>
		</div>
	{/if}

	<p class="auth-foot"><Lock size={14} /> Dienkripsi di browser · Argon2id + XChaCha20-Poly1305</p>
</div>

<style>
	.logo.big {
		width: 48px;
		height: 48px;
		border-radius: 12px;
	}
	ol.stepper {
		list-style: none;
		padding: 0;
		margin: 0;
	}
	@media print {
		:global(body) * {
			visibility: hidden;
		}
		.print-area,
		.print-area * {
			visibility: visible;
		}
		.print-area {
			position: absolute;
			inset: 0;
			border: 0;
		}
		.no-print {
			display: none !important;
		}
	}
</style>
