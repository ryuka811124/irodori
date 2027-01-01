import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vitest/config'

// Two pages from one project: the studio, and the page that runs on every display. They share the drawing code,
// so a preview in the studio and the screen on the wall cannot differ.
export default defineConfig(({ mode }) => ({
  plugins: [svelte()],
  build: {
    outDir: mode === 'screen' ? 'dist-screen' : 'dist',
    rollupOptions: { input: mode === 'screen' ? 'screen.html' : 'index.html' },
    target: 'es2022',
  },
  server: { proxy: { '/api': { target: 'http://127.0.0.1:8036', ws: true }, '/view': 'http://127.0.0.1:8050', '/files': 'http://127.0.0.1:8050' } },
  test: { include: ['src/**/*.test.ts'] },
}))
