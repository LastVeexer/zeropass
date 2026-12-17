<script lang="ts">
	// Pengukur kekuatan 4 segmen + label teks (status tidak hanya lewat warna).
	import { measure, type Strength } from '#lib/strength.js';

	interface Props {
		password: string;
		userInputs?: string[];
		score?: number;
	}
	let { password, userInputs = [], score = $bindable(0) }: Props = $props();
	let result: Strength = $state({ score: 0, label: '', crackTime: '', warning: '' });
	let seq = 0;

	$effect(() => {
		const pw = password;
		const inputs = userInputs;
		const mine = ++seq;
		measure(pw, inputs).then((r) => {
			if (mine === seq) {
				result = r;
				score = r.score;
			}
		});
	});
	const colorVar = $derived(
		['--zp-danger', '--zp-danger', '--zp-warning', '--zp-info', '--zp-accent'][result.score]
	);
</script>

<div class="strength" data-score={password ? Math.max(result.score, 1) : 0} aria-live="polite">
	<div class="bars"><i></i><i></i><i></i><i></i></div>
	{#if password}
		<div class="meta">
			<b style="color: var({colorVar})">{result.label}</b>
			<span class="subtle">Perkiraan waktu tebak: {result.crackTime}</span>
		</div>
	{/if}
</div>
