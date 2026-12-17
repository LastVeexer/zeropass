<script lang="ts">
	// Pemulihan dengan Recovery Key: membuka vault lalu langsung mengganti master password.
	// Recovery Key tetap berlaku setelah dipakai; buat yang baru di Pengaturan bila perlu.
	import KeyRound from '@lucide/svelte/icons/key-round';
	import Lock from '@lucide/svelte/icons/lock';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
	import SecretField from '#lib/components/SecretField.svelte';
	import StrengthMeter from '#lib/components/StrengthMeter.svelte';
	import { session } from '#lib/vault/session.svelte.js';
	import { ApiError } from '#lib/api.js';

	let key = $state('');
	let password = $state('');
	let confirm = $state('');
	let score = $state(0);
	let busy = $state(false);
	let error = $state('');

	// 11 grup × 5 karakter Base32 (A–Z, 2–7).
	const cleaned = $derived(key.toUpperCase().replace(/[^A-Z2-7]/g, ''));
	const keyComplete = $derived(cleaned.length === 55);
	const match = $derived(confirm.length > 0 && confirm === password);
	const canSubmit = $derived(keyComplete && score >= 3 && match && !busy);

	function formatKey() {
		key = (cleaned.match(/.{1,5}/g) ?? []).join('-');
	}

	async function submit() {
		if (!canSubmit) return;
		busy = true;
		error = '';
		try {
			await session.recover(key, password);
			password = confirm = key = '';
		} catch (e) {
			if (e instanceof ApiError && e.code === 'too_many_attempts') {
				error = `Terlalu banyak percobaan. Coba lagi dalam ${e.retryAfter ?? 30} detik.`;
			} else if (e instanceof ApiError) {
				error = e.code === 'login_failed' || e.code === 'unauthorized' ? 'Recovery Key salah.' : e.message;
			} else {
				// Gagal di browser: checksum atau dekripsi gagal → kunci salah ketik.
				error = 'Recovery Key tidak valid. Periksa lagi setiap grup.';
			}
		} finally {
			busy = false;
		}
	}
</script>

<div class="auth">
	<form class="card card-pad stack" onsubmit={(e) => { e.preventDefault(); submit(); }}>
		<span class="logo big"><KeyRound size={22} /></span>
		<div>
			<h1>Pulihkan dengan Recovery Key</h1>
			<p class="muted">Masukkan Recovery Key yang Anda simpan saat setup, lalu buat master password baru.</p>
		</div>
		<div class="field">
			<label for="rk">Recovery Key</label>
			<div class="input mono" class:invalid={!!error}>
				<input id="rk" bind:value={key} onblur={formatKey} autocomplete="off" spellcheck="false" autocapitalize="characters" placeholder="XXXXX-XXXXX-…" />
			</div>
			<span class="hint">{cleaned.length}/55 karakter · tanda strip dan spasi diabaikan</span>
		</div>
		<div class="stack" style="gap: 8px">
			<SecretField id="pw" label="Master password baru" bind:value={password} autocomplete="new-password" />
			<StrengthMeter {password} bind:score />
		</div>
		<SecretField id="pw2" label="Ulangi master password baru" bind:value={confirm} autocomplete="new-password" invalid={confirm.length > 0 && !match} />
		<div class="banner warning"><TriangleAlert size={18} /><p>Semua sesi lain dikeluarkan dan 2FA dimatikan (aktifkan lagi di Pengaturan). Recovery Key ini tetap berlaku; sebaiknya buat yang baru setelah dipakai.</p></div>
		{#if error}<p class="err" role="alert">{error}</p>{/if}
		<button class="btn btn-primary lg block" disabled={!canSubmit}>
			{#if busy}<LoaderCircle class="spin" size={18} /> Memulihkan…{:else}Pulihkan vault{/if}
		</button>
		<a href="/unlock" class="small">Kembali ke layar buka kunci</a>
	</form>
	<p class="auth-foot"><Lock size={14} /> Recovery Key diproses di browser dan tidak dikirim ke server</p>
</div>

<style>
	.logo.big {
		width: 48px;
		height: 48px;
		border-radius: 12px;
	}
	.small {
		font-size: var(--zp-text-sm);
		text-align: center;
	}
</style>
