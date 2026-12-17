<script lang="ts">
	// Generator password/passphrase. Tidak ada riwayat (DESIGN.md layar 06).
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import Copy from '@lucide/svelte/icons/copy';
	import { session } from '#lib/vault/session.svelte.js';
	import { copySecret } from '#lib/clipboard.svelte.js';
	import PwText from './PwText.svelte';

	let { onuse, compact = false }: { onuse?: (pw: string) => void; compact?: boolean } = $props();

	let mode: 'password' | 'passphrase' = $state('password');
	let length = $state(24);
	let lower = $state(true);
	let upper = $state(true);
	let digits = $state(true);
	let symbols = $state(true);
	let avoidAmbiguous = $state(false);
	let words = $state(5);
	let separator = $state('-');
	let capitalize = $state(true);
	let includeNumber = $state(true);
	let value = $state('');
	let entropy = $state(0);
	let error = $state('');

	async function generate() {
		const zp = await session.crypto();
		try {
			if (mode === 'password') {
				value = zp.generatePassword(length, lower, upper, digits, symbols, avoidAmbiguous);
				entropy = zp.passwordEntropy(length, lower, upper, digits, symbols, avoidAmbiguous);
			} else {
				value = zp.generatePassphrase(words, separator, capitalize, includeNumber);
				entropy = zp.passphraseEntropy(words, includeNumber);
			}
			error = '';
		} catch {
			error = 'Pilih minimal satu jenis karakter.';
		}
	}

	$effect(() => {
		// Buat ulang setiap pengaturan berubah.
		void [mode, length, lower, upper, digits, symbols, avoidAmbiguous, words, separator, capitalize, includeNumber];
		generate();
	});

	const strength = $derived(entropy >= 100 ? 'Sangat kuat' : entropy >= 75 ? 'Kuat' : entropy >= 50 ? 'Cukup' : 'Lemah');
</script>

<div class="gen stack" class:compact>
	<div class="segmented" role="tablist" aria-label="Jenis">
		<button type="button" role="tab" aria-selected={mode === 'password'} class:on={mode === 'password'} onclick={() => (mode = 'password')}>Password</button>
		<button type="button" role="tab" aria-selected={mode === 'passphrase'} class:on={mode === 'passphrase'} onclick={() => (mode = 'passphrase')}>Passphrase</button>
	</div>

	<div class="out">
		<div class="val" aria-live="polite"><PwText {value} /></div>
		<div class="row">
			<button type="button" class="btn-icon" aria-label="Buat ulang" title="Buat ulang" onclick={generate}><RefreshCw size={18} /></button>
			<button type="button" class="btn-icon" aria-label="Salin" title="Salin" onclick={() => copySecret(value, 'Password')}><Copy size={18} /></button>
		</div>
	</div>
	<div class="row subtle" style="font-size: var(--zp-text-xs)">
		<span class="badge" class:accent={entropy >= 75} class:warning={entropy < 75}>{strength}</span>
		<span>≈ {Math.round(entropy)} bit entropi</span>
	</div>
	{#if error}<p class="err">{error}</p>{/if}

	{#if mode === 'password'}
		<label class="field">
			<span class="label">Panjang: <b>{length}</b></span>
			<input class="range" type="range" min="8" max="128" bind:value={length} />
		</label>
		<div class="opts">
			<label class="row"><input type="checkbox" class="cb" bind:checked={upper} /> A–Z</label>
			<label class="row"><input type="checkbox" class="cb" bind:checked={lower} /> a–z</label>
			<label class="row"><input type="checkbox" class="cb" bind:checked={digits} /> 0–9</label>
			<label class="row"><input type="checkbox" class="cb" bind:checked={symbols} /> !@#$</label>
			<label class="row wide"><input type="checkbox" class="cb" bind:checked={avoidAmbiguous} /> Hindari karakter mirip (I l 1 O 0)</label>
		</div>
	{:else}
		<label class="field">
			<span class="label">Jumlah kata: <b>{words}</b></span>
			<input class="range" type="range" min="3" max="12" bind:value={words} />
		</label>
		<div class="opts">
			<label class="field"><span class="label">Pemisah</span>
				<div class="input"><select bind:value={separator}><option value="-">- (strip)</option><option value=".">. (titik)</option><option value="_">_ (garis bawah)</option><option value=" ">spasi</option></select></div>
			</label>
			<label class="row"><input type="checkbox" class="cb" bind:checked={capitalize} /> Huruf besar di awal kata</label>
			<label class="row"><input type="checkbox" class="cb" bind:checked={includeNumber} /> Sisipkan angka</label>
		</div>
		<p class="hint">Daftar kata: EFF Large Wordlist (CC BY 3.0 US).</p>
	{/if}

	{#if onuse}
		<button type="button" class="btn btn-primary" onclick={() => onuse(value)}>Pakai password ini</button>
	{/if}
</div>

<style>
	.out {
		display: flex;
		align-items: center;
		gap: 8px;
		padding: 14px 16px;
		background: var(--zp-surface-2);
		border: 1px solid var(--zp-border);
		border-radius: var(--zp-radius-md);
	}
	.val {
		flex: 1;
		min-width: 0;
		font-size: 18px;
		line-height: 26px;
		word-break: break-all;
	}
	.compact .val {
		font-size: 15px;
	}
	.opts {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 10px 16px;
	}
	.opts .wide {
		grid-column: 1 / -1;
	}
	@media (max-width: 500px) {
		.opts {
			grid-template-columns: 1fr;
		}
	}
</style>
