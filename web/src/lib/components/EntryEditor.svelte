<script lang="ts">
	// Form tambah/edit entri (DESIGN.md layar 05). Ctrl S simpan, Esc batal.
	import Plus from '@lucide/svelte/icons/plus';
	import X from '@lucide/svelte/icons/x';
	import Eye from '@lucide/svelte/icons/eye';
	import EyeOff from '@lucide/svelte/icons/eye-off';
	import WandSparkles from '@lucide/svelte/icons/wand-sparkles';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import ChevronLeft from '@lucide/svelte/icons/chevron-left';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import EntryTile from './EntryTile.svelte';
	import Generator from './Generator.svelte';
	import StrengthMeter from './StrengthMeter.svelte';
	import { session } from '#lib/vault/session.svelte.js';
	import type { VaultItem } from '#lib/vault/types.js';

	interface Props {
		item: VaultItem;
		isNew: boolean;
		/** Jumlah entri lain yang memakai password yang sedang diketik. */
		reusedCount: (pw: string) => number;
		onsave: (item: VaultItem) => Promise<void>;
		oncancel: () => void;
		ontrash?: () => void;
	}
	let { item = $bindable(), isNew, reusedCount, onsave, oncancel, ontrash }: Props = $props();

	let showPw = $state(false);
	let genOpen = $state(false);
	let busy = $state(false);
	let error = $state('');
	let totpValid: boolean | null = $state(null);
	let nameEl: HTMLInputElement | undefined = $state();

	$effect(() => {
		if (isNew) nameEl?.focus();
	});

	$effect(() => {
		const secret = item.totp.trim();
		if (!secret) {
			totpValid = null;
			return;
		}
		session.crypto().then((zp) => {
			try {
				zp.totpNow(secret, Date.now());
				totpValid = true;
			} catch {
				totpValid = false;
			}
		});
	});

	const reused = $derived(item.password ? reusedCount(item.password) : 0);
	const canSave = $derived(item.name.trim() !== '' && totpValid !== false && !busy);

	async function save() {
		if (!canSave) {
			if (!item.name.trim()) error = 'Nama wajib diisi.';
			return;
		}
		busy = true;
		error = '';
		try {
			item.urls = item.urls.map((u) => u.trim()).filter(Boolean);
			item.fields = item.fields.filter((f) => f.name.trim() || f.value);
			item.totp = item.totp.trim();
			await onsave(item);
		} catch (e) {
			error = e instanceof Error ? e.message : String(e);
		} finally {
			busy = false;
		}
	}

	function onkeydown(e: KeyboardEvent) {
		if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') {
			e.preventDefault();
			save();
		} else if (e.key === 'Escape' && !genOpen) {
			e.preventDefault();
			oncancel();
		} else if (e.key === 'Escape' && genOpen) {
			genOpen = false;
		}
	}
</script>

<svelte:window {onkeydown} />

<form class="editor" onsubmit={(e) => { e.preventDefault(); save(); }}>
	<div class="detail-head">
		<button type="button" class="btn-icon back" aria-label="Batal" onclick={oncancel}><ChevronLeft size={20} /></button>
		<EntryTile name={item.name} type={item.type} large />
		<div class="grow">
			<h2>{isNew ? (item.type === 'login' ? 'Login baru' : 'Catatan baru') : item.type === 'login' ? 'Edit login' : 'Edit catatan'}</h2>
			<div class="muted small">Dienkripsi di browser sebelum disimpan</div>
		</div>
		<div class="actions">
			<button type="button" class="btn btn-ghost sm" onclick={oncancel} disabled={busy}>Batal</button>
			<button class="btn btn-primary sm" disabled={!canSave}>
				{#if busy}<LoaderCircle class="spin" size={16} />{/if} Simpan <span class="kbd kbd-on-accent">Ctrl S</span>
			</button>
		</div>
	</div>

	<div class="detail-body" style="gap: 16px">
		<div class="two">
			<div class="field">
				<label for="e-name">Nama</label>
				<div class="input"><input id="e-name" bind:this={nameEl} bind:value={item.name} maxlength="200" autocomplete="off" placeholder="mis. Gmail" /></div>
			</div>
			<div class="field">
				<label for="e-type">Tipe</label>
				<div class="input"><select id="e-type" bind:value={item.type}><option value="login">Login</option><option value="secure_note">Catatan aman</option></select></div>
			</div>
		</div>

		{#if item.type === 'login'}
			<div class="field">
				<label for="e-user">Username / email</label>
				<div class="input"><input id="e-user" bind:value={item.username} autocomplete="off" spellcheck="false" autocapitalize="off" /></div>
			</div>

			<div class="field">
				<label for="e-pw">Password</label>
				<div class="pwrow">
					<div class="input grow" class:mono={showPw}>
						<input id="e-pw" type={showPw ? 'text' : 'password'} bind:value={item.password} autocomplete="new-password" spellcheck="false" autocapitalize="off" />
						<button type="button" class="btn-icon" class:on={showPw} aria-label={showPw ? 'Sembunyikan' : 'Tampilkan'} onclick={() => (showPw = !showPw)}>
							{#if showPw}<EyeOff size={18} />{:else}<Eye size={18} />{/if}
						</button>
					</div>
					<button type="button" class="btn btn-secondary" aria-expanded={genOpen} onclick={() => (genOpen = !genOpen)}><WandSparkles size={16} /> Generate</button>
					{#if genOpen}
						<div class="popover" role="dialog" aria-label="Generator password">
							<Generator compact onuse={(pw) => { item.password = pw; showPw = true; genOpen = false; }} />
						</div>
					{/if}
				</div>
				{#if item.password}
					<StrengthMeter password={item.password} userInputs={[item.name, item.username]} />
					{#if reused > 0}<span class="hint error">Password ini juga dipakai di {reused} entri lain.</span>{/if}
				{/if}
			</div>

			<div class="field">
				<span class="label">Website</span>
				{#each item.urls as _, i (i)}
					<div class="input">
						<input bind:value={item.urls[i]} placeholder="https://" autocomplete="off" spellcheck="false" autocapitalize="off" aria-label={`URL ${i + 1}`} />
						<button type="button" class="btn-icon" aria-label="Hapus URL" onclick={() => item.urls.splice(i, 1)}><X size={16} /></button>
					</div>
				{/each}
				<button type="button" class="link" onclick={() => item.urls.push('')}><Plus size={14} /> {item.urls.length ? 'Tambah URL lain' : 'Tambah URL'}</button>
			</div>

			<div class="field">
				<label for="e-totp">Kunci TOTP (2FA)</label>
				<div class="input mono" class:invalid={totpValid === false}>
					<input id="e-totp" bind:value={item.totp} autocomplete="off" spellcheck="false" autocapitalize="off" placeholder="Secret Base32 atau otpauth://…" />
					{#if totpValid === true}<span class="badge accent">Valid</span>{:else if totpValid === false}<span class="badge danger">Tidak valid</span>{/if}
				</div>
				<span class="hint">Tempel secret atau URI otpauth://. Scan QR akan hadir setelah v1.0.</span>
			</div>
		{/if}

		<div class="field">
			<label for="e-notes">{item.type === 'secure_note' ? 'Isi catatan' : 'Catatan'}</label>
			<div class="input textarea"><textarea id="e-notes" bind:value={item.notes} rows={item.type === 'secure_note' ? 10 : 4}></textarea></div>
		</div>

		<div class="field">
			<span class="label">Field tambahan</span>
			{#each item.fields as f, i (i)}
				<div class="frow-edit">
					<div class="input" style="width: 34%"><input bind:value={f.name} placeholder="Nama" aria-label="Nama field" autocomplete="off" /></div>
					<div class="input grow" class:mono={f.hidden}>
						<input type={f.hidden ? 'password' : 'text'} bind:value={f.value} placeholder="Nilai" aria-label="Nilai field" autocomplete="off" spellcheck="false" />
					</div>
					<label class="row small" title="Sembunyikan nilai"><input type="checkbox" class="cb" bind:checked={f.hidden} /> Rahasia</label>
					<button type="button" class="btn-icon" aria-label="Hapus field" onclick={() => item.fields.splice(i, 1)}><X size={16} /></button>
				</div>
			{/each}
			<button type="button" class="link" onclick={() => item.fields.push({ name: '', value: '', hidden: false })}><Plus size={14} /> Tambah field</button>
		</div>

		{#if error}<p class="err" role="alert">{error}</p>{/if}

		<div class="foot">
			<label class="row"><input type="checkbox" class="cb" bind:checked={item.favorite} /> Favorit</label>
			{#if !isNew && ontrash}
				<button type="button" class="btn btn-danger sm" onclick={ontrash}><Trash2 size={16} /> Pindahkan ke tempat sampah</button>
			{/if}
		</div>
	</div>
</form>

<style>
	.editor {
		display: contents;
	}
	.small {
		font-size: var(--zp-text-sm);
	}
	.two {
		display: grid;
		grid-template-columns: 1fr 180px;
		gap: 12px;
	}
	.pwrow {
		display: flex;
		gap: 8px;
		position: relative;
	}
	.pwrow .popover {
		top: calc(100% + 8px);
		right: 0;
	}
	.frow-edit {
		display: flex;
		gap: 8px;
		align-items: center;
	}
	.foot {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding-top: 4px;
	}
	.label {
		font-size: var(--zp-text-sm);
		font-weight: 500;
		color: var(--zp-text-muted);
	}
	.link {
		align-self: flex-start;
		display: inline-flex;
		align-items: center;
		gap: 6px;
		font-size: var(--zp-text-sm);
		color: var(--zp-accent);
		background: none;
		border: 0;
		padding: 2px 0;
		cursor: pointer;
	}
	.kbd-on-accent {
		border-color: rgba(0, 0, 0, 0.2);
		color: inherit;
		background: transparent;
	}
	@media (max-width: 600px) {
		.two {
			grid-template-columns: 1fr;
		}
		.frow-edit {
			flex-wrap: wrap;
		}
	}
</style>
