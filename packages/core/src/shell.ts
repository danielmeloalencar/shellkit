/**
 * Shell handle do @shellkit/core (SDK-DX v2 §1/2): cliente RPC + store externa
 * + eventos de domínio, num objeto só. Funções imperativas do catálogo e hooks
 * reativos operam sobre o MESMO handle/store.
 *
 * Não se impõe provider único: o handle padrão é configurável
 * (`createShell()` + `setDefaultShell()`); o adaptador React pode oferecer um
 * contexto opcional por cima, e o MockDesktop instala o seu.
 */
import { ShellClient, type ShellClientOptions, type ShellEvent } from "./client.ts";
import { ShellStore, type Snapshot } from "./store.ts";
import type { ShellSnapshot } from "./generated/protocol";

export type DomainListener = (payload: unknown) => void;

export interface ShellHandle {
  readonly client: ShellClient;
  readonly store: ShellStore;
  /** Escape hatch tipado do SDK-DX v2 §1: RPC fora do catálogo. */
  rpc<T = unknown>(method: string, params?: unknown): Promise<T>;
  /** Eventos de domínio (fora de `state.*`): ex.: `shortcut.fired`. */
  onDomain(kind: string, listener: DomainListener): () => void;
  /** Resolve quando o handshake inicial terminou (sucesso ou falha). */
  ready(): Promise<void>;
  /** Snapshot atual na forma do contrato (casting do JsonValue da store). */
  snapshot(): ShellSnapshot;
  /** Entrada única de eventos: alimenta a store e despacha domínios. O push
   *  do navegador (ADR-0006) e os testes/Mock usam este mesmo caminho. */
  push(event: ShellEvent): void;
  /** Encerra o long-poll pertencente a este handle. */
  close(): void;
}

export interface CreateShellOptions extends ShellClientOptions {
  client?: ShellClient;
  /** No navegador, inicia poll de ressincronização após o hello (default true). */
  autoPoll?: boolean;
}

export function createShell(opts: CreateShellOptions = {}): ShellHandle {
  const client = opts.client ?? new ShellClient(opts);
  const listeners = new Map<string, Set<DomainListener>>();
  let helloPromise: Promise<void> | null = null;
  let syncPromise: Promise<void> | null = null;
  let closed = false;

  // Toda lacuna faz um handshake novo; o hello inicial memoizado não pode ser
  // reutilizado para reidratar depois que o compositor já avançou o seq.
  const synchronize = (): Promise<void> => {
    if (!syncPromise) {
      syncPromise = client
        .hello()
        .then((h) => {
          store.hydrate(h.snapshot, h.seq);
        })
        .catch(() => {})
        .finally(() => {
          syncPromise = null;
        });
    }
    return syncPromise;
  };

  const store = new ShellStore({
    // Lacuna de seq ⇒ novo snapshot obrigatório (SPEC 6.1).
    onGap: () => {
      void synchronize();
    },
  });

  const hello = (): Promise<void> => {
    if (!helloPromise) helloPromise = synchronize();
    return helloPromise;
  };

  const push = (event: ShellEvent): void => {
    store.consume(event);
    if (!event.kind.startsWith("state.")) {
      const set = listeners.get(event.kind);
      if (set) for (const listener of set) listener(event.payload);
    }
  };

  // Push por frame é primário; long-poll fecha lacunas e recupera falhas de
  // transporte (ADR-0006). Em Node puro os testes/Mock chamam push diretamente.
  const win = (globalThis as unknown as { window?: Window }).window;
  if (win) {
    client.installPush(push);
    if (opts.autoPoll ?? true) {
      void hello().then(async () => {
        while (!closed) {
          try {
            await client.pollEvents(push, () => {}, () => closed);
          } catch {
            if (closed) break;
            await new Promise((resolve) => setTimeout(resolve, 25));
            await synchronize();
          }
        }
      });
    }
  }
  void hello();

  return {
    client,
    store,
    rpc: (method, params) => client.rpc(method, params),
    onDomain: (kind, listener) => {
      let set = listeners.get(kind);
      if (!set) {
        set = new Set();
        listeners.set(kind, set);
      }
      set.add(listener);
      return () => {
        set.delete(listener);
      };
    },
    ready: hello,
    snapshot: () => store.getSnapshot().data as unknown as ShellSnapshot,
    push,
    close: () => {
      closed = true;
    },
  };
}

let defaultShell: ShellHandle | null = null;

/** Configura o shell padrão das funções imperativas (e hooks sem contexto). */
export function setDefaultShell(handle: ShellHandle | null): void {
  defaultShell = handle;
}

export function getDefaultShell(): ShellHandle {
  if (!defaultShell) {
    throw new Error(
      "shell padrão não configurado: createShell() + setDefaultShell(), ou <ShellProvider>/<MockDesktop>",
    );
  }
  return defaultShell;
}

/** Status de um domínio do snapshot: ausente ⇒ unavailable (SPEC 7.3). */
export function domainStatus(
  shell: ShellHandle,
  present: (snap: ShellSnapshot) => boolean,
): "loading" | "ready" | "unavailable" {
  const state = shell.store.getSnapshot();
  if (state.status === "loading") return "loading";
  if (state.status === "unavailable") return "unavailable";
  return present(state.data as unknown as ShellSnapshot) ? "ready" : "unavailable";
}

export type { Snapshot, ShellEvent };