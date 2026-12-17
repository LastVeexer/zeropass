<script lang="ts">
	// Password dengan pewarnaan angka/simbol (mono), DESIGN.md §2.1.
	let { value }: { value: string } = $props();
	const parts = $derived(
		[...value].map((c) => ({ c, k: /[0-9]/.test(c) ? 'd' : /[^a-zA-Z0-9\s]/.test(c) ? 's' : '' }))
	);
</script>

<span class="pw">{#each parts as p, i (i)}{#if p.k}<span class={p.k}>{p.c}</span>{:else}{p.c}{/if}{/each}</span>
