import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Gate from-scratch + IIFE clássico para o WebView do Servo (SPEC 6.1).
export default defineConfig({
  // Library mode não substitui process.env.*: o WebView é browser, não Node.
  define: { "process.env.NODE_ENV": JSON.stringify("production") },
  plugins: [react()],
  resolve: { dedupe: ["react", "react-dom"] },
  build: {
    target: "es2022",
    lib: {
      entry: "src/main.jsx",
      name: "ShellkitFromScratch",
      formats: ["iife"],
      fileName: () => "shell.js",
    },
  },
});
