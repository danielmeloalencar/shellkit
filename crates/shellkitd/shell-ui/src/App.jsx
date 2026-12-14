import { useEffect, useMemo, useState } from "react";
import {
  WindowSurface,
  useApps,
  useAudio,
  useMoveDrag,
  useShell,
  useWindows,
} from "@shellkit/react";

function EmergencyOverlay() {
  const shell = useShell();
  const [visible, setVisible] = useState(false);
  const [error, setError] = useState("");
  useEffect(
    () => shell.onDomain("emergency.visible", (payload) => setVisible(Boolean(payload?.visible))),
    [shell],
  );
  if (!visible) return null;
  return (
    <section
      data-shellkit-emergency="visible"
      style={{
        position: "fixed", inset: 0, zIndex: 50000, display: "grid", placeItems: "center",
        background: "#260c12f2", color: "#fff", padding: 32, textAlign: "center",
      }}
    >
      <div style={{ maxWidth: 560, display: "grid", gap: 18, justifyItems: "center" }}>
        <strong style={{ fontSize: 30 }}>UI de emergência</strong>
        <p>O atalho fixo Ctrl+Shift+U veio do Rust. Os clientes Wayland continuam vivos.</p>
        <button
          data-shellkit-restart
          style={{ padding: "12px 18px", border: 0, borderRadius: 8, background: "#fff", color: "#451019" }}
          onClick={() => {
            setError("");
            shell.rpc("shell.restart", {}).catch((err) => setError(`${err.code}: ${err.message}`));
          }}
        >
          Recriar WebView e reidratar (Ctrl+Shift+E)
        </button>
        {error && <span role="alert">{error}</span>}
      </div>
    </section>
  );
}

function ClientWindow({ window: w }) {
  const { focus, close, minimize, maximize } = useWindows();
  const g = w.geometry;
  const drag = useMoveDrag(w);

  return (
    <article
      ref={drag.frameRef}
      data-shellkit-window={w.id}
      data-window-frame={w.id}
      onPointerDown={() => void focus(w.id)}
      onPointerMove={drag.onPointerMove}
      onPointerUp={drag.onPointerUp}
      onPointerCancel={drag.onPointerUp}
      style={{
        position: "absolute",
        ...drag.frameStyle,
        width: g.width,
        height: g.height,
        zIndex: w.z,
        display: w.minimized ? "none" : "flex",
        flexDirection: "column",
        overflow: "hidden",
        border: w.focused ? "1px solid #67e8f9" : "1px solid #334155",
        borderRadius: 8,
        background: "#000",
        boxShadow: "0 18px 50px #0008",
      }}
    >
      <header
        ref={drag.headerRef}
        data-shellkit-titlebar={w.id}
        onPointerDown={drag.onHeaderPointerDown}
        style={{ display: "flex", alignItems: "center", gap: 6, padding: "5px 8px", background: "#172033", fontSize: 12, cursor: drag.dragging ? "grabbing" : "grab", touchAction: "none" }}
      >
        <span style={{ flex: 1 }}>{w.title ?? w.appId ?? w.id}</span>
        <button aria-label="minimizar" onClick={() => void minimize(w.id)}>−</button>
        <button aria-label="maximizar" onClick={() => void maximize(w.id, !w.maximized)}>□</button>
        <button aria-label="fechar" onClick={() => void close(w.id)}>×</button>
      </header>
      <div style={{ flex: 1, minHeight: 0 }}>
        <WindowSurface id={w.id} />
      </div>
    </article>
  );
}

export default function App() {
  const shell = useShell();
  const [cursor, setCursor] = useState({ x: 0, y: 0, visible: false });
  const { windows, status: windowsStatus } = useWindows();
  const [query, setQuery] = useState("");
  const { apps, all, status: appsStatus, launch } = useApps({ query });
  const audio = useAudio();
  const [launchError, setLaunchError] = useState("");
  useEffect(
    () => shell.onDomain("pointer.position", (payload) => {
      if (Number.isFinite(payload?.x) && Number.isFinite(payload?.y)) {
        setCursor({ x: payload.x, y: payload.y, visible: true });
      }
    }),
    [shell],
  );
  const visibleApps = useMemo(
    () => [...apps].sort((a, b) => Number(b.id === "foot") - Number(a.id === "foot")).slice(0, 24),
    [apps],
  );
  async function launchApp(id) {
    setLaunchError("");
    try {
      await launch(id);
    } catch (err) {
      setLaunchError(`${err.code ?? "error"}: ${err.message ?? String(err)}`);
    }
  }
  return (
    <main
      data-shellkit-react="ready"
      data-shellkit-windows-status={windowsStatus}
      data-shellkit-apps-status={appsStatus}
      data-shellkit-apps-count={all.length}
      data-shellkit-audio-status={audio.status}
      data-shellkit-audio-supported={String(audio.supported)}
      style={{ position: "fixed", inset: 0, overflow: "hidden", background: "radial-gradient(circle at 40% 20%,#183153,#080d16 65%)" }}
    >
      <div style={{ position: "absolute", inset: 0 }}>{windows.map((w) => <ClientWindow key={w.id} window={w} />)}</div>
      <header style={{ position: "fixed", top: 0, left: 0, right: 0, height: 38, zIndex: 20000, display: "flex", alignItems: "center", gap: 12, padding: "0 14px", background: "#0b1220ee", borderBottom: "1px solid #26364c", fontSize: 12 }}>
        <span className="pulse" style={{ width: 7, height: 7, borderRadius: 7, background: "#6ee7b7" }} />
        <strong>shellkit P1 · React real</strong>
        <span data-shellkit-windows-count={windows.length}>janelas: {windows.length}</span>
        <span style={{ flex: 1 }} />
        <span>apps: {appsStatus} · áudio: {audio.status}/{String(audio.supported)}</span>
        <span>Ctrl+Shift+U emergência · Ctrl+Shift+E restart</span>
      </header>
      <aside style={{ position: "fixed", left: 14, bottom: 14, zIndex: 20000, width: 310, maxHeight: "52vh", overflow: "auto", padding: 14, border: "1px solid #2b3b52", borderRadius: 14, background: "#0d1625f2", boxShadow: "0 20px 60px #0008" }}>
        <div style={{ display: "flex", alignItems: "center", gap: 8, marginBottom: 10 }}>
          <strong style={{ flex: 1 }}>Apps XDG reais</strong>
          <span>{all.length}</span>
        </div>
        <input
          data-shellkit-open-apps
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder="Buscar nos desktop entries…"
          style={{ width: "100%", marginBottom: 10, padding: 8, border: "1px solid #33465f", borderRadius: 7, background: "#080f1b", color: "#fff" }}
        />
        <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 6 }}>
          {visibleApps.map((app) => (
            <button
              key={app.id}
              data-shellkit-app-id={app.id}
              title={app.exec}
              onClick={() => void launchApp(app.id)}
              style={{ minHeight: 42, overflow: "hidden", border: "1px solid #30435d", borderRadius: 7, background: app.id === "foot" ? "#164e63" : "#172237", color: "#eef6ff", fontSize: 11 }}
            >
              {app.name}
            </button>
          ))}
        </div>
        {launchError && <p role="alert" data-shellkit-launch-error style={{ color: "#fda4af", fontSize: 12 }}>{launchError}</p>}
        <p style={{ margin: "10px 0 0", color: "#91a4bc", fontSize: 11 }}>Snapshot, busca e launch por @shellkit/react; nenhum MockDesktop.</p>
      </aside>
      {cursor.visible && (
        <div
          data-shellkit-software-cursor="1"
          aria-hidden="true"
          style={{ position: "fixed", left: 0, top: 0, width: 14, height: 18, pointerEvents: "none", zIndex: 100000, transform: `translate3d(${cursor.x - 1}px, ${cursor.y - 1}px, 0)`, clipPath: "polygon(0 0, 0 16px, 5px 11px, 9px 18px, 12px 16px, 8px 10px, 14px 10px)", background: "#fff", filter: "drop-shadow(1px 1px 0 #000)" }}
        />
      )}
      <EmergencyOverlay />
    </main>
  );
}
