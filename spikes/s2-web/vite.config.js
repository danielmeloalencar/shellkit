import { defineConfig } from 'vite'
import { fileURLToPath } from 'node:url'

// S2: bundle único CLÁSSICO (iife) servido por shell://app/ no harness.
// Lição S1: módulos ES falham em file://; aqui o protocolo shell:// entrega
// os arquivos, mas mantemos iife para não depender de CORS de módulo.
// `@shellkit/core` aponta para a FONTE TS (o tsc do core é o gate de tipos;
// o vite/esbuild só transpila).
export default defineConfig({
  base: './',
  resolve: {
    alias: {
      '@shellkit/core': fileURLToPath(new URL('../../packages/core/src/index.ts', import.meta.url)),
    },
  },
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