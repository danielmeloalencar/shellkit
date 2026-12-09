import { createRoot } from "react-dom/client";
import { ShellProvider } from "@shellkit/react";
import App from "./App.jsx";

// Somente transporte shell:// real. MockDesktop não pertence a este pacote.
createRoot(document.getElementById("root")).render(
  <ShellProvider>
    <App />
  </ShellProvider>,
);
