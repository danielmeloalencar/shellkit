/**
 * Arquivo de VERIFICAÇÃO do critério 3 do S2 (SPEC 6.2): erro de tipo em
 * chamada da ponte deve ser pego em compilação. `tsc -p tsconfig.bad.json`
 * DEVE falhar (exit != 0) enquanto `npm run typecheck` (core limpo) passa.
 * Este arquivo nunca é emitado nem empacotado.
 */
import { ShellClient, type ShellEvent } from "../index";

const client = new ShellClient();

// ERRO 1: rpc devolve Promise<T>, não number.
const wrong: number = client.rpc("shell.hello");

// ERRO 2: method é string, não number.
client.rpc(42);

// ERRO 3: seq é number, não string.
client.hello().then((hello) => {
  const seq: string = hello.seq;
  void seq;
});

// ERRO 4: campo inexistente no evento tipado.
const ev = {} as ShellEvent;
const nope: number = ev.naoExiste;
void wrong;
void nope;