<script lang="ts">
	import FileText from '@lucide/svelte/icons/file-text';
	import { tileColor, tileLetter } from '#lib/tile.js';
	import type { ItemType } from '#lib/vault/types.js';

	let { name, type, large = false }: { name: string; type: ItemType; large?: boolean } = $props();
</script>

{#if type === 'secure_note'}
	<span class="tile note" class:lg={large} aria-hidden="true"><FileText size={large ? 22 : 18} /></span>
{:else}
	<span class="tile" class:lg={large} style="background: {tileColor(name)}" aria-hidden="true">{tileLetter(name)}</span>
{/if}
