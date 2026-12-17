<script lang="ts">
	// Input rahasia: tersamar default, tombol mata, opsional tombol salin.
	import Eye from '@lucide/svelte/icons/eye';
	import EyeOff from '@lucide/svelte/icons/eye-off';
	import type { Snippet } from 'svelte';

	interface Props {
		value: string;
		id: string;
		label?: string;
		placeholder?: string;
		autocomplete?: 'off' | 'current-password' | 'new-password';
		invalid?: boolean;
		describedby?: string;
		autofocus?: boolean;
		size?: 'md' | 'lg';
		disabled?: boolean;
		onenter?: () => void;
		trailing?: Snippet;
	}
	let {
		value = $bindable(),
		id,
		label,
		placeholder = '',
		autocomplete = 'off',
		invalid = false,
		describedby,
		autofocus = false,
		size = 'md',
		disabled = false,
		onenter,
		trailing
	}: Props = $props();
	let shown = $state(false);
	let el: HTMLInputElement | undefined = $state();

	$effect(() => {
		if (autofocus) el?.focus();
	});
</script>

<div class="field">
	{#if label}<label for={id}>{label}</label>{/if}
	<div class="input" class:invalid class:lg={size === 'lg'} class:mono={shown}>
		<input
			bind:this={el}
			{id}
			type={shown ? 'text' : 'password'}
			bind:value
			{placeholder}
			{autocomplete}
			{disabled}
			spellcheck="false"
			autocapitalize="off"
			aria-invalid={invalid}
			aria-describedby={describedby}
			onkeydown={(e) => {
				if (e.key === 'Enter' && onenter) {
					e.preventDefault();
					onenter();
				}
			}}
		/>
		{@render trailing?.()}
		<button
			type="button"
			class="btn-icon"
			aria-label={shown ? 'Sembunyikan' : 'Tampilkan'}
			title={shown ? 'Sembunyikan' : 'Tampilkan'}
			onclick={() => (shown = !shown)}
		>
			{#if shown}<EyeOff size={18} />{:else}<Eye size={18} />{/if}
		</button>
	</div>
</div>

<style>
	.lg {
		height: var(--zp-control-h-lg);
		font-size: var(--zp-text-lg);
	}
</style>
