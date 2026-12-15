// minimal (preset): usa a camada fina OPCIONAL de componentes prontos.
// Tudo aqui é substituível por componentes próprios (ver ../from-scratch).
import { useEffect, useState } from "react";
import {
  Desktop,
  Dock,
  Launcher,
  Panel,
  QuickSettings,
  Tray,
  WindowWithFrame,
  useClipboard,
  useSession,
  useShell,
  useWindows,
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

// ADR-0023: diálogo de FileChooser alimentado pelo evento `portal.request`
// (backend real do xdg-desktop-portal). A escolha/cancel volta por RPC
// tipado `portal.answer` ao Rust, que responde ao daemon.
function PortalDialog() {
  const shell = useShell();
  const [request, setRequest] = useState(null);
  const [path, setPath] = useState("");
  useEffect(
    () =>
      shell.onDomain("portal.request", (payload) => {
        setRequest(payload);
        setPath("");
      }),
    [shell],
  );
  if (!request) return null;
  return (
    <div data-shellkit-portal-dialog style={{ position: "fixed", inset: 0, zIndex: 40000, display: "grid", placeItems: "center", background: "#00000066" }}>
      <div style={{ display: "grid", gap: 12, padding: 20, background: "#1e293b", color: "#fff", borderRadius: 8, minWidth: 360 }}>
        <strong>Escolher arquivo — {request.appId}</strong>
        <span>{request.title} ({request.mode})</span>
        <input
          data-shellkit-portal-path
          value={path}
          onChange={(event) => setPath(event.target.value)}
          placeholder="/tmp/a.txt"
          style={{ padding: 8 }}
        />
        <div style={{ display: "flex", gap: 8 }}>
          <button
            data-shellkit-portal-open
            onClick={() => {
              void shell.rpc("portal.answer", { id: request.id, paths: [path] }).catch(() => {});
              setRequest(null);
            }}
          >
            Abrir
          </button>
          <button
            data-shellkit-portal-cancel
            onClick={() => {
              void shell.rpc("portal.answer", { id: request.id, cancel: true }).catch(() => {});
              setRequest(null);
            }}
          >
            Cancelar
          </button>
        </div>
      </div>
    </div>
  );
}

export default function App() {
  const shell = useShell();
  const { windows } = useWindows();
  const { state, user } = useSession();
  const clipboard = useClipboard();
  const [launcherOpen, setLauncherOpen] = useState(false);
  const [dragging, setDragging] = useState(false);
  useEffect(() => {
    // Feedback real do arraste (eventos push do Rust, ADR-0022): o selo
    // mostra que o grab está ativo e quando termina.
    const offStarted = shell.onDomain("dnd.started", () => setDragging(true));
    const offFinished = shell.onDomain("dnd.finished", () => setDragging(false));
    return () => {
      offStarted();
      offFinished();
    };
  }, [shell]);
  return (
    <Desktop>
      {windows.map((w) => (
        <WindowWithFrame key={w.id} window={w} />
      ))}
      <Panel>
        <button data-shellkit-open-apps onClick={() => setLauncherOpen(true)}>Apps</button>
        <button
          data-shellkit-copy
          title="Copia texto pela seleção do Wayland — cole em um cliente (foot: Ctrl+Shift+V)"
          onClick={() => void clipboard.copy(`shellkit clipboard OK ${new Date().toISOString()}`)}
        >
          copiar
        </button>
        <button
          data-shellkit-drag
          title="Pressione e arraste para um cliente — solte sobre o app e cole (ADR-0022)"
          onPointerDown={() =>
            // RPC do contexto (escape hatch tipado): a função global do
            // catálogo exigiria setDefaultShell, que o minimal não tem.
            void shell
              .rpc("dnd.startDrag", {
                text: `shellkit drag OK ${new Date().toISOString()}`,
              })
              .catch(() => {})
          }
        >
          arrastar
        </button>
        {dragging ? (
          <span data-shellkit-dnd-badge style={{ color: "#6ee7b7" }}>
            arrastando — solte sobre um app
          </span>
        ) : null}
        <span className="pulse" style={{ width: 6, height: 6, borderRadius: 6, background: "#6ee7b7" }} />
        <span style={{ flex: 1 }}>shellkit minimal</span>
        <Tray />
        <span>
          {user?.name ?? "—"} · {state}
        </span>
      </Panel>
      {/* Serviços reais da ponte M5 (rede, energia, áudio, tray…): o que não
          existe nesta máquina aparece como indisponível, nunca inventado. */}
      <QuickSettings />
      <Dock />
      <Launcher open={launcherOpen} onClose={() => setLauncherOpen(false)} />
      <PortalDialog />
      <EmergencyOverlay />
    </Desktop>
  );
}