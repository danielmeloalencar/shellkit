import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import {
  WindowSurface,
  useApps,
  useAudio,
  useShell,
  useWindows,
} from "@shellkit/react";

const moveControllers = new Map();

function moveStats() {
  return (window.__shellkitMoveStats ??= {
    seq: 0,
    transformWrites: 0,
    layoutWrites: 0,
    rpcSent: 0,
    handoffs: 0,
    captureErrors: 0,
    titlebarErrors: 0,
    rpcErrors: 0,
    resizeUnsupported: 0,
    last: null,
  });
}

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
  const { focus, close, minimize, maximize, setGeometry } = useWindows();
  const shell = useShell();
  const g = w.geometry;
  const articleRef = useRef(null);
  const headerRef = useRef(null);
  const dragRef = useRef(null);
  const stopWindowListeners = useRef(null);
  const geometryRef = useRef(g);
  geometryRef.current = g;
  const [drag, setDrag] = useState(null);
  const transformDrag = drag?.mode === "transform";

  useLayoutEffect(() => {
    const height = headerRef.current?.getBoundingClientRect().height ?? 0;
    void shell
      .rpc("windows.setTitlebarHeight", { id: w.id, height })
      .catch(() => {
        moveStats().titlebarErrors += 1;
      });
  }, [shell, w.id]);

  function beginMove(x, y, pointerId, capture) {
    if (dragRef.current) return;
    const start = { ...geometryRef.current };
    const next = {
      pointerId, startX: x, startY: y, start, latest: start,
      ending: false,
      // No handoff o Rust move a geometria em cada motion (ADR-0016); a web
      // segue o snapshot, sem transform próprio nem RPC de posição.
      mode: capture ? (window.__shellkitMoveControl ? "control" : "transform") : "handoff",
    };
    dragRef.current = next;
    setDrag(next);
    if (!capture) moveStats().handoffs += 1;
    try {
      articleRef.current.setPointerCapture(pointerId);
    } catch {
      moveStats().captureErrors += 1;
    }
    // Mesma rede dupla do domicile: captura no elemento e listeners globais.
    const onMove = (event) => moveTo(event.clientX, event.clientY);
    const onUp = (event) => endMove(event.clientX, event.clientY);
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onUp);
    stopWindowListeners.current = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("pointercancel", onUp);
    };
  }

  function moveTo(x, y) {
    const current = dragRef.current;
    if (!current || current.ending) return;
    const dx = x - current.startX;
    const dy = y - current.startY;
    const latest = { ...current.start, x: current.start.x + dx, y: current.start.y + dy };
    current.latest = latest;
    const stats = moveStats();
    stats.seq += 1;
    stats.last = { x, y, dx, dy, mode: current.mode };
    if (current.mode === "transform") {
      articleRef.current.style.transform = `translate3d(${dx}px, ${dy}px, 0)`;
      stats.transformWrites += 1;
    } else if (current.mode === "control") {
      // Controle A/B do caminho legado: geometria CSS + configure a cada RPC.
      articleRef.current.style.left = `${latest.x}px`;
      articleRef.current.style.top = `${latest.y}px`;
      stats.layoutWrites += 2;
    }
    // Handoff: o modelo Rust já foi movido neste motion. A moldura usa g.x/g.y
    // do snapshot; transform ou RPC aqui recriaria a divergência.
    if (current.mode === "handoff") return;
    stats.rpcSent += 1;
    const now = performance.now();
    current.rpcAt ??= 0;
    if (now - current.rpcAt >= 16) {
      current.rpcAt = now;
      void setGeometry(w.id, latest).catch(() => { stats.rpcErrors += 1; });
    }
  }

  function endMove(x, y) {
    const current = dragRef.current;
    if (!current || current.ending) return;
    stopWindowListeners.current?.();
    stopWindowListeners.current = null;
    moveTo(x, y);
    if (current.mode === "handoff") {
      // A posição final já está no modelo Rust, inclusive se a web perdeu o
      // pointerup; windows.moveEnded cobre esse segundo caminho.
      dragRef.current = null;
      setDrag(null);
      return;
    }
    const final = { ...current.start, x: current.start.x + x - current.startX, y: current.start.y + y - current.startY };
    void setGeometry(w.id, final).catch(() => { moveStats().rpcErrors += 1; });
    current.ending = true;
    if (current.mode === "control") {
      dragRef.current = null;
      setDrag(null);
    } else {
      setDrag({ ...current });
    }
  }

  useEffect(() => {
    moveControllers.set(w.id, ({ x, y, pointerId }) => beginMove(x, y, pointerId, false));
    const offEnded = shell.onDomain("windows.moveEnded", (payload) => {
      if (payload?.id !== w.id) return;
      stopWindowListeners.current?.();
      stopWindowListeners.current = null;
      dragRef.current = null;
      setDrag(null);
    });
    return () => {
      offEnded();
      stopWindowListeners.current?.();
      if (moveControllers.has(w.id)) moveControllers.delete(w.id);
    };
  }, [shell, w.id]);

  useEffect(() => {
    if (!drag?.ending || drag.mode !== "transform") return;
    const final = drag.latest;
    if (g.x === final.x && g.y === final.y && g.width === final.width && g.height === final.height) {
      dragRef.current = null;
      setDrag(null);
    }
  }, [g.x, g.y, g.width, g.height, drag]);

  return (
    <article
      ref={articleRef}
      data-shellkit-window={w.id}
      onPointerDown={() => void focus(w.id)}
      onPointerMove={(event) => moveTo(event.clientX, event.clientY)}
      onPointerUp={(event) => endMove(event.clientX, event.clientY)}
      onPointerCancel={(event) => endMove(event.clientX, event.clientY)}
      style={{
        position: "absolute", left: transformDrag ? drag.start.x : g.x, top: transformDrag ? drag.start.y : g.y,
        width: g.width, height: g.height, transform: transformDrag ? undefined : "none",
        zIndex: w.z, display: w.minimized ? "none" : "flex", flexDirection: "column",
        overflow: "hidden", border: w.focused ? "1px solid #67e8f9" : "1px solid #334155",
        borderRadius: 8, background: "#000", boxShadow: "0 18px 50px #0008",
        willChange: transformDrag ? "transform" : undefined,
      }}
    >
      <header
        ref={headerRef}
        data-shellkit-titlebar={w.id}
        onPointerDown={(event) => {
          if (event.button !== 0 || event.target.tagName === "BUTTON") return;
          beginMove(event.clientX, event.clientY, event.pointerId, true);
        }}
        style={{ display: "flex", alignItems: "center", gap: 6, padding: "5px 8px", background: "#172033", fontSize: 12, cursor: drag ? "grabbing" : "grab", touchAction: "none" }}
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
  const lastResize = useRef("");
  useEffect(() => {
    const offPointer = shell.onDomain("pointer.position", (payload) => {
      if (Number.isFinite(payload?.x) && Number.isFinite(payload?.y)) {
        setCursor({ x: payload.x, y: payload.y, visible: true });
      }
    });
    const offMove = shell.onDomain("windows.moveRequest", (payload) => {
      if (payload?.id) moveControllers.get(payload.id)?.(payload);
    });
    const offResize = shell.onDomain("windows.resizeRequest", (payload) => {
      // Um mesmo press pode reaparecer na fila de domínio; só contamos uma vez.
      const key = `${payload?.id}:${payload?.x}:${payload?.y}:${payload?.pointerId}`;
      if (lastResize.current === key) return;
      lastResize.current = key;
      // Handoff compartilhado, mas resize não é aplicado pela UI nesta tarefa.
      moveStats().resizeUnsupported += 1;
    });
    return () => { offPointer(); offMove(); offResize(); };
  }, [shell]);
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
