import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

// Example minimal: bundle de navegador comum com MockDesktop (sem compositor).
// @shellkit/react resolve pela exports map do pacote (fonte TS transpilada).
export default defineConfig({
  plugins: [react()],
  // O SDK resolve react pelo node_modules do pacote: sem dedupe haveria duas
  // cópias de React (hooks quebram com "invalid hook call").
  resolve: { dedupe: ['react', 'react-dom'] },
  build: { target: 'es2022' },
})