// E2E: menjalankan UI hasil build terhadap zeropass.exe yang sudah berjalan.
// Lihat docs/DEVELOPMENT.md bagian "Tes end-to-end".
import { defineConfig } from '@playwright/test';

export default defineConfig({
	testDir: 'e2e',
	timeout: 120_000,
	workers: 1,
	use: {
		baseURL: process.env.ZP_E2E_URL ?? 'http://localhost:8743',
		acceptDownloads: true,
		permissions: ['clipboard-read', 'clipboard-write'],
		launchOptions: process.env.CHROME_PATH ? { executablePath: process.env.CHROME_PATH } : {}
	}
});
