/**
 * Catálogo de capacidades imperativas do SDK-DX v2 §3 (A–I; [P] fica fora até
 * novo ADR). Cada função opera sobre o shell padrão (`getDefaultShell`), o
 * MESMO core/store dos hooks reativos do @shellkit/react.
 *
 * Convenções (SPEC 7.3 / SDK-DX v2 §1): getters nunca lançam por hardware
 * ausente — devolvem lista vazia / null com o domínio `unavailable` no hook;
 * `has*()` são síncronos e honestos; ações retornam Promise e rejeitam com
 * `RpcError` tipado (`code`, `message`) quando o Rust não implementa a rota.
 */
import { getDefaultShell, domainStatus, type ShellHandle } from "./shell.ts";
import type {
  AppEntry,
  AppsState,
  AudioNode,
  AudioState,
  AudioStream,
  BatteryState,
  BluetoothDevice,
  BluetoothState,
  ClipboardState,
  ConnectivityState,
  EthernetDevice,
  EthernetState,
  IdleState,
  InputState,
  KeyboardLayout,
  NightLightState,
  Notification,
  NotificationsState,
  OutputInfo,
  OutputsState,
  PowerState,
  SessionSnapshot,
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
  BrightnessState,
} from "./generated/protocol";

const snap = () => getDefaultShell().snapshot();
const rpc = <T>(method: string, params?: unknown): Promise<T> =>
  getDefaultShell().rpc<T>(method, params);
async function ready(): Promise<void> {
  await getDefaultShell().ready();
}

// --- A. Apps e lançamento ---
export async function getInstalledApps(): Promise<AppEntry[]> {
  await ready();
  return snap().apps?.all ?? [];
}
export async function searchApps(q: string): Promise<AppEntry[]> {
  const needle = q.trim().toLowerCase();
  const all = await getInstalledApps();
  if (!needle) return all;
  return all.filter((a) => a.name.toLowerCase().includes(needle));
}
export async function getApp(id: string): Promise<AppEntry | null> {
  return (await getInstalledApps()).find((a) => a.id === id) ?? null;
}
export async function getRecentApps(): Promise<string[]> {
  await ready();
  return snap().apps?.recent ?? [];
}
export async function getRunningApps(): Promise<string[]> {
  await ready();
  return snap().apps?.running ?? [];
}
/** URL do ícone servido pelo shell (`shell://icon/<id>?size=`); null se ausente. */
export async function getAppIcon(id: string, size = 48): Promise<string | null> {
  const app = await getApp(id);
  if (!app?.icon) return null;
  return `shell://icon/${encodeURIComponent(id)}?size=${size}`;
}
export function launchApp(id: string): Promise<unknown> {
  return rpc("apps.launch", { id });
}
export function launchWithFiles(id: string, files: readonly string[]): Promise<unknown> {
  return rpc("apps.launchWith", { id, files });
}
export function pinApp(id: string): Promise<unknown> {
  return rpc("apps.pin", { id });
}
export function unpinApp(id: string): Promise<unknown> {
  return rpc("apps.unpin", { id });
}

// --- B. Janelas e workspaces ---
export async function getWindows(): Promise<WindowSnapshot[]> {
  await ready();
  return Object.values(snap().windows ?? {}).filter(
    (w): w is WindowSnapshot => !!w,
  );
}
export async function getWindow(id: string): Promise<WindowSnapshot | null> {
  await ready();
  return snap().windows?.[id] ?? null;
}
export async function getFocusedWindow(): Promise<WindowSnapshot | null> {
  return (await getWindows()).find((w) => w.focused) ?? null;
}
export function focusWindow(id: string | null): Promise<unknown> {
  return rpc("windows.focus", { id });
}
export function closeWindow(id: string): Promise<unknown> {
  return rpc("windows.close", { id });
}
export function minimizeWindow(id: string, value = true): Promise<unknown> {
  return rpc("windows.minimize", { id, value });
}
export function maximizeWindow(id: string, value = true): Promise<unknown> {
  return rpc("windows.maximize", { id, value });
}
export function fullscreenWindow(id: string, value = true): Promise<unknown> {
  return rpc("windows.fullscreen", { id, value });
}
export function moveWindowToWorkspace(id: string, workspace: string): Promise<unknown> {
  return rpc("windows.moveToWorkspace", { id, workspace });
}
export function moveWindowToOutput(id: string, output: string): Promise<unknown> {
  return rpc("windows.moveToOutput", { id, output });
}
export function setWindowGeometry(id: string, rect: WindowGeometry): Promise<unknown> {
  return rpc("windows.setGeometry", { id, rect });
}
export function raiseWindow(id: string): Promise<unknown> {
  return rpc("windows.raise", { id });
}
export async function getWorkspaces(): Promise<WorkspaceEntry[]> {
  await ready();
  return snap().workspaces?.list ?? [];
}
export async function getActiveWorkspace(): Promise<string | null> {
  await ready();
  return snap().workspaces?.active ?? null;
}
export function createWorkspace(name: string): Promise<unknown> {
  return rpc("workspaces.create", { name });
}
export function removeWorkspace(id: string): Promise<unknown> {
  return rpc("workspaces.remove", { id });
}
export function activateWorkspace(id: string): Promise<unknown> {
  return rpc("workspaces.activate", { id });
}
export function renameWorkspace(id: string, name: string): Promise<unknown> {
  return rpc("workspaces.rename", { id, name });
}

// --- C. Monitores, brilho, night light, tema, wallpaper ---
export async function getOutputs(): Promise<OutputInfo[]> {
  await ready();
  return snap().outputs?.list ?? [];
}
export function setOutputLayout(
  layout: "single" | "extend" | "mirror" | string,
): Promise<unknown> {
  return rpc("outputs.setLayout", { layout });
}
export function setOutputMode(id: string, mode: { width: number; height: number; refresh_mhz: number }): Promise<unknown> {
  return rpc("outputs.setMode", { id, mode });
}
export function setOutputScale(id: string, scale: number): Promise<unknown> {
  return rpc("outputs.setScale", { id, scale });
}
export function setOutputPosition(id: string, x: number, y: number): Promise<unknown> {
  return rpc("outputs.setPosition", { id, x, y });
}
export function enableOutput(id: string, enabled: boolean): Promise<unknown> {
  return rpc("outputs.enable", { id, enabled });
}
export function setPrimaryOutput(id: string): Promise<unknown> {
  return rpc("outputs.setPrimary", { id });
}
export async function getBrightness(output?: string): Promise<number | null> {
  await ready();
  const b = snap().brightness;
  if (!b?.supported) return null;
  if (output) return b.outputs?.[output] ?? null;
  return b.value;
}
export function hasBacklight(): boolean {
  return snap().brightness?.supported === true;
}
export function setBrightness(value: number, output?: string): Promise<unknown> {
  return rpc("brightness.set", { value, output });
}
export async function getNightLight(): Promise<NightLightState | null> {
  await ready();
  return snap().night_light ?? null;
}
export function setNightLight(cfg: {
  enabled?: boolean;
  temperature?: number;
  schedule?: string | null;
}): Promise<unknown> {
  return rpc("nightlight.set", cfg);
}
export async function getTheme(): Promise<ThemeState | null> {
  await ready();
  return snap().theme ?? null;
}
export function setScheme(scheme: "light" | "dark" | "auto"): Promise<unknown> {
  return rpc("theme.setScheme", { scheme });
}
export function setAccent(accent: string): Promise<unknown> {
  return rpc("theme.setAccent", { accent });
}
export async function getWallpaper(output?: string): Promise<string | null> {
  await ready();
  const w = snap().wallpaper;
  if (!w) return null;
  if (output) return w.outputs?.[output] ?? null;
  return w.path;
}
export function setWallpaper(
  output: string | null,
  path: string,
  mode = "zoom",
): Promise<unknown> {
  return rpc("wallpaper.set", { output, path, mode });
}

// --- D. Rede ---
export async function getConnectivity(): Promise<ConnectivityState | null> {
  await ready();
  return snap().connectivity ?? null;
}
export function hasWifi(): boolean {
  return snap().wifi?.present === true;
}
export function hasEthernet(): boolean {
  return snap().ethernet?.present === true;
}
export async function getWifiDevice(): Promise<WifiState | null> {
  await ready();
  return snap().wifi ?? null;
}
export function setWifiEnabled(enabled: boolean): Promise<unknown> {
  return rpc("wifi.setEnabled", { enabled });
}
export function scanWifi(): Promise<unknown> {
  return rpc("wifi.scan", {});
}
export async function getWifiNetworks(): Promise<WifiNetwork[]> {
  await ready();
  return snap().wifi?.networks ?? [];
}
export async function getSavedNetworks(): Promise<string[]> {
  await ready();
  return snap().wifi?.saved ?? [];
}
export function connectWifi(ssid: string, password?: string): Promise<unknown> {
  return rpc("wifi.connect", { ssid, password });
}
export function disconnectWifi(): Promise<unknown> {
  return rpc("wifi.disconnect", {});
}
export function forgetWifi(ssid: string): Promise<unknown> {
  return rpc("wifi.forget", { ssid });
}
export async function getEthernetDevices(): Promise<EthernetDevice[]> {
  await ready();
  return snap().ethernet?.devices ?? [];
}

// --- E. Bluetooth ---
export function hasBluetooth(): boolean {
  return snap().bluetooth?.present === true;
}
export async function getBluetooth(): Promise<BluetoothState | null> {
  await ready();
  return snap().bluetooth ?? null;
}
export function setBluetoothPowered(powered: boolean): Promise<unknown> {
  return rpc("bluetooth.setPowered", { powered });
}
export function startBluetoothDiscovery(): Promise<unknown> {
  return rpc("bluetooth.startDiscovery", {});
}
export function stopBluetoothDiscovery(): Promise<unknown> {
  return rpc("bluetooth.stopDiscovery", {});
}
export async function getBluetoothDevices(): Promise<BluetoothDevice[]> {
  await ready();
  return snap().bluetooth?.devices ?? [];
}
export function pairBluetoothDevice(id: string): Promise<unknown> {
  return rpc("bluetooth.pair", { id });
}
export function connectBluetoothDevice(id: string): Promise<unknown> {
  return rpc("bluetooth.connect", { id });
}
export function disconnectBluetoothDevice(id: string): Promise<unknown> {
  return rpc("bluetooth.disconnect", { id });
}
export function forgetBluetoothDevice(id: string): Promise<unknown> {
  return rpc("bluetooth.forget", { id });
}

// --- F. Áudio ---
export function hasAudio(): boolean {
  return snap().audio?.present === true;
}
export async function getAudio(): Promise<AudioState | null> {
  await ready();
  return snap().audio ?? null;
}
export async function getAudioNodes(): Promise<AudioNode[]> {
  await ready();
  return snap().audio?.nodes ?? [];
}
export function setVolume(node: string, volume: number): Promise<unknown> {
  return rpc("audio.setVolume", { node, volume });
}
export function muteNode(node: string, muted: boolean): Promise<unknown> {
  return rpc("audio.mute", { node, muted });
}
export function setDefaultOutput(node: string): Promise<unknown> {
  return rpc("audio.setDefaultOutput", { node });
}
export function setDefaultInput(node: string): Promise<unknown> {
  return rpc("audio.setDefaultInput", { node });
}
export function moveStream(stream: string, node: string): Promise<unknown> {
  return rpc("audio.moveStream", { stream, node });
}
export async function getAudioStreams(): Promise<AudioStream[]> {
  await ready();
  return snap().audio?.streams ?? [];
}
export function setStreamVolume(stream: string, volume: number): Promise<unknown> {
  return rpc("audio.setStreamVolume", { stream, volume });
}
export function setStreamMute(stream: string, muted: boolean): Promise<unknown> {
  return rpc("audio.setStreamMute", { stream, muted });
}

// --- G. Energia ---
export function hasBattery(): boolean {
  return snap().power?.battery?.present === true;
}
export async function getBattery(): Promise<BatteryState | null> {
  await ready();
  return snap().power?.battery ?? null;
}
export async function getPowerProfile(): Promise<string | null> {
  await ready();
  return snap().power?.profile ?? null;
}
export function setPowerProfile(
  profile: "balanced" | "performance" | "power-saver" | string,
): Promise<unknown> {
  return rpc("power.setProfile", { profile });
}

// --- H. Notificações, tray, clipboard ---
export async function getNotifications(): Promise<Notification[]> {
  await ready();
  return snap().notifications?.list ?? [];
}
export async function getDnd(): Promise<boolean> {
  await ready();
  return snap().notifications?.dnd ?? false;
}
export function dismissNotification(id: number): Promise<unknown> {
  return rpc("notifications.dismiss", { id });
}
export function invokeNotification(id: number, action: string): Promise<unknown> {
  return rpc("notifications.invoke", { id, action });
}
export function clearNotifications(): Promise<unknown> {
  return rpc("notifications.clear", {});
}
export function setDnd(dnd: boolean): Promise<unknown> {
  return rpc("notifications.setDnd", { dnd });
}
export function notify(n: {
  title: string;
  body?: string;
  icon?: string;
  actions?: { id: string; label: string }[];
}): Promise<unknown> {
  return rpc("notifications.notify", n);
}
export async function getTrayItems(): Promise<TrayItem[]> {
  await ready();
  return snap().tray?.items ?? [];
}
export async function getTrayMenu(id: string): Promise<TrayMenuEntry[]> {
  return (await getTrayItems()).find((i) => i.id === id)?.menu ?? [];
}
export function activateTrayItem(id: string): Promise<unknown> {
  return rpc("tray.activate", { id });
}
export function secondaryActivateTrayItem(id: string): Promise<unknown> {
  return rpc("tray.secondaryActivate", { id });
}
export function scrollTrayItem(id: string, delta: number): Promise<unknown> {
  return rpc("tray.scroll", { id, delta });
}
export function triggerTrayMenu(id: string, entry: string): Promise<unknown> {
  return rpc("tray.triggerMenu", { id, entry });
}
export async function getClipboard(): Promise<ClipboardState | null> {
  await ready();
  return snap().clipboard ?? null;
}
export function copyToClipboard(content: string, mimetype = "text/plain"): Promise<unknown> {
  return rpc("clipboard.copy", { content, mimetype });
}
export function pasteFromClipboard(): Promise<unknown> {
  return rpc("clipboard.paste", {});
}
export function clearClipboard(): Promise<unknown> {
  return rpc("clipboard.clear", {});
}

// --- I. Sessão, idle, input, atalhos ---
export async function getSession(): Promise<SessionSnapshot | null> {
  await ready();
  return snap().session ?? null;
}
export async function getUser(): Promise<UserInfo | null> {
  await ready();
  return snap().session?.user ?? null;
}
export function lockSession(): Promise<unknown> {
  return rpc("session.lock", {});
}
/** Segredo: o corpo desta rota nunca vai para log (SPEC 6.1). */
export function unlockSession(password: string): Promise<unknown> {
  return rpc("session.authenticate", { password });
}
export function logout(): Promise<unknown> {
  return rpc("session.logout", {});
}
export function suspend(): Promise<unknown> {
  return rpc("session.suspend", {});
}
export function reboot(): Promise<unknown> {
  return rpc("session.reboot", {});
}
export function poweroff(): Promise<unknown> {
  return rpc("session.poweroff", {});
}
export async function getIdle(): Promise<IdleState | null> {
  await ready();
  return snap().idle ?? null;
}
export function inhibitIdle(): Promise<unknown> {
  return rpc("idle.inhibit", {});
}
export async function getKeyboardLayouts(): Promise<KeyboardLayout[]> {
  await ready();
  return snap().input?.layouts ?? [];
}
export async function getPointerConfig(): Promise<Pick<
  InputState,
  "pointer_speed" | "natural_scroll"
> | null> {
  await ready();
  const i = snap().input;
  if (!i) return null;
  return { pointer_speed: i.pointer_speed, natural_scroll: i.natural_scroll };
}
export function setKeyboardLayout(id: string): Promise<unknown> {
  return rpc("input.setLayout", { id });
}
export function setRepeat(delayMs: number, rate: number): Promise<unknown> {
  return rpc("input.setRepeat", { delay_ms: delayMs, rate });
}
export function setPointerSpeed(speed: number): Promise<unknown> {
  return rpc("input.setPointerSpeed", { speed });
}
export function setNaturalScroll(enabled: boolean): Promise<unknown> {
  return rpc("input.setNaturalScroll", { enabled });
}
/**
 * Registra um acorde na tabela do Rust e chama `fn` quando `shortcut.fired`
 * chega (o Rust nunca espera o JS). Devolve a função de unregister.
 */
export function registerShortcut(chord: string, fn: () => void): () => void {
  const shell = getDefaultShell();
  const actionId = `js:${chord}`;
  void shell.rpc("shortcuts.register", { chord, action_id: actionId });
  const off = shell.onDomain("shortcut.fired", (payload) => {
    const p = payload as { action_id?: string } | null;
    if (p?.action_id === actionId) fn();
  });
  return () => {
    off();
    void shell.rpc("shortcuts.unregister", { chord });
  };
}
export async function getRegisteredShortcuts(): Promise<ShortcutBinding[]> {
  await ready();
  return snap().shortcuts?.registered ?? [];
}

// --- Status/suporte por domínio (para hooks e UI honesta) ---
export const domainSupport = {
  apps: (s: ShellHandle) => domainStatus(s, (x) => !!x.apps),
  windows: (s: ShellHandle) => domainStatus(s, (x) => !!x.windows),
  workspaces: (s: ShellHandle) => domainStatus(s, (x) => !!x.workspaces),
  outputs: (s: ShellHandle) => domainStatus(s, (x) => !!x.outputs),
  brightness: (s: ShellHandle) => domainStatus(s, (x) => x.brightness?.supported === true),
  nightLight: (s: ShellHandle) => domainStatus(s, (x) => x.night_light?.supported === true),
  theme: (s: ShellHandle) => domainStatus(s, (x) => !!x.theme),
  wallpaper: (s: ShellHandle) => domainStatus(s, (x) => !!x.wallpaper),
  connectivity: (s: ShellHandle) => domainStatus(s, (x) => !!x.connectivity),
  wifi: (s: ShellHandle) => domainStatus(s, (x) => x.wifi?.present === true),
  ethernet: (s: ShellHandle) => domainStatus(s, (x) => x.ethernet?.present === true),
  bluetooth: (s: ShellHandle) => domainStatus(s, (x) => x.bluetooth?.present === true),
  audio: (s: ShellHandle) => domainStatus(s, (x) => x.audio?.present === true),
  power: (s: ShellHandle) => domainStatus(s, (x) => !!x.power),
  notifications: (s: ShellHandle) => domainStatus(s, (x) => !!x.notifications),
  tray: (s: ShellHandle) => domainStatus(s, (x) => !!x.tray),
  clipboard: (s: ShellHandle) => domainStatus(s, (x) => !!x.clipboard),
  session: (s: ShellHandle) => domainStatus(s, (x) => !!x.session),
  idle: (s: ShellHandle) => domainStatus(s, (x) => !!x.idle),
  input: (s: ShellHandle) => domainStatus(s, (x) => !!x.input),
  shortcuts: (s: ShellHandle) => domainStatus(s, (x) => !!x.shortcuts),
} as const;

export type {
  AppEntry,
  AppsState,
  AudioState,
  BluetoothState,
  ClipboardState,
  ConnectivityState,
  EthernetState,
  IdleState,
  InputState,
  NightLightState,
  NotificationsState,
  OutputsState,
  PowerState,
  SessionSnapshot,
  ShortcutsState,
  ThemeState,
  TrayState,
  WallpaperState,
  WifiState,
  WorkspacesState,
  BrightnessState,
};