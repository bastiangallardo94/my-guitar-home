import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import { alphaTab } from '@coderline/alphatab-vite';

const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  // assetOutputDir: false evita que el plugin copie a public/ todos los formatos
  // heredados de Bravura y los SoundFonts duplicados; los recortamos a mano.
  plugins: [react(), alphaTab({ assetOutputDir: false })],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || '127.0.0.1',
    watch: { ignored: ['**/src-tauri/**', '**/crates/**', '**/design/**', '**/docs/**'] },
  },
  envPrefix: ['VITE_', 'TAURI_ENV_*'],
  build: {
    target: 'es2022',
    minify: process.env.TAURI_ENV_DEBUG ? false : 'esbuild',
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
    // alphaTab es un chunk pesado cargado solo al abrir Práctica/importar.
    chunkSizeWarningLimit: 1400,
  },
});
