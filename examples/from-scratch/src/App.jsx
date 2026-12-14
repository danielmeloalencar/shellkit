// GATE SDK-DX v2 §5: desktop completo com APENAS funções/hooks do catálogo +
// componentes próprios do dev. ZERO componentes prontos do @shellkit/react
// (o lint de imports prova). A lógica (estado, efeitos, Context) é livre.
import { useEffect, useRef, useState } from "react";
import {
  useWindows,
  useApps,
  useSession,
  useShell,
  useMoveDrag,
  useConnectivity,
  usePower,
  useAudio,
  useTray,
} from "@shellkit/react";

function EmergencyOverlay() {
  const shell = useShell();
  const [visible, setVisible] = useState(false);
  useEffect(
    () => shell.onDomain("emergency.visible", (payload) => setVisible(Boolean(payload?.visible))),
    [shell],
  );
  if (!visible) return null;
  return (
    <div data-shellkit-emergency="visible" style={{ position: "fixed", inset: 0, zIndex: 50000, display: "grid", placeItems: "center", background: "#350d16f2", color: "#fff" }}>
      <div style={{ display: "grid", gap: 16, justifyItems: "center" }}>
        <strong>Emergência — clientes Wayland preservados</strong>
        <button data-shellkit-restart onClick={() => void shell.rpc("shell.restart", {})}>
          Recriar WebView e reidratar
        </button>
      </div>
    </div>
  );
}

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
  const { focus, close, minimize, maximize } = useWindows();
  const drag = useMoveDrag(w);
  const g = w.geometry;
  return (
    <div
      data-move-frame={w.id}
      ref={drag.frameRef}
      onPointerDown={() => void focus(w.id)}
      onPointerMove={drag.onPointerMove}
      onPointerUp={drag.onPointerUp}
      onPointerCancel={drag.onPointerUp}
      style={{
        position: "absolute",
        left: drag.frameStyle.left,
        top: drag.frameStyle.top,
        transform: drag.frameStyle.transform,
        willChange: drag.frameStyle.willChange,
        width: g.width,
        height: g.height,
        zIndex: w.z,
        display: w.minimized ? "none" : "flex",
        flexDirection: "column",
        border: "1px solid #566",
        background: "#000",
      }}
    >
      <div ref={drag.headerRef} onPointerDown={drag.onHeaderPointerDown} style={{ display: "flex", gap: 4, background: "#223", color: "#eee", font: "12px sans-serif", padding: "2px 6px", cursor: drag.dragging ? "grabbing" : "grab", touchAction: "none" }}>
        <span style={{ flex: 1 }}>{w.title ?? w.id}</span>
        <button onClick={() => void minimize(w.id)}>_</button>
        <button onClick={() => void maximize(w.id, !w.maximized)}>[]</button>
        <button onClick={() => void close(w.id)}>x</button>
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

// Serviços reais da ponte M5 (rede, energia, áudio, tray), escritos do zero:
// o que não existe nesta máquina aparece como indisponível, nunca inventado.
function MyServices() {
  const connectivity = useConnectivity();
  const power = usePower();
  const audio = useAudio();
  const tray = useTray();
  const battery =
    power.hasBattery && power.battery.percent !== null
      ? ` · bateria ${Math.round(power.battery.percent * 100)}%`
      : "";
  return (
    <span data-shellkit-services style={{ display: "inline-flex", gap: 8, alignItems: "center" }}>
      <span data-shellkit-connectivity>
        {connectivity.supported ? (connectivity.online ? `online` : "offline") : "rede: —"}
      </span>
      <span data-shellkit-power>
        {power.supported ? `${power.profile}${battery}` : "energia: —"}
      </span>
      <span data-shellkit-audio>{audio.supported ? `áudio ok` : "áudio: —"}</span>
      {tray.items.map((item) => (
        <button
          key={item.id}
          data-shellkit-tray-item={item.id}
          title={item.title}
          onClick={() => void tray.activate(item.id)}
        >
          {item.title}
        </button>
      ))}
    </span>
  );
}

function MyBar() {
  const { windows, focus } = useWindows();
  const { user } = useSession();
  const [gridOpen, setGridOpen] = useState(false);
  return (
    <>
      <div style={{ position: "fixed", top: 0, left: 0, right: 0, height: 26, display: "flex", gap: 8, alignItems: "center", padding: "0 8px", background: "#111c", color: "#eee", font: "13px sans-serif", zIndex: 9000 }}>
        <button data-shellkit-open-apps onClick={() => setGridOpen(true)}>apps</button>
        <span className="pulse" style={{ width: 6, height: 6, borderRadius: 6, background: "#6ee7b7" }} />
        {windows.map((w) => (
          <button key={w.id} onClick={() => void focus(w.id)} style={{ fontWeight: w.focused ? 700 : 400 }}>
            {w.title ?? w.id}
          </button>
        ))}
        <span style={{ flex: 1 }} />
        <MyServices />
        <span>{user?.name ?? "—"}</span>
        <MyClock />
      </div>
      {gridOpen && <MyGrid onClose={() => setGridOpen(false)} />}
    </>
  );
}

function MyGrid({ onClose }) {
  const [query, setQuery] = useState("");
  const { apps, launch } = useApps({ query });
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
            data-shellkit-app-id={a.id}
            style={{ width: 90, height: 64 }}
            onClick={() => {
              void launch(a.id);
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

export default function App() {
  const { windows } = useWindows();
  return (
    <div style={{ position: "fixed", inset: 0, background: "#14161c", overflow: "hidden" }}>
      {windows.map((w) => (
        <MyFrame key={w.id} w={w} />
      ))}
      <MyBar />
      <EmergencyOverlay />
    </div>
  );
}