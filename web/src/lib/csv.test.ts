import { describe, expect, it } from 'vitest';
import { exportCsv, importCsv, parseCsv, toCsv } from './csv';
import { emptyItem } from './vault/types';

describe('CSV', () => {
	it('parse kutip, koma, dan baris baru di dalam kutip', () => {
		const rows = parseCsv('a,"b,c","d ""e""\nf"\r\n1,2,3\n');
		expect(rows).toEqual([
			['a', 'b,c', 'd "e"\nf'],
			['1', '2', '3']
		]);
	});

	it('impor Bitwarden', () => {
		const csv =
			'folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp\n' +
			',1,login,GitHub,catatan,,0,https://github.com,me@x.com,p@ss,JBSWY3DPEHPK3PXP\n' +
			',,note,Wi-Fi,"SSID: rumah",,0,,,,\n' +
			',,card,Kartu,,,0,,,,\n';
		const r = importCsv(csv);
		expect(r.format).toBe('bitwarden');
		expect(r.items).toHaveLength(2);
		expect(r.skipped).toBe(1);
		expect(r.items[0]).toMatchObject({ name: 'GitHub', username: 'me@x.com', password: 'p@ss', favorite: true, urls: ['https://github.com'] });
		expect(r.items[1].type).toBe('secure_note');
	});

	it('impor Chrome', () => {
		const r = importCsv('name,url,username,password,note\nGmail,https://mail.google.com,a@b.c,xyz,\n');
		expect(r.format).toBe('chrome');
		expect(r.items[0]).toMatchObject({ name: 'Gmail', username: 'a@b.c', password: 'xyz' });
	});

	it('ekspor lalu impor ulang tetap sama, dan formula diamankan', () => {
		const it = emptyItem();
		it.name = 'Bank, "utama"';
		it.username = 'saya';
		it.password = '-a,b"c\nd ';
		it.urls = ['https://a.com', 'https://b.com'];
		const csv = exportCsv([it]);
		const back = importCsv(csv).items[0];
		expect(back.name).toBe(it.name);
		expect(back.password).toBe(it.password);
		expect(back.urls).toEqual(it.urls);
		expect(toCsv([['=1+1']])).toBe("'=1+1\r\n");
	});
});
