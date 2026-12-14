/**
 * Move de janelas com pointer events e geometria autoritativa no Rust (SPEC 5.2).
 *
 * O visual acompanha o ponteiro por `translate3d` durante o grab; cada posição
 * também é publicada por `windows.setGeometry`. No release, o transform só sai
 * quando o snapshot final chega, para que base e deslocamento não somem duas
 * vezes. A altura da titlebar é medida pela página, não fixada no Rust.
 */
import {
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
} from "react";
import type { WindowGeometry, WindowSnapshot } from "@shellkit/core";
import { useShell } from "./provider.ts";
import { useWindows } from "./hooks.ts";

type Drag = {
  pointerId: number;
  startX: number;
  startY: number;
  start: WindowGeometry;
  latest: WindowGeometry;
  ending: boolean;
  mode: "transform" | "control" | "handoff";
};

type HandedPress = { id: string; x: number; y: number; pointerId?: number };

type PointerLike = {
  button: number;
  pointerId: number;
  clientX: number;
  clientY: number;
};

const controllers = new Map<string, (press: HandedPress) => void>();

type MoveStats = {
  seq: number;
  transformWrites: number;
  layoutWrites: number;
  rpcSent: number;
  handoffs: number;
  captureErrors: number;
  titlebarErrors: number;
  rpcErrors: number;
  resizeUnsupported: number;
  last: null | { x: number; y: number; dx: number; dy: number; mode: Drag["mode"] };
};

/** Instrumentação única lida pelas provas DOM, sem alterar a lógica do drag. */
function moveStats(): MoveStats {
  const root = globalThis.window as unknown as { __shellkitMoveStats?: MoveStats };
  return (root.__shellkitMoveStats ??= {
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

export function nextMoveRect(
  start: WindowGeometry,
  x: number,
  y: number,
  startX: number,
  startY: number,
): WindowGeometry {
  return {
    ...start,
    x: start.x + (x - startX),
    y: start.y + (y - startY),
  };
}

export interface MoveDrag {
  frameRef: { current: HTMLElement | null };
  headerRef: { current: HTMLElement | null };
  frameStyle: CSSProperties;
  dragging: boolean;
  onFramePointerDown(event: PointerLike): void;
  onHeaderPointerDown(event: PointerLike & { target?: { tagName?: string } }): void;
  onPointerMove(event: PointerLike): void;
  onPointerUp(event: PointerLike): void;
}

/** Use num componente de moldura para ligar o drag da titlebar e o handoff SSD. */
export function useMoveDrag(w: WindowSnapshot): MoveDrag {
  const shell = useShell();
  const { setGeometry } = useWindows();
  const g = w.geometry;
  const frameRef = useRef<HTMLElement | null>(null);
  const headerRef = useRef<HTMLElement | null>(null);
  const dragRef = useRef<Drag | null>(null);
  // O grab continua mesmo quando o ponteiro sai do frame (domicile
  // `useFloatDrag.ts`: listener em `window` + pointer capture).
  const stopWindowListeners = useRef<(() => void) | null>(null);
  const geometryRef = useRef(g);
  geometryRef.current = g;
  const lastResize = useRef("");
  const [drag, setDrag] = useState<Drag | null>(null);
  const transformDrag = drag?.mode === "transform";

  useLayoutEffect(() => {
    const height = headerRef.current?.getBoundingClientRect().height ?? 0;
    void shell.rpc("windows.setTitlebarHeight", { id: w.id, height }).catch(() => {
      moveStats().titlebarErrors += 1;
      // Sem a medida, o roteador usa altura 0; o drag ainda funciona.
    });
  }, [shell, w.id]);

  useEffect(() => {
    // 0 é o ID do mouse no Servo pinado; o handoff Rust publica esse valor.
    // No handoff o Rust move a geometria em cada motion (ADR-0016): a web só
    // acompanha o snapshot, sem transform próprio nem RPC de posição.
    controllers.set(w.id, (press) => begin(press.x, press.y, press.pointerId ?? 0, "handoff"));
    return () => {
      if (controllers.get(w.id) !== undefined) controllers.delete(w.id);
    };
  }, [w.id]);

  useEffect(() => {
    const offMove = shell.onDomain("windows.moveRequest", (payload) => {
      const press = payload as HandedPress;
      if (press?.id) controllers.get(press.id)?.(press);
    });
    const offEnded = shell.onDomain("windows.moveEnded", (payload) => {
      const ended = payload as { id?: string };
      if (ended?.id !== w.id) return;
      stopWindowListeners.current?.();
      stopWindowListeners.current = null;
      dragRef.current = null;
      setDrag(null);
    });
    const offResize = shell.onDomain("windows.resizeRequest", (payload) => {
      const press = payload as HandedPress;
      const key = `${press?.id}:${press?.x}:${press?.y}:${press?.pointerId}`;
      if (lastResize.current === key) return;
      lastResize.current = key;
      moveStats().resizeUnsupported += 1;
      // Resize por pedido do cliente não é aplicado nesta camada.
    });
    return () => {
      offMove();
      offEnded();
      offResize();
    };
  }, [shell]);

  useEffect(() => () => stopWindowListeners.current?.(), []);

  useEffect(() => {
    if (!drag?.ending || drag.mode !== "transform") return;
    const final = drag.latest;
    if (
      g.x === final.x &&
      g.y === final.y &&
      g.width === final.width &&
      g.height === final.height
    ) {
      dragRef.current = null;
      setDrag(null);
    }
  }, [g.x, g.y, g.width, g.height, drag]);

  function begin(
    x: number,
    y: number,
    pointerId: number,
    explicitMode?: Drag["mode"],
  ) {
    if (dragRef.current) return;
    const start = { ...geometryRef.current };
    const next: Drag = {
      pointerId,
      startX: x,
      startY: y,
      start,
      latest: start,
      ending: false,
      mode:
        explicitMode ??
        (globalThis.window && "__shellkitMoveControl" in globalThis.window &&
        (globalThis.window as unknown as { __shellkitMoveControl: boolean }).__shellkitMoveControl
          ? "control"
          : "transform"),
    };
    dragRef.current = next;
    setDrag(next);
    if (next.mode === "handoff") moveStats().handoffs += 1;
    try {
      frameRef.current?.setPointerCapture(pointerId);
    } catch {
      moveStats().captureErrors += 1;
      // Servo devolve Ok sem captura quando não há ponteiro ativo.
    }
    // Rede dupla: `pointermove` em `window` mantém o arraste mesmo se a
    // captura não pegar (ponteiro fora da janela em movimento rápido).
    const onMove = (event: PointerLike) => moveTo(event.clientX, event.clientY);
    const onUp = (event: PointerLike) => end(event.clientX, event.clientY);
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onUp);
    stopWindowListeners.current = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("pointercancel", onUp);
    };
  }

  function moveTo(x: number, y: number) {
    const current = dragRef.current;
    if (!current || current.ending) return;
    const latest = nextMoveRect(current.start, x, y, current.startX, current.startY);
    current.latest = latest;
    const dx = x - current.startX;
    const dy = y - current.startY;
    const stats = moveStats();
    stats.seq += 1;
    stats.last = { x, y, dx, dy, mode: current.mode };

    // Visual local síncrono: pointermove altera apenas a composição da moldura.
    // Não há RPC nem atualização de React neste caminho.
    if (current.mode === "transform") {
      if (frameRef.current) {
        frameRef.current.style.transform = `translate3d(${dx}px, ${dy}px, 0)`;
      }
      stats.transformWrites += 1;
    } else if (current.mode === "control" && frameRef.current) {
      frameRef.current.style.left = `${latest.x}px`;
      frameRef.current.style.top = `${latest.y}px`;
      stats.layoutWrites += 2;
    }

    // Handoff: o Rust já moveu a geometria neste motion; a web apenas lê o
    // snapshot. Nem transform local, nem RPC — não há atraso a compensar.
    if (current.mode === "handoff") return;
    stats.rpcSent += 1;

    // Modelo Rust/HIT: polling leve, uma RPC por frame ao invés de uma por evento.
    // O release sempre commita a posição final imediatamente.
    const now = performance.now();
    const dragRecord = current as Drag & { rpcAt?: number; rpcTimer?: number };
    if (now - (dragRecord.rpcAt ?? 0) >= 16) {
      dragRecord.rpcAt = now;
      void setGeometry(w.id, latest).catch(() => {
        stats.rpcErrors += 1;
      });
    }
  }

  function end(x: number, y: number) {
    const current = dragRef.current;
    if (!current || current.ending) return;
    stopWindowListeners.current?.();
    stopWindowListeners.current = null;
    moveTo(x, y);
    const final = nextMoveRect(current.start, x, y, current.startX, current.startY);
    if (current.mode === "handoff") {
      // Geometria final já está no modelo Rust; apenas libera o estado web.
      dragRef.current = null;
      setDrag(null);
      return;
    }
    void setGeometry(w.id, final).catch(() => {
      moveStats().rpcErrors += 1;
    });
    current.ending = true;
    if (current.mode === "control") {
      dragRef.current = null;
      setDrag(null);
    } else {
      setDrag({ ...current });
    }
  }

  const frameStyle = useMemo<CSSProperties>(
    () => ({
      left: transformDrag ? drag!.start.x : g.x,
      top: transformDrag ? drag!.start.y : g.y,
      transform: transformDrag ? undefined : "none",
      willChange: transformDrag ? "transform" : undefined,
    }),
    [transformDrag, drag, g.x, g.y],
  );

  return {
    frameRef,
    headerRef,
    frameStyle,
    dragging: Boolean(drag),
    onFramePointerDown: () => {},
    onHeaderPointerDown: (event) => {
      if (event.button !== 0 || event.target?.tagName === "BUTTON") return;
      begin(event.clientX, event.clientY, event.pointerId);
    },
    onPointerMove: (event) => moveTo(event.clientX, event.clientY),
    onPointerUp: (event) => end(event.clientX, event.clientY),
  };
}
