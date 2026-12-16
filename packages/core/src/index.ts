/**
 * @shellkit/core — cliente RPC tipado, store externa e catálogo de capacidades
 * imperativas da ponte `shell://` (SPEC 6/7; SDK-DX v2 §3).
 *
 * Tipos gerados de Rust por ts-rs (`src/generated/protocol.ts`); não editar.
 * O core recusa `protocolVersion` com major diferente do esperado.
 */
export {
  ShellClient,
  RpcError,
  isRpcOk,
  TOKEN_HEADER,
} from "./client.ts";
export type {
  HelloResult,
  RpcErr,
  RpcOk,
  ShellEvent,
  RpcResponse,
  ShellPushGlobal,
  ShellClientOptions,
} from "./client.ts";
export type { JsonValue } from "./generated/serde_json/JsonValue.ts";

/** Store externa (subscribe/getSnapshot) e contrato de patches de estado. */
export { ShellStore, StoreError, patchFromEvent } from "./store.ts";
export type {
  GapInfo,
  Path,
  ShellState,
  ShellStoreOptions,
  Snapshot,
  StatePatch,
  StoreStatus,
} from "./store.ts";

/** Shell handle: cliente + store + domínios, sem provider imposto. */
export {
  createShell,
  setDefaultShell,
  getDefaultShell,
  domainStatus,
} from "./shell.ts";
export type { ShellHandle, CreateShellOptions, DomainListener } from "./shell.ts";

/** Catálogo de capacidades imperativas (SDK-DX v2 §3 A–I). */
export * from "./catalog.ts";
/** As mesmas ações, vinculadas a um handle explícito para adaptadores. */
export { shellActions } from "./actions.ts";
export type { ShellActions } from "./actions.ts";

/** Tipos de domínio do contrato (gerados; fonte: shellkit-protocol). */
export type {
  AppEntry,
  AppsState,
  AudioNode,
  AudioStream,
  AudioState,
  BatteryState,
  BluetoothDevice,
  BluetoothPairingState,
  BluetoothState,
  BrightnessState,
  ClipboardState,
  ConnectivityState,
  EthernetDevice,
  EthernetState,
  IdleState,
  InputState,
  KeyboardLayout,
  NightLightState,
  Notification,
  NotificationAction,
  NotificationsState,
  OutputInfo,
  OutputMode,
  OutputPosition,
  OutputsState,
  PowerState,
  SessionSnapshot,
  ShellSnapshot,
  ShortcutBinding,
  ShortcutsState,
  ThemeState,
  TrayItem,
  TrayMenuEntry,
  TrayState,
  UserInfo,
  WallpaperState,
  WifiNetwork,
  WifiState,
  WindowGeometry,
  WindowSnapshot,
  WorkspaceEntry,
  WorkspacesState,
} from "./generated/protocol";