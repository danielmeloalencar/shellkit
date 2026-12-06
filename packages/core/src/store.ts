/**
 * Store externa agnóstica de framework do @shellkit/core (SPEC 2, 7, 7.3).
 *
 * O Rust é dono do estado: o JS recebe um snapshot no `shell.hello` e patches
 * nos eventos, e envia comandos por RPC. Aqui não há cópia autoritativa —
 * apenas o último snapshot imutável recebido, pronto para
 * `useSyncExternalStore` no adaptador React (e para adaptadores finos futuros).
 *
 * Convenção de payload dos eventos de estado (contrato desta store, não da
 * ponte — o `ShellEvent.payload` é JsonValue arbitrário):
 *
 *   { kind: "state.replace", payload: { op: "replace", value: { ... } } }
 *   { kind: "state.set",     payload: { op: "set", path: [...], value: ... } }
 *   { kind: "state.remove",  payload: { op: "remove", path: [...] } }
 *
 * Outros `kind`s são eventos de domínio: avançam o seq, mas não mexem no
 * snapshot. Lacuna de seq marca o estado `unavailable` e avisa `onGap` — a
 * aplicação deve pedir um novo snapshot (handshake) antes de continuar.
 */
import type { JsonValue } from "./generated/serde_json/JsonValue.ts";
import type { ShellEvent } from "./generated/protocol.ts";

/** Objeto JSON conforme o tipo gerado por ts-rs (`JsonValue`). */
type JsonObject = { [key: string]: JsonValue | undefined };

/** ciclo de vida da store, conforme a convenção de hooks da SPEC 7.3. */
export type StoreStatus = "loading" | "ready" | "unavailable";

/** A raiz do snapshot é um objeto JSON; valores são os do protocolo gerado. */
export type Snapshot = Readonly<Record<string, JsonValue>>;

export interface ShellState {
  readonly status: StoreStatus;
  readonly data: Snapshot;
}

/** Caminho de um campo: chaves de objeto ou índices de array. */
export type Path = readonly (string | number)[];

export type StatePatch =
  | { readonly op: "replace"; readonly value: Snapshot }
  | { readonly op: "set"; readonly path: Path; readonly value: JsonValue }
  | { readonly op: "remove"; readonly path: Path };

export interface GapInfo {
  readonly expected: number;
  readonly got: number;
}

/** Erro tipado de estado (a SPEC 7.3 exige `code` + `message`). */
export class StoreError extends Error {
  readonly code: string;
  constructor(code: string, message: string) {
    super(message);
    this.name = "StoreError";
    this.code = code;
  }
}

export interface ShellStoreOptions {
  /** Chamado quando o seq vem com lacuna: novo snapshot é obrigatório. */
  onGap?: (info: GapInfo) => void;
  /** Erros de patch/seq no caminho de push não são lançados no produtor. */
  onError?: (error: StoreError) => void;
}

function isObject(value: JsonValue | undefined): value is JsonObject {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** Cópia profunda antes de congelar: o chamador conserva seu objeto mutável. */
function cloneJson(value: JsonValue): JsonValue {
  if (Array.isArray(value)) return value.map(cloneJson);
  if (isObject(value)) {
    const out: JsonObject = {};
    for (const key of Object.keys(value)) {
      const child = value[key];
      if (child !== undefined) out[key] = cloneJson(child);
    }
    return out as JsonValue;
  }
  return value;
}

function deepFreeze<T extends JsonValue>(value: T): T {
  if (Array.isArray(value) || isObject(value)) {
    for (const child of Object.values(value)) deepFreeze(child);
    Object.freeze(value);
  }
  return value;
}

function checkPath(path: Path): void {
  if (!Array.isArray(path) || path.length === 0) {
    throw new StoreError("invalid_path", "path de patch vazio ou inválido");
  }
  for (const part of path) {
    if (typeof part !== "string" && !Number.isSafeInteger(part)) {
      throw new StoreError("invalid_path", "path de patch deve conter chaves ou índices");
    }
  }
}

function setAt(node: JsonValue, path: Path, value: JsonValue, depth: number): JsonValue {
  const key = path[depth];
  if (Array.isArray(node)) {
    const index = Number(key);
    if (!Number.isSafeInteger(index) || index < 0 || index >= node.length) {
      throw new StoreError("invalid_path", `índice de array fora do intervalo: ${String(key)}`);
    }
    const copy = node.slice();
    copy[index] = depth + 1 === path.length ? value : setAt(node[index], path, value, depth + 1);
    return copy;
  }
  if (isObject(node)) {
    const name = String(key);
    if (!(name in node)) {
      throw new StoreError("invalid_path", `campo ausente no snapshot: ${name}`);
    }
    const copy: JsonObject = { ...node };
    copy[name] =
      depth + 1 === path.length ? value : setAt(node[name] as JsonValue, path, value, depth + 1);
    return copy as JsonValue;
  }
  throw new StoreError("invalid_path", "path atravessa valor escalar");
}

function removeAt(node: JsonValue, path: Path, depth: number): JsonValue {
  const key = path[depth];
  if (Array.isArray(node)) {
    const index = Number(key);
    if (!Number.isSafeInteger(index) || index < 0 || index >= node.length) {
      throw new StoreError("invalid_path", `índice de array fora do intervalo: ${String(key)}`);
    }
    const copy = node.slice();
    if (depth + 1 === path.length) copy.splice(index, 1);
    else copy[index] = removeAt(node[index], path, depth + 1);
    return copy;
  }
  if (isObject(node)) {
    const name = String(key);
    if (!(name in node)) {
      throw new StoreError("invalid_path", `campo ausente no snapshot: ${name}`);
    }
    const copy: JsonObject = { ...node };
    if (depth + 1 === path.length) delete copy[name];
    else copy[name] = removeAt(node[name] as JsonValue, path, depth + 1);
    return copy as JsonValue;
  }
  throw new StoreError("invalid_path", "path atravessa valor escalar");
}

/** Converte o payload de um evento `state.*` em patch tipado. */
export function patchFromEvent(event: ShellEvent): StatePatch | null {
  switch (event.kind) {
    case "state.replace":
    case "state.set":
    case "state.remove":
      break;
    default:
      return null; // evento de domínio: não altera o snapshot
  }
  const payload = event.payload;
  if (!isObject(payload) || typeof payload.op !== "string") {
    throw new StoreError("invalid_patch", `payload de ${event.kind} sem op`);
  }
  if (payload.op === "replace") {
    if (!isObject(payload.value)) {
      throw new StoreError("invalid_patch", "replace exige objeto em value");
    }
    return { op: "replace", value: payload.value as Snapshot };
  }
  if (payload.op === "set" || payload.op === "remove") {
    if (!Array.isArray(payload.path)) {
      throw new StoreError("invalid_patch", `${payload.op} exige array em path`);
    }
    const path = payload.path as Path;
    checkPath(path);
    if (payload.op === "set") {
      if (!("value" in payload)) {
        throw new StoreError("invalid_patch", "set exige value");
      }
      return { op: "set", path, value: payload.value as JsonValue };
    }
    return { op: "remove", path };
  }
  throw new StoreError("invalid_patch", `op desconhecido: ${payload.op}`);
}

export class ShellStore {
  #current: ShellState = { status: "loading", data: Object.freeze({}) };
  #seq = 0;
  #listeners = new Set<() => void>();
  #onGap?: (info: GapInfo) => void;
  #onError?: (error: StoreError) => void;

  constructor(options: ShellStoreOptions = {}) {
    this.#onGap = options.onGap;
    this.#onError = options.onError;
  }

  /** Identidade estável entre mudanças — exigido por `useSyncExternalStore`. */
  getSnapshot = (): ShellState => this.#current;

  /** Último seq recebido (inclusive eventos de domínio). */
  get seq(): number {
    return this.#seq;
  }

  subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => {
      this.#listeners.delete(listener);
    };
  };

  /** Só notifica quando o recorte escolhido muda (SPEC 7.3, hooks com filtro). */
  subscribeSelected<T>(selector: (state: ShellState) => T, listener: () => void): () => void {
    let previous = selector(this.#current);
    return this.subscribe(() => {
      const next = selector(this.#current);
      if (!Object.is(next, previous)) {
        previous = next;
        listener();
      }
    });
  }

  /** Snapshot inicial do handshake. A raiz é copiada e congelada. */
  hydrate(snapshot: JsonValue, seq: number): void {
    if (!isObject(snapshot)) {
      throw new StoreError("invalid_snapshot", "snapshot do shell.hello deve ser objeto");
    }
    if (!Number.isSafeInteger(seq) || seq < 0) {
      throw new StoreError("invalid_seq", `seq inválido: ${seq}`);
    }
    this.#seq = seq;
    this.#current = {
      status: "ready",
      data: deepFreeze(cloneJson(snapshot) as Snapshot),
    };
    this.#emit();
  }

  /** Aplica um patch diretamente (MockDesktop, testes, comandos locais). */
  apply(patch: StatePatch): void {
    const data = this.#current.data;
    let next: Snapshot;
    if (patch.op === "replace") {
      next = deepFreeze(cloneJson(patch.value) as Snapshot);
    } else if (patch.op === "set") {
      checkPath(patch.path);
      next = deepFreeze(setAt(data, patch.path, patch.value, 0) as Snapshot);
    } else {
      checkPath(patch.path);
      next = deepFreeze(removeAt(data, patch.path, 0) as Snapshot);
    }
    this.#current = { status: "ready", data: next };
    this.#emit();
  }

  /**
   * Consome um `ShellEvent` do push/long-poll: avança o seq, detecta lacunas
   * e aplica somente patches `state.*`. Nunca lança no produtor do evento.
   */
  consume(event: ShellEvent): void {
    const seq = event.seq;
    if (!Number.isSafeInteger(seq) || seq < 0) {
      this.#onError?.(new StoreError("invalid_seq", `seq de evento inválido: ${seq}`));
      return;
    }
    if (seq <= this.#seq) return; // duplicata ou evento atrasado
    if (this.#current.status === "loading") {
      this.#onError?.(new StoreError("not_hydrated", "evento recebido antes do handshake"));
      return;
    }
    if (seq > this.#seq + 1) {
      const info = { expected: this.#seq + 1, got: seq };
      this.#seq = seq;
      this.#current = { ...this.#current, status: "unavailable" };
      this.#onGap?.(info);
      this.#emit();
      return;
    }
    if (this.#current.status === "unavailable") {
      // Após lacuna, só um novo `hydrate` restaura o estado; eventos apenas
      // avançam o seq para não reabrir a mesma lacuna.
      this.#seq = seq;
      return;
    }

    this.#seq = seq;
    let patch: StatePatch | null;
    try {
      patch = patchFromEvent(event);
    } catch (error) {
      this.#onError?.(
        error instanceof StoreError ? error : new StoreError("invalid_patch", String(error)),
      );
      return;
    }
    if (patch === null) return; // evento de domínio: sem mudança de snapshot
    try {
      this.apply(patch);
    } catch (error) {
      this.#onError?.(
        error instanceof StoreError ? error : new StoreError("invalid_patch", String(error)),
      );
    }
  }

  #emit(): void {
    for (const listener of this.#listeners) listener();
  }
}
