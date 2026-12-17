// Alur lengkap: setup → tambah entri → kunci → buka → 2FA → ekspor/impor → pemulihan.
// Butuh server baru (database kosong). ZP_SETUP_TOKEN wajib diisi.
import { createHmac } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { expect, test, type Page } from '@playwright/test';

const MASTER = 'Kuda-Lompat-Biru-Sepeda-Tujuh';
const NEW_MASTER = 'Gunung-Hujan-Merah-Kopi-Sembilan';

function base32(s: string): Buffer {
	const A = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
	let bits = '';
	for (const c of s.replace(/[\s=]/g, '').toUpperCase()) bits += A.indexOf(c).toString(2).padStart(5, '0');
	const out = [];
	for (let i = 0; i + 8 <= bits.length; i += 8) out.push(parseInt(bits.slice(i, i + 8), 2));
	return Buffer.from(out);
}

function totp(secret: string, offsetSteps = 0): string {
	const step = Math.floor(Date.now() / 30_000) + offsetSteps;
	const msg = Buffer.alloc(8);
	msg.writeBigUInt64BE(BigInt(step));
	const h = createHmac('sha1', base32(secret)).update(msg).digest();
	const o = h[h.length - 1] & 15;
	return String((h.readUInt32BE(o) & 0x7fffffff) % 1_000_000).padStart(6, '0');
}

async function unlock(page: Page, pw: string) {
	await page.getByLabel('Master password').fill(pw);
	await page.getByRole('button', { name: 'Buka vault' }).click();
}

test('alur utama ZeroPass', async ({ page }) => {
	const token = process.env.ZP_SETUP_TOKEN;
	test.skip(!token, 'ZP_SETUP_TOKEN belum diisi');
	const errors: string[] = [];
	page.on('pageerror', (e) => errors.push(e.message));
	page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
	page.on('response', (r) => r.status() === 404 && errors.push(`404 ${r.url()}`));

	// ---- setup ----
	await page.goto('/');
	await expect(page).toHaveURL(/\/setup$/);
	await page.getByLabel('Token setup').fill(token!);
	await page.getByLabel('Master password', { exact: true }).fill(MASTER);
	await page.getByLabel('Ulangi master password').fill(MASTER);
	await page.getByLabel('Petunjuk (opsional)').fill('kuda dan sepeda');
	const next = page.getByRole('button', { name: /Lanjut ke Recovery Key/ });
	await expect(next).toBeEnabled({ timeout: 15_000 });
	await next.click();
	await expect(page.locator('.recovery-key span')).toHaveCount(11, { timeout: 15_000 });
	const groups = await page.locator('.recovery-key span').allTextContents();
	const recoveryKey = groups.join('-');
	const label = await page.locator('label[for=check]').textContent();
	const n = Number(label!.match(/ke-(\d+)/)![1]);
	await page.getByLabel(/Ketik grup ke-/).fill(groups[n - 1]);
	await page.getByLabel(/Saya sudah menyimpan/).check();
	await page.getByRole('button', { name: 'Buat vault' }).click();
	await expect(page.getByRole('heading', { name: 'Vault siap' })).toBeVisible();
	await page.getByRole('button', { name: 'Buka vault' }).click();
	await expect(page).toHaveURL(/\/vault/);
	await expect(page.getByRole('heading', { name: 'Vault masih kosong' })).toBeVisible();

	// ---- tambah entri ----
	await page.getByRole('button', { name: 'Tambah login' }).click();
	await page.getByLabel('Nama', { exact: true }).fill('GitHub');
	await page.getByLabel('Username / email').fill('saya@contoh.id');
	await page.getByLabel('Password', { exact: true }).fill('Vx7#pQ!2mK9&wTz4@Lr8');
	await page.getByLabel('Kunci TOTP (2FA)').fill('JBSWY3DPEHPK3PXP');
	await expect(page.getByText('Valid', { exact: true })).toBeVisible();
	await page.keyboard.press('Control+s');
	await expect(page.getByRole('heading', { name: 'GitHub' })).toBeVisible();
	await expect(page.getByText(/^\d{3} \d{3}$/)).toBeVisible();

	await page.getByRole('button', { name: 'Baru' }).click();
	await page.getByLabel('Tipe').selectOption('secure_note');
	await page.getByLabel('Nama', { exact: true }).fill('Wi-Fi tamu');
	await page.getByLabel('Isi catatan').fill('SSID: Rumah\nPassword: tamu123');
	await page.getByRole('button', { name: /Simpan/ }).click();
	await expect(page.getByRole('heading', { name: 'Wi-Fi tamu' })).toBeVisible();

	// ---- cari ----
	await page.keyboard.press('/');
	await page.keyboard.type('git');
	await expect(page.locator('.list').getByRole('option')).toHaveCount(1);
	await expect(page.locator('.list mark').first()).toHaveText(/git/i);
	await page.keyboard.press('Escape');
	await expect(page.locator('.list').getByRole('option')).toHaveCount(2);

	// ---- kunci & buka ----
	await page.locator('body').click();
	await page.keyboard.press('Control+l');
	await expect(page).toHaveURL(/\/unlock/);
	await expect(page.getByText('Petunjuk: kuda dan sepeda')).toBeVisible();
	await unlock(page, 'salah-sekali');
	await expect(page.getByRole('alert')).toContainText(/Master password salah\. \d percobaan lagi/);
	await unlock(page, MASTER);
	await expect(page).toHaveURL(/\/vault/);
	await expect(page.locator('.list').getByRole('option')).toHaveCount(2);

	// ---- 2FA ----
	await page.locator('.sidebar').getByRole('link', { name: 'Pengaturan' }).click();
	await page.getByRole('button', { name: 'Aktifkan' }).click();
	await page.getByRole('dialog').getByLabel('Master password').fill(MASTER);
	await page.getByRole('button', { name: 'Lanjut' }).click();
	await expect(page.getByAltText('QR code 2FA')).toBeVisible({ timeout: 15_000 });
	const secret = (await page.getByLabel('Kunci 2FA').inputValue()).replace(/\s/g, '');
	await page.getByLabel('Kode dari aplikasi').fill(totp(secret));
	await page.getByRole('dialog').getByRole('button', { name: 'Aktifkan' }).click();
	await expect(page.getByText('Aktif', { exact: true })).toBeVisible();

	await page.getByRole('button', { name: /Kunci vault/ }).click();
	await unlock(page, MASTER);
	await expect(page.getByRole('heading', { name: 'Verifikasi 2 langkah' })).toBeVisible();
	// Kode langkah berikutnya: menghindari tolakan anti-replay untuk kode yang baru dipakai.
	await page.getByLabel('Digit 1').fill(totp(secret, 1));
	await expect(page).toHaveURL(/\/vault/, { timeout: 15_000 });

	// ---- ekspor .zpx lalu impor (semua duplikat dilewati) ----
	await page.locator('.sidebar').getByRole('link', { name: 'Backup & ekspor' }).click();
	await page.getByRole('button', { name: 'Backup sekarang' }).click();
	await expect(page.getByText('Manual', { exact: true })).toBeVisible();
	await expect(page.getByText('Terverifikasi').first()).toBeVisible();
	await page.getByRole('button', { name: 'Ekspor .zpx' }).click();
	await page.getByLabel('Password ekspor', { exact: true }).fill('Ekspor-Aman-Sekali-2026');
	await page.getByLabel('Ulangi password ekspor').fill('Ekspor-Aman-Sekali-2026');
	const dl = page.waitForEvent('download');
	await page.getByRole('dialog').getByRole('button', { name: 'Ekspor' }).click();
	const file = await (await dl).path();
	expect((await readFile(file)).subarray(0, 4).toString()).toBe('ZPX1');
	await page.locator('input[type=file]').setInputFiles(file);
	await page.getByRole('dialog').getByLabel('Password ekspor').fill('Ekspor-Aman-Sekali-2026');
	await page.getByRole('button', { name: 'Buka' }).click();
	await expect(page.getByRole('dialog')).toContainText('Lewati 2 entri yang sudah ada');
	await expect(page.getByRole('button', { name: 'Impor 0 entri' })).toBeDisabled();
	await page.getByRole('button', { name: 'Batal' }).click();

	// ---- impor CSV Bitwarden ----
	const csv = 'folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp\n,1,login,Email kantor,,,0,https://mail.contoh.id,kerja@contoh.id,Rahasia-Kantor-99,\n';
	await page.locator('input[type=file]').setInputFiles({ name: 'bitwarden.csv', mimeType: 'text/csv', buffer: Buffer.from(csv) });
	await page.getByRole('button', { name: 'Impor 1 entri' }).click();
	await page.locator('.sidebar').getByRole('link', { name: 'Favorit' }).click();
	await expect(page.locator('.list').getByRole('option', { name: /Email kantor/ })).toBeVisible();

	// ---- tempat sampah ----
	await page.locator('.sidebar').getByRole('link', { name: 'Semua item' }).click();
	await page.locator('.list').getByRole('option', { name: /Wi-Fi tamu/ }).click();
	await page.getByRole('button', { name: 'Pindahkan ke tempat sampah' }).click();
	await page.locator('.sidebar').getByRole('link', { name: 'Tempat sampah' }).click();
	await page.locator('.list').getByRole('option', { name: /Wi-Fi tamu/ }).click();
	await page.getByRole('button', { name: 'Pulihkan' }).click();
	await page.locator('.sidebar').getByRole('link', { name: 'Semua item' }).click();
	await expect(page.locator('.list').getByRole('option')).toHaveCount(3);

	// ---- pemulihan dengan Recovery Key ----
	await page.getByRole('button', { name: /Kunci vault/ }).click();
	await page.getByRole('link', { name: /Pakai Recovery Key/ }).click();
	await page.getByLabel('Recovery Key').fill(recoveryKey.toLowerCase().replaceAll('-', ' '));
	await page.getByLabel('Master password baru', { exact: true }).fill(NEW_MASTER);
	await page.getByLabel('Ulangi master password baru').fill(NEW_MASTER);
	const rec = page.getByRole('button', { name: 'Pulihkan vault' });
	await expect(rec).toBeEnabled({ timeout: 15_000 });
	await rec.click();
	await expect(page).toHaveURL(/\/vault/, { timeout: 20_000 });
	await expect(page.locator('.list').getByRole('option')).toHaveCount(3);

	// Master password baru berlaku; 2FA dimatikan oleh pemulihan.
	await page.getByRole('button', { name: /Kunci vault/ }).click();
	await unlock(page, NEW_MASTER);
	await expect(page).toHaveURL(/\/vault/, { timeout: 15_000 });

	expect(errors.filter((e) => !/401|403|429/.test(e))).toEqual([]);
});
