/**
 * Bundle de teste do S2: mede os DOIS mecanismos de evento e a ponte RPC.
 * Orquestrado pelo harness Rust via evaluate_javascript (fases); resultados
 * em window.__s2.stats.
 */
import { ShellClient, RpcError, type ShellEvent } from "@shellkit/core";

const now = (): number =>
  typeof performance !== "undefined" && typeof performance.now === "function"
    ? performance.now()
    : Date.now();

interface Stats {
  hello: null | { protocolVersion: string; seq: number; tokenReceived: boolean };
  rpc: { count: number; p50: number; p95: number; p99: number; getP50: number };
  push: { received: number; gaps: number; expected: number };
  poll: { received: number; gaps: number; expected: number; done: boolean };
  auth: { ok: boolean; wrongPasswordRejected: boolean; errCode: string };
  noToken: { rpc403: boolean; events403: boolean };
  nav: { attempted: boolean };
}

const stats: Stats = {
  hello: null,
  rpc: { count: 0, p50: 0, p95: 0, p99: 0, getP50: 0 },
  push: { received: 0, gaps: 0, expected: 0 },
  poll: { received: 0, gaps: 0, expected: 0, done: false },
  auth: { ok: false, wrongPasswordRejected: false, errCode: "" },
  noToken: { rpc403: false, events403: false },
  nav: { attempted: false },
};

const client = new ShellClient();
let lastPushSeq = 0;
let lastPollSeq = 0;

declare global {
  interface Window {
    __s2: {
      stats: Stats;
      hello: () => Promise<void>;
      runRpc: () => Promise<void>;
      runAuth: () => Promise<void>;
      runNoToken: () => Promise<void>;
      runPoll: (seconds: number) => Promise<number>;
      installPush: () => void;
      resetPush: () => void;
      resetPoll: () => void;
      tryNavigate: () => void;
    };
  }
}

async function hello(): Promise<void> {
  const result = await client.hello(1);
  // O token NÃO vai para stats/evidência (SPEC 4.5: nunca em log).
  stats.hello = {
    protocolVersion: result.protocol_version,
    seq: result.seq,
    tokenReceived: result.token.length > 0,
  };
  lastPushSeq = result.seq;
  lastPollSeq = result.seq;
  document.getElementById("status")!.textContent = "handshake ok";
}

async function runRpc(): Promise<void> {
  const samples: number[] = [];
  for (let i = 0; i < 1000; i++) {
    const t0 = now();
    const res = await client.rpc<{ i: number }>("s2.ping", { i });
    if (res.i !== i) throw new Error(`s2.ping devolveu ${res.i}, esperado ${i}`);
    samples.push(now() - t0);
  }
  samples.sort((a, b) => a - b);
  const pick = (q: number) => samples[Math.min(samples.length - 1, Math.floor(q * samples.length))];
  stats.rpc = { count: samples.length, p50: pick(0.5), p95: pick(0.95), p99: pick(0.99), getP50: 0 };
  // Sonda: custo do pipeline de rede SEM dreno de corpo (GET → 404 imediato).
  // Distingue "fetch em si" de "dreno IPC do corpo POST".
  const gets: number[] = [];
  for (let i = 0; i < 100; i++) {
    const t0 = now();
    await fetch("shell://rpc/nope");
    gets.push(now() - t0);
  }
  gets.sort((a, b) => a - b);
  stats.rpc.getP50 = gets[Math.floor(0.5 * gets.length)];
}

async function runAuth(): Promise<void> {
  try {
    await client.rpc("session.authenticate", { password: "hunter2" });
    stats.auth.ok = true;
  } catch (err) {
    stats.auth.errCode = err instanceof RpcError ? err.code : "unexpected";
  }
  try {
    await client.rpc("session.authenticate", { password: "errada" });
  } catch (err) {
    stats.auth.wrongPasswordRejected = err instanceof RpcError && err.code === "unauthorized";
  }
}

async function runNoToken(): Promise<void> {
  // RPC sem token → 403 (caminho bruto: o cliente sempre envia token).
  const rpcRes = await fetch("shell://rpc/s2.ping", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: "{}",
  });
  stats.noToken.rpc403 = rpcRes.status === 403;
  const evRes = await fetch("shell://events?since=0");
  stats.noToken.events403 = evRes.status === 403;
}

function installPush(): void {
  client.installPush((event) => {
    if (event.seq !== lastPushSeq + 1) stats.push.gaps += 1;
    lastPushSeq = event.seq;
    stats.push.received += 1;
  });
}

function resetPush(): void {
  stats.push = { received: 0, gaps: 0, expected: 0 };
  lastPushSeq = client.seq;
}

function resetPoll(): void {
  stats.poll = { received: 0, gaps: 0, expected: 0, done: false };
  lastPollSeq = client.seq;
}

async function runPoll(seconds: number): Promise<number> {
  const deadline = now() + seconds * 1000;
  const startSeq = lastPollSeq;
  const received = await client.pollEvents(
    (event: ShellEvent) => {
      if (event.seq !== lastPollSeq + 1) stats.poll.gaps += 1;
      lastPollSeq = event.seq;
      stats.poll.received += 1;
    },
    () => {
      stats.poll.gaps += 1;
    },
    () => now() >= deadline,
  );
  stats.poll.expected = lastPollSeq - startSeq;
  stats.poll.done = true;
  return received;
}

async function tryNavigate(): Promise<void> {
  stats.nav.attempted = true;
  try {
    location.assign("http://example.com/");
  } catch {
    // negada no lado Rust; o flag fica lá.
  }
}

window.__s2 = {
  stats,
  hello,
  runRpc,
  runAuth,
  runNoToken,
  runPoll,
  installPush,
  resetPush,
  resetPoll,
  tryNavigate,
};
document.getElementById("status")!.textContent = "bundle pronto";