<script lang="ts">
	// Menampilkan Recovery Key (11 grup × 5) dengan tombol salin / unduh / cetak.
	import Copy from '@lucide/svelte/icons/copy';
	import Download from '@lucide/svelte/icons/download';
	import { copySecret } from '#lib/clipboard.svelte.js';

	let { value }: { value: string } = $props();
	const groups = $derived(value.split('-'));

	function download() {
		const text = `ZeroPass Recovery Key\n\n${value}\n\nSimpan di tempat aman dan terpisah dari perangkat Anda.\nSiapa pun yang memegang Recovery Key ini bisa membuka vault Anda.\n`;
		const url = URL.createObjectURL(new Blob([text], { type: 'text/plain' }));
		const a = document.createElement('a');
		a.href = url;
		a.download = 'ZeroPass-Recovery-Key.txt';
		a.click();
		setTimeout(() => URL.revokeObjectURL(url), 1000);
	}
</script>

<div class="recovery-key" aria-label="Recovery Key">
	{#each groups as g, i (i)}<span>{g}</span>{/each}
</div>
<div class="row">
	<button type="button" class="btn btn-secondary sm" onclick={() => copySecret(value, 'Recovery Key')}><Copy size={16} /> Salin</button>
	<button type="button" class="btn btn-secondary sm" onclick={download}><Download size={16} /> Unduh .txt</button>
</div>
