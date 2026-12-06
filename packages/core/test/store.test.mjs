// Testes da store externa do @shellkit/core (SPEC 2, 7.3).
// Rodam em Node comum, sem compositor e sem DOM: node --test test/*.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";

import { ShellStore, StoreError, patchFromEvent } from "../src/store.ts";

const event = (seq, kind, payload) => ({ seq, kind, payload });

test("estado inicial é loading, imutável e com identidade estável", () => {
  const store = new ShellStore();
  const first = store.getSnapshot();
  assert.equal(first.status, "loading");
  assert.deepEqual(first.data, {});
  assert.strictEqual(store.getSnapshot(), first);
  assert.equal(store.seq, 0);
});

test("hydrate congela o snapshot, copia a entrada e notifica uma vez", () => {
  const store = new ShellStore();
  let notices = 0;
  const unsubscribe = store.subscribe(() => notices++);
  const input = { windows: { w1: { title: "a" } }, volume: 50 };
  store.hydrate(input, 7);

  assert.equal(notices, 1);
  assert.equal(store.seq, 7);
  assert.equal(store.getSnapshot().status, "ready");
  assert.deepEqual(store.getSnapshot().data, input);
  assert.throws(() => {
    store.getSnapshot().data.volume = 99;
  }, TypeError);
  input.volume = 10; // a cópia congelada não acompanha o objeto do chamador
  assert.equal(store.getSnapshot().data.volume, 50);
  assert.strictEqual(store.getSnapshot(), store.getSnapshot());
  unsubscribe();
  store.hydrate({ volume: 1 }, 8);
  assert.equal(notices, 1);
});

test("patch set/remove cria novo snapshot sem mutar o anterior", () => {
  const store = new ShellStore();
  store.hydrate({ windows: { w1: { title: "a" } }, volume: 50 }, 10);
  const before = store.getSnapshot();

  store.consume(
    event(11, "state.set", { op: "set", path: ["windows", "w1", "title"], value: "b" }),
  );
  const after = store.getSnapshot();
  assert.equal(after.data.windows.w1.title, "b");
  assert.equal(before.data.windows.w1.title, "a");
  assert.notStrictEqual(after, before);
  assert.equal(store.seq, 11);

  store.consume(event(12, "state.remove", { op: "remove", path: ["volume"] }));
  assert.equal("volume" in store.getSnapshot().data, false);
  assert.equal(store.getSnapshot().data.windows.w1.title, "b");
});

test("replace troca a raiz e ignora arrays/campos ausentes com erro tipado", () => {
  const store = new ShellStore();
  const errors = [];
  store.hydrate({ a: 1 }, 1);
  store.consume(event(2, "state.replace", { op: "replace", value: { b: 2 } }));
  assert.deepEqual(store.getSnapshot().data, { b: 2 });

  const tagged = new ShellStore({ onError: (e) => errors.push(e) });
  tagged.hydrate({ a: 1 }, 1);
  tagged.consume(event(2, "state.set", { op: "set", path: ["missing", "x"], value: 3 }));
  assert.deepEqual(tagged.getSnapshot().data, { a: 1 });
  assert.equal(errors.length, 1);
  assert.ok(errors[0] instanceof StoreError);
  assert.equal(errors[0].code, "invalid_path");
});

test("eventos de domínio avançam o seq sem mudar o snapshot", () => {
  const store = new ShellStore();
  let notices = 0;
  store.subscribe(() => notices++);
  store.hydrate({ volume: 10 }, 1);
  notices = 0; // o hydrate já notificou uma vez
  const data = store.getSnapshot().data;

  store.consume(event(2, "window.focused", { id: "w1" }));
  assert.equal(store.seq, 2);
  assert.strictEqual(store.getSnapshot().data, data);
  assert.equal(notices, 0);

  store.consume(event(3, "state.set", { op: "set", path: ["volume"], value: 20 }));
  assert.equal(store.getSnapshot().data.volume, 20);
  assert.equal(notices, 1);
});

test("duplicata/atrasado é ignorado; lacuna marca unavailable e pede snapshot", () => {
  const gaps = [];
  const store = new ShellStore({ onGap: (info) => gaps.push(info) });
  store.hydrate({ volume: 10 }, 5);
  const before = store.getSnapshot();

  store.consume(event(5, "state.set", { op: "set", path: ["volume"], value: 99 }));
  store.consume(event(4, "state.set", { op: "set", path: ["volume"], value: 99 }));
  assert.strictEqual(store.getSnapshot(), before);
  assert.equal(store.seq, 5);

  store.consume(event(8, "state.set", { op: "set", path: ["volume"], value: 99 }));
  assert.equal(store.getSnapshot().status, "unavailable");
  assert.equal(store.getSnapshot().data.volume, 10);
  assert.deepEqual(gaps, [{ expected: 6, got: 8 }]);

  // Eventos seguintes não reaplicam patch até o novo handshake.
  store.consume(event(9, "state.set", { op: "set", path: ["volume"], value: 42 }));
  assert.equal(store.getSnapshot().data.volume, 10);
  store.hydrate({ volume: 42 }, 9);
  assert.equal(store.getSnapshot().status, "ready");
  assert.equal(store.getSnapshot().data.volume, 42);
});

test("erros de payload e seq não lançam no produtor do evento", () => {
  const errors = [];
  const store = new ShellStore({ onError: (e) => errors.push(e) });
  store.hydrate({ a: 1 }, 1);
  store.consume(event(2, "state.set", {}));
  store.consume(event(3, "state.set", { op: "nope", path: ["a"], value: 2 }));
  store.consume({ seq: -1, kind: "state.set", payload: {} });
  assert.deepEqual(
    errors.map((e) => e.code),
    ["invalid_patch", "invalid_patch", "invalid_seq"],
  );
  assert.equal(store.getSnapshot().data.a, 1);
});

test("evento antes do handshake é recusado sem corromper o loading", () => {
  const errors = [];
  const store = new ShellStore({ onError: (e) => errors.push(e) });
  store.consume(event(1, "state.set", { op: "set", path: ["a"], value: 1 }));
  assert.equal(errors[0].code, "not_hydrated");
  assert.equal(store.getSnapshot().status, "loading");
  assert.deepEqual(store.getSnapshot().data, {});
});

test("subscribeSelected notifica só quando o recorte muda", () => {
  const store = new ShellStore();
  store.hydrate({ volume: 10, title: "a" }, 1);
  let volumeNotices = 0;
  store.subscribeSelected((s) => s.data.volume, () => volumeNotices++);
  store.consume(event(2, "state.set", { op: "set", path: ["title"], value: "b" }));
  assert.equal(volumeNotices, 0);
  store.consume(event(3, "state.set", { op: "set", path: ["volume"], value: 11 }));
  assert.equal(volumeNotices, 1);
  store.consume(event(4, "state.set", { op: "set", path: ["volume"], value: 11 }));
  assert.equal(volumeNotices, 1);
});

test("patchFromEvent ignora domínio e valida a forma do payload", () => {
  assert.equal(patchFromEvent(event(1, "volume.changed", { a: 1 })), null);
  assert.deepEqual(
    patchFromEvent(event(1, "state.set", { op: "set", path: ["a"], value: 1 })),
    { op: "set", path: ["a"], value: 1 },
  );
  assert.throws(
    () => patchFromEvent(event(1, "state.replace", { op: "replace", value: [] })),
    (e) => e instanceof StoreError && e.code === "invalid_patch",
  );
});
