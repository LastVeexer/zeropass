import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vitest/config';

export default defineConfig({
	plugins: [
		sveltekit({
			compilerOptions: {
				runes: ({ filename }) =>
					filename.split(/[/\\]/).includes('node_modules') ? undefined : true
			},
			// UI dibangun menjadi file statis lalu di-embed ke zeropass.exe.
			// Semua rute ditangani di browser (SPA), server hanya menyajikan index.html.
			adapter: adapter({ fallback: 'index.html', strict: true })
		})
	],
	server: {
		// `npm run dev`: teruskan /api ke zeropass.exe lokal (lihat docs/DEVELOPMENT.md).
		proxy: {
			'/api': {
				target: 'http://127.0.0.1:8743',
				changeOrigin: true,
				configure: (proxy) => {
					proxy.on('proxyReq', (req) => {
						if (req.getHeader('origin')) req.setHeader('origin', 'http://127.0.0.1:8743');
					});
				}
			}
		}
	},
	build: {
		// Jangan inline aset kecil sebagai data: URL; CSP server hanya mengizinkan font-src 'self'.
		assetsInlineLimit: 0,
		// Kamus zxcvbn (~1,5 MB) sengaja satu chunk yang dimuat saat dibutuhkan.
		chunkSizeWarningLimit: 2500
	},
	test: {
		include: ['src/**/*.test.ts']
	}
});
