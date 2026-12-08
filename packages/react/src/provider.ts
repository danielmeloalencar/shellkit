/**
 * Contexto OPCIONAL do @shellkit/react (SDK-DX v2 §1: lógica é do dev; não se
 * impõe provider único). Sem `<ShellProvider>`, hooks e funções usam o shell
 * padrão do core (`setDefaultShell`). Com provider, o contexto vence — o dev
 * pode ter quantos shells/contextos quiser; as ações dos hooks são vinculadas
 * ao handle do contexto sem alterar o padrão global.
 */
import {
  createContext,
  createElement,
  useContext,
  useEffect,
  useMemo,
  type ReactNode,
} from "react";
import {
  createShell,
  getDefaultShell,
  type CreateShellOptions,
  type ShellHandle,
} from "@shellkit/core";

export const ShellContext = createContext<ShellHandle | null>(null);

/** Contexto se houver; senão o shell padrão do core. */
export function useShell(): ShellHandle {
  return useContext(ShellContext) ?? getDefaultShell();
}

export interface ShellProviderProps extends CreateShellOptions {
  /** Handle pronto (ex.: MockDesktop); senão createShell(opts). */
  shell?: ShellHandle;
  children?: ReactNode;
}

export function ShellProvider({ shell, children, ...opts }: ShellProviderProps) {
  // opts vale na criação; trocar de shell em runtime = trocar a prop `shell`.
  const handle = useMemo(() => shell ?? createShell(opts), [shell]);
  useEffect(
    () => () => {
      // Só fecha o long-poll de handles que este provider criou.
      if (!shell) handle.close();
    },
    [handle, shell],
  );
  return createElement(ShellContext.Provider, { value: handle }, children);
}