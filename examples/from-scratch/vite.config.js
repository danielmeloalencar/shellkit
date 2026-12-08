import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

// Gate from-scratch: nenhum componente pronto é importado (lint de imports).
export default defineConfig({
  plugins: [react()],
  resolve: { dedupe: ['react', 'react-dom'] },
  build: { target: 'es2022' },
})