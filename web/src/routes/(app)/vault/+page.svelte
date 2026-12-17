<script lang="ts">
	// Vault: daftar + detail/edit (DESIGN.md layar 04, 04b, 04c, 05).
	// Status layar ada di URL (?f=filter&id=…&edit=1 / &new=login) supaya tombol Back bekerja.
	import Plus from '@lucide/svelte/icons/plus';
	import Search from '@lucide/svelte/icons/search';
	import Star from '@lucide/svelte/icons/star';
	import X from '@lucide/svelte/icons/x';
	import Upload from '@lucide/svelte/icons/upload';
	import ShieldCheck from '@lucide/svelte/icons/shield-check';
	import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { tick, untrack } from 'svelte';
	import EntryTile from '#lib/components/EntryTile.svelte';
	import EntryDetail from '#lib/components/EntryDetail.svelte';
	import EntryEditor from '#lib/components/EntryEditor.svelte';
	import Dialog from '#lib/components/Dialog.svelte';
	import { session } from '#lib/vault/session.svelte.js';
	import { emptyItem, type Entry, type ItemType, type VaultItem } from '#lib/vault/types.js';
	import { prefs, savePrefs } from '#lib/prefs.svelte.js';
	import { copySecret, showToast } from '#lib/clipboard.svelte.js';
	import { hostLabel } from '#lib/format.js';

	type Filter = 'all' | 'fav' | 'login' | 'note' | 'trash';
	const TITLES: Record<Filter, string> = {
		all: 'Semua item',
		fav: 'Favorit',
		login: 'Login',
		note: 'Catatan aman',
		trash: 'Tempat sampah'
	};

	let query = $state('');
	let searchEl: HTMLInputElement | undefined = $state();
	let listEl: HTMLDivElement | undefined = $state();
	let draft: VaultItem | null = $state(null);
	let confirmPurge = $state(false);
	let confirmEmpty = $state(false);
	let busy = $state(false);

	const params = $derived(page.url.searchParams);
	const filter = $derived((['all', 'fav', 'login', 'note', 'trash'].includes(params.get('f') ?? '') ? params.get('f') : 'all') as Filter);
	const selectedId = $derived(params.get('id'));
	const editing = $derived(params.get('edit') === '1');
	const newType = $derived(params.get('new') as ItemType | null);
	const selected = $derived(selectedId ? session.get(selectedId) : undefined);

	const collator = new Intl.Collator('id-ID', { sensitivity: 'base', numeric: true });
	const q = $derived(query.trim().toLowerCase());

	function matches(e: Entry): boolean {
		if (!q) return true;
		const it = e.item;
		return (
			it.name.toLowerCase().includes(q) ||
			it.username.toLowerCase().includes(q) ||
			it.urls.some((u) => u.toLowerCase().includes(q)) ||
			(it.type === 'secure_note' && it.notes.toLowerCase().includes(q))
		);
	}

	const visible = $derived.by(() => {
		const list = session.entries.filter((e) => {
			if (filter === 'trash') return e.deletedAt !== null;
			if (e.deletedAt !== null) return false;
			if (filter === 'fav') return e.item.favorite;
			if (filter === 'login') return e.item.type === 'login';
			if (filter === 'note') return e.item.type === 'secure_note';
			return true;
		});
		const found = list.filter(matches);
		found.sort((a, b) =>
			prefs.sort === 'updated'
				? (b.item.modified || b.updatedAt) - (a.item.modified || a.updatedAt)
				: collator.compare(a.item.name, b.item.name)
		);
		return found;
	});

	// Favorit di atas (kecuali saat mencari, di tampilan Favorit, atau di tempat sampah).
	const groups = $derived.by(() => {
		if (q || filter === 'fav' || filter === 'trash') return [{ title: '', items: visible }];
		const fav = visible.filter((e) => e.item.favorite);
		const rest = visible.filter((e) => !e.item.favorite);
		const restTitle = prefs.sort === 'name' ? 'A – Z' : 'Terbaru diubah';
		return fav.length
			? [
					{ title: 'Favorit', items: fav },
					{ title: restTitle, items: rest }
				].filter((g) => g.items.length)
			: [{ title: '', items: rest }];
	});
	const flat = $derived(groups.flatMap((g) => g.items));

	/** Hitung pemakaian password yang sama (deteksi password dipakai ulang). */
	const pwCount = $derived.by(() => {
		const m = new Map<string, number>();
		for (const e of session.entries) {
			if (e.deletedAt === null && e.item.type === 'login' && e.item.password) {
				m.set(e.item.password, (m.get(e.item.password) ?? 0) + 1);
			}
		}
		return m;
	});
	const reusedFor = (pw: string, selfId: string | null) => {
		const n = pwCount.get(pw) ?? 0;
		const self = selfId ? session.get(selfId) : undefined;
		return Math.max(0, n - (self && self.deletedAt === null && self.item.password === pw ? 1 : 0));
	};

	// Siapkan salinan yang bisa diedit saat masuk mode edit/baru.
	$effect(() => {
		const [t, ed, id] = [newType, editing, selectedId];
		untrack(() => {
			const cur = id ? session.get(id) : undefined;
			if (t) draft = emptyItem(t === 'secure_note' ? 'secure_note' : 'login');
			else if (ed && cur) draft = structuredClone($state.snapshot(cur.item));
			else draft = null;
		});
	});

	function nav(changes: Record<string, string | null>, replace = false) {
		const u = new URL(page.url.href);
		for (const [k, v] of Object.entries(changes)) {
			if (v === null) u.searchParams.delete(k);
			else u.searchParams.set(k, v);
		}
		goto(`${u.pathname}${u.search}`, { replace, reset: false });
	}

	const select = (id: string) => nav({ id, edit: null, new: null }, !!selectedId);
	const back = () => nav({ id: null, edit: null, new: null });

	async function save(item: VaultItem) {
		const id = await session.save(newType ? null : selectedId, item);
		showToast(newType ? 'Entri ditambahkan.' : 'Perubahan disimpan.');
		nav({ id, edit: null, new: null }, true);
	}

	async function run(fn: () => Promise<unknown>, ok?: string) {
		busy = true;
		try {
			await fn();
			if (ok) showToast(ok);
		} catch (e) {
			showToast(e instanceof Error ? e.message : String(e));
		} finally {
			busy = false;
		}
	}

	async function toggleFavorite(e: Entry) {
		await run(() => session.save(e.id, { ...e.item, favorite: !e.item.favorite }));
	}

	async function trash(e: Entry) {
		const idx = flat.findIndex((x) => x.id === e.id);
		await run(() => session.trash(e.id), 'Dipindahkan ke tempat sampah.');
		const next = flat.filter((x) => x.id !== e.id)[Math.min(idx, flat.length - 2)];
		nav({ id: next?.id ?? null, edit: null }, true);
	}

	async function purge() {
		if (!selected) return;
		const id = selected.id;
		await run(() => session.purge(id), 'Dihapus permanen.');
		confirmPurge = false;
		nav({ id: null }, true);
	}

	async function emptyTrash() {
		const ids = session.entries.filter((e) => e.deletedAt !== null).map((e) => e.id);
		await run(async () => {
			for (const id of ids) await session.purge(id);
		}, 'Tempat sampah dikosongkan.');
		confirmEmpty = false;
		nav({ id: null }, true);
	}

	function highlight(text: string): { t: string; m: boolean }[] {
		if (!q || !text) return [{ t: text, m: false }];
		const out: { t: string; m: boolean }[] = [];
		const lower = text.toLowerCase();
		let i = 0;
		for (;;) {
			const j = lower.indexOf(q, i);
			if (j < 0) break;
			if (j > i) out.push({ t: text.slice(i, j), m: false });
			out.push({ t: text.slice(j, j + q.length), m: true });
			i = j + q.length;
		}
		if (i < text.length) out.push({ t: text.slice(i), m: false });
		return out;
	}

	function subtitle(e: Entry): string {
		if (e.item.type === 'secure_note') return 'Catatan aman';
		return e.item.username || (e.item.urls[0] ? hostLabel(e.item.urls[0]) : '');
	}

	async function move(delta: number) {
		if (!flat.length) return;
		const idx = flat.findIndex((e) => e.id === selectedId);
		const next = flat[Math.max(0, Math.min(flat.length - 1, idx < 0 ? 0 : idx + delta))];
		select(next.id);
		await tick();
		listEl?.querySelector<HTMLElement>(`[data-id="${next.id}"]`)?.scrollIntoView({ block: 'nearest' });
	}

	function typing(t: EventTarget | null) {
		const el = t as HTMLElement | null;
		return !!el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT' || el.isContentEditable);
	}

	function onkeydown(e: KeyboardEvent) {
		if (draft || confirmPurge || confirmEmpty) return; // editor punya pintasannya sendiri
		const mod = e.ctrlKey || e.metaKey;
		const k = e.key.toLowerCase();
		if (e.key === '/' && !typing(e.target)) {
			e.preventDefault();
			searchEl?.focus();
		} else if (e.key === 'Escape') {
			if (query) query = '';
			else if (selectedId) back();
			searchEl?.blur();
		} else if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && (!typing(e.target) || e.target === searchEl)) {
			e.preventDefault();
			move(e.key === 'ArrowDown' ? 1 : -1);
		} else if (mod && k === 'n' && filter !== 'trash') {
			e.preventDefault();
			nav({ new: 'login', id: null, edit: null });
		} else if (mod && k === 'c' && selected && !typing(e.target) && !getSelection()?.toString()) {
			if (selected.item.password) {
				e.preventDefault();
				copySecret(selected.item.password, 'Password');
			}
		} else if (mod && k === 'b' && selected && !typing(e.target)) {
			if (selected.item.username) {
				e.preventDefault();
				copySecret(selected.item.username, 'Username');
			}
		} else if (e.key === 'Enter' && e.target === searchEl && flat.length) {
			select(flat[0].id);
		}
	}

	function setSort(v: 'name' | 'updated') {
		prefs.sort = v;
		savePrefs();
	}

	const trashCount = $derived(session.entries.filter((e) => e.deletedAt !== null).length);
	const isEmptyVault = $derived(session.entries.length === 0);
</script>

<svelte:window {onkeydown} />

<div class="split" class:has-detail={!!(selected || draft)}>
	<section class="list-col" aria-label="Daftar entri">
		<div class="list-head">
			<div class="row">
				<h3>{TITLES[filter]}</h3>
				{#if filter === 'trash'}
					{#if trashCount}<button class="btn btn-ghost sm" onclick={() => (confirmEmpty = true)}>Kosongkan</button>{/if}
				{:else}
					<button class="btn btn-primary sm" onclick={() => nav({ new: filter === 'note' ? 'secure_note' : 'login', id: null, edit: null })} title="Entri baru (Ctrl N)"><Plus size={16} /> Baru</button>
				{/if}
			</div>
			<div class="input">
				<Search size={18} color="var(--zp-text-subtle)" />
				<input bind:this={searchEl} bind:value={query} type="search" placeholder="Cari di vault…" aria-label="Cari di vault" autocomplete="off" spellcheck="false" />
				{#if query}
					<button class="btn-icon" aria-label="Hapus pencarian" onclick={() => (query = '')}><X size={16} /></button>
				{:else}
					<span class="kbd">/</span>
				{/if}
			</div>
			<div class="row">
				<span class="hint">{q ? `${visible.length} hasil` : `${visible.length} item`}</span>
				<label class="hint row" style="gap: 4px">Urut:
					<select class="sort" aria-label="Urutkan" value={prefs.sort} onchange={(e) => setSort((e.currentTarget as HTMLSelectElement).value as 'name' | 'updated')}>
						<option value="name">Nama</option>
						<option value="updated">Terakhir diubah</option>
					</select>
				</label>
			</div>
		</div>
		{#if session.broken.length}
			<div class="banner danger" style="margin: 8px 8px 0"><TriangleAlert size={18} /><p>{session.broken.length} entri gagal didekripsi dan disembunyikan. Pulihkan dari backup jika perlu.</p></div>
		{/if}
		<div class="list" bind:this={listEl} role="listbox" aria-label={TITLES[filter]}>
			{#each groups as g (g.title)}
				{#if g.title}<div class="list-group"><h4>{g.title}</h4></div>{/if}
				{#each g.items as e (e.id)}
					<button class="item" class:on={e.id === selectedId} data-id={e.id} role="option" aria-selected={e.id === selectedId} onclick={() => select(e.id)}>
						<EntryTile name={e.item.name} type={e.item.type} />
						<span class="txt">
							<span class="t">{#each highlight(e.item.name || '(tanpa nama)') as p, i (i)}{#if p.m}<mark>{p.t}</mark>{:else}{p.t}{/if}{/each}</span>
							<span class="s">{#each highlight(subtitle(e)) as p, i (i)}{#if p.m}<mark>{p.t}</mark>{:else}{p.t}{/if}{/each}</span>
						</span>
						{#if e.item.favorite && filter !== 'fav'}<Star class="star" size={14} fill="currentColor" />{/if}
					</button>
				{/each}
			{/each}
			{#if !flat.length}
				<div class="list-empty">
					{#if q}Tidak ada yang cocok dengan “{query.trim()}”.
					{:else if filter === 'trash'}Tempat sampah kosong.
					{:else if filter === 'fav'}Belum ada favorit. Tandai entri dengan bintang.
					{:else if !isEmptyVault}Belum ada entri di sini.
					{/if}
				</div>
			{/if}
		</div>
	</section>

	<section class="detail" aria-label="Detail entri">
		{#if draft}
			<EntryEditor
				bind:item={draft}
				isNew={!!newType}
				reusedCount={(pw) => reusedFor(pw, newType ? null : selectedId)}
				onsave={save}
				oncancel={() => (newType ? back() : nav({ edit: null }, true))}
				ontrash={selected ? () => trash(selected) : undefined}
			/>
		{:else if selected}
			<EntryDetail
				entry={selected}
				reused={reusedFor(selected.item.password, selected.id)}
				onedit={() => nav({ edit: '1' })}
				onfavorite={() => toggleFavorite(selected)}
				ontrash={() => trash(selected)}
				onrestore={() => run(() => session.restore(selected.id), 'Entri dipulihkan.')}
				onpurge={() => (confirmPurge = true)}
				onback={back}
			/>
		{:else if isEmptyVault}
			<div class="empty-detail">
				<div class="stack" style="align-items: center; max-width: 380px">
					<span class="logo big"><ShieldCheck size={26} /></span>
					<h2>Vault masih kosong</h2>
					<p class="muted">Tambahkan login pertama Anda, atau impor dari Bitwarden/Chrome CSV.</p>
					<div class="row">
						<button class="btn btn-primary" onclick={() => nav({ new: 'login' })}><Plus size={16} /> Tambah login</button>
						<a class="btn btn-secondary" href="/backup"><Upload size={16} /> Impor</a>
					</div>
				</div>
			</div>
		{:else}
			<div class="empty-detail">
				<div class="stack" style="align-items: center; gap: 8px">
					<p>Pilih entri di daftar.</p>
					<p class="hint"><span class="kbd">/</span> cari · <span class="kbd">↑</span><span class="kbd">↓</span> pilih · <span class="kbd">Ctrl C</span> salin password · <span class="kbd">Ctrl B</span> salin username</p>
				</div>
			</div>
		{/if}
	</section>
</div>

<Dialog bind:open={confirmPurge} title="Hapus permanen?" busy={busy}>
	<p>“{selected?.item.name}” akan dihapus dari server dan tidak bisa dikembalikan, kecuali dari backup.</p>
	{#snippet footer()}
		<button class="btn btn-ghost" disabled={busy} onclick={() => (confirmPurge = false)}>Batal</button>
		<button class="btn btn-danger-solid" disabled={busy} onclick={purge}>Hapus permanen</button>
	{/snippet}
</Dialog>

<Dialog bind:open={confirmEmpty} title="Kosongkan tempat sampah?" busy={busy}>
	<p>{trashCount} entri akan dihapus permanen dan tidak bisa dikembalikan, kecuali dari backup.</p>
	{#snippet footer()}
		<button class="btn btn-ghost" disabled={busy} onclick={() => (confirmEmpty = false)}>Batal</button>
		<button class="btn btn-danger-solid" disabled={busy} onclick={emptyTrash}>Kosongkan</button>
	{/snippet}
</Dialog>

<style>
	.sort {
		background: transparent;
		border: 0;
		color: var(--zp-text-muted);
		font: inherit;
		cursor: pointer;
	}
	.sort option {
		background: var(--zp-surface-2);
	}
	.item {
		width: 100%;
		text-align: left;
		border: 0;
		background: transparent;
		color: inherit;
		font: inherit;
		cursor: pointer;
	}
	.item .t,
	.item .s {
		display: block;
	}
	.list-head .input input[type='search']::-webkit-search-cancel-button {
		display: none;
	}
	.logo.big {
		width: 56px;
		height: 56px;
		border-radius: 16px;
	}
</style>
