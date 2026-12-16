/**
 * Ações do catálogo SDK-DX v2 vinculadas a um ShellHandle explícito.
 *
 * As funções imperativas de `catalog.ts` resolvem o shell padrão; adaptadores
 * com Context usam este mesmo núcleo RPC sem transformar o Context em global.
 * O objeto é memoizado por handle para manter as referências das ações estáveis.
 */
import type { ShellHandle } from "./shell.ts";
import type { WindowGeometry } from "./generated/protocol";

function createActions(shell: ShellHandle) {
  const rpc = <T>(method: string, params?: unknown): Promise<T> =>
    shell.rpc<T>(method, params);

  return {
    // A. Apps e lançamento
    launchApp(id: string): Promise<unknown> {
      return rpc("apps.launch", { id });
    },
    launchWithFiles(id: string, files: readonly string[]): Promise<unknown> {
      return rpc("apps.launchWith", { id, files });
    },
    pinApp(id: string): Promise<unknown> {
      return rpc("apps.pin", { id });
    },
    unpinApp(id: string): Promise<unknown> {
      return rpc("apps.unpin", { id });
    },

    // B. Janelas e workspaces
    focusWindow(id: string | null): Promise<unknown> {
      return rpc("windows.focus", { id });
    },
    closeWindow(id: string): Promise<unknown> {
      return rpc("windows.close", { id });
    },
    minimizeWindow(id: string, value = true): Promise<unknown> {
      return rpc("windows.minimize", { id, value });
    },
    maximizeWindow(id: string, value = true): Promise<unknown> {
      return rpc("windows.maximize", { id, value });
    },
    fullscreenWindow(id: string, value = true): Promise<unknown> {
      return rpc("windows.fullscreen", { id, value });
    },
    moveWindowToWorkspace(id: string, workspace: string): Promise<unknown> {
      return rpc("windows.moveToWorkspace", { id, workspace });
    },
    moveWindowToOutput(id: string, output: string): Promise<unknown> {
      return rpc("windows.moveToOutput", { id, output });
    },
    setWindowGeometry(id: string, rect: WindowGeometry): Promise<unknown> {
      return rpc("windows.setGeometry", { id, rect });
    },
    raiseWindow(id: string): Promise<unknown> {
      return rpc("windows.raise", { id });
    },
    createWorkspace(name: string): Promise<unknown> {
      return rpc("workspaces.create", { name });
    },
    removeWorkspace(id: string): Promise<unknown> {
      return rpc("workspaces.remove", { id });
    },
    activateWorkspace(id: string): Promise<unknown> {
      return rpc("workspaces.activate", { id });
    },
    renameWorkspace(id: string, name: string): Promise<unknown> {
      return rpc("workspaces.rename", { id, name });
    },

    // C. Monitores, brilho, night light, tema e wallpaper
    setOutputLayout(layout: "single" | "extend" | "mirror" | string): Promise<unknown> {
      return rpc("outputs.setLayout", { layout });
    },
    setOutputMode(
      id: string,
      mode: { width: number; height: number; refresh_mhz: number },
    ): Promise<unknown> {
      return rpc("outputs.setMode", { id, mode });
    },
    setOutputScale(id: string, scale: number): Promise<unknown> {
      return rpc("outputs.setScale", { id, scale });
    },
    setOutputPosition(id: string, x: number, y: number): Promise<unknown> {
      return rpc("outputs.setPosition", { id, x, y });
    },
    enableOutput(id: string, enabled: boolean): Promise<unknown> {
      return rpc("outputs.enable", { id, enabled });
    },
    setPrimaryOutput(id: string): Promise<unknown> {
      return rpc("outputs.setPrimary", { id });
    },
    setBrightness(value: number, output?: string): Promise<unknown> {
      return rpc("brightness.set", { value, output });
    },
    setNightLight(cfg: {
      enabled?: boolean;
      temperature?: number;
      schedule?: string | null;
    }): Promise<unknown> {
      return rpc("nightlight.set", cfg);
    },
    setScheme(scheme: "light" | "dark" | "auto"): Promise<unknown> {
      return rpc("theme.setScheme", { scheme });
    },
    setAccent(accent: string): Promise<unknown> {
      return rpc("theme.setAccent", { accent });
    },
    setWallpaper(output: string | null, path: string, mode = "zoom"): Promise<unknown> {
      return rpc("wallpaper.set", { output, path, mode });
    },

    // D. Rede
    setWifiEnabled(enabled: boolean): Promise<unknown> {
      return rpc("wifi.setEnabled", { enabled });
    },
    scanWifi(): Promise<unknown> {
      return rpc("wifi.scan", {});
    },
    connectWifi(ssid: string, password?: string): Promise<unknown> {
      return rpc("wifi.connect", { ssid, password });
    },
    disconnectWifi(): Promise<unknown> {
      return rpc("wifi.disconnect", {});
    },
    forgetWifi(ssid: string): Promise<unknown> {
      return rpc("wifi.forget", { ssid });
    },

    // E. Bluetooth
    setBluetoothPowered(powered: boolean): Promise<unknown> {
      return rpc("bluetooth.setPowered", { powered });
    },
    startBluetoothDiscovery(): Promise<unknown> {
      return rpc("bluetooth.startDiscovery", {});
    },
    stopBluetoothDiscovery(): Promise<unknown> {
      return rpc("bluetooth.stopDiscovery", {});
    },
    pairBluetoothDevice(id: string, accepted?: boolean): Promise<unknown> {
      return rpc("bluetooth.pair", accepted === undefined ? { id } : { id, accepted });
    },
    connectBluetoothDevice(id: string): Promise<unknown> {
      return rpc("bluetooth.connect", { id });
    },
    disconnectBluetoothDevice(id: string): Promise<unknown> {
      return rpc("bluetooth.disconnect", { id });
    },
    forgetBluetoothDevice(id: string): Promise<unknown> {
      return rpc("bluetooth.forget", { id });
    },

    // F. Áudio
    setVolume(node: string, volume: number): Promise<unknown> {
      return rpc("audio.setVolume", { node, volume });
    },
    muteNode(node: string, muted: boolean): Promise<unknown> {
      return rpc("audio.mute", { node, muted });
    },
    setDefaultOutput(node: string): Promise<unknown> {
      return rpc("audio.setDefaultOutput", { node });
    },
    setDefaultInput(node: string): Promise<unknown> {
      return rpc("audio.setDefaultInput", { node });
    },
    moveStream(stream: string, node: string): Promise<unknown> {
      return rpc("audio.moveStream", { stream, node });
    },
    setStreamVolume(stream: string, volume: number): Promise<unknown> {
      return rpc("audio.setStreamVolume", { stream, volume });
    },
    setStreamMute(stream: string, muted: boolean): Promise<unknown> {
      return rpc("audio.setStreamMute", { stream, muted });
    },

    // G. Energia
    setPowerProfile(
      profile: "balanced" | "performance" | "power-saver" | string,
    ): Promise<unknown> {
      return rpc("power.setProfile", { profile });
    },

    // H. Notificações, tray e clipboard
    dismissNotification(id: number): Promise<unknown> {
      return rpc("notifications.dismiss", { id });
    },
    invokeNotification(id: number, action: string): Promise<unknown> {
      return rpc("notifications.invoke", { id, action });
    },
    clearNotifications(): Promise<unknown> {
      return rpc("notifications.clear", {});
    },
    setDnd(dnd: boolean): Promise<unknown> {
      return rpc("notifications.setDnd", { dnd });
    },
    notify(n: {
      title: string;
      body?: string;
      icon?: string;
      actions?: { id: string; label: string }[];
    }): Promise<unknown> {
      return rpc("notifications.notify", n);
    },
    activateTrayItem(id: string): Promise<unknown> {
      return rpc("tray.activate", { id });
    },
    secondaryActivateTrayItem(id: string): Promise<unknown> {
      return rpc("tray.secondaryActivate", { id });
    },
    scrollTrayItem(id: string, delta: number): Promise<unknown> {
      return rpc("tray.scroll", { id, delta });
    },
    triggerTrayMenu(id: string, entry: string): Promise<unknown> {
      return rpc("tray.triggerMenu", { id, entry });
    },
    copyToClipboard(content: string, mimetype = "text/plain"): Promise<unknown> {
      return rpc("clipboard.copy", { content, mimetype });
    },
    pasteFromClipboard(): Promise<unknown> {
      return rpc("clipboard.paste", {});
    },
    clearClipboard(): Promise<unknown> {
      return rpc("clipboard.clear", {});
    },
    /** ADR-0022: arrasta texto do desktop para apps; só instala com o botão
     *  esquerdo fisicamente pressionado (o Rust valida). */
    startDrag(text: string): Promise<unknown> {
      return rpc("dnd.startDrag", { text });
    },

    // I. Sessão, idle, input e atalhos
    lockSession(): Promise<unknown> {
      return rpc("session.lock", {});
    },
    /** Segredo: o corpo desta rota nunca vai para log (SPEC 6.1). */
    unlockSession(password: string): Promise<unknown> {
      return rpc("session.authenticate", { password });
    },
    logout(): Promise<unknown> {
      return rpc("session.logout", {});
    },
    suspend(): Promise<unknown> {
      return rpc("session.suspend", {});
    },
    reboot(): Promise<unknown> {
      return rpc("session.reboot", {});
    },
    poweroff(): Promise<unknown> {
      return rpc("session.poweroff", {});
    },
    inhibitIdle(): Promise<unknown> {
      return rpc("idle.inhibit", {});
    },
    setKeyboardLayout(id: string): Promise<unknown> {
      return rpc("input.setLayout", { id });
    },
    setRepeat(delayMs: number, rate: number): Promise<unknown> {
      return rpc("input.setRepeat", { delay_ms: delayMs, rate });
    },
    setPointerSpeed(speed: number): Promise<unknown> {
      return rpc("input.setPointerSpeed", { speed });
    },
    setNaturalScroll(enabled: boolean): Promise<unknown> {
      return rpc("input.setNaturalScroll", { enabled });
    },
    registerShortcut(chord: string, fn: () => void): () => void {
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
    },
  };
}

export type ShellActions = ReturnType<typeof createActions>;
const actionCache = new WeakMap<ShellHandle, ShellActions>();

/** Ações tipadas estáveis que sempre usam o handle recebido. */
export function shellActions(shell: ShellHandle): ShellActions {
  const cached = actionCache.get(shell);
  if (cached) return cached;
  const actions = createActions(shell);
  actionCache.set(shell, actions);
  return actions;
}
