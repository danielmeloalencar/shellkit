/**
 * Componentes prontos = camada FINA OPCIONAL (SDK-DX v2 §4), headless-first.
 * Nenhum é o único acesso a uma capacidade: tudo aqui é construível do zero
 * com as funções/hooks do §3 (ver examples/from-scratch). Customização =
 * construir seu próprio componente com os dados, não "alguns estilos".
 *
 * Sem JSX de propósito: a fonte roda em Node puro (type stripping) nos testes.
 */
import { createElement, useState, type CSSProperties, type ReactNode } from "react";
import type { AppEntry, WindowSnapshot } from "@shellkit/core";
import { useApps, useWindows } from "./hooks.ts";
import { WindowSurface } from "./window-surface.ts";
import { useMoveDrag } from "./window-drag.ts";

export interface WindowFrameProps {
  window: WindowSnapshot;
  children?: ReactNode;
  style?: CSSProperties;
  /** Cabeçalho próprio do dev; default: título + botões de ação. */
  header?: ReactNode;
}

/** Moldura posicionada pela geometria autoritativa do Rust (SPEC 5.2). */
export function WindowFrame({ window: w, children, style, header }: WindowFrameProps) {
  const { focus, close, minimize, maximize } = useWindows();
  const g = w.geometry;
  const drag = useMoveDrag(w);
  return createElement(
    "div",
    {
      "data-window-frame": w.id,
      ref: drag.frameRef,
      onPointerMove: drag.onPointerMove,
      onPointerUp: drag.onPointerUp,
      onPointerCancel: drag.onPointerUp,
      style: {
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
        border: "1px solid #3a4152",
        borderRadius: 6,
        overflow: "hidden",
        background: "#000",
        ...style,
      },
      onPointerDown: () => void focus(w.id),
    },
    header ??
      createElement(
        "div",
        {
          ref: drag.headerRef,
          onPointerDown: drag.onHeaderPointerDown,
          style: {
            display: "flex",
            gap: 4,
            alignItems: "center",
            padding: "2px 6px",
            cursor: drag.dragging ? "grabbing" : "grab",
            touchAction: "none",
            background: "#20242e",
            color: "#dfe3ec",
            font: "12px sans-serif",
          },
        },
        createElement("span", { style: { flex: 1 } }, w.title ?? w.appId ?? w.id),
        createElement("button", { onClick: () => void minimize(w.id) }, "–"),
        createElement("button", { onClick: () => void maximize(w.id, !w.maximized) }, "□"),
        createElement("button", { onClick: () => void close(w.id) }, "×"),
      ),
    createElement("div", { style: { flex: 1, minHeight: 0 } }, children),
  );
}

export interface PanelProps {
  children?: ReactNode;
  style?: CSSProperties;
}

/** Barra superior simples; o conteúdo é do dev. */
export function Panel({ children, style }: PanelProps) {
  return createElement(
    "div",
    {
      "data-shellkit-panel": true,
      style: {
        position: "fixed",
        top: 0,
        left: 0,
        right: 0,
        height: 28,
        display: "flex",
        alignItems: "center",
        gap: 8,
        padding: "0 8px",
        background: "#181c24ee",
        color: "#dfe3ec",
        font: "13px sans-serif",
        zIndex: 10000,
        ...style,
      },
    },
    children,
  );
}

export interface DockProps {
  apps?: readonly AppEntry[];
  style?: CSSProperties;
}

/** Dock inferior: lança apps com um clique (useApps por baixo). */
export function Dock({ apps, style }: DockProps) {
  const fromHook = useApps();
  const list = apps ?? fromHook.apps;
  return createElement(
    "div",
    {
      "data-shellkit-dock": true,
      style: {
        position: "fixed",
        bottom: 8,
        left: "50%",
        transform: "translateX(-50%)",
        display: "flex",
        gap: 6,
        padding: 6,
        background: "#181c24cc",
        borderRadius: 10,
        zIndex: 10000,
        ...style,
      },
    },
    list.map((a) =>
      createElement(
        "button",
        {
          key: a.id,
          title: a.name,
          "data-shellkit-app-id": a.id,
          onClick: () => void fromHook.launch(a.id),
          style: { font: "12px sans-serif" },
        },
        a.name,
      ),
    ),
  );
}

export interface LauncherProps {
  open: boolean;
  onClose?: () => void;
}

/** Grade de apps com busca (useApps({query}) por baixo). */
export function Launcher({ open, onClose }: LauncherProps) {
  const [query, setQuery] = useState("");
  const { apps, launch } = useApps({ query });
  if (!open) return null;
  return createElement(
    "div",
    {
      "data-shellkit-launcher": true,
      style: {
        position: "fixed",
        inset: 0,
        background: "#10131add",
        zIndex: 10001,
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        padding: 48,
        gap: 16,
      },
      onClick: onClose,
    },
    createElement("input", {
      autoFocus: true,
      placeholder: "Buscar apps…",
      value: query,
      onClick: (e: { stopPropagation: () => void }) => e.stopPropagation(),
      onChange: (e: { target: { value: string } }) => setQuery(e.target.value),
      style: { width: 320, padding: 8, font: "14px sans-serif" },
    }),
    createElement(
      "div",
      {
        style: { display: "flex", flexWrap: "wrap", gap: 12, justifyContent: "center" },
        onClick: (e: { stopPropagation: () => void }) => e.stopPropagation(),
      },
      apps.map((a) =>
        createElement(
          "button",
          {
            key: a.id,
            "data-shellkit-app-id": a.id,
            onClick: () => {
              void launch(a.id);
              onClose?.();
            },
            style: { width: 96, height: 72, font: "12px sans-serif" },
          },
          a.name,
        ),
      ),
    ),
  );
}

/** Superfície + moldura prontas para o caso comum (opcional). */
export function WindowWithFrame({ window: w }: { window: WindowSnapshot }) {
  return createElement(WindowFrame, { window: w }, createElement(WindowSurface, { id: w.id }));
}