// GATE SDK-DX v2 §5: desktop completo com APENAS funções/hooks do catálogo +
// componentes próprios do dev. ZERO componentes prontos do @shellkit/react
// (o lint de imports prova). A lógica (estado, efeitos, Context) é livre.
import { useEffect, useRef, useState } from "react";
import {
  useWindows,
  useApps,
  useSession,
  focusWindow,
  closeWindow,
  minimizeWindow,
  maximizeWindow,
  launchApp,
} from "@shellkit/react";
import { MockDesktop } from "@shellkit/react/testing";
import { mockState } from "./mock-state.js";

// Superfície do cliente escrita do zero: o gancho é um atributo público do
// canvas, não um componente obrigatório (headless-first, SDK-DX v2 §4).
function MySurface({ id, width, height }) {
  const ref = useRef(null);
  useEffect(() => {
    ref.current?.getContext("2d");
  }, [id, width, height]);
  return (
    <canvas
      ref={ref}
      data-shellkit-external-image={id}
      width={Math.round(width)}
      height={Math.round(height)}
      style={{ display: "block", width: "100%", height: "100%" }}
    />
  );
}

function MyFrame({ w }) {
  const g = w.geometry;
  return (
    <div
      onPointerDown={() => void focusWindow(w.id)}
      style={{
        position: "absolute",
        left: g.x,
        top: g.y,
        width: g.width,
        height: g.height,
        zIndex: w.z,
        display: w.minimized ? "none" : "flex",
        flexDirection: "column",
        border: "1px solid #566",
        background: "#000",
      }}
    >
      <div style={{ display: "flex", gap: 4, background: "#223", color: "#eee", font: "12px sans-serif", padding: "2px 6px" }}>
        <span style={{ flex: 1 }}>{w.title ?? w.id}</span>
        <button onClick={() => void minimizeWindow(w.id)}>_</button>
        <button onClick={() => void maximizeWindow(w.id, !w.maximized)}>[]</button>
        <button onClick={() => void closeWindow(w.id)}>x</button>
      </div>
      <div style={{ flex: 1, minHeight: 0 }}>
        <MySurface id={w.id} width={g.width} height={g.height} />
      </div>
    </div>
  );
}

function MyClock() {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const t = setInterval(() => setNow(new Date()), 1000);
    return () => clearInterval(t);
  }, []);
  return <span>{now.toLocaleTimeString("pt-BR")}</span>;
}

function MyBar() {
  const { windows } = useWindows();
  const { user } = useSession();
  const [gridOpen, setGridOpen] = useState(false);
  return (
    <>
      <div style={{ position: "fixed", top: 0, left: 0, right: 0, height: 26, display: "flex", gap: 8, alignItems: "center", padding: "0 8px", background: "#111c", color: "#eee", font: "13px sans-serif", zIndex: 9000 }}>
        <button onClick={() => setGridOpen(true)}>apps</button>
        {windows.map((w) => (
          <button key={w.id} onClick={() => void focusWindow(w.id)} style={{ fontWeight: w.focused ? 700 : 400 }}>
            {w.title ?? w.id}
          </button>
        ))}
        <span style={{ flex: 1 }} />
        <span>{user?.name ?? "—"}</span>
        <MyClock />
      </div>
      {gridOpen && <MyGrid onClose={() => setGridOpen(false)} />}
    </>
  );
}

function MyGrid({ onClose }) {
  const [query, setQuery] = useState("");
  const { apps } = useApps({ query });
  return (
    <div onClick={onClose} style={{ position: "fixed", inset: 0, background: "#000c", zIndex: 9001, display: "flex", flexDirection: "column", alignItems: "center", padding: 40, gap: 12 }}>
      <input
        autoFocus
        value={query}
        placeholder="buscar…"
        onClick={(e) => e.stopPropagation()}
        onChange={(e) => setQuery(e.target.value)}
        style={{ width: 300, padding: 6 }}
      />
      <div onClick={(e) => e.stopPropagation()} style={{ display: "flex", gap: 10, flexWrap: "wrap", justifyContent: "center" }}>
        {apps.map((a) => (
          <button
            key={a.id}
            style={{ width: 90, height: 64 }}
            onClick={() => {
              void launchApp(a.id);
              onClose();
            }}
          >
            {a.name}
          </button>
        ))}
      </div>
    </div>
  );
}

function MyDesktop() {
  const { windows } = useWindows();
  return (
    <div style={{ position: "fixed", inset: 0, background: "#14161c", overflow: "hidden" }}>
      {windows.map((w) => (
        <MyFrame key={w.id} w={w} />
      ))}
      <MyBar />
    </div>
  );
}

export default function App() {
  return (
    <MockDesktop state={mockState}>
      <MyDesktop />
    </MockDesktop>
  );
}