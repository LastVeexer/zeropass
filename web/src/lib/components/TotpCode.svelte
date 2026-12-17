<script lang="ts">
	// Kode TOTP entri: dihitung di browser (zp-crypto WASM), diperbarui tiap detik.
	import Copy from '@lucide/svelte/icons/copy';
	import { onDestroy } from 'svelte';
	import { session } from '#lib/vault/session.svelte.js';
	import { copySecret } from '#lib/clipboard.svelte.js';

	let { secret }: { secret: string } = $props();
	let code = $state('');
	let left = $state(0);
	let period = $state(30);
	let invalid = $state(false);

	async function tick() {
		const zp = await session.crypto();
		try {
			const [c, l, p] = zp.totpNow(secret, Date.now());
			code = c;
			left = Number(l);
			period = Number(p);
			invalid = false;
		} catch {
			invalid = true;
		}
	}
	$effect(() => {
		void secret;
		tick();
	});
	const t = setInterval(tick, 1000);
	onDestroy(() => clearInterval(t));
	const C = 2 * Math.PI * 9;
	const pretty = $derived(code.length === 6 ? `${code.slice(0, 3)} ${code.slice(3)}` : code.length === 8 ? `${code.slice(0, 4)} ${code.slice(4)}` : code);
</script>

{#if invalid}
	<span class="err">Kunci TOTP tidak valid</span>
{:else}
	<div class="row grow">
		<span class="mono totp" class:warn={left < 5}>{pretty}</span>
		<span class="grow"></span>
		<svg class="ring" viewBox="0 0 22 22" aria-hidden="true">
			<circle class="bg" cx="11" cy="11" r="9" style="stroke: var(--zp-surface-3)" />
			<circle class="fg" cx="11" cy="11" r="9" stroke-dasharray={C} stroke-dashoffset={C * (1 - left / period)} style={left < 5 ? 'stroke: var(--zp-warning)' : ''} />
		</svg>
		<span class="subtle" style="font-size: var(--zp-text-sm)">{left} dtk</span>
		<button type="button" class="btn-icon" aria-label="Salin kode" title="Salin kode" onclick={(e) => { e.stopPropagation(); copySecret(code, 'Kode'); }}>
			<Copy size={18} />
		</button>
	</div>
{/if}

<style>
	.totp {
		font-size: 22px;
		font-weight: 600;
		color: var(--zp-accent);
		letter-spacing: 0.06em;
	}
	.totp.warn {
		color: var(--zp-warning);
	}
</style>
