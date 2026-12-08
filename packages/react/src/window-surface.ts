/**
 * `<WindowSurface id={w.id} />` (SPEC 5): o conteúdo do cliente Wayland dentro
 * da cena web, sem hole-punch. Renderiza um `<canvas>` com o atributo
 * `data-shellkit-external-image` (gancho canvas-reuse do Servo patchado,
 * ADR-0001/0004); o Rust publica a textura do cliente como imagem externa.
 *
 * O canvas participa do layout CSS normal: posicionamento/stacking/efeitos são
 * do dev (WindowFrame etc.), a partir da geometria autoritativa do Rust.
 * Janela inexistente/removeida ⇒ null (a superfície some da cena).
 */
import {
  createElement,
  useCallback,
  useEffect,
  useRef,
  useSyncExternalStore,
  type CSSProperties,
} from "react";
import type { ShellState, WindowSnapshot } from "@shellkit/core";
import { useShell } from "./provider.ts";

export interface WindowSurfaceProps {
  id: string;
  className?: string;
  style?: CSSProperties;
}

export function WindowSurface({ id, className, style }: WindowSurfaceProps) {
  const { store } = useShell();
  const select = useCallback(
    (s: ShellState): WindowSnapshot | null =>
      (s.data.windows as unknown as Record<string, WindowSnapshot> | undefined)?.[id] ??
      null,
    [id],
  );
  const subscribe = useCallback(
    (cb: () => void) => store.subscribeSelected(select, cb),
    [store, select],
  );
  const win = useSyncExternalStore(
    subscribe,
    () => select(store.getSnapshot()),
    () => select(store.getSnapshot()),
  );
  const ref = useRef<HTMLCanvasElement | null>(null);
  const width = win?.geometry.width;
  const height = win?.geometry.height;
  // O gancho canvas-reuse só registra a imagem externa quando o canvas tem um
  // contexto de renderização (Placeholder não tem ImageKey) — lição do P1
  // passo 4. Re-executa quando o tamanho muda (resize re-registra).
  useEffect(() => {
    ref.current?.getContext("2d");
  }, [id, width, height]);
  if (!win) return null;
  const g = win.geometry;
  return createElement("canvas", {
    ref,
    "data-shellkit-external-image": id,
    width: Math.round(g.width),
    height: Math.round(g.height),
    className,
    style: { display: "block", width: "100%", height: "100%", ...style },
  });
}