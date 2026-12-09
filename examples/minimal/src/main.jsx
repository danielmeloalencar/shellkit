import { createRoot } from "react-dom/client";
import { ShellProvider } from "@shellkit/react";
import App from "./App.jsx";

// Entry de produção: RPC/eventos shell:// reais; nenhum MockDesktop no bundle.
createRoot(document.getElementById("root")).render(
  <ShellProvider>
    <App />
  </ShellProvider>,
);
