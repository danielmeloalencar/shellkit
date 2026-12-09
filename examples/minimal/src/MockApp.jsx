import { MockDesktop } from "@shellkit/react/testing";
import App from "./App.jsx";
import { mockState } from "./mock-state.js";

// Entry explícito de desenvolvimento/teste; nunca entra no build de produção.
export default function MockApp() {
  return (
    <MockDesktop state={mockState}>
      <App />
    </MockDesktop>
  );
}
