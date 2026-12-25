import { fileURLToPath } from 'node:url'

import vue from '@vitejs/plugin-vue'
import Icons from 'unplugin-icons/vite'
import { defineConfig } from 'vite'

/** Builds the viewer on a page of its own, for its browser tests. */
export default defineConfig({
  root: fileURLToPath(new URL('.', import.meta.url)),
  plugins: [vue(), Icons({ compiler: 'vue3' })],
  worker: { format: 'es' },
  build: {
    outDir: process.env.PAIRDRAW_VIEWER_DIST ?? 'dist',
    emptyOutDir: true,
    assetsInlineLimit: 0,
    target: 'es2023'
  }
})
