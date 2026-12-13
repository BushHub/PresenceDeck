import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

const host = process.env['TAURI_DEV_HOST'];

// Settings follow the Tauri guide: a fixed port and no screen clearing, so the
// Tauri CLI can find the dev server and keep its own output visible.
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host ?? false,
    hmr: host ? { protocol: 'ws', host, port: 1421 } : true,
    watch: { ignored: ['**/src-tauri/**'] },
  },
  envPrefix: ['VITE_', 'TAURI_ENV_'],
  build: {
    target: 'es2022',
    minify: !process.env['TAURI_ENV_DEBUG'],
    sourcemap: Boolean(process.env['TAURI_ENV_DEBUG']),
  },
});
