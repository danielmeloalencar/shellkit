import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Gate from-scratch + IIFE clássico para o WebView do Servo (SPEC 6.1).
export default defineConfig({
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
