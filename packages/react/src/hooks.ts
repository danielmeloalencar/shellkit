/**
 * Hooks reativos do catálogo SDK-DX v2 §3 (A–I), sobre a MESMA store do core
 * que as funções imperativas. Seletor por domínio: só re-renderiza quando o
 * recorte muda (SPEC 7.3). `status`/`supported` honestos; hardware ausente
 * nunca lança. Ações delegam às funções imperativas do core (mesmo RPC).
 */
import { useCallback, useEffect, useMemo, useSyncExternalStore } from "react";
import {
  domainSupport,
  type ShellHandle,
  type ShellState,
  type StoreStatus,
  type ShellSnapshot,
  type AppsState,
  type WorkspacesState,
  type OutputsState,
  type BrightnessState,
  type NightLightState,
  type ThemeState,
  type WallpaperState,
  type ConnectivityState,
  type WifiState,
  type EthernetState,
  type BluetoothState,
  type AudioState,
  type PowerState,
  type NotificationsState,
  type TrayState,
  type ClipboardState,
  type SessionSnapshot,
  type IdleState,
  type InputState,
  type ShortcutsState,
  type WindowSnapshot,
  launchApp,
  launchWithFiles,
  pinApp,
  unpinApp,
  focusWindow,
  closeWindow,
  minimizeWindow,
  maximizeWindow,
  fullscreenWindow,
  moveWindowToWorkspace,
  moveWindowToOutput,
  setWindowGeometry,
  raiseWindow,
  createWorkspace,
  removeWorkspace,
  activateWorkspace,
  renameWorkspace,
  setOutputLayout,
  setOutputMode,
  setOutputScale,
  setOutputPosition,
  enableOutput,
  setPrimaryOutput,
  setBrightness,
  setNightLight,
  setScheme,
  setAccent,
  setWallpaper,
  setWifiEnabled,
  scanWifi,
  connectWifi,
  disconnectWifi,
  forgetWifi,
  setBluetoothPowered,
  startBluetoothDiscovery,
  stopBluetoothDiscovery,
  pairBluetoothDevice,
  connectBluetoothDevice,
  disconnectBluetoothDevice,
  forgetBluetoothDevice,
  setVolume,
  muteNode,
  setDefaultOutput,
  setDefaultInput,
  moveStream,
  setStreamVolume,
  setStreamMute,
  setPowerProfile,
  dismissNotification,
  invokeNotification,
  clearNotifications,
  setDnd,
  notify,
  activateTrayItem,
  secondaryActivateTrayItem,
  scrollTrayItem,
  triggerTrayMenu,
  copyToClipboard,
  pasteFromClipboard,
  clearClipboard,
  lockSession,
  unlockSession,
  logout,
  suspend,
  reboot,
  poweroff,
  inhibitIdle,
  setKeyboardLayout,
  setRepeat,
  setPointerSpeed,
  setNaturalScroll,
} from "@shellkit/core";
import { useShell } from "./provider.ts";

type Sel<T> = (snap: ShellSnapshot) => T;

const selApps: Sel<AppsState | null> = (x) => x.apps ?? null;
const selWindows: Sel<ShellSnapshot["windows"]> = (x) => x.windows ?? {};
const selWorkspaces: Sel<WorkspacesState | null> = (x) => x.workspaces ?? null;
const selOutputs: Sel<OutputsState | null> = (x) => x.outputs ?? null;
const selBrightness: Sel<BrightnessState | null> = (x) => x.brightness ?? null;
const selNightLight: Sel<NightLightState | null> = (x) => x.night_light ?? null;
const selTheme: Sel<ThemeState | null> = (x) => x.theme ?? null;
const selWallpaper: Sel<WallpaperState | null> = (x) => x.wallpaper ?? null;
const selConnectivity: Sel<ConnectivityState | null> = (x) => x.connectivity ?? null;
const selWifi: Sel<WifiState | null> = (x) => x.wifi ?? null;
const selEthernet: Sel<EthernetState | null> = (x) => x.ethernet ?? null;
const selBluetooth: Sel<BluetoothState | null> = (x) => x.bluetooth ?? null;
const selAudio: Sel<AudioState | null> = (x) => x.audio ?? null;
const selPower: Sel<PowerState | null> = (x) => x.power ?? null;
const selNotifications: Sel<NotificationsState | null> = (x) => x.notifications ?? null;
const selTray: Sel<TrayState | null> = (x) => x.tray ?? null;
const selClipboard: Sel<ClipboardState | null> = (x) => x.clipboard ?? null;
const selSession: Sel<SessionSnapshot | null> = (x) => x.session ?? null;
const selIdle: Sel<IdleState | null> = (x) => x.idle ?? null;
const selInput: Sel<InputState | null> = (x) => x.input ?? null;
const selShortcuts: Sel<ShortcutsState | null> = (x) => x.shortcuts ?? null;

/** Recorte estável da store + status do domínio (SPEC 7.3). */
function useSlice<T>(
  shell: ShellHandle,
  sel: Sel<T>,
  support: (s: ShellHandle) => StoreStatus,
): { status: StoreStatus; value: T } {
  const select = useCallback((st: ShellState) => sel(st.data as unknown as ShellSnapshot), [sel]);
  const subscribe = useCallback(
    (cb: () => void) => shell.store.subscribeSelected(select, cb),
    [shell, select],
  );
  const value = useSyncExternalStore(
    subscribe,
    () => select(shell.store.getSnapshot()),
    () => select(shell.store.getSnapshot()),
  );
  const status = useSyncExternalStore(
    shell.store.subscribe,
    () => support(shell),
    () => support(shell),
  );
  return { status, value };
}

// --- A. Apps ---
export interface UseAppsOptions {
  query?: string;
  category?: string;
}
export function useApps(opts: UseAppsOptions = {}) {
  const shell = useShell();
  const { status, value } = useSlice(shell, selApps, domainSupport.apps);
  const { query, category } = opts;
  const apps = useMemo(() => {
    let list = value?.all ?? [];
    if (category) list = list.filter((a) => a.categories.includes(category));
    const needle = query?.trim().toLowerCase();
    if (needle) list = list.filter((a) => a.name.toLowerCase().includes(needle));
    return list;
  }, [value, query, category]);
  return useMemo(
    () => ({
      status,
      supported: status === "ready",
      apps,
      all: value?.all ?? [],
      byCategory: value?.by_category ?? {},
      recent: value?.recent ?? [],
      running: value?.running ?? [],
      pinned: value?.pinned ?? [],
      launch: launchApp,
      launchWith: launchWithFiles,
      pin: pinApp,
      unpin: unpinApp,
    }),
    [status, apps, value],
  );
}

// --- B. Janelas e workspaces ---
export interface WindowsFilter {
  workspace?: string;
}
export function useWindows(filter: WindowsFilter = {}) {
  const shell = useShell();
  const { status, value } = useSlice(shell, selWindows, domainSupport.windows);
  const workspace = filter.workspace;
  const windows = useMemo(() => {
    const list = Object.values(value).filter((w): w is WindowSnapshot => !!w);
    const scoped =
      workspace === undefined || workspace === "current"
        ? list
        : list.filter((w) => w.workspace === workspace);
    return scoped.sort((a, b) => a.z - b.z);
  }, [value, workspace]);
  return useMemo(
    () => ({
      status,
      windows,
      focus: focusWindow,
      close: closeWindow,
      minimize: minimizeWindow,
      maximize: maximizeWindow,
      fullscreen: fullscreenWindow,
      moveToWorkspace: moveWindowToWorkspace,
      moveToOutput: moveWindowToOutput,
      setGeometry: setWindowGeometry,
      raise: raiseWindow,
    }),
    [status, windows],
  );
}

export function useFocusedWindow() {
  const shell = useShell();
  const sel = useCallback(
    (x: ShellSnapshot) => Object.values(x.windows ?? {}).find((w) => w?.focused) ?? null,
    [],
  );
  const { status, value } = useSlice(shell, sel, domainSupport.windows);
  return useMemo(() => ({ status, window: value }), [status, value]);
}

export function useWorkspaces() {
  const shell = useShell();
  const { status, value } = useSlice(shell, selWorkspaces, domainSupport.workspaces);
  return useMemo(
    () => ({
      status,
      list: value?.list ?? [],
      active: value?.active ?? null,
      create: createWorkspace,
      remove: removeWorkspace,
      activate: activateWorkspace,
      rename: renameWorkspace,
    }),
    [status, value],
  );
}

// --- C. Monitores etc. ---
export function useOutputs() {
  const shell = useShell();
  const { status, value } = useSlice(shell, selOutputs, domainSupport.outputs);
  return useMemo(
    () => ({
      status,
      outputs: value?.list ?? [],
      layout: value?.layout ?? null,
      setLayout: setOutputLayout,
      setMode: setOutputMode,
      setScale: setOutputScale,
      setPosition: setOutputPosition,
      enable: enableOutput,
      setPrimary: setPrimaryOutput,
    }),
    [status, value],
  );
}

export function useBrightness(output?: string) {
  const shell = useShell();
  const { status, value } = useSlice(shell, selBrightness, domainSupport.brightness);
  const level = output ? (value?.outputs?.[output] ?? null) : (value?.value ?? null);
  return useMemo(
    () => ({
      status,
      supported: value?.supported === true,
      value: level,
      set: setBrightness,
    }),
    [status, value, level],
  );
}

export function useNightLight() {
  const shell = useShell();
  const { status, value } = useSlice(shell, selNightLight, domainSupport.nightLight);
  return useMemo(
    () => ({
      status,
      supported: value?.supported === true,
      enabled: value?.enabled ?? false,
      temperature: value?.temperature ?? null,
      schedule: value?.schedule ?? null,
      set: setNightLight,
    }),
    [status, value],
  );
}

export function useTheme() {
  const shell = useShell();
  const { status, value } = useSlice(shell, selTheme, domainSupport.theme);
  return useMemo(
    () => ({
      status,
      scheme: value?.scheme ?? null,
      followSystem: value?.follow_system ?? false,
      accent: value?.accent ?? null,
      setScheme,
      setAccent,
    }),
    [status, value],
  );
}

export function useWallpaper(output?: string) {
  const shell = useShell();
  const { status, value } = useSlice(shell, selWallpaper, domainSupport.wallpaper);
  const path = output ? (value?.outputs?.[output] ?? null) : (value?.path ?? null);
  return useMemo(
    () => ({ status, path, mode: value?.mode ?? null, set: setWallpaper }),
    [status, value, path],
  );
}

// --- D. Rede ---
export function useConnectivity() {
  const shell = useShell();
  const { status, value } = useSlice(shell, selConnectivity, domainSupport.connectivity);
  return useMemo(
    () => ({
      status,
      online: value?.online ?? false,
      level: value?.level ?? null,
      type: value?.type ?? null,
    }),
    [status, value],
  );
}

export function useWifi() {
  const shell = useShell();
  const { status, value } = useSlice(shell, selWifi, domainSupport.wifi);
  return useMemo(
    () => ({
      status,
      present: value?.present === true,
      enabled: value?.enabled ?? false,
      networks: value?.networks ?? [],
      active: value?.active ?? null,
      saved: value?.saved ?? [],
      setEnabled: setWifiEnabled,
      scan: scanWifi,
      connect: connectWifi,
      disconnect: disconnectWifi,
      forget: forgetWifi,
    }),
    [status, value],
  );
}

export function useEthernet() {
  const shell = useShell();
  const { status, value } = useSlice(shell, selEthernet, domainSupport.ethernet);
  return useMemo(
    () => ({ status, present: value?.present === true, devices: value?.devices ?? [] }),
    [status, value],
  );
}

// --- E. Bluetooth ---
export function useBluetooth() {
  const shell = useShell();
  const { status, value } = useSlice(shell, selBluetooth, domainSupport.bluetooth);
  return useMemo(
    () => ({
      status,
      present: value?.present === true,
      powered: value?.powered ?? false,
      discovering: value?.discovering ?? false,
      devices: value?.devices ?? [],
      setPowered: setBluetoothPowered,
      startDiscovery: startBluetoothDiscovery,
      stopDiscovery: stopBluetoothDiscovery,
      pair: pairBluetoothDevice,
      connect: connectBluetoothDevice,
      disconnect: disconnectBluetoothDevice,
      forget: forgetBluetoothDevice,
    }),
    [status, value],
  );
}

// --- F. Áudio ---
export function useAudio() {
  const shell = useShell();
  const { status, value } = useSlice(shell, selAudio, domainSupport.audio);
  return useMemo(
    () => ({
      status,
      present: value?.present === true,
      nodes: value?.nodes ?? [],
      streams: value?.streams ?? [],
      setVolume,
      mute: muteNode,
      setDefaultOutput,
      setDefaultInput,
      moveStream,
      setStreamVolume,
      setStreamMute,
    }),
    [status, value],
  );
}

// --- G. Energia ---
export function usePower() {
  const shell = useShell();
  const { status, value } = useSlice(shell, selPower, domainSupport.power);
  return useMemo(
    () => ({
      status,
      battery: value?.battery ?? null,
      hasBattery: value?.battery?.present === true,
      profile: value?.profile ?? null,
      profiles: value?.profiles ?? [],
      setProfile: setPowerProfile,
    }),
    [status, value],
  );
}

// --- H. Notificações, tray, clipboard ---
export function useNotifications() {
  const shell = useShell();
  const { status, value } = useSlice(shell, selNotifications, domainSupport.notifications);
  return useMemo(
    () => ({
      status,
      list: value?.list ?? [],
      dnd: value?.dnd ?? false,
      dismiss: dismissNotification,
      invoke: invokeNotification,
      clear: clearNotifications,
      setDnd,
      notify,
    }),
    [status, value],
  );
}

export function useTray() {
  const shell = useShell();
  const { status, value } = useSlice(shell, selTray, domainSupport.tray);
  return useMemo(
    () => ({
      status,
      items: value?.items ?? [],
      activate: activateTrayItem,
      secondaryActivate: secondaryActivateTrayItem,
      scroll: scrollTrayItem,
      triggerMenu: triggerTrayMenu,
    }),
    [status, value],
  );
}

export function useClipboard() {
  const shell = useShell();
  const { status, value } = useSlice(shell, selClipboard, domainSupport.clipboard);
  return useMemo(
    () => ({
      status,
      mimetypes: value?.mimetypes ?? [],
      content: value?.content ?? null,
      copy: copyToClipboard,
      paste: pasteFromClipboard,
      clear: clearClipboard,
    }),
    [status, value],
  );
}

// --- I. Sessão, idle, input, atalhos ---
export function useSession() {
  const shell = useShell();
  const { status, value } = useSlice(shell, selSession, domainSupport.session);
  return useMemo(
    () => ({
      status,
      state: value?.state ?? null,
      user: value?.user ?? null,
      lock: lockSession,
      unlock: unlockSession,
      logout,
      suspend,
      reboot,
      poweroff,
    }),
    [status, value],
  );
}

export function useIdle(opts: { after?: number; onIdle?: () => void } = {}) {
  const shell = useShell();
  const { status, value } = useSlice(shell, selIdle, domainSupport.idle);
  const { after, onIdle } = opts;
  const idle = value?.idle ?? false;
  // Timer client-side do dev: dispara onIdle após `after` ms ocioso.
  useEffect(() => {
    if (idle && after !== undefined && onIdle) {
      const t = setTimeout(onIdle, after);
      return () => clearTimeout(t);
    }
    return undefined;
  }, [idle, after, onIdle]);
  return useMemo(
    () => ({
      status,
      idle,
      inhibited: value?.inhibited ?? false,
      inhibit: inhibitIdle,
    }),
    [status, value, idle],
  );
}

export function useInput() {
  const shell = useShell();
  const { status, value } = useSlice(shell, selInput, domainSupport.input);
  return useMemo(
    () => ({
      status,
      layouts: value?.layouts ?? [],
      activeLayout: value?.active_layout ?? null,
      repeatDelayMs: value?.repeat_delay_ms ?? null,
      repeatRate: value?.repeat_rate ?? null,
      pointerSpeed: value?.pointer_speed ?? null,
      naturalScroll: value?.natural_scroll ?? false,
      setLayout: setKeyboardLayout,
      setRepeat,
      setPointerSpeed,
      setNaturalScroll,
    }),
    [status, value],
  );
}

/** Registra o acorde na tabela do Rust; `fn` roda em `shortcut.fired`. */
export function useShortcut(chord: string, fn: () => void): void {
  const shell = useShell();
  const actionId = `js:${chord}`;
  useEffect(() => {
    void shell.rpc("shortcuts.register", { chord, action_id: actionId });
    const off = shell.onDomain("shortcut.fired", (payload) => {
      const p = payload as { action_id?: string } | null;
      if (p?.action_id === actionId) fn();
    });
    return () => {
      off();
      void shell.rpc("shortcuts.unregister", { chord });
    };
  }, [shell, chord, actionId, fn]);
}

export function useShortcuts() {
  const shell = useShell();
  const { status, value } = useSlice(shell, selShortcuts, domainSupport.shortcuts);
  return useMemo(
    () => ({ status, registered: value?.registered ?? [] }),
    [status, value],
  );
}