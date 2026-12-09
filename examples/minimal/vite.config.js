import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Produção = um IIFE clássico para shell://app/shell.js (SPEC 6.1).
// O index estático em public/ é copiado ao dist sem transformar em módulo ES.
export default defineConfig({
  // Library mode não substitui process.env.*: o WebView é browser, não Node.
  define: { "process.env.NODE_ENV": JSON.stringify("production") },
  plugins: [react()],
  resolve: { dedupe: ["react", "react-dom"] },
  build: {
    target: "es2022",
    lib: {
      entry: "src/main.jsx",
      name: "ShellkitMinimal",
      formats: ["iife"],
      fileName: () => "shell.js",
    },
  },
});
