<script lang="ts">
	// Pengaturan (DESIGN.md layar 07, 08): keamanan, auto-lock, tampilan, update.
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
	import Monitor from '@lucide/svelte/icons/monitor';
	import Download from '@lucide/svelte/icons/download';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import ShieldCheck from '@lucide/svelte/icons/shield-check';
	import Check from '@lucide/svelte/icons/check';
	import Clock from '@lucide/svelte/icons/clock';
	import Info from '@lucide/svelte/icons/info';
	import { goto } from '$app/navigation';
	import { onMount } from 'svelte';
	import QRCode from 'qrcode';
	import Dialog from '#lib/components/Dialog.svelte';
	import SecretField from '#lib/components/SecretField.svelte';
	import StrengthMeter from '#lib/components/StrengthMeter.svelte';
	import RecoveryKeyBox from '#lib/components/RecoveryKeyBox.svelte';
	import { session } from '#lib/vault/session.svelte.js';
	import { api, ApiError, type AuditEntry, type SessionInfo, type UpdateSummary } from '#lib/api.js';
	import { prefs, savePrefs, type Theme } from '#lib/prefs.svelte.js';
	import { showToast } from '#lib/clipboard.svelte.js';
	import { fmtDate, fmtDateTime, fmtRelative } from '#lib/format.js';

	let sessions: SessionInfo[] = $state([]);
	let audit: AuditEntry[] = $state([]);
	let showSessions = $state(false);
	let showAudit = $state(false);

	onMount(() => {
		session.refreshAccount().catch(() => {});
		loadSessions();
		loadUpdate();
	});

	// ---------- update (M5) ----------
	let upd: UpdateSummary | null = $state(null);
	let updChecking = $state(false);
	let updOpen = $state(false);
	let updPw = $state('');
	let updBusy = $state(false);
	let updErr = $state('');
	let tokOpen = $state(false);
	let tokVal = $state('');
	let tokBusy = $state(false);
	let tokErr = $state('');
	let showNotes = $state(false);

	async function loadUpdate() {
		upd = await api<UpdateSummary>('GET', '/update').catch(() => null);
	}
	async function checkUpdate() {
		updChecking = true;
		try {
			upd = await api<UpdateSummary>('POST', '/update/check');
			if (upd.check.error) showToast(upd.check.error);
			else if (!upd.check.available) showToast('ZeroPass sudah versi terbaru.');
		} catch (e) {
			showToast(errText(e));
		} finally {
			updChecking = false;
		}
	}
	async function saveToken() {
		tokBusy = true;
		tokErr = '';
		try {
			upd = await api<UpdateSummary>('PUT', '/update/token', { token: tokVal.trim() });
			tokOpen = false;
			tokVal = '';
			showToast('Token GitHub disimpan (terenkripsi di server).');
		} catch (e) {
			tokErr = errText(e);
		} finally {
			tokBusy = false;
		}
	}
	async function removeToken() {
		upd = await api<UpdateSummary>('DELETE', '/update/token').catch(() => upd);
		showToast('Token GitHub dihapus.');
	}
	function openUpdate() {
		updPw = updErr = '';
		updOpen = true;
	}
	async function applyUpdate() {
		if (!upd?.check.latest_version || !updPw) return;
		updBusy = true;
		updErr = '';
		try {
			const auth_key = await session.authKeyFor(updPw);
			const r = await api<{ id: string; version: string }>('POST', '/update/apply', { auth_key });
			updPw = '';
			updOpen = false;
			const from = upd.current;
			// Vault dikunci dulu: server akan restart, kunci tidak boleh tertinggal di memori.
			await session.lock('manual', false);
			goto(`/updating?v=${encodeURIComponent(r.version)}&from=${encodeURIComponent(from)}`, { replace: true });
		} catch (e) {
			updErr = errText(e);
		} finally {
			updBusy = false;
		}
	}
	const JOB_TEXT: Record<string, string> = {
		running: 'Sedang berjalan',
		done: 'Berhasil',
		failed: 'Dibatalkan',
		rolled_back: 'Gagal, versi lama dipulihkan'
	};

	async function loadSessions() {
		sessions = await api<SessionInfo[]>('GET', '/sessions').catch(() => []);
	}
	async function loadAudit() {
		audit = await api<AuditEntry[]>('GET', '/audit?limit=100').catch(() => []);
	}

	function errText(e: unknown): string {
		if (e instanceof ApiError) {
			if (e.code === 'too_many_attempts') return `Terlalu banyak percobaan. Coba lagi dalam ${e.retryAfter ?? 30} detik.`;
			if (e.code === 'login_failed') return 'Master password salah.';
			if (e.code === 'bad_request' && /kode/.test(e.message)) return 'Kode 2FA salah.';
		}
		return e instanceof Error ? e.message : String(e);
	}

	// ---------- ganti master password ----------
	let pwOpen = $state(false);
	let pwCur = $state('');
	let pwNew = $state('');
	let pwNew2 = $state('');
	let pwScore = $state(0);
	let pwBusy = $state(false);
	let pwErr = $state('');
	const pwOk = $derived(!!pwCur && pwScore >= 3 && pwNew === pwNew2 && pwNew !== pwCur);

	async function changePassword() {
		if (!pwOk) return;
		pwBusy = true;
		pwErr = '';
		try {
			await session.changePassword(pwCur, pwNew);
			pwOpen = false;
			showToast('Master password diganti. Sesi di perangkat lain dikeluarkan.');
			loadSessions();
			session.refreshAccount();
		} catch (e) {
			pwErr = errText(e);
		} finally {
			pwBusy = false;
		}
	}
	function openPw() {
		pwCur = pwNew = pwNew2 = pwErr = '';
		pwOpen = true;
	}

	// ---------- 2FA ----------
	let tfOpen = $state(false);
	let tfStep: 'auth' | 'scan' | 'disable' = $state('auth');
	let tfPw = $state('');
	let tfCode = $state('');
	let tfSecret = $state('');
	let tfQr = $state('');
	let tfBusy = $state(false);
	let tfErr = $state('');

	function openTotp() {
		tfPw = tfCode = tfSecret = tfQr = tfErr = '';
		tfStep = session.account?.totp_enabled ? 'disable' : 'auth';
		tfOpen = true;
	}

	async function totpStart() {
		tfBusy = true;
		tfErr = '';
		try {
			const current_auth_key = await session.authKeyFor(tfPw);
			const r = await api<{ secret: string; otpauth_uri: string }>('POST', '/account/totp/setup', { current_auth_key });
			tfSecret = r.secret;
			tfQr = await QRCode.toDataURL(r.otpauth_uri, { margin: 1, width: 208, errorCorrectionLevel: 'M' });
			tfPw = '';
			tfStep = 'scan';
		} catch (e) {
			tfErr = errText(e);
		} finally {
			tfBusy = false;
		}
	}

	async function totpEnable() {
		tfBusy = true;
		tfErr = '';
		try {
			await api('POST', '/account/totp/enable', { code: tfCode.replace(/\s/g, '') });
			tfOpen = false;
			showToast('Verifikasi 2 langkah aktif.');
			session.refreshAccount();
		} catch (e) {
			tfErr = errText(e);
		} finally {
			tfBusy = false;
		}
	}

	async function totpDisable() {
		tfBusy = true;
		tfErr = '';
		try {
			const current_auth_key = await session.authKeyFor(tfPw);
			await api('POST', '/account/totp/disable', { current_auth_key, code: tfCode.replace(/\s/g, '') });
			tfOpen = false;
			showToast('Verifikasi 2 langkah dimatikan.');
			session.refreshAccount();
		} catch (e) {
			tfErr = errText(e);
		} finally {
			tfBusy = false;
		}
	}

	// ---------- Recovery Key baru ----------
	let rkOpen = $state(false);
	let rkPw = $state('');
	let rkKey = $state('');
	let rkSaved = $state(false);
	let rkBusy = $state(false);
	let rkErr = $state('');

	function openRk() {
		rkPw = rkKey = rkErr = '';
		rkSaved = false;
		rkOpen = true;
	}
	async function rotate() {
		rkBusy = true;
		rkErr = '';
		try {
			rkKey = await session.rotateRecoveryKey(rkPw);
			rkPw = '';
		} catch (e) {
			rkErr = errText(e);
		} finally {
			rkBusy = false;
		}
	}
	function closeRk() {
		rkKey = '';
		rkOpen = false;
	}

	// ---------- sesi ----------
	async function revoke(id: number) {
		try {
			await api('DELETE', `/sessions/${id}`);
			showToast('Sesi dikeluarkan.');
			loadSessions();
		} catch (e) {
			showToast(errText(e));
		}
	}

	function device(ua: string): string {
		if (!ua) return 'Perangkat tidak dikenal';
		const os = /Android/.test(ua) ? 'Android' : /iPhone|iPad/.test(ua) ? 'iOS' : /Windows/.test(ua) ? 'Windows' : /Mac OS/.test(ua) ? 'macOS' : /Linux/.test(ua) ? 'Linux' : '';
		const br = /Edg\//.test(ua) ? 'Edge' : /Firefox\//.test(ua) ? 'Firefox' : /Chrome\//.test(ua) ? 'Chrome' : /Safari\//.test(ua) ? 'Safari' : 'Browser';
		return os ? `${br} di ${os}` : br;
	}

	const EVENTS: Record<string, string> = {
		setup: 'Vault dibuat',
		setup_rejected: 'Setup ditolak (token salah)',
		login: 'Berhasil membuka vault',
		login_failed: 'Master password salah',
		login_failed_totp: 'Kode 2FA salah',
		logout: 'Vault dikunci',
		reauth_failed: 'Konfirmasi password gagal',
		password_changed: 'Master password diganti',
		recovery_used: 'Dipulihkan dengan Recovery Key',
		recovery_failed: 'Recovery Key salah',
		recovery_key_rotated: 'Recovery Key baru dibuat',
		session_revoked: 'Sesi dikeluarkan',
		totp_enabled: '2FA diaktifkan',
		totp_disabled: '2FA dimatikan',
		backup_manual: 'Backup manual dibuat',
		update_requested: 'Update dimulai',
		update_token_set: 'Token GitHub diubah',
		update_token_removed: 'Token GitHub dihapus'
	};
	const BAD = new Set(['login_failed', 'login_failed_totp', 'reauth_failed', 'recovery_failed', 'setup_rejected']);

	function setTheme(t: Theme) {
		prefs.theme = t;
		savePrefs();
	}
</script>

<section class="page">
	<div class="page-head"><h1>Pengaturan</h1></div>
	<div class="page-body">
		{#if upd?.check.available && upd.check.latest_version}
			<div class="banner accent upd" role="status">
				<span class="icon"><Download size={18} /></span>
				<div class="grow">
					<div class="t"><b>Update tersedia: v{upd.check.latest_version}</b> <span class="badge accent"><ShieldCheck size={12} /> Tanda tangan valid</span></div>
					<div class="d">{upd.check.notes?.split('\n')[0] ?? ''}{upd.check.released_at ? ` · dirilis ${upd.check.released_at}` : ''}</div>
				</div>
				<button class="btn btn-ghost sm" onclick={() => (showNotes = !showNotes)}>Catatan rilis</button>
				<button class="btn btn-primary sm" disabled={upd.pending} onclick={openUpdate}><Download size={16} /> Update sekarang</button>
			</div>
			{#if showNotes}<pre class="notes card card-pad">{upd.check.notes}</pre>{/if}
		{/if}
		{#if upd?.job && (upd.job.state === 'rolled_back' || upd.job.state === 'failed') && upd.job.version !== upd.current}
			<div class="banner danger" role="alert"><span class="icon"><TriangleAlert size={18} /></span><p><b>Update ke v{upd.job.version} gagal.</b> {upd.job.message}</p></div>
		{/if}
		<div class="section">
			<h4>Keamanan</h4>
			<div class="card">
				<div class="srow">
					<div class="grow"><div class="t">Master password</div><div class="d">Untuk membuka vault; tidak pernah dikirim ke server</div></div>
					<button class="btn btn-secondary sm" onclick={openPw}>Ganti</button>
				</div>
				<div class="srow">
					<div class="grow"><div class="t">Verifikasi 2 langkah (TOTP)</div><div class="d">Minta kode authenticator saat membuka vault</div></div>
					{#if session.account?.totp_enabled}<span class="badge accent">Aktif</span>{:else}<span class="badge">Mati</span>{/if}
					<button class="btn btn-ghost sm" onclick={openTotp}>{session.account?.totp_enabled ? 'Matikan' : 'Aktifkan'}</button>
				</div>
				<div class="srow">
					<div class="grow"><div class="t">Recovery Key</div><div class="d">Membuat yang baru membatalkan Recovery Key lama</div></div>
					<button class="btn btn-secondary sm" onclick={openRk}>Buat baru</button>
				</div>
				<div class="srow">
					<div class="grow"><div class="t">Sesi aktif</div><div class="d">{sessions.length} perangkat{sessions.find((s) => s.current) ? ` · ${device(sessions.find((s) => s.current)!.user_agent)} (ini)` : ''}</div></div>
					<button class="btn btn-ghost sm" aria-expanded={showSessions} onclick={() => { showSessions = !showSessions; if (showSessions) loadSessions(); }}>{showSessions ? 'Tutup' : 'Lihat'}</button>
				</div>
				{#if showSessions}
					{#each sessions as s (s.id)}
						<div class="srow sub">
							<Monitor size={18} color="var(--zp-text-subtle)" />
							<div class="grow">
								<div class="t">{device(s.user_agent)} {#if s.current}<span class="badge accent">Perangkat ini</span>{/if}</div>
								<div class="d">Aktif {fmtRelative(s.last_seen_at)} · masuk {fmtDateTime(s.created_at)}</div>
							</div>
							{#if !s.current}<button class="btn btn-ghost sm" onclick={() => revoke(s.id)}>Keluarkan</button>{/if}
						</div>
					{/each}
				{/if}
			</div>
		</div>

		<div class="section">
			<h4>Auto-lock &amp; clipboard</h4>
			<div class="card">
				<div class="srow">
					<label class="grow" for="s-idle"><div class="t">Kunci otomatis saat tidak aktif</div></label>
					<div class="input sel"><select id="s-idle" bind:value={prefs.autoLockMinutes} onchange={savePrefs}>
						{#each [1, 2, 5, 10, 15, 30] as m (m)}<option value={m}>{m} menit</option>{/each}
					</select></div>
				</div>
				<div class="srow">
					<label class="grow" for="s-hidden"><div class="t">Kunci saat tab disembunyikan</div><div class="d">Setelah tab/aplikasi di latar belakang</div></label>
					<div class="input sel"><select id="s-hidden" bind:value={prefs.lockOnHiddenMinutes} onchange={savePrefs}>
						<option value={0}>Langsung</option>
						{#each [1, 2, 5] as m (m)}<option value={m}>{m} menit</option>{/each}
					</select></div>
				</div>
				<div class="srow">
					<label class="grow" for="s-clip"><div class="t">Bersihkan clipboard</div><div class="d">Setelah menyalin password atau kode</div></label>
					<div class="input sel"><select id="s-clip" bind:value={prefs.clipboardSeconds} onchange={savePrefs}>
						{#each [15, 30, 60, 90] as s (s)}<option value={s}>{s} detik</option>{/each}
						<option value={0}>Tidak pernah</option>
					</select></div>
				</div>
			</div>
			<p class="hint">Sesi di server juga berakhir sendiri setelah 30 menit tanpa aktivitas atau 12 jam sejak login.</p>
		</div>

		<div class="section">
			<h4>Tampilan</h4>
			<div class="card">
				<div class="srow">
					<div class="grow"><div class="t">Tema</div></div>
					<div class="segmented" role="radiogroup" aria-label="Tema">
						{#each [['light', 'Terang'], ['dark', 'Gelap'], ['system', 'Sistem']] as [v, l] (v)}
							<button role="radio" aria-checked={prefs.theme === v} class:on={prefs.theme === v} onclick={() => setTheme(v as Theme)}>{l}</button>
						{/each}
					</div>
				</div>
			</div>
		</div>

		<div class="section">
			<h4>Aktivitas</h4>
			<div class="card">
				<div class="srow">
					<div class="grow"><div class="t">Log keamanan</div><div class="d">Login, login gagal, perubahan password dan 2FA. Tidak berisi data vault.</div></div>
					<button class="btn btn-ghost sm" aria-expanded={showAudit} onclick={() => { showAudit = !showAudit; if (showAudit) loadAudit(); }}>{showAudit ? 'Tutup' : 'Lihat'}</button>
				</div>
				{#if showAudit}
					<div class="table-wrap">
						<table class="table">
							<thead><tr><th>Waktu</th><th>Kejadian</th><th>Perangkat</th></tr></thead>
							<tbody>
								{#each audit as a, i (i)}
									<tr>
										<td class="mono muted nowrap">{fmtDateTime(a.ts)}</td>
										<td>{#if BAD.has(a.event)}<span class="badge danger">{EVENTS[a.event] ?? a.event}</span>{:else}{EVENTS[a.event] ?? a.event}{/if}</td>
										<td class="muted">{device(a.detail)}</td>
									</tr>
								{:else}
									<tr><td colspan="3" class="muted">Belum ada catatan.</td></tr>
								{/each}
							</tbody>
						</table>
					</div>
				{/if}
			</div>
		</div>

		<div class="section">
			<h4>Tentang</h4>
			<div class="card">
				<div class="srow">
					<div class="grow">
						<div class="t">ZeroPass v{session.status?.version ?? '?'}</div>
						<div class="d">Argon2id {session.account ? `${Math.round(session.account.kdf.m_kib / 1024)} MiB · t=${session.account.kdf.t} · p=${session.account.kdf.p}` : ''} · XChaCha20-Poly1305 · vault dibuat {session.account ? fmtDate(session.account.created_at) : '—'}</div>
					</div>
				</div>
				<div class="srow">
					<div class="grow">
						<div class="t">Update</div>
						<div class="d">
							{#if !upd}Status update tidak bisa dimuat.
							{:else if !upd.key_id}Build ini tidak punya kunci rilis, jadi update in-app mati. Pasang versi resmi dari release.ps1.
							{:else if !upd.repo}Repo update belum diatur di config.toml (bagian [update]).
							{:else if !upd.token_set}Isi token GitHub (read-only) agar ZeroPass bisa mengecek rilis di {upd.repo}.
							{:else if upd.pending}Update sedang dipasang oleh ZeroPass Updater…
							{:else if upd.check.error}Cek terakhir gagal: {upd.check.error}
							{:else if upd.check.blocked}v{upd.check.latest_version} tersedia tetapi {upd.check.blocked}.
							{:else if upd.check.checked_at}{upd.check.available ? `v${upd.check.latest_version} tersedia` : 'Sudah versi terbaru'} · dicek {fmtRelative(upd.check.checked_at)}
							{:else}Belum pernah dicek. ZeroPass mengecek otomatis setiap 6 jam.{/if}
						</div>
					</div>
					{#if upd?.key_id && upd.repo && upd.token_set}
						<button class="btn btn-ghost sm" disabled={updChecking} onclick={checkUpdate}>{#if updChecking}<LoaderCircle class="spin" size={16} />{:else}<RefreshCw size={16} />{/if} Cek sekarang</button>
					{/if}
				</div>
				{#if upd?.key_id}
					<div class="srow">
						<div class="grow">
							<div class="t">Token GitHub</div>
							<div class="d">{upd.token_set ? 'Tersimpan, terenkripsi DPAPI di server.' : 'Belum diisi.'} Kunci rilis <span class="mono">{upd.key_id}</span> (Ed25519 + ML-DSA-65).</div>
						</div>
						{#if upd.token_set}<button class="btn btn-ghost sm" onclick={removeToken}>Hapus</button>{/if}
						<button class="btn btn-secondary sm" onclick={() => { tokVal = tokErr = ''; tokOpen = true; }}>{upd.token_set ? 'Ganti' : 'Isi token'}</button>
					</div>
				{/if}
				{#if upd?.job}
					<div class="srow"><div class="grow d" style="margin: 0">Update terakhir (v{upd.job.version}): {JOB_TEXT[upd.job.state] ?? upd.job.state} · {fmtDateTime(upd.job.updated_at)}</div></div>
				{/if}
			</div>
		</div>
	</div>
</section>

<!-- Ganti master password -->
<Dialog bind:open={pwOpen} title="Ganti master password" busy={pwBusy}>
	<form id="f-pw" class="stack" onsubmit={(e) => { e.preventDefault(); changePassword(); }}>
		<SecretField id="pw-cur" label="Master password saat ini" bind:value={pwCur} autocomplete="current-password" />
		<div class="stack" style="gap: 8px">
			<SecretField id="pw-new" label="Master password baru" bind:value={pwNew} autocomplete="new-password" />
			<StrengthMeter password={pwNew} bind:score={pwScore} />
		</div>
		<SecretField id="pw-new2" label="Ulangi master password baru" bind:value={pwNew2} autocomplete="new-password" invalid={pwNew2.length > 0 && pwNew2 !== pwNew} />
		<p class="hint">Isi vault tidak dienkripsi ulang; hanya Vault Key yang dibungkus ulang. Perangkat lain akan dikeluarkan.</p>
		{#if pwErr}<p class="err" role="alert">{pwErr}</p>{/if}
	</form>
	{#snippet footer()}
		<button class="btn btn-ghost" disabled={pwBusy} onclick={() => (pwOpen = false)}>Batal</button>
		<button class="btn btn-primary" form="f-pw" disabled={!pwOk || pwBusy}>{#if pwBusy}<LoaderCircle class="spin" size={16} />{/if} Ganti password</button>
	{/snippet}
</Dialog>

<!-- Update -->
<Dialog bind:open={updOpen} title={`Pasang update v${upd?.check.latest_version ?? ''}`} busy={updBusy}>
	<form id="f-upd" class="stack" onsubmit={(e) => { e.preventDefault(); applyUpdate(); }}>
		<p class="muted small" style="margin-top: -8px">Dari v{upd?.current}{upd?.check.released_at ? ` · dirilis ${upd.check.released_at}` : ''}</p>
		<ul class="checks card card-pad">
			<li><span class="ok"><Check size={14} /></span> Tanda tangan Ed25519 + ML-DSA-65 cocok</li>
			<li><span class="ok"><Check size={14} /></span> Versi lebih baru dari v{upd?.current}</li>
			<li><span class="wait"><Clock size={14} /></span> Backup database dibuat sebelum mengganti program</li>
		</ul>
		{#if upd?.check.notes}<p class="small" style="white-space: pre-line"><b>Yang berubah:</b> <span class="muted">{upd.check.notes}</span></p>{/if}
		<div class="banner info"><span class="icon"><Info size={18} /></span><p>ZeroPass akan offline sekitar 1–2 menit. Jika versi baru gagal start, versi lama dan database dipulihkan otomatis.</p></div>
		<SecretField id="upd-pw" label="Konfirmasi dengan master password" bind:value={updPw} autocomplete="current-password" />
		{#if updErr}<p class="err" role="alert">{updErr}</p>{/if}
	</form>
	{#snippet footer()}
		<button class="btn btn-ghost" disabled={updBusy} onclick={() => (updOpen = false)}>Batal</button>
		<button class="btn btn-primary" form="f-upd" disabled={!updPw || updBusy}>{#if updBusy}<LoaderCircle class="spin" size={16} /> Mengunduh &amp; memverifikasi…{:else}<RefreshCw size={16} /> Update &amp; restart{/if}</button>
	{/snippet}
</Dialog>

<Dialog bind:open={tokOpen} title="Token GitHub untuk update" busy={tokBusy}>
	<form id="f-tok" class="stack" onsubmit={(e) => { e.preventDefault(); saveToken(); }}>
		<p class="small muted">Buat <b>fine-grained token</b> di GitHub → Settings → Developer settings → Personal access tokens: hanya repo <span class="mono">{upd?.repo}</span>, izin <b>Contents: Read-only</b>. Token hanya dipakai untuk membaca rilis.</p>
		<SecretField id="tok" label="Token" bind:value={tokVal} autocomplete="off" />
		{#if tokErr}<p class="err" role="alert">{tokErr}</p>{/if}
	</form>
	{#snippet footer()}
		<button class="btn btn-ghost" disabled={tokBusy} onclick={() => (tokOpen = false)}>Batal</button>
		<button class="btn btn-primary" form="f-tok" disabled={!tokVal.trim() || tokBusy}>{#if tokBusy}<LoaderCircle class="spin" size={16} />{/if} Simpan</button>
	{/snippet}
</Dialog>

<!-- 2FA -->
<Dialog bind:open={tfOpen} title={tfStep === 'disable' ? 'Matikan verifikasi 2 langkah' : 'Aktifkan verifikasi 2 langkah'} busy={tfBusy}>
	{#if tfStep === 'auth'}
		<form id="f-tf" class="stack" onsubmit={(e) => { e.preventDefault(); totpStart(); }}>
			<p class="muted">Konfirmasi master password untuk membuat kunci 2FA baru.</p>
			<SecretField id="tf-pw" label="Master password" bind:value={tfPw} autocomplete="current-password" />
			{#if tfErr}<p class="err" role="alert">{tfErr}</p>{/if}
		</form>
	{:else if tfStep === 'scan'}
		<form id="f-tf" class="stack" onsubmit={(e) => { e.preventDefault(); totpEnable(); }}>
			<p class="muted">Scan QR ini dengan aplikasi authenticator (Google Authenticator, Aegis, 2FAS, dll.), lalu masukkan kode 6 digit.</p>
			<div class="qr"><img src={tfQr} alt="QR code 2FA" width="208" height="208" /></div>
			<div class="field">
				<span class="label">Atau masukkan kunci manual</span>
				<div class="input mono"><input readonly value={tfSecret.replace(/(.{4})/g, '$1 ').trim()} aria-label="Kunci 2FA" /></div>
			</div>
			<div class="field">
				<label for="tf-code">Kode dari aplikasi</label>
				<div class="input mono lg"><input id="tf-code" bind:value={tfCode} inputmode="numeric" maxlength="7" autocomplete="one-time-code" /></div>
			</div>
			{#if tfErr}<p class="err" role="alert">{tfErr}</p>{/if}
		</form>
	{:else}
		<form id="f-tf" class="stack" onsubmit={(e) => { e.preventDefault(); totpDisable(); }}>
			<div class="banner warning"><TriangleAlert size={18} /><p>Tanpa 2FA, siapa pun yang tahu master password dan ada di tailnet Anda bisa membuka vault.</p></div>
			<SecretField id="tf-pw2" label="Master password" bind:value={tfPw} autocomplete="current-password" />
			<div class="field">
				<label for="tf-code2">Kode 2FA saat ini</label>
				<div class="input mono"><input id="tf-code2" bind:value={tfCode} inputmode="numeric" maxlength="7" autocomplete="one-time-code" /></div>
			</div>
			{#if tfErr}<p class="err" role="alert">{tfErr}</p>{/if}
		</form>
	{/if}
	{#snippet footer()}
		<button class="btn btn-ghost" disabled={tfBusy} onclick={() => (tfOpen = false)}>Batal</button>
		{#if tfStep === 'auth'}
			<button class="btn btn-primary" form="f-tf" disabled={!tfPw || tfBusy}>{#if tfBusy}<LoaderCircle class="spin" size={16} />{/if} Lanjut</button>
		{:else if tfStep === 'scan'}
			<button class="btn btn-primary" form="f-tf" disabled={tfCode.replace(/\s/g, '').length !== 6 || tfBusy}>Aktifkan</button>
		{:else}
			<button class="btn btn-danger-solid" form="f-tf" disabled={!tfPw || tfCode.replace(/\s/g, '').length !== 6 || tfBusy}>{#if tfBusy}<LoaderCircle class="spin" size={16} />{/if} Matikan 2FA</button>
		{/if}
	{/snippet}
</Dialog>

<!-- Recovery Key baru -->
<Dialog bind:open={rkOpen} title="Buat Recovery Key baru" busy={rkBusy || (!!rkKey && !rkSaved)} onclose={closeRk}>
	{#if !rkKey}
		<form id="f-rk" class="stack" onsubmit={(e) => { e.preventDefault(); rotate(); }}>
			<div class="banner warning"><TriangleAlert size={18} /><p>Recovery Key lama langsung tidak berlaku. Pastikan Anda bisa menyimpan yang baru sekarang.</p></div>
			<SecretField id="rk-pw" label="Master password" bind:value={rkPw} autocomplete="current-password" />
			{#if rkErr}<p class="err" role="alert">{rkErr}</p>{/if}
		</form>
	{:else}
		<div class="stack">
			<p class="muted">Ditampilkan sekali ini saja. Simpan di tempat aman, terpisah dari perangkat ini.</p>
			<RecoveryKeyBox value={rkKey} />
			<label class="checkbox"><input type="checkbox" class="cb" bind:checked={rkSaved} /> Saya sudah menyimpan Recovery Key baru.</label>
		</div>
	{/if}
	{#snippet footer()}
		{#if !rkKey}
			<button class="btn btn-ghost" disabled={rkBusy} onclick={() => (rkOpen = false)}>Batal</button>
			<button class="btn btn-primary" form="f-rk" disabled={!rkPw || rkBusy}>{#if rkBusy}<LoaderCircle class="spin" size={16} />{/if} Buat Recovery Key</button>
		{:else}
			<button class="btn btn-primary" disabled={!rkSaved} onclick={closeRk}>Selesai</button>
		{/if}
	{/snippet}
</Dialog>

<style>
	.upd { align-items: center; margin-bottom: 24px; }
	.upd .t { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
	.upd .d { color: var(--zp-text-muted); }
	.notes { white-space: pre-wrap; font-family: inherit; margin: -12px 0 24px; }
	.checks { list-style: none; margin: 0; display: grid; gap: 10px; }
	.checks li { display: flex; gap: 10px; align-items: center; }
	.checks .ok, .checks .wait { display: inline-grid; place-items: center; width: 22px; height: 22px; border-radius: 50%; }
	.checks .ok { background: var(--zp-accent-soft); color: var(--zp-accent); }
	.checks .wait { color: var(--zp-text-subtle); border: 1px solid var(--zp-border); }
	.sel {
		width: 160px;
		height: 34px;
	}
	.srow.sub {
		background: var(--zp-surface-2);
	}
	.srow label.grow {
		cursor: default;
	}
	.qr {
		display: grid;
		place-items: center;
		padding: 12px;
		background: #fff;
		border-radius: var(--zp-radius-md);
		width: max-content;
		margin: 0 auto;
	}
	.qr img {
		display: block;
		image-rendering: pixelated;
	}
	.label {
		font-size: var(--zp-text-sm);
		font-weight: 500;
		color: var(--zp-text-muted);
	}
	.table-wrap {
		overflow-x: auto;
		border-top: 1px solid var(--zp-border);
	}
	.nowrap {
		white-space: nowrap;
	}
</style>
