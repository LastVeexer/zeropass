<script lang="ts">
	// Kerangka aplikasi setelah vault terbuka: sidebar (desktop), tab bar (ponsel), auto-lock.
	import Shield from '@lucide/svelte/icons/shield';
	import LayoutGrid from '@lucide/svelte/icons/layout-grid';
	import Star from '@lucide/svelte/icons/star';
	import Globe from '@lucide/svelte/icons/globe';
	import FileText from '@lucide/svelte/icons/file-text';
	import WandSparkles from '@lucide/svelte/icons/wand-sparkles';
	import Archive from '@lucide/svelte/icons/archive';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import Settings from '@lucide/svelte/icons/settings';
	import Clock from '@lucide/svelte/icons/clock';
	import Lock from '@lucide/svelte/icons/lock';
	import { page } from '$app/state';
	import { onMount, type Snippet } from 'svelte';
	import { session } from '#lib/vault/session.svelte.js';
	import { lockTimer, startAutoLock, stopAutoLock } from '#lib/vault/autolock.svelte.js';
	import { fmtCountdown } from '#lib/format.js';

	let { children }: { children: Snippet } = $props();

	onMount(() => {
		startAutoLock();
		return stopAutoLock;
	});

	const active = $derived(session.entries.filter((e) => e.deletedAt === null));
	const counts = $derived({
		all: active.length,
		fav: active.filter((e) => e.item.favorite).length,
		login: active.filter((e) => e.item.type === 'login').length,
		note: active.filter((e) => e.item.type === 'secure_note').length,
		trash: session.entries.length - active.length
	});

	const path = $derived(page.url.pathname);
	const filter = $derived(page.url.searchParams.get('f') ?? 'all');
	const on = (p: string, f?: string) => path === p && (f === undefined || filter === f);

	function onkeydown(e: KeyboardEvent) {
		if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'l') {
			e.preventDefault();
			session.lock('manual');
		}
	}
</script>

<svelte:window {onkeydown} />

{#snippet nav(href: string, label: string, Icon: typeof Star, isOn: boolean, count?: number)}
	<a class="nav-item" class:on={isOn} {href} aria-current={isOn ? 'page' : undefined} title={label}>
		<Icon size={18} /><span class="lbl">{label}</span>{#if count !== undefined}<span class="count">{count}</span>{/if}
	</a>
{/snippet}

<div class="app">
	<aside class="sidebar" aria-label="Navigasi">
		<div class="brand"><span class="logo"><Shield size={18} /></span><span>ZeroPass</span></div>
		{@render nav('/vault', 'Semua item', LayoutGrid, on('/vault', 'all'), counts.all)}
		{@render nav('/vault?f=fav', 'Favorit', Star, on('/vault', 'fav'), counts.fav)}
		<div class="nav-label"><h4>Tipe</h4></div>
		{@render nav('/vault?f=login', 'Login', Globe, on('/vault', 'login'), counts.login)}
		{@render nav('/vault?f=note', 'Catatan aman', FileText, on('/vault', 'note'), counts.note)}
		<div class="nav-sep"></div>
		{@render nav('/generator', 'Generator', WandSparkles, on('/generator'))}
		{@render nav('/backup', 'Backup & ekspor', Archive, on('/backup'))}
		{@render nav('/vault?f=trash', 'Tempat sampah', Trash2, on('/vault', 'trash'), counts.trash)}
		{@render nav('/settings', 'Pengaturan', Settings, on('/settings'))}
		<div class="lockbox">
			<div class="timer" title="Auto-lock"><Clock size={16} /><span>Auto-lock dalam {fmtCountdown(lockTimer.secondsLeft)}</span></div>
			<button class="btn btn-secondary block" onclick={() => session.lock('manual')} title="Kunci vault (Ctrl L)">
				<Lock size={16} /><span class="lbl">Kunci vault</span> <span class="kbd" style="margin-left: auto">Ctrl L</span>
			</button>
		</div>
	</aside>
	<main class="main">
		{@render children()}
	</main>
	<nav class="tabbar" aria-label="Navigasi">
		<a href="/vault" class:on={path === '/vault'}><LayoutGrid size={20} />Vault</a>
		<a href="/generator" class:on={path === '/generator'}><WandSparkles size={20} />Generator</a>
		<a href="/settings" class:on={path === '/settings' || path === '/backup'}><Settings size={20} />Pengaturan</a>
		<button onclick={() => session.lock('manual')}><Lock size={20} />Kunci</button>
	</nav>
</div>
