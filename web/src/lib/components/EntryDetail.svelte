<script lang="ts">
	// Tampilan detail entri (DESIGN.md layar 04). Rahasia tersamar default; salin memakai copySecret.
	import Copy from '@lucide/svelte/icons/copy';
	import Eye from '@lucide/svelte/icons/eye';
	import EyeOff from '@lucide/svelte/icons/eye-off';
	import Pencil from '@lucide/svelte/icons/pencil';
	import Star from '@lucide/svelte/icons/star';
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
	import ShieldCheck from '@lucide/svelte/icons/shield-check';
	import ShieldAlert from '@lucide/svelte/icons/shield-alert';
	import ChevronLeft from '@lucide/svelte/icons/chevron-left';
	import EntryTile from './EntryTile.svelte';
	import PwText from './PwText.svelte';
	import TotpCode from './TotpCode.svelte';
	import { copySecret } from '#lib/clipboard.svelte.js';
	import { quickScore } from '#lib/strength.js';
	import { fmtDate, fmtRelative } from '#lib/format.js';
	import type { Entry } from '#lib/vault/types.js';

	interface Props {
		entry: Entry;
		/** Jumlah entri lain yang memakai password yang sama. */
		reused: number;
		onedit: () => void;
		onfavorite: () => void;
		ontrash: () => void;
		onrestore: () => void;
		onpurge: () => void;
		onback: () => void;
	}
	let { entry, reused, onedit, onfavorite, ontrash, onrestore, onpurge, onback }: Props = $props();

	let showPw = $state(false);
	let shownFields: Record<number, boolean> = $state({});
	$effect(() => {
		// Sembunyikan lagi saat pindah entri.
		void entry.id;
		showPw = false;
		shownFields = {};
	});

	const it = $derived(entry.item);
	const inTrash = $derived(entry.deletedAt !== null);
	const score = $derived(quickScore(it.password));
	const typeLabel = $derived(it.type === 'login' ? 'Login' : 'Catatan aman');

	function safeHref(u: string): string | null {
		try {
			const url = new URL(u.includes('://') ? u : `https://${u}`);
			return url.protocol === 'https:' || url.protocol === 'http:' ? url.href : null;
		} catch {
			return null;
		}
	}
</script>

<div class="detail-head">
	<button class="btn-icon back" aria-label="Kembali ke daftar" onclick={onback}><ChevronLeft size={20} /></button>
	<EntryTile name={it.name} type={it.type} large />
	<div class="grow">
		<h2 class="title">{it.name || '(tanpa nama)'}</h2>
		<div class="muted small row" style="gap: 4px">
			{typeLabel}
			{#if it.favorite}· <Star size={14} fill="currentColor" color="var(--zp-warning)" /> Favorit{/if}
			{#if inTrash}· <span class="badge danger">Di tempat sampah</span>{/if}
		</div>
	</div>
	<div class="actions">
		{#if inTrash}
			<button class="btn btn-secondary sm" onclick={onrestore}><RotateCcw size={16} /> Pulihkan</button>
			<button class="btn btn-danger sm" onclick={onpurge}><Trash2 size={16} /> Hapus permanen</button>
		{:else}
			<button class="btn-icon" class:on={it.favorite} aria-pressed={it.favorite} aria-label="Favorit" title="Favorit" onclick={onfavorite}>
				<Star size={18} fill={it.favorite ? 'currentColor' : 'none'} />
			</button>
			<button class="btn btn-secondary sm" onclick={onedit}><Pencil size={16} /> Edit</button>
			<button class="btn-icon" aria-label="Pindahkan ke tempat sampah" title="Pindahkan ke tempat sampah" onclick={ontrash}><Trash2 size={18} /></button>
		{/if}
	</div>
</div>

<div class="detail-body">
	{#if it.type === 'login' && (it.username || it.password || it.totp)}
		<div class="fieldset">
			{#if it.username}
				<div class="frow">
					<div class="grow"><div class="k">Username</div><div class="v">{it.username}</div></div>
					<div class="acts">
						<button class="btn-icon" aria-label="Salin username" title="Salin username (Ctrl B)" onclick={() => copySecret(it.username, 'Username')}><Copy size={18} /></button>
					</div>
				</div>
			{/if}
			{#if it.password}
				<div class="frow">
					<div class="grow">
						<div class="k">Password</div>
						<div class="v">{#if showPw}<PwText value={it.password} />{:else}<span class="dots">••••••••••••</span>{/if}</div>
					</div>
					{#if reused > 0}
						<span class="badge warning" title="Password yang sama dipakai di entri lain"><ShieldAlert size={14} /> Dipakai ulang ({reused})</span>
					{:else if score >= 3}
						<span class="badge accent"><ShieldCheck size={14} /> Kuat</span>
					{:else}
						<span class="badge warning"><ShieldAlert size={14} /> {score === 2 ? 'Cukup' : 'Lemah'}</span>
					{/if}
					<div class="acts">
						<button class="btn-icon" class:on={showPw} aria-label={showPw ? 'Sembunyikan' : 'Tampilkan'} title={showPw ? 'Sembunyikan' : 'Tampilkan'} onclick={() => (showPw = !showPw)}>
							{#if showPw}<EyeOff size={18} />{:else}<Eye size={18} />{/if}
						</button>
						<button class="btn-icon" aria-label="Salin password" title="Salin password (Ctrl C)" onclick={() => copySecret(it.password, 'Password')}><Copy size={18} /></button>
					</div>
				</div>
			{/if}
			{#if it.totp}
				<div class="frow">
					<div class="grow"><div class="k">Kode verifikasi (TOTP)</div><TotpCode secret={it.totp} /></div>
				</div>
			{/if}
		</div>
	{/if}

	{#if it.urls.length}
		<div class="fieldset">
			{#each it.urls as u, i (i)}
				{@const href = safeHref(u)}
				<div class="frow">
					<div class="grow"><div class="k">Website</div><div class="v ell">{u}</div></div>
					<div class="acts">
						{#if href}<a class="btn-icon" {href} target="_blank" rel="noopener noreferrer" aria-label="Buka" title="Buka di tab baru"><ExternalLink size={18} /></a>{/if}
						<button class="btn-icon" aria-label="Salin URL" title="Salin URL" onclick={() => copySecret(u, 'URL')}><Copy size={18} /></button>
					</div>
				</div>
			{/each}
		</div>
	{/if}

	{#if it.fields.length}
		<div class="fieldset">
			{#each it.fields as f, i (i)}
				<div class="frow">
					<div class="grow">
						<div class="k">{f.name || 'Field'}</div>
						<div class="v" class:mono={f.hidden && shownFields[i]}>{#if f.hidden && !shownFields[i]}<span class="dots">••••••••</span>{:else}{f.value}{/if}</div>
					</div>
					<div class="acts">
						{#if f.hidden}
							<button class="btn-icon" aria-label="Tampilkan" title="Tampilkan" onclick={() => (shownFields[i] = !shownFields[i])}>
								{#if shownFields[i]}<EyeOff size={18} />{:else}<Eye size={18} />{/if}
							</button>
						{/if}
						<button class="btn-icon" aria-label="Salin" title="Salin" onclick={() => copySecret(f.value, f.name || 'Field')}><Copy size={18} /></button>
					</div>
				</div>
			{/each}
		</div>
	{/if}

	{#if it.notes}
		<div class="fieldset">
			<div class="frow" style="align-items: flex-start">
				<div class="grow"><div class="k">{it.type === 'secure_note' ? 'Isi catatan' : 'Catatan'}</div><div class="v notes">{it.notes}</div></div>
				<div class="acts"><button class="btn-icon" aria-label="Salin catatan" title="Salin catatan" onclick={() => copySecret(it.notes, 'Catatan')}><Copy size={18} /></button></div>
			</div>
		</div>
	{/if}

	<div class="meta-line">
		<span>Dibuat {fmtDate(it.created || entry.createdAt)}</span>
		<span>Diubah {fmtRelative(it.modified || entry.updatedAt)}</span>
		{#if it.type === 'login' && it.password_changed}<span>Password diganti {fmtDate(it.password_changed)}</span>{/if}
		{#if inTrash && entry.deletedAt}<span>Dihapus {fmtRelative(entry.deletedAt)}</span>{/if}
	</div>
</div>

<style>
	.title {
		overflow-wrap: break-word;
	}
	.small {
		font-size: var(--zp-text-sm);
	}
	.v.notes {
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}
	.v.ell {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.v {
		overflow-wrap: anywhere;
	}
</style>
