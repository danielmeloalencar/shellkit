/**
 * @shellkit/react — adaptador React do shellkit (SPEC 7; SDK-DX v2).
 *
 * Capacidades primeiro: o dev importa funções imperativas e hooks reativos
 * (reexportados do @shellkit/core, sobre a MESMA store). Componentes prontos
 * são camada opcional headless-first — nenhum é o único acesso a uma
 * capacidade. Lógica (Context API, estado, efeitos) é livre.
 */
export * from "@shellkit/core";
export { ShellProvider, useShell } from "./provider.ts";
export type { ShellProviderProps } from "./provider.ts";
export * from "./hooks.ts";
export { WindowSurface } from "./window-surface.ts";
export type { WindowSurfaceProps } from "./window-surface.ts";
export { useMoveDrag, nextMoveRect } from "./window-drag.ts";
export type { MoveDrag } from "./window-drag.ts";
/** Camada fina opcional (SDK-DX v2 §4); nunca o único acesso a uma capacidade. */
export { WindowFrame, Panel, Dock, Launcher, WindowWithFrame } from "./components.ts";
export type {
  WindowFrameProps,
  PanelProps,
  DockProps,
  LauncherProps,
} from "./components.ts";
export {
  Desktop,
  QuickSettings,
  NotificationCenter,
  Tray,
  AltTab,
  LockScreen,
  OSD,
} from "./presets.ts";
export type { PresetProps, LockScreenProps, OsdProps } from "./presets.ts";