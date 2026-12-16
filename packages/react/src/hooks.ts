/**
 * Hooks reativos do catálogo SDK-DX v2 §3 (A–I), sobre a MESMA store do core
 * que as funções imperativas. Seletor por domínio: só re-renderiza quando o
 * recorte muda (SPEC 7.3). `status`/`supported` honestos; hardware ausente
 * nunca lança. Ações usam o catálogo vinculado ao mesmo handle das leituras;
 * um ShellProvider não altera o shell padrão global nem o de outro provider.
 */
import { useCallback, useEffect, useMemo, useSyncExternalStore } from "react";
import {
  domainSupport,
  shellActions,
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
} from "@shellkit/core";
import { useShell } from "./provider.ts";

type Sel<T> = (snap: ShellSnapshot) => T;

// Identidade estável também ANTES do handshake: um `{}` novo por leitura faz
// `useSyncExternalStore` repetir o render até estourar (React #185 no minimal).
const EMPTY_WINDOWS: NonNullable<ShellSnapshot["windows"]> = Object.freeze({});

const selApps: Sel<AppsState | null> = (x) => x.apps ?? null;
const selWindows: Sel<ShellSnapshot["windows"]> = (x) => x.windows ?? EMPTY_WINDOWS;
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
  const actions = shellActions(shell);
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
      launch: actions.launchApp,
      launchWith: actions.launchWithFiles,
      pin: actions.pinApp,
      unpin: actions.unpinApp,
    }),
    [status, apps, value, actions],
  );
}

/** Recentes e rodando: mesmo recorte `apps` da store de `useApps`. */
export function useRecentApps() {
  const shell = useShell();
  const { status, value } = useSlice(shell, selApps, domainSupport.apps);
  return useMemo(
    () => ({
      status,
      supported: status === "ready",
      recent: value?.recent ?? [],
      running: value?.running ?? [],
    }),
    [status, value],
  );
}

// --- B. Janelas e workspaces ---
export interface WindowsFilter {
  workspace?: string;
}
export function useWindows(filter: WindowsFilter = {}) {
  const shell = useShell();
  const actions = shellActions(shell);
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
      supported: status === "ready",
      windows,
      focus: actions.focusWindow,
      close: actions.closeWindow,
      minimize: actions.minimizeWindow,
      maximize: actions.maximizeWindow,
      fullscreen: actions.fullscreenWindow,
      moveToWorkspace: actions.moveWindowToWorkspace,
      moveToOutput: actions.moveWindowToOutput,
      setGeometry: actions.setWindowGeometry,
      raise: actions.raiseWindow,
    }),
    [status, windows, actions],
  );
}

export function useFocusedWindow() {
  const shell = useShell();
  const sel = useCallback(
    (x: ShellSnapshot) => Object.values(x.windows ?? {}).find((w) => w?.focused) ?? null,
    [],
  );
  const { status, value } = useSlice(shell, sel, domainSupport.windows);
  return useMemo(
    () => ({ status, supported: status === "ready", window: value }),
    [status, value],
  );
}

export function useWorkspaces() {
  const shell = useShell();
  const actions = shellActions(shell);
  const { status, value } = useSlice(shell, selWorkspaces, domainSupport.workspaces);
  return useMemo(
    () => ({
      status,
      supported: status === "ready",
      list: value?.list ?? [],
      active: value?.active ?? null,
      create: actions.createWorkspace,
      remove: actions.removeWorkspace,
      activate: actions.activateWorkspace,
      rename: actions.renameWorkspace,
    }),
    [status, value, actions],
  );
}

// --- C. Monitores etc. ---
export function useOutputs() {
  const shell = useShell();
  const actions = shellActions(shell);
  const { status, value } = useSlice(shell, selOutputs, domainSupport.outputs);
  return useMemo(
    () => ({
      status,
      supported: status === "ready",
      outputs: value?.list ?? [],
      layout: value?.layout ?? null,
      setLayout: actions.setOutputLayout,
      setMode: actions.setOutputMode,
      setScale: actions.setOutputScale,
      setPosition: actions.setOutputPosition,
      enable: actions.enableOutput,
      setPrimary: actions.setPrimaryOutput,
    }),
    [status, value, actions],
  );
}

export function useBrightness(output?: string) {
  const shell = useShell();
  const actions = shellActions(shell);
  const { status, value } = useSlice(shell, selBrightness, domainSupport.brightness);
  const level = output ? (value?.outputs?.[output] ?? null) : (value?.value ?? null);
  return useMemo(
    () => ({
      status,
      supported: status === "ready",
      value: level,
      set: actions.setBrightness,
    }),
    [status, value, level, actions],
  );
}

export function useNightLight() {
  const shell = useShell();
  const actions = shellActions(shell);
  const { status, value } = useSlice(shell, selNightLight, domainSupport.nightLight);
  return useMemo(
    () => ({
      status,
      supported: status === "ready",
      enabled: value?.enabled ?? false,
      temperature: value?.temperature ?? null,
      schedule: value?.schedule ?? null,
      set: actions.setNightLight,
    }),
    [status, value, actions],
  );
}

export function useTheme() {
  const shell = useShell();
  const actions = shellActions(shell);
  const { status, value } = useSlice(shell, selTheme, domainSupport.theme);
  return useMemo(
    () => ({
      status,
      supported: status === "ready",
      scheme: value?.scheme ?? null,
      followSystem: value?.follow_system ?? false,
      accent: value?.accent ?? null,
      setScheme: actions.setScheme,
      setAccent: actions.setAccent,
    }),
    [status, value, actions],
  );
}

export function useWallpaper(output?: string) {
  const shell = useShell();
  const actions = shellActions(shell);
  const { status, value } = useSlice(shell, selWallpaper, domainSupport.wallpaper);
  const path = output ? (value?.outputs?.[output] ?? null) : (value?.path ?? null);
  return useMemo(
    () => ({
      status,
      supported: status === "ready",
      path,
      mode: value?.mode ?? null,
      set: actions.setWallpaper,
    }),
    [status, value, path, actions],
  );
}

// --- D. Rede ---
export function useConnectivity() {
  const shell = useShell();
  const { status, value } = useSlice(shell, selConnectivity, domainSupport.connectivity);
  return useMemo(
    () => ({
      status,
      supported: status === "ready",
      online: value?.online ?? false,
      level: value?.level ?? null,
      type: value?.type ?? null,
    }),
    [status, value],
  );
}

export function useWifi() {
  const shell = useShell();
  const actions = shellActions(shell);
  const { status, value } = useSlice(shell, selWifi, domainSupport.wifi);
  return useMemo(
    () => ({
      status,
      supported: status === "ready",
      present: value?.present === true,
      enabled: value?.enabled ?? false,
      networks: value?.networks ?? [],
      active: value?.active ?? null,
      saved: value?.saved ?? [],
      setEnabled: actions.setWifiEnabled,
      scan: actions.scanWifi,
      connect: actions.connectWifi,
      disconnect: actions.disconnectWifi,
      forget: actions.forgetWifi,
    }),
    [status, value, actions],
  );
}

export function useEthernet() {
  const shell = useShell();
  const { status, value } = useSlice(shell, selEthernet, domainSupport.ethernet);
  return useMemo(
    () => ({
      status,
      supported: status === "ready",
      present: value?.present === true,
      devices: value?.devices ?? [],
    }),
    [status, value],
  );
}

// --- E. Bluetooth ---
export function useBluetooth() {
  const shell = useShell();
  const actions = shellActions(shell);
  const { status, value } = useSlice(shell, selBluetooth, domainSupport.bluetooth);
  return useMemo(
    () => ({
      status,
      supported: status === "ready",
      present: value?.present === true,
      powered: value?.powered ?? false,
      discovering: value?.discovering ?? false,
      devices: value?.devices ?? [],
      pairing: value?.pairing ?? null,
      setPowered: actions.setBluetoothPowered,
      startDiscovery: actions.startBluetoothDiscovery,
      stopDiscovery: actions.stopBluetoothDiscovery,
      pair: actions.pairBluetoothDevice,
      connect: actions.connectBluetoothDevice,
      disconnect: actions.disconnectBluetoothDevice,
      forget: actions.forgetBluetoothDevice,
    }),
    [status, value, actions],
  );
}

// --- F. Áudio ---
export function useAudio() {
  const shell = useShell();
  const actions = shellActions(shell);
  const { status, value } = useSlice(shell, selAudio, domainSupport.audio);
  return useMemo(
    () => ({
      status,
      supported: status === "ready",
      present: value?.present === true,
      nodes: value?.nodes ?? [],
      streams: value?.streams ?? [],
      setVolume: actions.setVolume,
      mute: actions.muteNode,
      setDefaultOutput: actions.setDefaultOutput,
      setDefaultInput: actions.setDefaultInput,
      moveStream: actions.moveStream,
      setStreamVolume: actions.setStreamVolume,
      setStreamMute: actions.setStreamMute,
    }),
    [status, value, actions],
  );
}

// --- G. Energia ---
export function usePower() {
  const shell = useShell();
  const actions = shellActions(shell);
  const { status, value } = useSlice(shell, selPower, domainSupport.power);
  return useMemo(
    () => ({
      status,
      supported: status === "ready",
      battery: value?.battery ?? null,
      hasBattery: value?.battery?.present === true,
      profile: value?.profile ?? null,
      profiles: value?.profiles ?? [],
      setProfile: actions.setPowerProfile,
    }),
    [status, value, actions],
  );
}

// --- H. Notificações, tray, clipboard ---
export function useNotifications() {
  const shell = useShell();
  const actions = shellActions(shell);
  const { status, value } = useSlice(shell, selNotifications, domainSupport.notifications);
  return useMemo(
    () => ({
      status,
      supported: status === "ready",
      list: value?.list ?? [],
      dnd: value?.dnd ?? false,
      dismiss: actions.dismissNotification,
      invoke: actions.invokeNotification,
      clear: actions.clearNotifications,
      setDnd: actions.setDnd,
      notify: actions.notify,
    }),
    [status, value, actions],
  );
}

export function useTray() {
  const shell = useShell();
  const actions = shellActions(shell);
  const { status, value } = useSlice(shell, selTray, domainSupport.tray);
  return useMemo(
    () => ({
      status,
      supported: status === "ready",
      items: value?.items ?? [],
      activate: actions.activateTrayItem,
      secondaryActivate: actions.secondaryActivateTrayItem,
      scroll: actions.scrollTrayItem,
      triggerMenu: actions.triggerTrayMenu,
    }),
    [status, value, actions],
  );
}

export function useClipboard() {
  const shell = useShell();
  const actions = shellActions(shell);
  const { status, value } = useSlice(shell, selClipboard, domainSupport.clipboard);
  return useMemo(
    () => ({
      status,
      supported: status === "ready",
      mimetypes: value?.mimetypes ?? [],
      content: value?.content ?? null,
      copy: actions.copyToClipboard,
      paste: actions.pasteFromClipboard,
      clear: actions.clearClipboard,
    }),
    [status, value, actions],
  );
}

// --- I. Sessão, idle, input, atalhos ---
export function useSession() {
  const shell = useShell();
  const actions = shellActions(shell);
  const { status, value } = useSlice(shell, selSession, domainSupport.session);
  return useMemo(
    () => ({
      status,
      supported: status === "ready",
      state: value?.state ?? null,
      user: value?.user ?? null,
      lock: actions.lockSession,
      unlock: actions.unlockSession,
      logout: actions.logout,
      suspend: actions.suspend,
      reboot: actions.reboot,
      poweroff: actions.poweroff,
    }),
    [status, value, actions],
  );
}

export function useIdle(opts: { after?: number; onIdle?: () => void } = {}) {
  const shell = useShell();
  const actions = shellActions(shell);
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
      supported: status === "ready",
      idle,
      inhibited: value?.inhibited ?? false,
      inhibit: actions.inhibitIdle,
    }),
    [status, value, idle, actions],
  );
}

export function useInput() {
  const shell = useShell();
  const actions = shellActions(shell);
  const { status, value } = useSlice(shell, selInput, domainSupport.input);
  return useMemo(
    () => ({
      status,
      supported: status === "ready",
      layouts: value?.layouts ?? [],
      activeLayout: value?.active_layout ?? null,
      repeatDelayMs: value?.repeat_delay_ms ?? null,
      repeatRate: value?.repeat_rate ?? null,
      pointerSpeed: value?.pointer_speed ?? null,
      naturalScroll: value?.natural_scroll ?? false,
      setLayout: actions.setKeyboardLayout,
      setRepeat: actions.setRepeat,
      setPointerSpeed: actions.setPointerSpeed,
      setNaturalScroll: actions.setNaturalScroll,
    }),
    [status, value, actions],
  );
}

/** Registra o acorde na tabela do Rust; `fn` roda em `shortcut.fired`. */
export function useShortcut(chord: string, fn: () => void): void {
  const actions = shellActions(useShell());
  useEffect(() => actions.registerShortcut(chord, fn), [actions, chord, fn]);
}

export function useShortcuts() {
  const shell = useShell();
  const { status, value } = useSlice(shell, selShortcuts, domainSupport.shortcuts);
  return useMemo(
    () => ({ status, supported: status === "ready", registered: value?.registered ?? [] }),
    [status, value],
  );
}