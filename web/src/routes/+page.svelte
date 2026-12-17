<script lang="ts">
	import { onMount } from 'svelte';
	import { loadCrypto } from '#lib/crypto/index.js';

	let status = $state('Memuat modul kripto…');

	onMount(async () => {
		const zp = await loadCrypto();
		status = `ZeroPass · zp-crypto v${zp.version()} siap. Antarmuka dibangun di milestone M3.`;
	});
</script>

<main>
	<h1>ZeroPass</h1>
	<p>{status}</p>
</main>
