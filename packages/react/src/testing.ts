/**
 * `@shellkit/react/testing` — `<MockDesktop state={...}>` (SPEC 7.3 / SDK-DX
 * v2 §5): paridade de TODA função/hook do catálogo em navegador comum ou Node.
 * O handle é um `createShell` real com `fetchImpl` injetado: o handshake
 * devolve o state dado; ações respondem `{accepted:true}` e ficam gravadas em
 * `handle.mockCalls`. O mock também vira o shell padrão do core, então as
 * funções imperativas funcionam dentro do MockDesktop sem configuração extra.
 */
import { createElement, useMemo, type ReactNode } from "react";
import {
  createShell,
  setDefaultShell,
  type ShellHandle,
  type ShellSnapshot,
} from "@shellkit/core";
import { ShellContext } from "./provider.ts";

export interface MockCall {
  readonly method: string;
  readonly params: unknown;
}

export type MockShellHandle = ShellHandle & { readonly mockCalls: readonly MockCall[] };

export interface MockDesktopProps {
  state: ShellSnapshot;
  children?: ReactNode;
}

export function MockDesktop({ state, children }: MockDesktopProps) {
  const handle = useMemo(() => {
    const calls: MockCall[] = [];
    const shell = createShell({
      // Mock é dev/teste e não faz tráfego de eventos: paridade vem de push().
      autoPoll: false,
      fetchImpl: (async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        const method = url.includes("/rpc/") ? url.split("/rpc/")[1] : "";
        const params = init?.body ? JSON.parse(String(init.body)) : {};
        calls.push({ method, params });
        const result =
          method === "shell.hello"
            ? { protocol_version: "1.0.0", seq: 1, snapshot: state, token: "mock-token" }
            : { accepted: true };
        return new Response(JSON.stringify({ ok: true, result }), {
          status: 200,
          headers: { "Content-Type": "application/json" },
        });
      }) as typeof fetch,
    });
    const mock = Object.assign(shell, { mockCalls: calls as readonly MockCall[] });
    // Hidrata já no primeiro render ( síncrono ): o hello assíncrono re-hidrata
    // com o mesmo conteúdo depois; sem isto, renderToString veria `loading`.
    mock.store.hydrate(state as unknown as Parameters<typeof mock.store.hydrate>[0], 1);
    setDefaultShell(mock);
    return mock;
  }, [state]);
  return createElement(ShellContext.Provider, { value: handle }, children);
}