// Testes do @shellkit/react (SDK-DX v2) em Node comum, sem compositor/DOM:
// renderToString + MockDesktop. Inclui o GATE DE PARIDADE: toda função do
// catálogo §3 roda dentro do MockDesktop sem lançar.
import assert from "node:assert/strict";
import { test } from "node:test";
import { createElement } from "react";
import { renderToString } from "react-dom/server";

import * as sdk from "../src/index.ts";
import { MockDesktop } from "../src/testing.ts";

const {
  useWindows,
  useApps,
  useFocusedWindow,
  useWorkspaces,
  useOutputs,
  useBrightness,
  useNightLight,
  useTheme,
  useWallpaper,
  useConnectivity,
  useWifi,
  useEthernet,
  useBluetooth,
  useAudio,
  usePower,
  useNotifications,
  useTray,
  useClipboard,
  useSession,
  useIdle,
  useInput,
  useShortcuts,
  useShortcut,
  WindowSurface,
  useShell,
  setDefaultShell,
} = sdk;

const state = {
  windows: {
    w1: {
      id: "w1",
      title: "foot",
      appId: "foot",
      workspace: "current",
      output: "nested-0",
      geometry: { x: 40, y: 40, width: 480, height: 320 },
      focused: true,
      minimized: false,
      maximized: false,
      fullscreen: false,
      urgency: false,
      pid: null,
      icon: null,
      z: 1,
    },
    w2: {
      id: "w2",
      title: null,
      appId: null,
      workspace: "current",
      output: "nested-0",
      geometry: { x: 70, y: 70, width: 480, height: 320 },
      focused: false,
      minimized: false,
      maximized: false,
      fullscreen: false,
      urgency: false,
      pid: null,
      icon: null,
      z: 2,
    },
  },
  apps: {
    all: [
      { id: "foot", name: "Foot", description: null, icon: "foot", categories: ["Terminal"], exec: "foot" },
      { id: "files", name: "Files", description: null, icon: null, categories: ["System"], exec: "nautilus" },
    ],
    by_category: { Terminal: ["foot"], System: ["files"] },
    recent: ["foot"],
    running: ["foot"],
    pinned: [],
  },
  session: { state: "active", user: null },
  workspaces: { list: [{ id: "current", name: "Principal" }], active: "current" },
  outputs: null,
  brightness: null,
  night_light: null,
  theme: { scheme: "dark", follow_system: false, accent: null },
  wallpaper: null,
  connectivity: { online: true, level: "full", type: "wifi" },
  wifi: {
    present: true,
    enabled: true,
    networks: [{ ssid: "MinhaRede", signal: 80, security: "wpa2", known: true, active: true }],
    active: "MinhaRede",
    saved: ["MinhaRede"],
  },
  ethernet: null,
  bluetooth: null,
  audio: null,
  power: null,
  notifications: { list: [], dnd: false },
  tray: { items: [] },
  clipboard: { mimetypes: ["text/plain"], content: "oi" },
  idle: { idle: false, inhibited: false, since_ms: 0 },
  input: null,
  shortcuts: { registered: [] },
};

function renderWith(probe) {
  return renderToString(createElement(MockDesktop, { state }, createElement(probe)));
}
const tick = () => new Promise((r) => setTimeout(r, 0));
const rpcCalls = (client) => client.mockCalls.filter((c) => c.method !== "shell.hello");

test("useWindows ordena por z e filtra por workspace real do snapshot", () => {
  let captured;
  function Probe() {
    captured = useWindows();
    return null;
  }
  renderWith(Probe);
  assert.equal(captured.status, "ready");
  assert.deepEqual(captured.windows.map((w) => w.id), ["w1", "w2"]);
  let other;
  function ProbeOther() {
    other = useWindows({ workspace: "inexistente" });
    return null;
  }
  renderWith(ProbeOther);
  assert.deepEqual(other.windows, []);
});

test("useApps({query,category}) filtra sobre a mesma store", () => {
  let captured;
  function Probe() {
    captured = useApps({ query: "foo" });
    return null;
  }
  renderWith(Probe);
  assert.deepEqual(captured.apps.map((a) => a.id), ["foot"]);
  let cat;
  function ProbeCat() {
    cat = useApps({ category: "System" });
    return null;
  }
  renderWith(ProbeCat);
  assert.deepEqual(cat.apps.map((a) => a.id), ["files"]);
});

test("ações do useWindows chamam RPC tipado (mock grava)", async () => {
  let captured;
  let client;
  function Probe() {
    captured = useWindows();
    client = useShell();
    return null;
  }
  renderWith(Probe);
  await tick();
  await captured.focus("w2");
  await captured.setGeometry("w1", { x: 80, y: 60, width: 400, height: 280 });
  await captured.minimize("w1");
  await captured.raise("w2");
  assert.deepEqual(rpcCalls(client).map((c) => c.method), [
    "windows.focus",
    "windows.setGeometry",
    "windows.minimize",
    "windows.raise",
  ]);
});

test("WindowSurface renderiza canvas com o gancho e a geometria autoritativa", () => {
  const html = renderWith(() => createElement(WindowSurface, { id: "w1" }));
  assert.match(html, /data-shellkit-external-image="w1"/);
  assert.match(html, /width="480"/);
  assert.match(html, /height="320"/);
  assert.equal(renderWith(() => createElement(WindowSurface, { id: "zzz" })), "");
});

test("hooks de domínio: status honesto (wifi ready, bluetooth unavailable)", () => {
  const seen = {};
  function Probe() {
    seen.wifi = useWifi();
    seen.bluetooth = useBluetooth();
    seeAll(seen);
    return null;
  }
  function seeAll(out) {
    out.apps = useApps();
    out.windows = useWindows();
    out.focused = useFocusedWindow();
    out.workspaces = useWorkspaces();
    out.outputs = useOutputs();
    out.brightness = useBrightness();
    out.nightLight = useNightLight();
    out.theme = useTheme();
    out.wallpaper = useWallpaper();
    out.connectivity = useConnectivity();
    out.ethernet = useEthernet();
    out.audio = useAudio();
    out.power = usePower();
    out.notifications = useNotifications();
    out.tray = useTray();
    out.clipboard = useClipboard();
    out.session = useSession();
    out.idle = useIdle();
    out.input = useInput();
    out.shortcuts = useShortcuts();
    useShortcut("Ctrl+Shift+T", () => {});
  }
  renderWith(Probe);
  assert.equal(seen.wifi.status, "ready");
  assert.equal(seen.wifi.present, true);
  assert.equal(seen.wifi.networks[0].ssid, "MinhaRede");
  assert.equal(seen.bluetooth.status, "unavailable");
  assert.equal(seen.bluetooth.present, false);
  assert.deepEqual(seen.bluetooth.devices, []);
  assert.equal(seen.focused.window.id, "w1");
  assert.equal(seen.theme.scheme, "dark");
  assert.equal(seen.clipboard.content, "oi");
  for (const [name, hook] of Object.entries(seen)) {
    assert.ok(
      ["loading", "ready", "unavailable"].includes(hook.status),
      `status inválido em ${name}: ${hook.status}`,
    );
  }
});

test("GATE DE PARIDADE: toda função do catálogo §3 roda no MockDesktop", async () => {
  renderWith(() => null);
  await tick();
  const g = { x: 1, y: 2, width: 3, height: 4 };
  const cases = [
    ["getInstalledApps", []],
    ["searchApps", ["foo"]],
    ["getApp", ["foot"]],
    ["getRecentApps", []],
    ["getRunningApps", []],
    ["getAppIcon", ["foot", 48]],
    ["launchApp", ["foot"]],
    ["launchWithFiles", ["foot", ["/tmp/a"]]],
    ["pinApp", ["foot"]],
    ["unpinApp", ["foot"]],
    ["getWindows", []],
    ["getWindow", ["w1"]],
    ["getFocusedWindow", []],
    ["focusWindow", ["w1"]],
    ["closeWindow", ["w1"]],
    ["minimizeWindow", ["w1"]],
    ["maximizeWindow", ["w1"]],
    ["fullscreenWindow", ["w1"]],
    ["moveWindowToWorkspace", ["w1", "current"]],
    ["moveWindowToOutput", ["w1", "nested-0"]],
    ["setWindowGeometry", ["w1", g]],
    ["raiseWindow", ["w1"]],
    ["getWorkspaces", []],
    ["getActiveWorkspace", []],
    ["createWorkspace", ["x"]],
    ["removeWorkspace", ["x"]],
    ["activateWorkspace", ["x"]],
    ["renameWorkspace", ["x", "y"]],
    ["getOutputs", []],
    ["setOutputLayout", ["single"]],
    ["setOutputMode", ["o", { width: 800, height: 600, refresh_mhz: 60000 }]],
    ["setOutputScale", ["o", 1]],
    ["setOutputPosition", ["o", 0, 0]],
    ["enableOutput", ["o", true]],
    ["setPrimaryOutput", ["o"]],
    ["getBrightness", []],
    ["hasBacklight", []],
    ["setBrightness", [0.5]],
    ["getNightLight", []],
    ["setNightLight", [{ enabled: true, temperature: 4000 }]],
    ["getTheme", []],
    ["setScheme", ["dark"]],
    ["setAccent", ["#ff0000"]],
    ["getWallpaper", []],
    ["setWallpaper", [null, "/tmp/w.png"]],
    ["getConnectivity", []],
    ["hasWifi", []],
    ["hasEthernet", []],
    ["getWifiDevice", []],
    ["setWifiEnabled", [true]],
    ["scanWifi", []],
    ["getWifiNetworks", []],
    ["getSavedNetworks", []],
    ["connectWifi", ["MinhaRede", "segredo"]],
    ["disconnectWifi", []],
    ["forgetWifi", ["MinhaRede"]],
    ["getEthernetDevices", []],
    ["hasBluetooth", []],
    ["getBluetooth", []],
    ["setBluetoothPowered", [true]],
    ["startBluetoothDiscovery", []],
    ["stopBluetoothDiscovery", []],
    ["getBluetoothDevices", []],
    ["pairBluetoothDevice", ["d"]],
    ["connectBluetoothDevice", ["d"]],
    ["disconnectBluetoothDevice", ["d"]],
    ["forgetBluetoothDevice", ["d"]],
    ["hasAudio", []],
    ["getAudio", []],
    ["getAudioNodes", []],
    ["setVolume", ["n", 0.5]],
    ["muteNode", ["n", true]],
    ["setDefaultOutput", ["n"]],
    ["setDefaultInput", ["n"]],
    ["moveStream", ["s", "n"]],
    ["getAudioStreams", []],
    ["setStreamVolume", ["s", 0.5]],
    ["setStreamMute", ["s", true]],
    ["hasBattery", []],
    ["getBattery", []],
    ["getPowerProfile", []],
    ["setPowerProfile", ["balanced"]],
    ["getNotifications", []],
    ["getDnd", []],
    ["dismissNotification", [1]],
    ["invokeNotification", [1, "a"]],
    ["clearNotifications", []],
    ["setDnd", [true]],
    ["notify", [{ title: "t", body: "b" }]],
    ["getTrayItems", []],
    ["getTrayMenu", ["t"]],
    ["activateTrayItem", ["t"]],
    ["secondaryActivateTrayItem", ["t"]],
    ["scrollTrayItem", ["t", 1]],
    ["triggerTrayMenu", ["t", "e"]],
    ["getClipboard", []],
    ["copyToClipboard", ["x"]],
    ["pasteFromClipboard", []],
    ["clearClipboard", []],
    ["getSession", []],
    ["getUser", []],
    ["lockSession", []],
    ["unlockSession", ["senha"]],
    ["logout", []],
    ["suspend", []],
    ["reboot", []],
    ["poweroff", []],
    ["getIdle", []],
    ["inhibitIdle", []],
    ["getKeyboardLayouts", []],
    ["getPointerConfig", []],
    ["setKeyboardLayout", ["us"]],
    ["setRepeat", [500, 30]],
    ["setPointerSpeed", [0]],
    ["setNaturalScroll", [true]],
    ["getRegisteredShortcuts", []],
  ];
  for (const [name, args] of cases) {
    const fn = sdk[name];
    assert.equal(typeof fn, "function", `função ausente do catálogo: ${name}`);
    const result = fn(...args);
    if (result && typeof result.then === "function") await result;
  }
  // registerShortcut devolve unregister (não é Promise).
  const off = sdk.registerShortcut("Ctrl+Shift+P", () => {});
  assert.equal(typeof off, "function");
  off();
  // 116 casos + registerShortcut = 117 capacidades imperativas do §3 (A–I).
  assert.equal(cases.length + 1, 117);
});

test("useShell sem provider nem shell padrão lança erro claro", () => {
  setDefaultShell(null);
  function Orphan() {
    useShell();
    return null;
  }
  assert.throws(() => renderToString(createElement(Orphan)), /shell padrão não configurado/);
});