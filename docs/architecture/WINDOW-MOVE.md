# Move de janelas, handoff SSD e pacing de configure

Data: 2026-12-09 · Escopo: move interativo no proxy aninhado. Resize e stretching não são implementados aqui.

## Invariante de autoridade

A SPEC 5.2 permanece: o `WindowModel` no Rust contém a geometria lógica
autoritativa. A titlebar React propõe `windows.setGeometry`; o Rust atualiza o
modelo e o `InputRouter`, que continua responsável pelo hit-test. Não existe ADR
de geometria CSS-autoritativa.

Durante o grab, a base visual da janela permanece fixa e um `translate3d(dx,dy,0)`
acompanha o ponteiro. Cada posição também vai ao Rust. No release, o transform só
é removido quando o snapshot com a geometria final chega; assim base e
deslocamento não são somados duas vezes nem há retorno à posição antiga.

Posição não é campo de `xdg_toplevel.configure`. Se somente `x/y` mudam e a
janela não estava maximizada, `apply_web_commands` não chama
`configure_toplevel`. Tamanho e saída de maximização continuam configurando o
cliente.

## Ordem do frame

```text
input/RPC/eventos Wayland
  → modelo + hit-test Rust
  → frame_clock.tick + window.__shellkit.push(state.replace/eventos)
  → pump do Servo (React/pointer events/display list)
  → paint + backend.submit
  → wl_surface.frame callbacks
```

O push ocorre antes do pump. A ordem anterior enfileirava `state.replace` depois
da apresentação e adiava sua aplicação ao pump seguinte.

## Um grab, duas origens

1. **Titlebar do shell:** `pointerdown` inicia o controlador React e captura o
   ponteiro no elemento da janela. `pointermove` escreve apenas o transform e
   emite o RPC; `pointerup/cancel` termina.
2. **Cliente SSD:** `XdgShellHandler::move_request` produz `CompEvent`. O
   shellkitd exige que `PointerHandle::has_grab(serial)` valide o press. Remove o
   `ClickGrab`, envia motion sem foco para dar leave ao cliente, estabelece o
   press correspondente no WebView e publica `windows.moveRequest`. O mesmo
   controlador React assume o grab; motions/releases seguintes são roteados ao
   WebView. O release limpa o estado físico do Smithay com foco vazio e não volta
   ao cliente.

`resize_request` atravessa o mesmo handoff e publica `windows.resizeRequest`.
Nesta tarefa a UI contabiliza `unsupported`, não muda geometria e não estica o
buffer. O release ainda encerra corretamente o grab.

## Pacing preparatório de configure

Cada toplevel admite até três seriais sem ack. O estado pendente mais recente
fica no `server_pending` do Smithay; requests acima do limite incrementam
`coalesced`, sem fila crescente. `ack_configure` retira o serial reconhecido e os
anteriores e drena `send_pending_configure`. Após 500 ms sem ack no limite, o
pacing libera a janela, contabiliza `timeout` e tenta drenar o estado mais novo.

Esse mecanismo é preparação para resize. Não implica casamento
commit↔configure, política de tamanho, stretching ou resize interativo.

## VERIFICADO nas fontes pinadas

- Smithay `57e69728`: assinaturas de `move_request`, `resize_request`,
  `ack_configure`, `Configure::Toplevel`, `send_configure -> Serial`,
  `send_pending_configure -> Option<Serial>`, `PointerHandle::has_grab`,
  `unset_grab`, `motion` e `button` (`docs/API-LEDGER.md`).
- Servo `b58f3fe6`: `Element.setPointerCapture`/`releasePointerCapture`; a
  captura exige um ponteiro ativo. Por isso o handoff estabelece o press no
  WebView antes de chamar o controlador.
- React (Context7, documentação oficial): handlers de pointer events e captura
  no `currentTarget`; refs permitem atualizar o DOM sem state por movimento.

A verificação runtime e os números antes/depois estão em `docs/MOVE/REPORT.md` e
`docs/evidence/MOVE/`; este documento não transforma código inspecionado em
medição.

## NÃO VERIFICADO / fora do escopo

- Ausência de qualquer reflow interno do Servo causado por `transform`. O gate
  mede zero escritas de `left/top/width/height` no caminho de tratamento e
  tamanho estável do canvas; não há marcador de reflow do engine nesta prova.
- Vsync/scanout físico, DRM, múltiplas saídas e latência fim-a-fim de hardware.
  O endpoint medido é `backend.submit` no proxy aninhado.
- Stretching do último buffer, resize interativo e casamento commit↔configure.
- Composição de transforms arbitrários com o opt-in `surface_placements` do S6.
  O move da titlebar usa a geometria lógica não transformada; nenhuma matriz CSS
  é inventada para o hit-test.

## Resultado do spike decisivo (2026-12-10)

`docs/MOVE/REPORT.md` compara A e B com cliente Wayland real. A venceu:
p95 de 5,35 ms (titlebar) e 5,72 ms (handoff), offset 0 px, zero configures e
zero escritas de geometria CSS no caminho A. B (`left/top` + configure por
movimento, a ponte disponível no Servo) teve p95 de 17,45 ms, 41 configures e
82 escritas de geometria CSS, portanto reprovou o gate de 1 frame. A decisão
está no ADR-0016: geometria permanece no Rust; o ADR-0015 (orçamento aberto)
não foi consumido porque nenhum patch novo no Servo foi necessário.

`docs/MOVE/FEASIBILITY.md` registra a consulta R9 que motivou isso: WebRender
0.70.1 tem propriedades dinâmicas, mas o Servo só expõe a de pinch-zoom por
WebView; não existe binding por elemento sem tocar `layout`/`script`. Nenhum
Chromium/cc foi usado.

