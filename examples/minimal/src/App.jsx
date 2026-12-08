// minimal (preset): usa a camada fina OPCIONAL de componentes prontos.
// Tudo aqui é substituível por componentes próprios (ver ../from-scratch).
import { useState } from "react";
import {
  Dock,
  Launcher,
  Panel,
  WindowWithFrame,
  useSession,
  useWindows,
} from "@shellkit/react";
import { MockDesktop } from "@shellkit/react/testing";
import { mockState } from "./mock-state.js";

function Desktop() {
  const { windows } = useWindows();
  const { state, user } = useSession();
  const [launcherOpen, setLauncherOpen] = useState(false);
  return (
    <div style={{ position: "fixed", inset: 0, background: "#14161c", overflow: "hidden" }}>
      {windows.map((w) => (
        <WindowWithFrame key={w.id} window={w} />
      ))}
      <Panel>
        <button onClick={() => setLauncherOpen(true)}>Apps</button>
        <span style={{ flex: 1 }}>shellkit minimal</span>
        <span>
          {user?.name ?? "—"} · {state}
        </span>
      </Panel>
      <Dock />
      <Launcher open={launcherOpen} onClose={() => setLauncherOpen(false)} />
    </div>
  );
}

export default function App() {
  return (
    <MockDesktop state={mockState}>
      <Desktop />
    </MockDesktop>
  );
}