import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

// S1: bundle único carregado via file:// no WebView do harness.
// base './' faz os assets resolverem relativos ao index.html.
// format 'iife': script CLÁSSICO (sem CORS de módulo) — em file:// o fetch
// de módulos ES falhava ("Module fetching failed",
// components/script/scripting/module_loading.rs:505); clássico é o caminho
// que o harness controla. Ver docs/spikes/S1/REPORT.md quando escrito.
export default defineConfig({
  plugins: [react()],
  base: './',
  build: {
    target: 'es2022',
    rollupOptions: {
      output: {
        format: 'iife',
        inlineDynamicImports: true,
      },
    },
  },
})