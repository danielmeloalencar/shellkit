# P1 — Esqueleto andante: relatório final

Data: 2026-12-09 · Status: **CONCLUÍDO** · Aceite visual: **APROVADO pelo humano**.

## Veredito

O P1 entregou um desktop real em `shell://app/` com React/`@shellkit/react`, um
cliente Wayland real (`foot`) composto dentro de `<WindowSurface>` e integrado
ao estado autoritativo do Rust. Os três bundles exercitados — `shell-ui`,
`examples/minimal` e `examples/from-scratch` — passaram na prova completa contra
o compositor aninhado. Nenhum patch novo foi feito no Servo (ADR-0013) e não
houve contato upstream (ADR-0010).

## Critérios de saída

| Critério (PLAN §7) | Resultado | Evidência |
|---|---|---|
| 1. Cliente xdg real em `<WindowSurface>` | **OK** — `foot`SHM apareceu e respondeu a `ls`+Enter nos três shells; commits `2→6`/`3→7` | `docs/evidence/P1/launcher-click-final.log`; `launcher-*-foot.png` |
| 2. `useWindows`/`useApps` contra o Rust + MockDesktop | **OK** — 84 entries XDG reais no snapshot; clique React em `foot` criou `w1`; RPCs `focus`, `setGeometry`, `maximize`, `minimize`, `raise`, `close` retornaram `ok:true`; `fullscreen`/`launchWith` retornaram `unsupported` | `launcher-click-final.log`; `packages/react/test/react.test.mjs`; `sdk-ci` |
| 3. Emergência embutida + restart real | **OK** — Ctrl+Shift+U abriu o overlay; clique React em `shell.restart` recriou o `WebView`, reidratou e preservou `w1` com canvas registrado | `launcher-*-emergency.png`; `launcher-*-pos-restart.png` |
| 4. Gates | **OK** — fmt, clippy, testes Rust/JS, typecheck, ledger 0 falhas, no-readback estático + runtime com controle negativo | `final-gates-commit.log`/exit; `sdk-ci` |
| 5. Evidência bruta + aceite visual | **OK** — logs, capturas reais (`dev-screenshot`), relatório e aprovação humana | `docs/evidence/P1/`; aprovação registrada na sessão |

## O que mudou

- **`crates/shellkitd/shell-ui/`**: desktop React de integração (lista/busca XDG,
  `useAudio` honesto, `<WindowSurface>`, overlay de emergência), bundle IIFE em
  `dist/shell.js` servido por `shell://app/`.
- **`crates/shellkitd/src/main.rs`**: prova scriptada strict, RPC tokenizada pela
  própria página (`shell.hello` + `x-shellkit-token`), leitura tipada de `JSValue`
  (o Servo devolve `Boolean(true)`, não o texto `true`), captura do FBO composto
  sob `dev-screenshot`, welcome embutido e navegação restrita a `shell://`.
- **Vite/library mode**: `process.env.NODE_ENV` não é substituído
  automaticamente em library mode; `define` foi aplicado nos três bundles e um
  gate passou a rejeitar o vazamento da API do Node no WebView. Fonte: Context7
  `/vitejs/vite` 6.4.x, registrada no API-LEDGER e em `docs/TOOLS.md`.
- **`@shellkit/react`**: `selWindows` passou a usar um objeto congelado estável
  antes do handshake. Um `{}` novo por leitura fazia `useSyncExternalStore`
  repetir o render e estourar com React #185 no `minimal` interativo. Teste de
  regressão adicionado em `packages/react/test/react.test.mjs`.
- **`freedesktop-desktop-entry@0.8.4`**: varredura XDG real, `argv` do `.desktop`
  sem shell, `WAYLAND_DISPLAY` do socket do shellkitd e `Child` retido no loop
  principal. Apps ocultos/sem `Exec` filtrados; precedência do primeiro ID.

## Execução dos examples no compositor aninhado

Do root do repositório, com os bundles já gerados:

```bash
npm --prefix examples/minimal run build
SHELLKIT_SOCKET=shellkit-minimal LIBGL_ALWAYS_SOFTWARE=1 \
  target/debug/shellkitd nested --desktop examples/minimal/dist
```

```bash
npm --prefix examples/from-scratch run build
SHELLKIT_SOCKET=shellkit-fromscratch LIBGL_ALWAYS_SOFTWARE=1 \
  target/debug/shellkitd nested --desktop examples/from-scratch/dist
```

O desktop de integração usado nas provas:

```bash
npm --prefix crates/shellkitd/shell-ui run build
SHELLKIT_SOCKET=shellkit-react LIBGL_ALWAYS_SOFTWARE=1 \
  target/debug/shellkitd nested --desktop crates/shellkitd/shell-ui/dist
```

Sem `--desktop`, o binário mostra somente o welcome offline embutido, sem RPC
nem token, com os dois comandos acima na própria página
(`docs/evidence/P1/welcome.png`).

## Evidência principal

- `docs/evidence/P1/launcher-click-final.log` — três provas com exit 0 e `PROVA CONCLUÍDA`.
- `docs/evidence/P1/launcher-{shell-ui,minimal,from-scratch}-foot.png` — `foot` com texto digitado, launcher/grade fechados.
- `docs/evidence/P1/launcher-*-emergency.png` e `launcher-*-pos-restart.png` — overlay e cliente preservado.
- `docs/evidence/P1/welcome.png` e `welcome-capture.log` — welcome sem desktop, com navegação externa negada.
- `docs/evidence/P1/minimal-interactive-regression.log` — sessão interativa de 12 s sem `console Error` após a correção do React #185.
- `docs/evidence/P1/final-gates-commit.log` — gates finais sobre a árvore commitada.
- `docs/evidence/P1/no-readback-runtime-{trace,selftest}.log` — zero leituras no trace e duas no controle negativo.
- `docs/evidence/P1/ledger-final.log` — 256 ok / 115 avisos / **0 falhas**.
- `docs/evidence/P1/github-run-final.json` — GitHub Actions `js-sdk.yml`
  `success` no SHA `371d69d070c2f65f99556942c14c6497bb5188f9`, run
  [48233406618](https://github.com/danielmeloalencar/shellkit/actions/runs/48233406618).

## Fora do escopo / pendências para M4+

- `shellkitd session` ainda é recusado: DRM, udev, libinput e libseat são M4.
- Serviços M5 (áudio, rede, brilho etc.) permanecem `unavailable` com
  `supported:false`, sem exceção lançada.
- `apps.launchWith`, `pin`, `unpin` e `windows.fullscreen` devolvem `unsupported`;
  `recent`, `running`, `pinned` permanecem vazios até M5/M7.
- Gate de memória da SPEC 6.4 em RELEASE (push primário, carga realista) continua
  como medição própria conforme ADR-0011; não bloqueia o esqueleto.
- Nenhuma evidência de sessão real ou DRM foi produzida no P1.
