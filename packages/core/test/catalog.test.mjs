// Testes do catálogo imperativo do @shellkit/core (SDK-DX v2 §3) em Node puro:
// createShell com fetchImpl injetado + setDefaultShell; sem compositor/DOM.
import assert from "node:assert/strict";
import { test } from "node:test";

import {
  createShell,
  setDefaultShell,
  getDefaultShell,
  domainStatus,
  getInstalledApps,
  searchApps,
  getApp,
  getRecentApps,
  launchApp,
  launchWithFiles,
  getWindows,
  focusWindow,
  setWindowGeometry,
  hasWifi,
  hasBluetooth,
  hasBacklight,
  getBluetooth,
  getBluetoothDevices,
  getWifiNetworks,
  connectWifi,
  disconnectWifi,
  forgetWifi,
  setWifiEnabled,
  setBluetoothPowered,
  startBluetoothDiscovery,
  stopBluetoothDiscovery,
  pairBluetoothDevice,
  forgetBluetoothDevice,
  scanWifi,
  getBrightness,
  registerShortcut,
  getRegisteredShortcuts,
  copyToClipboard,
  startDrag,
} from "../src/index.ts";

const fixture = {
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
  },
  apps: {
    all: [
      { id: "foot", name: "Foot", description: null, icon: "foot", categories: ["Terminal"], exec: "foot" },
      { id: "files", name: "Files", description: null, icon: null, categories: ["System"], exec: "nautilus" },
    ],
    by_category: { Terminal: ["foot"] },
    recent: ["foot"],
    running: ["foot"],
    pinned: [],
  },
  session: { state: "active", user: null },
  workspaces: null,
  outputs: null,
  brightness: null,
  night_light: null,
  theme: null,
  wallpaper: null,
  connectivity: null,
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
  notifications: null,
  tray: null,
  clipboard: null,
  idle: null,
  input: null,
  shortcuts: { registered: [] },
};

function mockShell() {
  const calls = [];
  const listeners = new Map();
  const shell = createShell({
    fetchImpl: async (input, init) => {
      const url = String(input);
      const method = url.includes("/rpc/") ? url.split("/rpc/")[1] : "";
      const params = init?.body ? JSON.parse(String(init.body)) : {};
      calls.push({ method, params });
      const result =
        method === "shell.hello"
          ? { protocol_version: "1.0.0", seq: 1, snapshot: fixture, token: "t" }
          : { accepted: true };
      return new Response(JSON.stringify({ ok: true, result }), { status: 200 });
    },
  });
  setDefaultShell(shell);
  return { shell, calls };
}

test("getters de apps leem o snapshot; search filtra; launch chama RPC", async () => {
  const { calls } = mockShell();
  await getDefaultShell().ready();
  const all = await getInstalledApps();
  assert.equal(all.length, 2);
  assert.equal(all[0].id, "foot");
  assert.deepEqual((await searchApps("foo")).map((a) => a.id), ["foot"]);
  assert.equal((await getApp("files")).name, "Files");
  assert.equal(await getApp("zzz"), null);
  assert.deepEqual(await getRecentApps(), ["foot"]);
  await launchApp("foot");
  await launchWithFiles("foot", ["/tmp/a"]);
  assert.deepEqual(calls.filter((c) => c.method.startsWith("apps.")).map((c) => c.method), [
    "apps.launch",
    "apps.launchWith",
  ]);
});

test("janelas: getWindows/focus/setGeometry sobre o mesmo store do snapshot", async () => {
  const { calls } = mockShell();
  await getDefaultShell().ready();
  const wins = await getWindows();
  assert.equal(wins.length, 1);
  assert.equal(wins[0].appId, "foot");
  await focusWindow("w1");
  await setWindowGeometry("w1", { x: 1, y: 2, width: 3, height: 4 });
  assert.deepEqual(calls.at(-1), {
    method: "windows.setGeometry",
    params: { id: "w1", rect: { x: 1, y: 2, width: 3, height: 4 } },
  });
});

test("has* honestos e domínios ausentes devolvem vazio/null, nunca lançam", async () => {
  const { shell } = mockShell();
  await shell.ready();
  assert.equal(hasWifi(), true);
  assert.equal(hasBluetooth(), false);
  assert.equal(hasBacklight(), false);
  assert.equal(await getBluetooth(), null);
  assert.deepEqual(await getBluetoothDevices(), []);
  assert.equal(await getBrightness(), null);
  assert.equal(domainStatus(shell, (s) => s.wifi?.present === true), "ready");
  assert.equal(domainStatus(shell, (s) => !!s.bluetooth), "unavailable");
  const nets = await getWifiNetworks();
  assert.equal(nets[0].ssid, "MinhaRede");
  await connectWifi("MinhaRede", "segredo");
});

test("ações Wi-Fi usam os métodos RPC registrados pelo shellkitd", async () => {
  const { calls } = mockShell();
  await getDefaultShell().ready();
  await setWifiEnabled(false);
  await scanWifi();
  await connectWifi("MinhaRede", "senha-de-prova");
  await disconnectWifi();
  await forgetWifi("MinhaRede");
  assert.deepEqual(
    calls.filter((c) => c.method.startsWith("wifi.")).map((c) => ({
      method: c.method,
      params: c.params,
    })),
    [
      { method: "wifi.setEnabled", params: { enabled: false } },
      { method: "wifi.scan", params: {} },
      {
        method: "wifi.connect",
        params: { ssid: "MinhaRede", password: "senha-de-prova" },
      },
      { method: "wifi.disconnect", params: {} },
      { method: "wifi.forget", params: { ssid: "MinhaRede" } },
    ],
  );
});

test("ações Bluetooth usam os métodos RPC do SDK", async () => {
  const { calls } = mockShell();
  await getDefaultShell().ready();
  await setBluetoothPowered(true);
  await startBluetoothDiscovery();
  await stopBluetoothDiscovery();
  await pairBluetoothDevice("/org/bluez/hci0/dev_test");
  await pairBluetoothDevice("/org/bluez/hci0/dev_test", true);
  await forgetBluetoothDevice("/org/bluez/hci0/dev_test");
  assert.deepEqual(
    calls.filter((c) => c.method.startsWith("bluetooth.")).map((c) => ({
      method: c.method,
      params: c.params,
    })),
    [
      { method: "bluetooth.setPowered", params: { powered: true } },
      { method: "bluetooth.startDiscovery", params: {} },
      { method: "bluetooth.stopDiscovery", params: {} },
      { method: "bluetooth.pair", params: { id: "/org/bluez/hci0/dev_test" } },
      {
        method: "bluetooth.pair",
        params: { id: "/org/bluez/hci0/dev_test", accepted: true },
      },
      { method: "bluetooth.forget", params: { id: "/org/bluez/hci0/dev_test" } },
    ],
  );
});

test("registerShortcut registra no Rust e dispara por shortcut.fired", async () => {
  const { shell, calls } = mockShell();
  await shell.ready();
  let fired = 0;
  const off = registerShortcut("Ctrl+Shift+T", () => {
    fired += 1;
  });
  assert.deepEqual(calls.at(-1), {
    method: "shortcuts.register",
    params: { chord: "Ctrl+Shift+T", action_id: "js:Ctrl+Shift+T" },
  });
  // Simula o push de domínio do Rust pelo mesmo caminho do navegador.
  shell.push({ seq: 2, kind: "shortcut.fired", payload: { action_id: "js:Ctrl+Shift+T" } });
  assert.equal(fired, 1);
  off();
  shell.push({ seq: 3, kind: "shortcut.fired", payload: { action_id: "js:Ctrl+Shift+T" } });
  assert.equal(fired, 1);
  assert.deepEqual(await getRegisteredShortcuts(), []);
});

test("sem shell padrão configurado o erro é claro", () => {
  setDefaultShell(null);
  assert.throws(() => getDefaultShell(), /shell padrão não configurado/);
});

test("copyToClipboard envia content+mimetype (contrato lido pelo Rust)", async () => {
  const { calls } = mockShell();
  await getDefaultShell().ready();
  await copyToClipboard("shellkit clipboard OK", "text/plain");
  assert.deepEqual(calls.at(-1), {
    method: "clipboard.copy",
    params: { content: "shellkit clipboard OK", mimetype: "text/plain" },
  });
});

test("startDrag envia text (contrato lido pelo Rust, ADR-0022)", async () => {
  const { calls } = mockShell();
  await getDefaultShell().ready();
  await startDrag("shellkit drag OK");
  assert.deepEqual(calls.at(-1), {
    method: "dnd.startDrag",
    params: { text: "shellkit drag OK" },
  });
});