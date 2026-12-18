<script lang="ts">
	// Layar proses update (DESIGN.md layar 08b). Server sudah mengunduh,
	// memverifikasi, dan membuat backup sebelum halaman ini dibuka; sisanya
	// dikerjakan task "ZeroPass Updater". Halaman ini hanya memantau /api/health.
	import Check from '@lucide/svelte/icons/check';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
	import { page } from '$app/state';
	import { onMount } from 'svelte';

	const target = page.url.searchParams.get('v') ?? '';
	const from = page.url.searchParams.get('from') ?? '';

	// 0..4 langkah selesai; 2 = menunggu updater, 3 = server mati/restart.
	let done = $state(2);
	let failed = $state('');
	let slow = $state(false);

	async function healthVersion(): Promise<string | null> {
		try {
			const r = await fetch('/api/health', { cache: 'no-store' });
			if (!r.ok) return null;
			return ((await r.json()) as { version?: string }).version ?? null;
		} catch {
			return null;
		}
	}

	onMount(() => {
		const started = Date.now();
		let sawDown = false;
		let stop = false;
		(async () => {
			while (!stop) {
				const v = await healthVersion();
				if (v === null) {
					sawDown = true;
					done = 3;
				} else if (v === target) {
					done = 4;
					// Muat ulang penuh: UI versi baru ikut terpakai. Vault sudah terkunci.
					setTimeout(() => location.replace('/unlock'), 1200);
					return;
				} else if (sawDown && v === from) {
					failed = 'Update gagal. Versi lama dan database sudah dipulihkan otomatis. Detailnya ada di Pengaturan setelah membuka vault.';
					return;
				}
				// Updater berjalan tiap menit; lebih dari 3 menit tanpa restart berarti ada yang salah.
				if (!sawDown && Date.now() - started > 3 * 60_000) slow = true;
				if (Date.now() - started > 10 * 60_000) {
					failed = 'Update tidak selesai dalam 10 menit. Buka vault lalu periksa Pengaturan → Update.';
					return;
				}
				await new Promise((r) => setTimeout(r, 2000));
			}
		})();
		return () => (stop = true);
	});

	const steps = ['Mengunduh dan memverifikasi rilis', 'Membuat backup database', 'Mengganti program dan restart', 'Health check versi baru'];
</script>

<div class="auth">
	<div class="card card-pad stack upd">
		<div>
			<h1>Memperbarui ke v{target}</h1>
			<p class="muted small">Jangan tutup tab ini. Halaman akan memuat ulang sendiri.</p>
		</div>
		{#if failed}
			<div class="banner danger" role="alert"><span class="icon"><TriangleAlert size={18} /></span><p>{failed}</p></div>
			<a class="btn btn-secondary" href="/unlock" onclick={(e) => { e.preventDefault(); location.replace('/unlock'); }}>Buka vault</a>
		{:else}
			<ol class="steps">
				{#each steps as s, i (i)}
					<li class:now={i === done} class:todo={i > done}>
						{#if i < done}<span class="dot ok"><Check size={14} /></span>
						{:else if i === done}<span class="dot"><LoaderCircle class="spin" size={18} /></span>
						{:else}<span class="dot"></span>{/if}
						{s}
					</li>
				{/each}
			</ol>
			<div class="bar"><span style="width: {Math.min(100, (done / 4) * 100 + 8)}%"></span></div>
			{#if slow}
				<div class="banner warning"><span class="icon"><TriangleAlert size={18} /></span><p>Updater belum mengambil update ini. Pastikan task <b>ZeroPass Updater</b> terpasang (jalankan ulang install.ps1 di Optiplex).</p></div>
			{/if}
			<p class="muted small">Vault sudah terkunci. Setelah update, buka dengan master password seperti biasa.</p>
		{/if}
	</div>
</div>

<style>
	.upd { width: 520px; max-width: calc(100% - 32px); }
	.steps { list-style: none; margin: 0; padding: 0; display: grid; gap: 14px; }
	.steps li { display: flex; gap: 12px; align-items: center; }
	.steps li.now { font-weight: 600; }
	.steps li.todo { color: var(--zp-text-subtle); }
	.dot { display: inline-grid; place-items: center; width: 22px; height: 22px; border-radius: 50%; border: 1px solid var(--zp-border); color: var(--zp-accent); }
	.dot.ok { background: var(--zp-accent); border-color: var(--zp-accent); color: var(--zp-bg, #0a0d12); }
	.bar { height: 4px; border-radius: 2px; background: var(--zp-border); overflow: hidden; }
	.bar span { display: block; height: 100%; background: var(--zp-accent); transition: width 0.4s; }
</style>
