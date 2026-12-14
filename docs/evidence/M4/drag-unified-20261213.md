# M4 — uma única implementação de drag e bundles reproduzíveis

Data: 2026-12-13 · Status: **IMPLEMENTADO E VERDE EM NESTED**.

## Mudanças

- `crates/shellkitd/shell-ui/src/App.jsx` não tem mais `moveControllers`,
  `beginMove`, `moveTo`, `endMove` ou uma segunda máquina de estados.
  `ClientWindow` usa exclusivamente `useMoveDrag` de `@shellkit/react`.
- O hook compartilhado mantém `window.__shellkitMoveStats`, necessário ao gate
  de primeiro frame: sequência/modo, handoffs, transform/layout writes, RPCs,
  captura/titlebar/erros e resize não suportado.
- A flag de controle foi corrigida para o contrato já usado pelo harness:
  `window.__shellkitMoveControl` (antes o hook lia o nome sem underscores).
- `tools/evidence/move-proof.sh` e `tools/test-tty.sh` rebuildam shell-ui,
  minimal e from-scratch antes de cada teste. O hash do bundle carregado é
  registrado pelo launcher TTY.
- `move-client` usa `std::env::temp_dir()` para o SHM; não depende mais de um
  `/tmp/opencode` que a execução root deixou inacessível ao usuário.

## Falhas intermediárias preservadas

1. Primeiro `handoff`: o cliente não criou toplevel porque o SHM antigo estava
   em `/tmp/opencode` root-owned. Corrigido o caminho; não houve mudança de
   permissões do sistema nem teste apresentado como verde antes da correção.
2. Primeiro `control`: falhou porque o hook lia `shellkitMoveControl`, enquanto
   harness/UI usam `__shellkitMoveControl`. As estatísticas mostraram
   `mode=transform` e `layoutWrites=0`. Corrigido o nome e repetido o teste.

## Resultados finais

Todos os modos usam o mesmo hook e um cliente Wayland real:

| Modo | Amostras | p95 | Offset p95/máx | Resultado |
|---|---:|---:|---:|---|
| handoff | 40 | 12,107 ms | 0 / 0 px | PASSA |
| transform | 40 | 13,063 ms | 0 / 0 px | PASSA |
| control | 40 | 18,283 ms | 0 / 0 px | PASSA (caminho legado) |
| resize | — | — | — | PASSA: stretch antes de commit, `resizeUnsupported=1` |
| minimal | 12 | — | 0 / 0 px | PASSA, sem novo configure |

Handoff também confirmou `handoffs=1`, `last.mode=handoff`,
`transformWrites=0` e `rpcSent=0`. Control confirmou o caminho legado depois da
correção da flag. O p95 de control não é o gate de transform e não foi misturado
com os resultados de transform.

`bash tools/evidence/sdk-ci.sh` terminou exit 0 após a última alteração do hook.
Logs: `drag-sdk-ci-20261213.log`, `drag-build-20261213.log`,
`drag-move-client-build-20261213.log` e `drag-unified-{handoff,transform,control,resize,minimal}-20261213.log`.
JSONs brutos: `docs/evidence/MOVE/{handoff,transform,control,resize,minimal}.json`.

## Limite

Estes resultados são nested, não uma nova medição DRM de commit→present. O
aceite físico de drag/maximize continua na validação NVIDIA única.
