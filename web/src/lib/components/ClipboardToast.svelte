<script lang="ts">
	import Check from '@lucide/svelte/icons/check';
	import { toast } from '#lib/clipboard.svelte.js';
	const C = 2 * Math.PI * 9;
</script>

<div class="toast-wrap" role="status" aria-live="polite">
	{#if toast.visible}
		<div class="toast">
			<Check size={16} />
			<span>
				{toast.message}
				{#if toast.total > 0}<b>{toast.remaining} dtk</b>{/if}
			</span>
			{#if toast.total > 0}
				<svg class="ring" viewBox="0 0 22 22" aria-hidden="true">
					<circle class="bg" cx="11" cy="11" r="9" />
					<circle class="fg" cx="11" cy="11" r="9" stroke-dasharray={C} stroke-dashoffset={C * (1 - toast.remaining / toast.total)} />
				</svg>
			{/if}
		</div>
	{/if}
</div>
