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
  useRecentApps,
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
  ShellProvider,
  createShell,
  useShell,
  setDefaultShell,
  nextMoveRect,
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
  audio: {
    present: true,
    nodes: [
      { id: "output:speakers", name: "Caixas", kind: "output", volume: 0.42, muted: false, default: true },
      { id: "output:hdmi", name: "HDMI", kind: "output", volume: 0.7, muted: true, default: false },
      { id: "input:mic", name: "Microfone", kind: "input", volume: 0.8, muted: false, default: true },
      { id: "profile:card.hdmi:output:hdmi-stereo", name: "HDMI / DisplayPort — GA106 High Definition Audio Controller", kind: "profile", volume: 0, muted: false, default: true },
      { id: "profile:card.hdmi:output:hdmi-stereo-extra1", name: "HDMI / DisplayPort 2 — GA106 High Definition Audio Controller", kind: "profile", volume: 0, muted: false, default: false },
      { id: "profile:card.analog:output:analog-stereo+input:analog-stereo", name: "Saída de linha — Starship/Matisse HD Audio Controller", kind: "profile", volume: 0, muted: false, default: false },
      { id: "profile:card.analog:output:iec958-stereo+input:analog-stereo", name: "Saída digital (S/PDIF) — Starship/Matisse HD Audio Controller", kind: "profile", volume: 0, muted: false, default: false },
    ],
    streams: [
      { id: "playback:42", app_id: "firefox", name: "Firefox", volume: 0.65, muted: false, node_id: "output:speakers" },
    ],
  },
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

test("useAudio publica snapshot rico e chama os sete RPCs de áudio", async () => {
  let captured;
  let client;
  function Probe() {
    captured = useAudio();
    client = useShell();
    return null;
  }
  renderWith(Probe);
  await tick();
  assert.equal(captured.present, true);
  assert.deepEqual(captured.nodes.map((node) => node.id), [
    "output:speakers",
    "output:hdmi",
    "input:mic",
    "profile:card.hdmi:output:hdmi-stereo",
    "profile:card.hdmi:output:hdmi-stereo-extra1",
    "profile:card.analog:output:analog-stereo+input:analog-stereo",
    "profile:card.analog:output:iec958-stereo+input:analog-stereo",
  ]);
  assert.equal(captured.streams[0].node_id, "output:speakers");
  await captured.setVolume("output:speakers", 0.5);
  await captured.mute("output:speakers", true);
  await captured.setDefaultOutput("output:hdmi");
  await captured.setDefaultInput("input:mic");
  await captured.moveStream("playback:42", "output:hdmi");
  await captured.setStreamVolume("playback:42", 0.6);
  await captured.setStreamMute("playback:42", true);
  assert.deepEqual(rpcCalls(client), [
    { method: "audio.setVolume", params: { node: "output:speakers", volume: 0.5 } },
    { method: "audio.mute", params: { node: "output:speakers", muted: true } },
    { method: "audio.setDefaultOutput", params: { node: "output:hdmi" } },
    { method: "audio.setDefaultInput", params: { node: "input:mic" } },
    { method: "audio.moveStream", params: { stream: "playback:42", node: "output:hdmi" } },
    { method: "audio.setStreamVolume", params: { stream: "playback:42", volume: 0.6 } },
    { method: "audio.setStreamMute", params: { stream: "playback:42", muted: true } },
  ]);
});

test("QuickSettings mostra saída default, volume e mudo do snapshot", () => {
  const html = renderWith(() => createElement(sdk.QuickSettings));
  assert.match(html, /data-shellkit-audio="true"/);
  assert.match(html, /Caixas/);
  assert.match(html, /Volume 42%/);
  assert.match(html, /data-shellkit-audio-mute="true"/);
  assert.match(html, /Mudo/);
});

test("QuickSettings usa seletor próprio e slider com commit explícito", () => {
  const html = renderWith(() => createElement(sdk.QuickSettings));
  assert.doesNotMatch(html, /<select/i);
  assert.match(html, /data-shellkit-audio-output-toggle="true"/);
  assert.match(html, /data-shellkit-audio-output-list="true"/);
  assert.match(html, /HDMI \/ DisplayPort — GA106 High Definition Audio Controller/);
  assert.match(html, /Saída de linha — Starship\/Matisse HD Audio Controller/);
  assert.match(html, /Saída digital \(S\/PDIF\) — Starship\/Matisse HD Audio Controller/);
  assert.match(
    html,
    /data-shellkit-audio-output-option="profile:card\.hdmi:output:hdmi-stereo-extra1"/,
  );
  assert.match(html, /data-shellkit-audio-volume-commit="true"/);
  assert.match(html, /font-variant-numeric:tabular-nums/);
});

test("nextMoveRect aplica o delta do ponteiro à caixa inicial sem escala", () => {
  const start = { x: 40, y: 60, width: 480, height: 320 };
  assert.deepEqual(nextMoveRect(start, 180, 140, 100, 100), {
    x: 120,
    y: 100,
    width: 480,
    height: 320,
  });
  assert.deepEqual(start, { x: 40, y: 60, width: 480, height: 320 });
});

test("WindowSurface renderiza canvas com o gancho e a geometria autoritativa", () => {
  const html = renderWith(() => createElement(WindowSurface, { id: "w1" }));
  assert.match(html, /data-shellkit-external-image="w1"/);
  assert.match(html, /width="480"/);
  assert.match(html, /height="320"/);
  assert.equal(renderWith(() => createElement(WindowSurface, { id: "zzz" })), "");
});

const requiredHooks = [
  "useApps",
  "useRecentApps",
  "useWindows",
  "useFocusedWindow",
  "useWorkspaces",
  "useOutputs",
  "useBrightness",
  "useNightLight",
  "useTheme",
  "useWallpaper",
  "useConnectivity",
  "useWifi",
  "useEthernet",
  "useBluetooth",
  "useAudio",
  "usePower",
  "useNotifications",
  "useTray",
  "useClipboard",
  "useSession",
  "useIdle",
  "useInput",
  "useShortcut",
];

function seeAll(out) {
  out.useApps = useApps();
  out.useRecentApps = useRecentApps();
  out.useWindows = useWindows();
  out.useFocusedWindow = useFocusedWindow();
  out.useWorkspaces = useWorkspaces();
  out.useOutputs = useOutputs();
  out.useBrightness = useBrightness();
  out.useNightLight = useNightLight();
  out.useTheme = useTheme();
  out.useWallpaper = useWallpaper();
  out.useConnectivity = useConnectivity();
  out.useWifi = useWifi();
  out.useEthernet = useEthernet();
  out.useBluetooth = useBluetooth();
  out.useAudio = useAudio();
  out.usePower = usePower();
  out.useNotifications = useNotifications();
  out.useTray = useTray();
  out.useClipboard = useClipboard();
  out.useSession = useSession();
  out.useIdle = useIdle();
  out.useInput = useInput();
  out.useShortcuts = useShortcuts();
  useShortcut("Ctrl+Shift+T", () => {});
}

test("componentes §4 são finos, opcionais e renderizam inclusive com asChild", () => {
  const names = [
    "Desktop",
    "Panel",
    "Dock",
    "Launcher",
    "QuickSettings",
    "NotificationCenter",
    "Tray",
    "AltTab",
    "LockScreen",
    "OSD",
  ];
  assert.equal(names.length, 10);
  for (const name of names) {
    assert.equal(typeof sdk[name], "function", `componente ausente do §4: ${name}`);
  }
  const html = renderToString(
    createElement(
      MockDesktop,
      { state },
      createElement(
        sdk.Desktop,
        null,
        createElement(sdk.Panel),
        createElement(sdk.Dock),
        createElement(sdk.Launcher, { open: true }),
        createElement(sdk.QuickSettings),
        createElement(sdk.NotificationCenter),
        createElement(sdk.Tray),
        createElement(sdk.AltTab),
        createElement(sdk.OSD, { message: "Volume 50%" }),
      ),
    ),
  );
  for (const marker of [
    "data-shellkit-desktop",
    "data-shellkit-panel",
    "data-shellkit-dock",
    "data-shellkit-launcher",
    "data-shellkit-quick-settings",
    "data-shellkit-notification-center",
    "data-shellkit-tray",
    "data-shellkit-alt-tab",
    "data-shellkit-osd",
  ]) {
    assert.ok(html.includes(marker), `preset não renderizou ${marker}`);
  }
  const locked = renderToString(
    createElement(
      MockDesktop,
      { state: { ...state, session: { ...state.session, state: "locked" } } },
      createElement(sdk.LockScreen),
    ),
  );
  assert.match(locked, /data-shellkit-lock-screen/);
  assert.match(locked, /type="password"/);
  const slotted = renderToString(
    createElement(
      MockDesktop,
      { state },
      createElement(
        sdk.QuickSettings,
        { asChild: true, style: { color: "red" } },
        createElement("aside", { id: "quick-slot", style: { color: "blue" } }),
      ),
    ),
  );
  assert.match(slotted, /<aside/);
  assert.match(slotted, /id="quick-slot"/);
  assert.match(slotted, /color:blue/);
  assert.match(slotted, /data-shellkit-quick-settings/);
});

test("quick settings só mostra ações Wi-Fi com dispositivo presente", () => {
  const present = renderToString(
    createElement(MockDesktop, { state }, createElement(sdk.QuickSettings)),
  );
  assert.match(present, /data-shellkit-wifi-enabled="true"/);
  assert.match(present, /data-shellkit-wifi-transition=""/);
  assert.match(present, /Wi-Fi ligado/);
  assert.match(present, /data-shellkit-wifi-scan/);
  assert.match(present, /data-shellkit-wifi-networks/);
  assert.match(present, /display:none/);
  assert.match(present, /data-shellkit-wifi-network="MinhaRede"/);
  assert.match(present, /data-shellkit-wifi-disconnect/);
  assert.match(present, /type="password"/);
  assert.match(present, /data-shellkit-wifi-password/);
  assert.match(present, /data-shellkit-wifi-forget="MinhaRede"/);

  const absent = renderToString(
    createElement(
      MockDesktop,
      { state: { ...state, wifi: { ...state.wifi, present: false } } },
      createElement(sdk.QuickSettings),
    ),
  );
  assert.doesNotMatch(absent, /data-shellkit-wifi-enabled/);
  assert.doesNotMatch(absent, /data-shellkit-wifi-scan/);
  assert.doesNotMatch(absent, /data-shellkit-wifi-networks/);
});

test("quick settings mostra descoberta e dispositivo Bluetooth real", () => {
  const html = renderToString(
    createElement(
      MockDesktop,
      {
        state: {
          ...state,
          bluetooth: {
            present: true,
            powered: true,
            discovering: false,
            devices: [
              {
                id: "dev1",
                name: "Fone",
                kind: "audio",
                paired: true,
                connected: false,
                battery: 80,
              },
            ],
          },
        },
      },
      createElement(sdk.QuickSettings),
    ),
  );
  assert.match(html, /data-shellkit-bluetooth-discovery/);
  assert.match(html, /data-shellkit-bluetooth-device="dev1"/);
  assert.match(html, /data-shellkit-bluetooth-forget="dev1"/);
  assert.match(html, /Desparear/);
  assert.doesNotMatch(html, /data-shellkit-bluetooth-pair="dev1"/);
});

test("pareamento Bluetooth mostra código real e resposta explícita", () => {
  const html = renderToString(
    createElement(
      MockDesktop,
      {
        state: {
          ...state,
          bluetooth: {
            present: true,
            powered: true,
            discovering: false,
            devices: [
              {
                id: "dev1",
                name: "Celular",
                kind: "phone",
                paired: false,
                connected: false,
                battery: null,
              },
            ],
            pairing: {
              device: "dev1",
              passkey: "000042",
              response_required: true,
            },
          },
        },
      },
      createElement(sdk.QuickSettings),
    ),
  );
  assert.match(html, /data-shellkit-bluetooth-pair="dev1"/);
  assert.doesNotMatch(html, /data-shellkit-bluetooth-forget="dev1"/);
  assert.match(html, /Confirme o código 000042 para Celular/);
  assert.match(html, /data-shellkit-bluetooth-pair-confirm="true"/);
  assert.match(html, /data-shellkit-bluetooth-pair-cancel="true"/);
});

test("descoberta Bluetooth mostra estado de busca quando o daemon confirma", () => {
  const html = renderToString(
    createElement(
      MockDesktop,
      {
        state: {
          ...state,
          bluetooth: {
            present: true,
            powered: true,
            discovering: true,
            devices: [],
          },
        },
      },
      createElement(sdk.QuickSettings),
    ),
  );
  assert.match(html, /data-shellkit-bluetooth-discovering="true"/);
  assert.match(html, /Buscando dispositivos…/);
});

test("quick settings lista perfis reais e destaca o ativo do snapshot", () => {
  const html = renderToString(
    createElement(
      MockDesktop,
      {
        state: {
          ...state,
          power: {
            profile: "balanced",
            profiles: ["power-saver", "balanced", "performance"],
            battery: {
              present: false,
              percent: null,
              state: "unknown",
              time_to_empty_min: null,
              time_to_full_min: null,
              ac_online: true,
            },
          },
        },
      },
      createElement(sdk.QuickSettings),
    ),
  );
  assert.match(html, /data-shellkit-power-profile="power-saver" data-shellkit-power-active="false"/);
  assert.match(
    html,
    /data-shellkit-power-profile="balanced" data-shellkit-power-active="true" aria-pressed="true"/,
  );
  assert.match(html, /data-shellkit-power-profile="performance" data-shellkit-power-active="false"/);
  assert.match(html, /✓ Equilibrado/);
  assert.match(html, /background:#2563eb/);
  assert.match(html, /font-weight:700/);
  assert.match(html, /Economia/);
  assert.match(html, /Desempenho/);
});

test("GATE DE PARIDADE: todos os hooks A–I do §3 existem e rodam no MockDesktop", () => {
  assert.equal(requiredHooks.length, 23);
  const seen = {};
  function Probe() {
    seeAll(seen);
    return null;
  }
  renderWith(Probe);
  for (const name of requiredHooks) {
    assert.equal(typeof sdk[name], "function", `hook ausente do catálogo: ${name}`);
    if (name !== "useShortcut") {
      assert.ok(seen[name], `hook não executado no MockDesktop: ${name}`);
    }
  }
  assert.equal(seen.useWifi.status, "ready");
  assert.equal(seen.useWifi.present, true);
  assert.equal(seen.useWifi.networks[0].ssid, "MinhaRede");
  assert.equal(seen.useBluetooth.status, "unavailable");
  assert.equal(seen.useBluetooth.present, false);
  assert.deepEqual(seen.useBluetooth.devices, []);
  assert.equal(seen.useFocusedWindow.window.id, "w1");
  assert.deepEqual(seen.useRecentApps.recent, ["foot"]);
  assert.deepEqual(seen.useRecentApps.running, ["foot"]);
  assert.equal(seen.useTheme.scheme, "dark");
  assert.equal(seen.useClipboard.content, "oi");
  for (const [name, hook] of Object.entries(seen)) {
    assert.ok(
      ["loading", "ready", "unavailable"].includes(hook.status),
      `status inválido em ${name}: ${hook.status}`,
    );
    assert.equal(typeof hook.supported, "boolean", `supported ausente em ${name}`);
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

test("dois ShellProviders isolam leituras e ações sem shell padrão", async () => {
  function providerShell(token) {
    const calls = [];
    const shell = createShell({
      fetchImpl: async (input, init) => {
        const url = String(input);
        const method = url.includes("/rpc/") ? url.split("/rpc/")[1] : "";
        calls.push({
          method,
          params: init?.body ? JSON.parse(String(init.body)) : {},
        });
        const result =
          method === "shell.hello"
            ? { protocol_version: "1.0.0", seq: 1, snapshot: state, token }
            : { accepted: true };
        return new Response(JSON.stringify({ ok: true, result }), { status: 200 });
      },
    });
    return { shell, calls };
  }
  const first = providerShell("provider-1");
  const second = providerShell("provider-2");
  const captured = {};
  function Probe({ name }) {
    captured[name] = { windows: useWindows(), apps: useApps() };
    return null;
  }
  setDefaultShell(null);
  renderToString(
    createElement(
      "div",
      null,
      createElement(
        ShellProvider,
        { shell: first.shell },
        createElement(Probe, { name: "first" }),
      ),
      createElement(
        ShellProvider,
        { shell: second.shell },
        createElement(Probe, { name: "second" }),
      ),
    ),
  );
  await Promise.all([first.shell.ready(), second.shell.ready()]);
  assert.throws(() => sdk.getDefaultShell(), /shell padrão não configurado/);
  await captured.first.windows.focus("w2");
  await captured.second.apps.launch("files");
  await captured.first.apps.launch("foot");
  assert.deepEqual(
    first.calls.filter((call) => call.method !== "shell.hello"),
    [
      { method: "windows.focus", params: { id: "w2" } },
      { method: "apps.launch", params: { id: "foot" } },
    ],
  );
  assert.deepEqual(
    second.calls.filter((call) => call.method !== "shell.hello"),
    [{ method: "apps.launch", params: { id: "files" } }],
  );
});

test("useShell sem provider nem shell padrão lança erro claro", () => {
  setDefaultShell(null);
  function Orphan() {
    useShell();
    return null;
  }
  assert.throws(() => renderToString(createElement(Orphan)), /shell padrão não configurado/);
});

test("useWindows com handshake pendente mantém recorte estável (React #185)", () => {
  setDefaultShell(null);
  const shell = createShell({
    autoPoll: false,
    // Nunca resolve: a store permanece em `loading`, como antes do shell.hello.
    fetchImpl: () => new Promise(() => {}),
  });
  function Probe() {
    const { windows } = useWindows();
    return createElement("span", null, `janelas:${windows.length}`);
  }
  assert.equal(
    renderToString(createElement(ShellProvider, { shell }, createElement(Probe))),
    "<span>janelas:0</span>",
  );
});

// Snapshot no formato EXATO que a ponte M5 publica nesta máquina (passo 4):
// sem backlight, sem adaptador Wi-Fi, sem bateria; PipeWire presente.
const realSessionState = {
  ...state,
  brightness: null,
  connectivity: { online: true, level: "full", type: "unknown" },
  wifi: { present: false, enabled: true, networks: [], active: null, saved: [] },
  bluetooth: null,
  audio: { present: true, nodes: [], streams: [] },
  power: {
    battery: {
      present: false,
      percent: null,
      state: "unknown",
      time_to_empty_min: null,
      time_to_full_min: null,
      ac_online: true,
    },
    profile: "performance",
    profiles: [],
  },
  tray: null,
};

test("hooks refletem o snapshot real da ponte M5 sem inventar valores", () => {
  let captured;
  function Probe() {
    captured = {
      connectivity: useConnectivity(),
      wifi: useWifi(),
      power: usePower(),
      audio: useAudio(),
      brightness: useBrightness(),
    };
    return null;
  }
  renderToString(
    createElement(MockDesktop, { state: realSessionState }, createElement(Probe)),
  );
  assert.equal(captured.connectivity.status, "ready");
  assert.equal(captured.connectivity.online, true);
  assert.equal(captured.connectivity.type, "unknown");
  // Wi-Fi lido de verdade, mas sem adaptador: domínio indisponível, não falso.
  assert.equal(captured.wifi.status, "unavailable");
  assert.equal(captured.wifi.supported, false);
  assert.equal(captured.wifi.present, false);
  assert.equal(captured.wifi.enabled, true);
  assert.deepEqual(captured.wifi.networks, []);
  // Bateria desconhecida chega como ausente, nunca como 0%.
  assert.equal(captured.power.status, "ready");
  assert.equal(captured.power.supported, true);
  assert.equal(captured.power.hasBattery, false);
  assert.equal(captured.power.battery.percent, null);
  assert.equal(captured.power.battery.ac_online, true);
  assert.equal(captured.power.profile, "performance");
  // Áudio detectado com nós vazios até a decisão do backend (OQ-10).
  assert.equal(captured.audio.status, "ready");
  assert.equal(captured.audio.present, true);
  assert.deepEqual(captured.audio.nodes, []);
  assert.deepEqual(captured.audio.streams, []);
  // Backlight ausente: hook indisponível, valor null, sem lançar.
  assert.equal(captured.brightness.status, "unavailable");
  assert.equal(captured.brightness.supported, false);
  assert.equal(captured.brightness.value, null);
});

test("ações de escrita de serviço mapeiam o unsupported do Rust para erro tipado", async () => {
  setDefaultShell(null);
  const shell = createShell({
    autoPoll: false,
    fetchImpl: async (input, init) => {
      const url = String(input);
      const method = url.includes("/rpc/") ? url.split("/rpc/")[1] : "";
      const result =
        method === "shell.hello"
          ? { protocol_version: "1.0.0", seq: 1, snapshot: realSessionState, token: "m5" }
          : null;
      if (result) {
        return new Response(JSON.stringify({ ok: true, result }), { status: 200 });
      }
      return new Response(
        JSON.stringify({
          ok: false,
          error: { code: "unsupported", message: "escrita de serviço não implementada no M5" },
        }),
        { status: 200 },
      );
    },
  });
  setDefaultShell(shell);
  await shell.ready();
  const asUnsupported = (error) => {
    assert.equal(error.code, "unsupported");
    return true;
  };
  await assert.rejects(sdk.setPowerProfile("balanced"), asUnsupported);
  await assert.rejects(sdk.setVolume("n", 0.5), asUnsupported);
  await assert.rejects(sdk.connectWifi("MinhaRede", "segredo"), asUnsupported);
  await assert.rejects(sdk.setBrightness(0.5), asUnsupported);
  await assert.rejects(sdk.setDnd(true), asUnsupported);
  setDefaultShell(null);
});