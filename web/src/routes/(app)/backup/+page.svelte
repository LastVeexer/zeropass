<script lang="ts">
	// Backup & ekspor (DESIGN.md layar 09). Semua berkas dibaca/dibuat di browser.
	import Upload from '@lucide/svelte/icons/upload';
	import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import FileLock from '@lucide/svelte/icons/file-lock';
	import Dialog from '#lib/components/Dialog.svelte';
	import SecretField from '#lib/components/SecretField.svelte';
	import StrengthMeter from '#lib/components/StrengthMeter.svelte';
	import { session } from '#lib/vault/session.svelte.js';
	import { exportCsv, importCsv } from '#lib/csv.js';
	import { normalizeItem, type VaultItem } from '#lib/vault/types.js';
	import { showToast } from '#lib/clipboard.svelte.js';
	import { api, ApiError, type BackupList } from '#lib/api.js';
	import { fmtDateTime, fmtRelative } from '#lib/format.js';
	import { onMount } from 'svelte';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';

	// ---------- backup server ----------
	let backups = $state<BackupList | null>(null);
	let backupBusy = $state(false);
	let showAll = $state(false);
	const KIND: Record<string, string> = { auto: 'Otomatis', manual: 'Manual', 'pre-restore': 'Sebelum restore', 'pre-update': 'Sebelum update' };
	const kindLabel = (k: string) => KIND[k] ?? (k.startsWith('pre-migrate') ? 'Sebelum migrasi' : k);
	const fmtSize = (n: number) => (n < 1024 * 1024 ? `${Math.max(1, Math.round(n / 1024))} KB` : `${(n / 1048576).toFixed(1).replace('.', ',')} MB`);
	const lastAuto = $derived(backups?.items.find((b) => b.kind === 'auto'));
	const shown = $derived(backups ? (showAll ? backups.items : backups.items.slice(0, 5)) : []);

	async function loadBackups() {
		backups = await api<BackupList>('GET', '/backups').catch(() => null);
	}
	onMount(loadBackups);

	async function backupNow() {
		backupBusy = true;
		try {
			await api('POST', '/backups');
			showToast('Backup dibuat dan diverifikasi.');
			await loadBackups();
		} catch (e) {
			showToast(e instanceof ApiError && e.code === 'too_many_attempts' ? `Tunggu ${e.retryAfter ?? 60} detik sebelum backup lagi.` : e instanceof Error ? e.message : String(e));
		} finally {
			backupBusy = false;
		}
	}

	const active = $derived(session.entries.filter((e) => e.deletedAt === null));
	const stamp = () => new Date().toISOString().slice(0, 10).replace(/-/g, '');

	function download(data: BlobPart, name: string, type: string) {
		const url = URL.createObjectURL(new Blob([data], { type }));
		const a = document.createElement('a');
		a.href = url;
		a.download = name;
		a.click();
		setTimeout(() => URL.revokeObjectURL(url), 1000);
	}

	// ---------- ekspor .zpx ----------
	let zpxOpen = $state(false);
	let zpxPw = $state('');
	let zpxPw2 = $state('');
	let zpxScore = $state(0);
	let zpxBusy = $state(false);
	let zpxErr = $state('');
	const zpxOk = $derived(zpxScore >= 3 && zpxPw === zpxPw2 && !zpxBusy);

	async function exportZpx() {
		zpxBusy = true;
		zpxErr = '';
		try {
			const zp = await session.crypto();
			await new Promise((r) => setTimeout(r, 40));
			const payload = JSON.stringify({
				format: 'zeropass-export',
				version: 1,
				exported_at: Date.now(),
				items: active.map((e) => $state.snapshot(e.item))
			});
			const sealed = zp.exportSeal(zpxPw, new TextEncoder().encode(payload));
			download(sealed as Uint8Array<ArrayBuffer>, `zeropass-${stamp()}.zpx`, 'application/octet-stream');
			zpxOpen = false;
			showToast(`${active.length} entri diekspor ke .zpx.`);
		} catch (e) {
			zpxErr = e instanceof Error ? e.message : String(e);
		} finally {
			zpxBusy = false;
			zpxPw = zpxPw2 = '';
		}
	}

	// ---------- ekspor CSV ----------
	let csvOpen = $state(false);
	let csvPw = $state('');
	let csvTyped = $state('');
	let csvBusy = $state(false);
	let csvErr = $state('');

	async function exportCsvFile() {
		csvBusy = true;
		csvErr = '';
		try {
			const ok = await session.verifyMasterPassword(csvPw);
			if (!ok) {
				csvErr = 'Master password salah.';
				return;
			}
			download(exportCsv(active.map((e) => e.item)), `zeropass-${stamp()}.csv`, 'text/csv;charset=utf-8');
			csvOpen = false;
			showToast('CSV diunduh. Hapus berkasnya setelah dipakai.', 6);
		} finally {
			csvBusy = false;
			csvPw = '';
		}
	}

	// ---------- impor ----------
	let dragging = $state(false);
	let fileInput: HTMLInputElement | undefined = $state();
	let pending = $state<{ name: string; items: VaultItem[]; skipped: number; format: string } | null>(null);
	let zpxFile = $state<{ name: string; data: Uint8Array } | null>(null);
	let zpxImportPw = $state('');
	let impOpen = $state(false);
	let impBusy = $state(false);
	let impErr = $state('');
	let impProgress = $state(0);
	let skipDupes = $state(true);

	const key = (it: VaultItem) => `${it.type}\u0000${it.name.toLowerCase()}\u0000${it.username.toLowerCase()}\u0000${it.password}`;
	const existing = $derived(new Set(active.map((e) => key(e.item))));
	const toImport = $derived(pending ? (skipDupes ? pending.items.filter((it) => !existing.has(key(it))) : pending.items) : []);
	const dupes = $derived(pending ? pending.items.length - pending.items.filter((it) => !existing.has(key(it))).length : 0);

	const FORMATS: Record<string, string> = { bitwarden: 'Bitwarden CSV', chrome: 'Chrome / Edge CSV', zeropass: 'ZeroPass CSV', zpx: 'ZeroPass .zpx' };

	async function readFile(f: File) {
		impErr = '';
		pending = null;
		zpxFile = null;
		zpxImportPw = '';
		if (f.size > 20 * 1024 * 1024) {
			impErr = 'Berkas terlalu besar (maks 20 MB).';
			impOpen = true;
			return;
		}
		const bytes = new Uint8Array(await f.arrayBuffer());
		const isZpx = bytes.length > 4 && new TextDecoder().decode(bytes.slice(0, 4)) === 'ZPX1';
		if (isZpx) {
			zpxFile = { name: f.name, data: bytes };
		} else {
			const r = importCsv(new TextDecoder().decode(bytes));
			if (r.format === 'unknown') impErr = 'Format tidak dikenali. Didukung: Bitwarden CSV, Chrome/Edge CSV, ZeroPass CSV, dan .zpx.';
			else pending = { name: f.name, items: r.items, skipped: r.skipped, format: r.format };
		}
		impOpen = true;
	}

	async function openZpx() {
		if (!zpxFile) return;
		impBusy = true;
		impErr = '';
		try {
			const zp = await session.crypto();
			await new Promise((r) => setTimeout(r, 40));
			let plain: Uint8Array;
			try {
				plain = zp.exportOpen(zpxImportPw, zpxFile.data);
			} catch {
				impErr = 'Password ekspor salah atau berkas rusak.';
				return;
			}
			const json = JSON.parse(new TextDecoder().decode(plain));
			plain.fill(0);
			if (json?.format !== 'zeropass-export' || !Array.isArray(json.items)) throw new Error('Isi .zpx tidak dikenali.');
			pending = { name: zpxFile.name, items: json.items.map((x: Partial<VaultItem>) => normalizeItem(x)), skipped: 0, format: 'zpx' };
			zpxFile = null;
		} catch (e) {
			impErr = e instanceof Error ? e.message : String(e);
		} finally {
			impBusy = false;
			zpxImportPw = '';
		}
	}

	async function runImport() {
		impBusy = true;
		impErr = '';
		impProgress = 0;
		let done = 0;
		try {
			for (const it of toImport) {
				const now = Date.now();
				await session.save(null, { ...it, created: it.created || now, modified: now });
				done++;
				impProgress = done;
			}
			showToast(`${done} entri diimpor.`);
			impOpen = false;
			pending = null;
		} catch (e) {
			impErr = `Berhenti setelah ${done} entri: ${e instanceof Error ? e.message : String(e)}`;
		} finally {
			impBusy = false;
		}
	}

	function onDrop(e: DragEvent) {
		e.preventDefault();
		dragging = false;
		const f = e.dataTransfer?.files?.[0];
		if (f) readFile(f);
	}
</script>

<section class="page">
	<div class="page-head">
		<div>
			<h1>Backup &amp; ekspor</h1>
			<p class="muted">Ekspor dan impor diproses di browser. Server tidak pernah melihat isi vault.</p>
		</div>
	</div>
	<div class="page-body">
		<div class="section">
			<h4>Backup otomatis di Optiplex</h4>
			<div class="card">
				<div class="srow">
					<div class="grow">
						<div class="t">Backup harian</div>
						<div class="d">
							{#if lastAuto}Terakhir {fmtRelative(lastAuto.created_at)} · {/if}disimpan {backups?.retention_days ?? 30} hari (7 terbaru selalu disimpan). Isinya terenkripsi.
						</div>
					</div>
					<button class="btn btn-ghost sm" aria-label="Muat ulang daftar" title="Muat ulang" onclick={loadBackups}><RefreshCw size={16} /></button>
					<button class="btn btn-secondary sm" disabled={backupBusy} onclick={backupNow}>{#if backupBusy}<LoaderCircle class="spin" size={16} />{/if} Backup sekarang</button>
				</div>
				{#if backups && backups.items.length}
					<div class="table-wrap">
						<table class="table">
							<thead><tr><th>Waktu</th><th>Jenis</th><th>Ukuran</th><th>Status</th></tr></thead>
							<tbody>
								{#each shown as b (b.name)}
									<tr title={b.name}>
										<td class="nowrap">{fmtDateTime(b.created_at)}</td>
										<td class="muted">{kindLabel(b.kind)}</td>
										<td class="mono muted">{fmtSize(b.size)}</td>
										<td><span class="badge accent">Terverifikasi</span></td>
									</tr>
								{/each}
							</tbody>
						</table>
					</div>
					{#if backups.items.length > 5}
						<button class="link-row" onclick={() => (showAll = !showAll)}>{showAll ? 'Tampilkan lebih sedikit' : `Tampilkan semua (${backups.items.length})`}</button>
					{/if}
				{:else if backups}
					<div class="srow"><div class="grow d" style="margin: 0">Belum ada backup. Backup otomatis pertama dibuat dalam satu jam setelah server berjalan.</div></div>
				{/if}
				<div class="srow" style="border-top: 1px solid var(--zp-border)">
					<div class="grow d" style="margin: 0">Folder: <span class="mono">{backups?.dir ?? '…'}</span>. Pemulihan dilakukan di Optiplex dengan <span class="mono">restore.ps1</span>, supaya tidak bisa dipicu dari browser. Salin folder ini berkala ke flashdisk atau cloud.</div>
				</div>
			</div>
		</div>

		<div class="section">
			<h4>Ekspor</h4>
			<div class="card">
				<div class="srow">
					<div class="grow"><div class="t">Ekspor terenkripsi (.zpx)</div><div class="d">Dikunci dengan password ekspor terpisah. Aman disimpan di flashdisk atau cloud.</div></div>
					<button class="btn btn-secondary sm" disabled={!active.length} onclick={() => { zpxErr = ''; zpxOpen = true; }}>Ekspor .zpx</button>
				</div>
				<div class="srow">
					<div class="grow"><div class="t">Ekspor CSV (tidak terenkripsi)</div><div class="d">Semua password terbaca siapa pun yang memegang berkas. Hapus setelah dipakai.</div></div>
					<button class="btn btn-danger sm" disabled={!active.length} onclick={() => { csvErr = ''; csvTyped = ''; csvOpen = true; }}>Ekspor CSV…</button>
				</div>
			</div>
		</div>

		<div class="section">
			<h4>Impor</h4>
			<!-- svelte-ignore a11y_no_static_element_interactions -->
			<div
				class="dropzone"
				class:drag={dragging}
				ondragover={(e) => { e.preventDefault(); dragging = true; }}
				ondragleave={() => (dragging = false)}
				ondrop={onDrop}
			>
				<Upload size={22} color="var(--zp-text-subtle)" />
				<div class="grow">
					<div style="font-weight: 500">Tarik berkas CSV atau .zpx ke sini</div>
					<div class="hint">Didukung: Bitwarden CSV, Chrome/Edge CSV, ZeroPass CSV dan .zpx. Berkas dibaca di browser, tidak diunggah mentah.</div>
				</div>
				<button class="btn btn-secondary sm" onclick={() => fileInput?.click()}>Pilih berkas</button>
				<input
					bind:this={fileInput}
					type="file"
					accept=".csv,.zpx,text/csv"
					hidden
					onchange={(e) => {
						const f = (e.currentTarget as HTMLInputElement).files?.[0];
						if (f) readFile(f);
						(e.currentTarget as HTMLInputElement).value = '';
					}}
				/>
			</div>
			<p class="hint">Setelah impor dari CSV, hapus berkas CSV aslinya dan kosongkan Recycle Bin.</p>
		</div>
	</div>
</section>

<Dialog bind:open={zpxOpen} title="Ekspor terenkripsi (.zpx)" busy={zpxBusy}>
	<form id="f-zpx" class="stack" onsubmit={(e) => { e.preventDefault(); if (zpxOk) exportZpx(); }}>
		<p class="muted">{active.length} entri (tanpa tempat sampah) akan dienkripsi dengan password ekspor. Simpan password ini; tanpa itu berkas tidak bisa dibuka.</p>
		<div class="stack" style="gap: 8px">
			<SecretField id="zpx-pw" label="Password ekspor" bind:value={zpxPw} autocomplete="new-password" />
			<StrengthMeter password={zpxPw} bind:score={zpxScore} />
		</div>
		<SecretField id="zpx-pw2" label="Ulangi password ekspor" bind:value={zpxPw2} autocomplete="new-password" invalid={zpxPw2.length > 0 && zpxPw2 !== zpxPw} />
		{#if zpxErr}<p class="err" role="alert">{zpxErr}</p>{/if}
	</form>
	{#snippet footer()}
		<button class="btn btn-ghost" disabled={zpxBusy} onclick={() => (zpxOpen = false)}>Batal</button>
		<button class="btn btn-primary" form="f-zpx" disabled={!zpxOk}>{#if zpxBusy}<LoaderCircle class="spin" size={16} /> Mengenkripsi…{:else}<FileLock size={16} /> Ekspor{/if}</button>
	{/snippet}
</Dialog>

<Dialog bind:open={csvOpen} title="Ekspor CSV tidak terenkripsi" busy={csvBusy}>
	<form id="f-csv" class="stack" onsubmit={(e) => { e.preventDefault(); if (csvPw && csvTyped === 'EKSPOR') exportCsvFile(); }}>
		<div class="banner danger"><TriangleAlert size={18} /><p><b>Semua password akan tersimpan sebagai teks biasa.</b> Siapa pun yang mendapat berkas ini bisa membaca seluruh isi vault Anda.</p></div>
		<SecretField id="csv-pw" label="Master password" bind:value={csvPw} autocomplete="current-password" />
		<div class="field">
			<label for="csv-typed">Ketik <b class="mono">EKSPOR</b> untuk melanjutkan</label>
			<div class="input mono"><input id="csv-typed" bind:value={csvTyped} autocomplete="off" spellcheck="false" /></div>
		</div>
		{#if csvErr}<p class="err" role="alert">{csvErr}</p>{/if}
	</form>
	{#snippet footer()}
		<button class="btn btn-ghost" disabled={csvBusy} onclick={() => (csvOpen = false)}>Batal</button>
		<button class="btn btn-danger-solid" form="f-csv" disabled={!csvPw || csvTyped !== 'EKSPOR' || csvBusy}>{#if csvBusy}<LoaderCircle class="spin" size={16} />{/if} Unduh CSV</button>
	{/snippet}
</Dialog>

<Dialog bind:open={impOpen} title="Impor" busy={impBusy}>
	<div class="stack">
		{#if zpxFile}
			<form id="f-imp" class="stack" onsubmit={(e) => { e.preventDefault(); if (zpxImportPw) openZpx(); }}>
				<p class="muted">Berkas <span class="mono">{zpxFile.name}</span> terenkripsi. Masukkan password ekspornya.</p>
				<SecretField id="imp-pw" label="Password ekspor" bind:value={zpxImportPw} autocomplete="off" />
			</form>
		{:else if pending}
			<p><b>{toImport.length}</b> entri akan ditambahkan dari <span class="mono">{pending.name}</span> ({FORMATS[pending.format] ?? pending.format}).</p>
			{#if pending.skipped}<p class="hint">{pending.skipped} baris dilewati karena kosong atau tipenya tidak didukung.</p>{/if}
			{#if dupes}
				<label class="checkbox"><input type="checkbox" class="cb" bind:checked={skipDupes} /> Lewati {dupes} entri yang sudah ada (nama, username dan password sama)</label>
			{/if}
			{#if impBusy}<p class="hint">Mengenkripsi dan menyimpan… {impProgress}/{toImport.length}</p>{/if}
		{/if}
		{#if impErr}<p class="err" role="alert">{impErr}</p>{/if}
	</div>
	{#snippet footer()}
		<button class="btn btn-ghost" disabled={impBusy} onclick={() => { impOpen = false; pending = null; zpxFile = null; }}>{pending || zpxFile ? 'Batal' : 'Tutup'}</button>
		{#if zpxFile}
			<button class="btn btn-primary" form="f-imp" disabled={!zpxImportPw || impBusy}>{#if impBusy}<LoaderCircle class="spin" size={16} />{/if} Buka</button>
		{:else if pending}
			<button class="btn btn-primary" disabled={!toImport.length || impBusy} onclick={runImport}>{#if impBusy}<LoaderCircle class="spin" size={16} />{/if} Impor {toImport.length} entri</button>
		{/if}
	{/snippet}
</Dialog>

<style>
	.table-wrap {
		overflow-x: auto;
		border-top: 1px solid var(--zp-border);
	}
	.nowrap {
		white-space: nowrap;
	}
	.link-row {
		width: 100%;
		padding: 10px;
		border: 0;
		border-top: 1px solid var(--zp-border);
		background: transparent;
		color: var(--zp-accent);
		font: inherit;
		font-size: var(--zp-text-sm);
		cursor: pointer;
	}
	.dropzone.drag {
		border-color: var(--zp-accent);
		background: var(--zp-accent-soft);
	}
</style>
