import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Artefato explícito para `shellkitd --desktop .../dist`: script clássico,
// porque o WebView pinado não carrega módulos ES neste caminho (S1/SPEC 6.1).
export default defineConfig({
  // Library mode não substitui process.env.*: o WebView é browser, não Node.
  define: { "process.env.NODE_ENV": JSON.stringify("production") },
  plugins: [react()],
  resolve: { dedupe: ["react", "react-dom"] },
  build: {
    target: "es2022",
    lib: {
      entry: "src/main.jsx",
      name: "ShellkitIntegrationUi",
      formats: ["iife"],
      fileName: () => "shell.js",
    },
  },
});
