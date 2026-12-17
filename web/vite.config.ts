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
	test: {
		include: ['src/**/*.test.ts']
	}
});
