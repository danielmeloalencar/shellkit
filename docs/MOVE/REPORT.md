# Spike decisivo de move/resize — relatório

Data: 2026-12-10 (UTC) · Veredito: **GO para A; NO-GO para B como implementado neste Servo** · Decisão: manter Rust autoritativo (ADR-0016).

## Pergunta e condições

Comparar, com o mesmo binário, bundle, resolução e cliente Wayland real:

- **A (Rust-autoritativo):** titlebar React com `translate3d`, push antes do pump, sem configure para `x/y` puro.
- **B (CSS/layout-autoritativo no Servo):** `left/top` por pointermove e configure por movimento — a ponte caixa→configure disponível no Servo pinado (`docs/MOVE/FEASIBILITY.md`).

Nenhum Chromium foi usado. O cliente `move-client` emite `xdg_toplevel.move/resize` com o serial real do press, e também pode reter commits para a prova de stretch.

## Números (40 amostras por modo, cliente real)

| Modo | p50 | p95 | offset p95 / máx | escritas de layout CSS | transform writes | configures a mais | handoffs |
|---|---:|---:|---:|---:|---:|---:|---:|
| B — `left/top` + configure (controle) | 15,85 ms | **17,45 ms** | 0,00 / 0,00 px | 82 | 0 | 41 | 0 |
| A — titlebar `translate3d` | 4,94 ms | **5,35 ms** | 0,00 / 0,00 px | 0 | 41 | 0 | 0 |
| A — handoff SSD (`xdg_toplevel.move`) | 4,87 ms | **5,72 ms** | 0,00 / 0,00 px | 0 | 42 | 0 | 1 |
| Resize — stretch antes do commit | — | — | caixa 480×340 sem novo buffer | — | — | 1 | 1 |

Gate: offset ≈ 0 px e p95 ≤ 16,67 ms (1 frame a 60 Hz no proxy). O intervalo termina em `backend.submit`; a leitura de `getBoundingClientRect` é posterior e não entra no tempo.

A não passou de 6 ms; B passou de 17 ms. A diferença não é margem de ruído: B executa 82 escritas de geometria CSS e 41 configures durante o mesmo drag; A executa zero de cada. A decisão não foi por custo de patch (ADR-0015 abriu o orçamento), mas por fluidez medida.

## Handoff SSD

`move-client` imprime `BUTTON serial=4`, `MOVE_REQUEST serial=4` e `LEAVE`; o compositor valida `has_grab`, remove o grab, envia leave sem release e publica o pedido ao WebView. O mesmo controlador React assume. Os 40 movimentos seguintes chegam ao WebView, com `handoffs=1` e nenhum configure de move. O resize usa o mesmo caminho; a UI não aplica tamanho ao cliente nesse pedido.

## Resize com stretch

Com `SHELLKIT_HOLD_COMMIT=1`, o cliente acka os configures mas não envia buffers novos (`HOLD_COMMIT serial=2`, `serial=3` no log). Após `windows.setGeometry` para 480×340:

- canvas passa a `width=480`, `height=340`;
- `commits` permanece 0→0;
- configure enviado (2→3) e acked;
- capturas `resize-before.png` e `resize-stretched.png` mostram a caixa maior antes de qualquer redraw do cliente.

O último frame é reamostrado na nova caixa pelo caminho de imagem externa do canvas (`ExternalImageProvider::registered`/`lock`). Não há stretching explícito no compositor nem `resizing` no engine — é o comportamento que o Servo pinado permite.

## Evidência bruta

- `docs/evidence/MOVE/control.json`, `transform.json`, `handoff.json`, `resize.json` — métricas e contadores.
- `docs/evidence/MOVE/*-exit.txt` e `*-.log` — saída do compositor **e** do cliente real.
- `docs/evidence/MOVE/frames/transform-01..08.png` — sequência do drag.
- `docs/evidence/MOVE/frames/resize-before.png` e `resize-stretched.png`.
- `docs/evidence/MOVE/no-readback*.log` — estático + runtime com controle negativo.
- `docs/evidence/MOVE/{fmt-gate,clippy,cargo-test,api-check,sdk-ci,example-*}-*.txt/.log`.
- `docs/evidence/MOVE/build-*.log` — builds com e sem `dev-screenshot`.

Runs scriptadas ignoram motion/button do host (`SHELLKIT_IGNORE_HOST_POINTER=1`), para que o operador possa usar o mouse sem contaminar a medição. A primeira tentativa sem esse isolamento foi contaminada por input humano e **não** é usada.

## VERIFICADO

- Titlebar medida pela própria página e entregue ao `InputRouter` (`windows.setTitlebarHeight`); o press inicial não vai ao cliente.
- A ordem push→pump e o `translate3d` entregam offset 0 e p95 ≤ 1 frame no proxy aninhado.
- Mudança só de `x/y` não emite configure; resize emite e é paced (3 seriais, ack/coalescência/timeout).
- Handoff `move/resize` com serial real, leave sem release e mesmo controlador.
- Stretch visual da caixa antes de novo commit do cliente, com cliente real retendo commits.
- Gates: fmt, clippy escopo, testes Rust, ledger 267 ok/0 falhas, no-readback estático+runtime, sdk-ci e os dois examples, todos exit 0.

## Porte para os examples compartilhados

O controlador foi movido para `packages/react/src/window-drag.ts` e ligado ao
componente opcional `WindowFrame` e ao hook público `useMoveDrag`. Assim o
`examples/minimal` (`WindowWithFrame`) e o `examples/from-scratch` (`MyFrame`)
usam o mesmo drag do `shell-ui`, sem duplicar a lógica.

Prova automatizada com `foot` real e input do host isolado: 12 amostras em cada
example, offset máximo **0,00 px**, geometria final 196×160/400×280 e nenhum
configure de move. Evidência em `docs/evidence/MOVE/minimal.json`,
`from-scratch.json`, `minimal.log` e `from-scratch.log`.

## NÃO VERIFICADO / fora do escopo

- Reflow interno do Servo: não há marcador runtime; o que é medido é zero escrita de geometria CSS no caminho A e escrita/custo no caminho B.
- Compositor-thread do Chromium/cc: fora de escopo por decisão do dono; o Servo não tem binding por elemento equivalente (`docs/MOVE/FEASIBILITY.md`).
- Scanout/vblank físico e multi-saída: números são do proxy winit; M4 precisa revalidar com DRM.
- Stretching 100% fiel do conteúdo do cliente: as capturas mostram a caixa maior antes do commit, mas o conteúdo usado é simples; não provamos artefatos em buffers complexos.
- Tiling, bordas de resize e Meta+drag do manganese: não implementados.

## Conclusão

O modelo A entrega o alvo com folga e sem perturbar o cliente. O modelo B, tal como o Servo pinado permite (CSS layout + configure), não atende ao gate de 1 frame sob a mesma carga. Mantemos a geometria autoritativa no Rust; a autoridade CSS só mudaria com um patch por elemento no Servo e nova medição, o que não é necessário para entregar o feel pedido.
