// Transporte real do createShell: push primário + long-poll + reidratação.
// O window mínimo é só o gancho global; fetchImpl simula a ponte shell://.
import assert from "node:assert/strict";
import { test } from "node:test";
import { ShellClient, createShell } from "../src/index.ts";

function snapshot(id, seqIgnored) {
  void seqIgnored;
  return {
    windows: id
      ? {
          [id]: {
            id,
            title: id,
            appId: "foot",
            workspace: "current",
            output: "nested-0",
            geometry: { x: 0, y: 0, width: 320, height: 200 },
            focused: true,
            minimized: false,
            maximized: false,
            fullscreen: false,
            urgency: false,
            pid: null,
            icon: null,
            z: 1,
          },
        }
      : {},
    apps: { all: [], by_category: {}, recent: [], running: [], pinned: [] },
    session: { state: "active", user: null },
    workspaces: null,
    outputs: null,
    brightness: null,
    night_light: null,
    theme: null,
    wallpaper: null,
    connectivity: null,
    wifi: null,
    ethernet: null,
    bluetooth: null,
    audio: null,
    power: null,
    notifications: null,
    tray: null,
    clipboard: null,
    idle: null,
    input: null,
    shortcuts: null,
  };
}

function installTestWindow(t) {
  const previous = Object.getOwnPropertyDescriptor(globalThis, "window");
  Object.defineProperty(globalThis, "window", {
    value: {},
    configurable: true,
    writable: true,
  });
  t.after(() => {
    if (previous) Object.defineProperty(globalThis, "window", previous);
    else delete globalThis.window;
  });
}

async function until(condition, message) {
  const deadline = Date.now() + 2_000;
  while (!condition()) {
    if (Date.now() > deadline) assert.fail(message);
    await new Promise((resolve) => setTimeout(resolve, 5));
  }
}

test("pollEvents ignora duplicata já entregue pelo push e só processa o evento novo", async (t) => {
  installTestWindow(t);
  const client = new ShellClient({
    fetchImpl: async (input) => {
      const url = String(input);
      if (url.includes("/rpc/shell.hello")) {
        return new Response(
          JSON.stringify({
            ok: true,
            result: { protocol_version: "1.0.0", seq: 1, snapshot: snapshot(null), token: "t" },
          }),
        );
      }
      return new Response(
        JSON.stringify([
          { seq: 2, kind: "domain", payload: null },
          { seq: 3, kind: "domain", payload: null },
        ]),
      );
    },
  });
  await client.hello();
  client.installPush(() => {});
  window.__shellkit.push({ seq: 2, kind: "domain", payload: null });
  const received = [];
  const gaps = [];
  const count = await client.pollEvents(
    (event) => received.push(event.seq),
    (expected, got) => gaps.push([expected, got]),
    () => received.length > 0,
    0,
  );
  assert.equal(count, 1);
  assert.deepEqual(received, [3]);
  assert.deepEqual(gaps, []);
});

test("createShell inicia poll após hello e reidrata por handshake numa lacuna real", async (t) => {
  installTestWindow(t);
  let serverSeq = 1;
  let currentId = null;
  let helloCalls = 0;
  let pollCalls = 0;
  const shell = createShell({
    fetchImpl: async (input) => {
      const url = String(input);
      if (url.includes("/rpc/shell.hello")) {
        helloCalls += 1;
        return new Response(
          JSON.stringify({
            ok: true,
            result: {
              protocol_version: "1.0.0",
              seq: serverSeq,
              snapshot: snapshot(currentId),
              token: `token-${helloCalls}`,
            },
          }),
        );
      }
      if (url.startsWith("shell://events?since=")) {
        pollCalls += 1;
        if (pollCalls === 1) {
          serverSeq = 2;
          currentId = "w1";
          return new Response(
            JSON.stringify([
              { seq: 2, kind: "state.replace", payload: { op: "replace", value: snapshot("w1") } },
            ]),
          );
        }
        if (pollCalls === 2) {
          serverSeq = 4;
          currentId = "w2";
          return new Response(
            JSON.stringify([
              { seq: 4, kind: "state.replace", payload: { op: "replace", value: snapshot("w2") } },
            ]),
          );
        }
        return new Response("[]");
      }
      throw new Error(`rota inesperada: ${url}`);
    },
  });
  t.after(() => shell.close());
  await until(
    () => helloCalls === 2 && shell.store.getSnapshot().status === "ready" && shell.store.seq === 4,
    "a lacuna seq 2→4 deveria disparar shell.hello e reidratar w2",
  );
  assert.equal(typeof window.__shellkit.push, "function");
  assert.ok(pollCalls >= 2);
  assert.deepEqual(Object.keys(shell.snapshot().windows), ["w2"]);
  shell.close();
});
