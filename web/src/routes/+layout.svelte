<script lang="ts">
	// Layout akar: memuat gaya & font lokal, menyiapkan sesi, dan mengarahkan
	// ke layar yang sesuai status (setup / unlock / vault).
	import '@fontsource/inter/400.css';
	import '@fontsource/inter/500.css';
	import '@fontsource/inter/600.css';
	import '@fontsource/inter/700.css';
	import '@fontsource/jetbrains-mono/400.css';
	import '@fontsource/jetbrains-mono/600.css';
	import '#lib/styles/zeropass.css';
	import '#lib/styles/app.css';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { onMount, type Snippet } from 'svelte';
	import ShieldAlert from '@lucide/svelte/icons/shield-alert';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import ClipboardToast from '#lib/components/ClipboardToast.svelte';
	import { session } from '#lib/vault/session.svelte.js';
	import { applyTheme, prefs } from '#lib/prefs.svelte.js';

	let { children }: { children: Snippet } = $props();

	onMount(() => {
		applyTheme();
		const mq = matchMedia('(prefers-color-scheme: light)');
		mq.addEventListener('change', applyTheme);
		session.init();
		return () => mq.removeEventListener('change', applyTheme);
	});

	$effect(() => {
		void prefs.theme;
		applyTheme();
	});

	const AUTH = ['/setup', '/unlock', '/recover'];
	// Halaman yang boleh dibuka saat vault terkunci (/updating: layar proses update).
	const LOCKED_OK = ['/unlock', '/recover', '/updating'];
	$effect(() => {
		const path = page.url.pathname;
		const phase = session.phase;
		if (phase === 'setup' && path !== '/setup') goto('/setup', { replace: true });
		else if (phase === 'locked' && !LOCKED_OK.includes(path)) goto('/unlock', { replace: true });
		else if (phase === 'unlocked' && (AUTH.includes(path) || path === '/')) goto('/vault', { replace: true });
	});

	const ready = $derived(
		(session.phase === 'setup' && page.url.pathname === '/setup') ||
			(session.phase === 'locked' && LOCKED_OK.includes(page.url.pathname)) ||
			(session.phase === 'unlocked' && !AUTH.includes(page.url.pathname) && page.url.pathname !== '/')
	);
</script>

{#if session.phase === 'error'}
	<div class="auth">
		<div class="card card-pad stack" style="width: 440px; max-width: calc(100% - 32px)">
			<ShieldAlert size={28} color="var(--zp-danger)" />
			<h1>ZeroPass tidak bisa dimuat</h1>
			<p class="muted">{session.bootError}</p>
			<button class="btn btn-secondary" onclick={() => location.reload()}>Coba lagi</button>
		</div>
	</div>
{:else if !ready}
	<div class="center-screen" aria-busy="true"><LoaderCircle class="spin" size={28} color="var(--zp-text-subtle)" /></div>
{:else}
	{@render children()}
{/if}
<ClipboardToast />
