/**
 * @shellkit/core — cliente RPC tipado da ponte `shell://` (SPEC 6/7).
 *
 * Tipos gerados de Rust por ts-rs (`src/generated/protocol.ts`); não editar.
 * O core recusa `protocolVersion` com major diferente do esperado.
 */
import type { HelloResult, RpcErr, RpcOk, ShellEvent } from "./generated/protocol";

export type { HelloResult, RpcErr, RpcOk, ShellEvent };

/** Store externa (subscribe/getSnapshot) e contrato de patches de estado. */
export { ShellStore, StoreError, patchFromEvent } from "./store.ts";
export type {
  GapInfo,
  Path,
  ShellState,
  ShellStoreOptions,
  Snapshot,
  StatePatch,
  StoreStatus,
} from "./store.ts";

/** Union do envelope de resposta (SPEC 6.1). */
export type RpcResponse = RpcOk | RpcErr;

/** Guard: o envelope gerado por ts-rs tem `ok: boolean` (não literal), então
 *  a discriminação nativa do TS não funciona; guard explícito resolve. */
export function isRpcOk(response: RpcResponse): response is RpcOk {
  return response.ok === true;
}

/** Header do token de capacidade (SPEC 4.5); nunca vai para log. */
export const TOKEN_HEADER = "x-shellkit-token";

export class RpcError extends Error {
  readonly code: string;
  constructor(code: string, message: string) {
    super(message);
    this.name = "RpcError";
    this.code = code;
  }
}

/** Objeto global que o mecanismo (i) de eventos usa para push por frame. */
export interface ShellPushGlobal {
  /** Um evento ou um lote coalescido do mesmo frame (SPEC 6.1). */
  push: (event: ShellEvent | ShellEvent[]) => void;
}

declare global {
  interface Window {
    __shellkit?: ShellPushGlobal;
  }
}

export interface ShellClientOptions {
  /** Base RPC (default `shell://rpc`). */
  rpcBase?: string;
  /** Base de eventos (default `shell://events`). */
  eventsBase?: string;
  /** Injeção para teste. */
  fetchImpl?: typeof globalThis.fetch;
}

export class ShellClient {
  #token: string | null = null;
  #seq = 0;
  #rpcBase: string;
  #eventsBase: string;
  #fetch: typeof globalThis.fetch;

  constructor(opts: ShellClientOptions = {}) {
    this.#rpcBase = opts.rpcBase ?? "shell://rpc";
    this.#eventsBase = opts.eventsBase ?? "shell://events";
    this.#fetch = opts.fetchImpl ?? globalThis.fetch.bind(globalThis);
  }

  get token(): string | null {
    return this.#token;
  }

  get seq(): number {
    return this.#seq;
  }

  /** Handshake: token de capacidade + seq + snapshot. Recusa major diferente. */
  async hello(expectedMajor = 1): Promise<HelloResult> {
    const res = await this.#fetch(`${this.#rpcBase}/shell.hello`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: "{}",
    });
    if (!res.ok) {
      throw new RpcError("handshake_failed", `shell.hello → HTTP ${res.status}`);
    }
    const body = (await res.json()) as RpcResponse;
    if (!isRpcOk(body)) {
      throw new RpcError(body.error.code, body.error.message);
    }
    const hello = body.result as unknown as HelloResult;
    const major = Number(hello.protocol_version.split(".")[0]);
    if (major !== expectedMajor) {
      throw new RpcError(
        "protocol_mismatch",
        `protocolVersion ${hello.protocol_version} (major ${major}) != esperado ${expectedMajor}`,
      );
    }
    this.#token = hello.token;
    this.#seq = hello.seq;
    return hello;
  }

  /** Chamada RPC tipada; exige handshake. Lança `RpcError` em `{ok:false}`. */
  async rpc<T = unknown>(method: string, params: unknown = {}): Promise<T> {
    if (this.#token === null) {
      throw new RpcError("no_handshake", "shell.hello pendente");
    }
    const res = await this.#fetch(`${this.#rpcBase}/${method}`, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        [TOKEN_HEADER]: this.#token,
      },
      body: JSON.stringify(params),
    });
    if (res.status === 403) {
      throw new RpcError("unauthorized", "token de capacidade ausente ou inválido");
    }
    const body = (await res.json()) as RpcResponse;
    if (!isRpcOk(body)) {
      throw new RpcError(body.error.code, body.error.message);
    }
    return body.result as T;
  }

  /** Mecanismo (i): instala `window.__shellkit.push` (push por frame do Rust). */
  installPush(onEvent: (event: ShellEvent) => void): void {
    const target = globalThis as unknown as { window?: Window };
    const win = target.window;
    if (!win) {
      throw new Error("installPush requer window");
    }
    win.__shellkit = {
      push: (event) => {
        const list = Array.isArray(event) ? event : [event];
        for (const e of list) {
          // O seq avançado aqui permite que o mecanismo (ii) (long-poll)
          // comece DEPOIS do (i) sem rever os eventos já recebidos.
          if (e.seq > this.#seq) this.#seq = e.seq;
          onEvent(e);
        }
      },
    };
  }

  /**
   * Mecanismo (ii): long-poll `shell://events?since=<seq>` até `stop()`.
   * Devolve quantos eventos chegou a processar; `onEvent` a cada lote.
   * Lacuna de seq é reportada via `onGap` (força novo snapshot na aplicação).
   */
  async pollEvents(
    onEvent: (event: ShellEvent) => void,
    onGap: (expected: number, got: number) => void,
    stop: () => boolean,
    pollDelayMs = 5,
  ): Promise<number> {
    let received = 0;
    while (!stop()) {
      const res = await this.#fetch(
        `${this.#eventsBase}?since=${this.#seq}`,
        { headers: { [TOKEN_HEADER]: this.#token ?? "" } },
      );
      if (res.status === 403) {
        throw new RpcError("unauthorized", "events sem token válido");
      }
      const events = (await res.json()) as ShellEvent[];
      for (const event of events) {
        if (event.seq !== this.#seq + 1) {
          onGap(this.#seq + 1, event.seq);
        }
        this.#seq = event.seq;
        onEvent(event);
        received += 1;
      }
      if (events.length === 0) {
        await new Promise((r) => setTimeout(r, pollDelayMs));
      }
    }
    return received;
  }
}