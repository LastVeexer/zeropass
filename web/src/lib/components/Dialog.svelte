<script lang="ts">
	// Modal: fokus terjebak di dalam, Esc menutup (kecuali saat proses).
	import type { Snippet } from 'svelte';

	interface Props {
		open: boolean;
		title: string;
		busy?: boolean;
		danger?: boolean;
		children: Snippet;
		footer?: Snippet;
		onclose?: () => void;
	}
	let { open = $bindable(), title, busy = false, children, footer, onclose }: Props = $props();
	let box: HTMLDivElement | undefined = $state();
	let previous: Element | null = null;

	function close() {
		if (busy) return;
		open = false;
		onclose?.();
	}

	$effect(() => {
		if (open && box) {
			previous = document.activeElement;
			const first = box.querySelector<HTMLElement>('input, select, textarea, button:not(.x)');
			first?.focus();
			return () => (previous as HTMLElement | null)?.focus?.();
		}
	});

	function onkeydown(e: KeyboardEvent) {
		if (e.key === 'Escape') {
			e.stopPropagation();
			close();
		} else if (e.key === 'Tab' && box) {
			const f = [...box.querySelectorAll<HTMLElement>('a, button, input, select, textarea, [tabindex]:not([tabindex="-1"])')].filter(
				(el) => !el.hasAttribute('disabled')
			);
			if (!f.length) return;
			const first = f[0];
			const last = f[f.length - 1];
			if (e.shiftKey && document.activeElement === first) {
				e.preventDefault();
				last.focus();
			} else if (!e.shiftKey && document.activeElement === last) {
				e.preventDefault();
				first.focus();
			}
		}
	}
</script>

{#if open}
	<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
	<div class="backdrop" onclick={(e) => e.target === e.currentTarget && close()}>
		<div class="modal" role="dialog" aria-modal="true" aria-labelledby="dlg-title" tabindex="-1" bind:this={box} {onkeydown}>
			<div class="modal-head"><h2 id="dlg-title">{title}</h2></div>
			<div class="modal-body">{@render children()}</div>
			{#if footer}<div class="modal-foot">{@render footer()}</div>{/if}
		</div>
	</div>
{/if}
