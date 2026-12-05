import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

// S1: bundle único carregado via file:// no WebView do harness.
// base './' faz os assets resolverem relativos ao index.html.
export default defineConfig({
  plugins: [react()],
  base: './',
  build: {
    target: 'es2022',
  },
})