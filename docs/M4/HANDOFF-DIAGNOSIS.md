# M4 — Diagnóstico do handoff de move (titlebar do cliente)

Data: 2026-12-11 (UTC) · Sessão 23e · Evidência: `docs/evidence/M4/tty-20261211-220103.log`
e `.metrics.json` (gnome-disks, 60 s, binário `b2ee07e1…33d8`).

## Sintoma (dado bruto)

| métrica | saída 0 | saída 1 |
|---|---:|---:|
| `drag_offset_px` p50 | 206,5 px | 1685,4 px |
| `drag_offset_px` p95 | 765,0 px | 2486,9 px |
| amostras de drag | 19.997 | 3.361 |
| `windows.setGeometry` durante o grab | 704 (antes do release) | — |

Log: 1 `handoff-aceito` (linha 1727, `point=(315.23,115.13)`) e 1
`grab-interativo-release` (linha 11451, `x=2519.78`). O offset esperado no
release era `2519.78 - (315.23 - 39.77) ≈ 2244 px`, mas a última geometria
antes do release era `rect=(443.77,264.87,480,320)` — **~1800 px de divergência**.
O JS recebeu 704 `pointermove` (a janela andou), mas parou de seguir o ponteiro
antes do release. É exatamente "mover rápido trava / às vezes a janela não sai
do lugar".

## Como o domicile resolve (referência pinada)

1. **Compositor valida o press e o entrega ao shell** — `xdg_shell.rs:302-306`
   (`move_request` → `hand_the_press_to_the_shell` → `WindowRequest::Move`).
   `hand_the_press_to_the_shell` (`xdg_shell.rs:482-508`) exige three coisas:
   `pointer.has_grab(serial)`, o `grab_start_data().focus` pertence ao mesmo
   cliente do surface e `held_buttons` não está vazio. Depois cleara
   `app`/`surface`/`held_buttons`, faz `unset_grab`, e envia um **leave** (motion
   com o mesmo `current_location()` + frame) ao cliente — sem release.
2. **O press continua vivo na página** — `docs/WRITING-A-SHELL.md:600-608`:
   "the button is still down, so the drag is the shell's to run from the page's
   own `pointerdown`: take pointer capture on an element of the shell's, and
   follow the moves until the release." A shell captura o `pointerdown` real
   (`followPresses`, `handed-drag.ts:33-49`, fase capture) e o repassa ao grab
   com o `pointerId` **real** (`useHandedPress.ts:10`, `useWindows.ts:249-274`).
3. **O grab usa `setPointerCapture(pointerId)` e escuta `pointermove` em
   `window`** — `useFloatDrag.ts:120-126` e `:165-206`. Capture garante que os
   moves continuem chegando mesmo quando o ponteiro sai do elemento; o listener
   global é a segunda rede. `onMove` é chamado a **cada** pointermove.

## Onde divergimos (causa raiz)

1. **`pointerId` errado — o bug decisivo.** `main.rs:1197-1201` publica
   `windows.moveRequest` com `"pointerId": 1`. No Servo pinado, mouse tem
   `PointerId::Mouse as i32 == 0` (`pointerevent.rs:35-38`: `NonPointerDevice =
   -1, Mouse` ⇒ `Mouse = 0`, verificado compilando o enum com rustc;
   `mouseevent.rs:320-370` passa `PointerId::Mouse` em todo pointerevent de
   mouse). `element.rs:4677-4716` `SetPointerCapture` **retorna `Ok(())` sem
   capturar** quando `is_active_pointer(id)` é falso (`document_event_handler.rs:2758-2769`:
   mouse só está ativo com botão pressionado). Nosso `window-drag.ts:145` chama
   `setPointerCapture(1)` — ID inexistente — e o `catch` nem dispara. Resultado:
   **nenhuma captura**. O drag só funciona enquanto o ponteiro está dentro do
   frame da janela; ao sair dele (fácil quando se move rápido e a geometria
   vem em saltos de ~16 ms), os `pointermove` param de chegar ao frame: a janela
   congela e o offset de amostragem explode. É o sintoma relatado.
2. **Âncora do press trocada pela posição atual.** `begin_interactive_request`
   usa `self.last_pointer` (`main.rs:1170`). Esse valor é atualizado por **todo**
   `HostInput::Motion` (`main.rs:819-821`) e pode ter avançado entre o press e o
   processamento do `move_request`. O Smithay guarda a posição **do click** em
   `GrabStartData::location` (`input/pointer/grab.rs:178`, global space;
   `grab_start_data()` em `input/pointer/mod.rs:217-220`). O domicile ancora o
   visual no press real da página; nós ancoramos numa posição possivelmente
   futura — daí o salto inicial e parte do offset.
3. **Validação mais fraca.** Validamos só `has_grab(serial)` e
   `interactive_grab.is_none()` (`main.rs:1156-1160`); não conferimos se o botão
   ainda está pressionado nem se o grab pertence ao mesmo cliente. O domicile
   exige as três condições, para descartar move request tardio após release.
4. **Listener só no elemento.** `window-drag.ts:213` usa `onPointerMove` do
   frame; o domicile usa `window.addEventListener("pointermove", …)`. Sem
   captura, isso é fatal; com captura correta, é redundância útil.

## Correção proposta (produção, não específica desta máquina)

- `main.rs`: antes de `unset_grab`, ler `grab_start_data()`; exigir
  `has_grab(serial)` + `focus.id().same_client_as(&surface.id())` +
  `current_pressed().contains(&0x110)`. Usar `start_data.location` como
  `point` para (a) o press sintetizado no WebView, (b) o `x/y` do
  `windows.moveRequest` e (c) `pointer_offset_*` do grab. `last_pointer`
  continua apenas para o `leave`motion e para o cursor.
- `main.rs`: publicar `"pointerId": 0` (ID real do mouse no Servo pinado, com
  entrada no API-LEDGER) no payload de `windows.moveRequest` / `resizeRequest`.
- `window-drag.ts`: manter `begin(event.pointerId …)` (já usa o payload) e,
  durante o grab, registrar `pointermove`/`pointerup` em `window` (padrão
  `follow` do domicile), removendo-os no release. `setPointerCapture` passa a
  funcionar com o ID correto.
- Nenhuma mudança de geometria autoritativa (ADR-0016), nenhum patch novo no
  Servo (ADR-0013), nenhuma métrica maquiada (SPEC 6.3).

## Patch aplicado (decisão humana 2026-12-11, sessão 23e)

- `crates/shellkitd/src/main.rs`: constante `SERVO_MOUSE_POINTER_ID = 0`;
  `Shell::pressed_buttons` rastreado em `HostInput::Button`; handoff valida
  `has_grab(serial)` + `focus.id().same_client_as(&surface.id())` + press vivo,
  ancora o press/payload/offset em `GrabStartData::location` (o leave ao cliente
  segue em `last_pointer`) e publica `pointerId: 0` em move/resize request.
- `packages/react/src/window-drag.ts`: `pointerId ?? 0` no handoff e listeners
  de `pointermove`/`pointerup`/`pointercancel` em `window` durante o grab,
  removidos no release/desmontagem.
- Gates locais: `cargo fmt -p shellkitd -- --check`, clippy `-D warnings`,
  32 testes, `npm --prefix packages/react run typecheck`, api-check 308 ok/0
  falhas, no-readback estático. Binário:
  `542cba85805789a5b62263ace2f0daf5f819a91e023880dffb079d1a92fd6288`.
  Logs em `docs/evidence/M4/handoff-*.log`. **Reteste físico pendente.**

## Rodada 2 — o pointerId estava certo, o atraso era do RPC

Run `tty-20261211-222601` (binário `542cba85…`, 60 s): 4 `handoff-aceito`,
0 `handoff-rejeitado`, `pointerId=0` confirmado no log — a captura foi
restaurada. Mesmo assim `drag_offset_px` p95 **1198/2646 px**
(p50 216/294; 18.787+4.209 amostras). O log mostra a causa:

- ~313 amostras de motion/s, mas só **753 `windows.setGeometry` em 60 s**
  (~12/s) — a geometria autoritativa do Rust só mudava quando chegava o RPC
  da web. Entre RPCs o ponteiro andava centenas de px e o sampling media esse
  atraso (p50 ≈ 216 px).
- Em 2 dos 4 releases não houve `setGeometry` final: a web tinha perdido o
  drag (capture/move) enquanto o Rust ainda achava que o grab estava ativo.
  Resultado: a janela parava de seguir quando o cursor saía da titlebar —
  exatamente o sintoma relatado.

### Correção 2 (autoridade do Rust no move interativo, ADR-0016)

- `main.rs`: em cada `HostInput::Motion` com grab `Move`, o Rust aplica
  `windows.setGeometry` no modelo (`x = output.x - pointer_offset_x`,
  `y = output.y - pointer_offset_y`), atualiza o roteador e marca dirty para o
  snapshot — sem esperar a web. RPC `windows.setGeometry` da web para a janela
  em grab é ignorado (evita regressão com valor atrasado). No release, o Rust
  publica `windows.moveEnded {id}` e libera o grab.
- `window-drag.ts`: handoff vira modo `handoff` — sem transform local e sem
  RPC; a moldura segue o snapshot (`g.x/g.y`). Evento `windows.moveEnded`
  limpa o estado do drag na web mesmo se ela perdeu o pointermove.
- Gates: fmt, clippy `-D warnings`, 32 testes, tsc, api-check 308/0,
  no-readback estático. Binário
  `42a7c8980727a75bba961142495883724e689b61b041aba976a21bc5d7094293`.
  **Reteste físico pendente.**

## Rodada 3 — a métrica zerou, mas a UI real ainda executava outro código

Runs físicas `tty-20261211-223337` e `tty-20261211-223731`, ambas com o
binário `42a7c898…4293`: o usuário manteve o sintoma, mas `drag_offset_px`
ficou p50/p95/p99 = **0 px** nas duas saídas. Isso não provou apresentação
correta: após a correção 2, essa métrica compara o ponteiro ao **modelo Rust**,
que o próprio motion acabou de atualizar. Ela não observa a posição no DOM nem
a display list apresentada. Na run `223731`: 2 handoffs, 0 rejeições, 2
releases e 2 `windows.setGeometry` tardios — incompatíveis com o novo contrato
snapshot-only.

A prova nested `bash tools/evidence/move-proof.sh handoff` expôs a causa no
artefato real. Apesar de `packages/react/src/window-drag.ts` já ter o modo
`handoff`, a execução produziu `domStats.last.mode="transform"`,
`transformWrites=42`, `rpcSent=42` e RPCs depois do release. Havia duas falhas
de entrega/implementação:

1. `crates/shellkitd/shell-ui/src/App.jsx` (`ClientWindow`) tem uma segunda
   implementação de drag, paralela ao hook compartilhado, e continuava sempre
   em `transform`/`control`. A prova nested usa esse desktop por padrão.
2. `tools/test-tty.sh minimal session` usa `examples/minimal/dist`; esse
   bundle e os demais ainda tinham timestamp de 10 de dezembro. Typecheck do
   pacote e build do Rust não rebuildam os bundles JavaScript. Assim, o teste
   físico tinha o Rust novo, mas o JS compartilhado antigo. O Rust ignorava o
   RPC durante o grab e o JS antigo continuava dependendo de transform/RPC,
   inclusive escrevendo uma posição atrasada no release.

### Comparação completa com o domicile

- `xdg_shell.rs:482-513` valida o press, limpa o foco do cliente, remove o grab
  do Smithay sem sintetizar release e emite leave; o press continua na página.
- `handed-drag.ts:33-56` guarda o press real em capture; `Stage` o entrega uma
  vez ao `FloatGrab`; `useHandedPress.ts:18-23` o aplica em layout effect.
- `useFloatDrag.ts:120-150` usa o pointerId real e capture no elemento;
  `follow-press.ts:24-54` escuta `window`, termina também em
  `lostpointercapture` ou no primeiro move sem botão.
- Cada move chama `onMove`; `Desktop.tsx:1358-1362` despacha `WindowMoved`;
  `window-state.ts:2797-2828` atualiza o float e `float.ts:234-238` aplica a
  nova posição. `FloatGrab.tsx:83` e `window-styles.ts:37-44` desenham essa
  mesma posição com `placedAt`. Titlebar e handoff usam o mesmo hook: não há
  uma implementação paralela na aplicação.

### Correção 3 — corrigir a UI que executa e o artefato entregue

- `shell-ui/src/App.jsx`: handoff agora é snapshot-only, com a mesma rede dupla
  de listeners/capture, sem transform nem RPC; `windows.moveEnded` limpa o
  estado mesmo com pointerup perdido. Os modos A/B da titlebar continuam.
- `main.rs` (`run_move_proof`): o modo handoff agora **reprova** qualquer
  transform/RPC e exige `last.mode="handoff"`. A prova já lia
  `getBoundingClientRect()` a cada amostra e exigia nova display list antes do
  submit; portanto o gate verde cobre modelo→DOM→paint, não só o modelo.
- Bundles reconstruídos: shell-ui, minimal e from-scratch.
- `test-tty.sh`: exige e loga o SHA-256 de `desktop/shell.js`, além do binário;
  o hash Rust sozinho não identifica a UI carregada.
- Gate red/green bruto: `handoff3-regression-gate-20261211.log` — ANTES
  `transform`, 42 transforms/RPCs; DEPOIS `handoff`, 0 transforms/layouts/RPCs,
  40 amostras, offset p95/máx 0 px, p95 12,794 ms. Sem `setGeometry` pós-release.
- Regressões: control, transform, minimal (com `SHELLKIT_DESKTOP` correto) e
  resize passaram; SDK CI, Clippy `-D warnings`, 32 testes, api-check 308/0 e
  no-readback estático passaram. Runtime no-readback: **NÃO EXECUTADO**.
- Binário `79c41f926637284656195fd5ba94d6b6f871e478d690f0a2ba82628ba84b261a`;
  minimal `shell.js` `4175fca286b4e7c06ffac86c2af644f7294e3ead119618cda8dcc2eba6ba39c8`.
  **Aceite físico em DRM/KMS pendente; M4 NÃO GO.**

## Aceite físico — handoff GTK/CSD RESOLVIDO

O dono executou `./tools/test-tty-quick.sh` na run
`tty-20261211-231814` e declarou: **"Agora sim, está resolvido. Ja testei o
./tools/test-tty-quick.sh"**. O log confirma o commit `64fa1e1`, o binário
`79c41f92…261a` e o desktop `4175fca2…39c8` entregues na correção 3.

Foram 4 handoffs `Move` aceitos, 0 rejeitados e 4 releases; uma verificação dos
intervalos entre cada handoff e seu release encontrou **0 RPCs
`windows.setGeometry` durante os grabs**. `drag_offset_px` ficou p50/p95/p99 =
0 px nas duas saídas (8.597 + 4.444 amostras) e input→present p95 foi
22,264/27,727 ms, dentro do gate de 50 ms.

O aceite visual do dono fecha o defeito da janela parar de acompanhar o cursor;
a métrica de offset sozinha não seria suficiente. Registro:
`docs/evidence/M4/handoff-physical-acceptance-20261211.txt`.

**M4 NÃO GO:** a mesma run teve commit→present p95 33,798/36,026 ms, acima do
gate ADR-0017 de 33,4 ms, além de `seq=0`, exit 8/drop-master e no-readback
runtime não executado.

## Fontes consultadas (R9)

| arquivo | linhas | uso |
|---|---|---|
| `referecias/domicile/platform/core/compositor/src/xdg_shell.rs` | 302-306, 470-508 | validação do press + handoff |
| `referecias/domicile/docs/WRITING-A-SHELL.md` | 600-608 | press vivo na página, capture, release |
| `referecias/domicile/shells/manganese/window-management/src/handed-drag.ts` | 33-49 | `followPresses` (fase capture) |
| `referecias/domicile/shells/manganese/window-management/src/useHandedPress.ts` | 10-… | replay do press real no grab |
| `referecias/domicile/shells/manganese/window-management/src/floating/useFloatDrag.ts` | 120-126, 165-206 | `setPointerCapture(realId)` + listener global |
| `referecias/servo/components/script/dom/event/pointerevent.rs` | 35-38 | `PointerId::Mouse as i32 == 0` |
| `referecias/servo/components/script/dom/event/mouseevent.rs` | 320-370 | mouse → pointerevent com `PointerId::Mouse` |
| `referecias/servo/components/script/dom/element/element.rs` | 4677-4716 | `setPointerCapture` silencioso se ponteiro inativo |
| `referecias/servo/components/script/dom/document/document_event_handler.rs` | 2758-2769 | mouse ativo ⇔ botão pressionado |
| `referecias/smithay/src/input/pointer/grab.rs` | 178-… | `GrabStartData::location` (click, global space) |
| `referecias/smithay/src/input/pointer/mod.rs` | 217-220, 444-446, 572-576 | `grab_start_data`, `current_location`, `current_pressed` |
| `wayland-backend-0.3.17/src/server_api.rs` | 173 | `ObjectId::same_client_as` |
| `crates/shellkitd/src/main.rs` | 819-847, 855-883, 1147-1220 | nosso handoff, amostragem e release |
| `packages/react/src/window-drag.ts` | 127-175, 209-215 | nosso drag e capture com ID 1 |
