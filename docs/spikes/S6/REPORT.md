# S6 — Input e foco de produção (SPEC 5.2/7.2, gate 6.3; ROADMAP M3)

Data: 2026-12-08 · Build: **release**, 60 Hz nominal · Veredito: **GO** (todos os critérios)

## Escopo e regra de hit-test

S6 fecha o roteamento de teclado/ponteiro entre o `WebView` do shell e clientes
Wayland reais, com **hit-test pela geometria lógica autoritativa do Rust**
(`crates/shellkit-web/src/input_router.rs`). Regra auto-imposta e fiscalizada:

- Transforms visuais **não** afetam o hit-test por padrão.
- Único opt-in: canal `surface_placements` com `visualOnly:false`, carimbado por
  frame. A página calcula `DOMMatrix.inverse()` (Web Platform) e o Rust **apenas
  aplica** o mapa `output_to_local` recebido — nenhuma inversão manual/hardcoded
  de matriz CSS (a inversão manual do demo G3 não foi reutilizada).
- **Sem novos patches no Servo** (ADR-0013): a série permanece em 590/600 linhas.

A correção de latência commit→present é **local ao harness** (espera o WebRender
pintar a imagem recém-publicada antes do present, com o frame clock dirigindo a
geração do frame dentro da espera). Nenhum patch novo no Servo foi necessário.

## Evidência de produção (run12)

Comando (binário release com `dev-screenshot` para a captura real):

```sh
CARGO_TARGET_DIR=/home/daniel/shellkit/.target \
  cargo build --release -j 2 -p shellkit-web --features dev-screenshot \
  --example s6-harness --example s6-input-client
S6_PHASES=coordinates,optin,keyboard,foot,metrics \
  .target/release/examples/s6-harness
```

Log bruto: `docs/evidence/S6/run12.txt` (`EXIT=0` em `run12-exit.txt`).
Cliente sintético de coordenadas: `s6-input-client --latency` (timestamps
`commit_us` por commit). Cliente real: `foot` (SHM). Captura real: `foot.png`.

### Veredito por critério

| Critério (SPEC) | Alvo | Medido (run12) | Veredito |
|---|---|---|---|
| Hit-test geometria lógica, erro nos cantos/centro (5.2/5.3) | ≤ 1 px | `geometria-padrão max_erro=0.00px` (5 pontos, transform CSS ativo sem opt-in) | **GO** |
| `visualOnly:true` não altera input | erro 0 / ignorado | `visualOnly=true erro=0.00px`; `visualIgnored=1` | **GO** |
| Opt-in transformado (`visualOnly:false`) | ≤ 1 px | `opt-in transform max_erro=0.00px` (5 pontos); `accepted=5` | **GO** |
| Contrato de frame do placement | não retroativo/futuro; expira | `stale=0 future=0 invalid=0`; aceito em `[current-2, current]` | **GO** |
| Latência do canal `surface_placements` | medida | `rpc_apply_us≈19,3–19,6 ms` (~1,16 frame a 60 Hz) | **GO** (medida) |
| Foco por `windows.focus`; teclado ao focado | funciona | `webview-keys antes="\|" depois="s6\|s6"`; cliente sintético recebeu teclado Wayland | **GO** |
| Acorde desconhecido passa ao foco | não bloqueia | Q sem modificadores entregue ao foco; Rust não espera JS | **GO** |
| Atalhos por tabela no Rust; emergência fixa | tabela compilada | `atalho-configurado ações=[Workspace(2)]`; `atalho-emergência ações=[…, RestartShell]` (Ctrl+Shift+E fixo, não sobrescrevível) | **GO** |
| Cursor via `notify_cursor_changed` | cursor correto | `webview-cursor=Text` | **GO** |
| Grab implícito com botão pressionado | arrasto não se perde | teste `grab_implicito_preserva_cliente_ate_soltar` + arrasto no foot fora da janela | **GO** |
| Cliente real `foot` composto e respondendo | digitar/clicar funciona | `foot-commits=3->26`; `foot-texto bright_pixels=380 span=136` (`shellkit-input-ok` na captura) | **GO** |
| p95 input→pixel (6.3) | ≤ 50 ms | **p50=4.40 / p95=12.14 / p99=16.56 ms** (n=525) | **GO** |
| p95 commit→present (6.3) | ≤ 1 frame (16,67 ms) | **p50=3.40 / p95=11.12 / p99=15.52 ms** (n=525) | **GO** |
| Perdas / coalescência | registrar | `enviados=525 recebidos=525 perdidos=0 coalescidos=0` | **GO** |
| Soak curto memória/fds | estável | `fds=66->66`; RSS 248536→253524 kB (+~5 MB na janela, platô); 9 amostras sem queda de fds | **GO** |
| Amostras invertidas (fronteira warmup) | não contaminar | `amostras-invertidas-descartadas=0` na run12 (warmup drenado antes da fronteira) | **GO** |

Resumo final: `frames=935 max_erro_px=0.00 placements=5 ações-globais=[Workspace(2), RestartShell]`.

### Latência: causa raiz e correção local

Diagnóstico (runs 8/10): commits importados no início de um frame eram amostrados
pelo WebRender só no frame seguinte, porque o harness apresentava a textura FBO
antes de o `paint()` consumir a nova imagem externa. O `unlock` da imagem externa
ocorre **dentro** do `paint()` (`Painter::render` → `Renderer::render`,
`third_party/servo/components/paint/painter.rs:438-477`), logo `unlock(seq)` ⇒ a
textura já contém o commit.

Correção (somente harness, `s6-harness.rs`): após publicar, esperar o unlock das
imagens recém-publicadas antes do present, **com `frame_clock.tick()` dentro da
espera** para dirigir a animação que gera o display list (sem o tick, o frame não
era gerado e a espera estourava o orçamento, derrubando o fps — observado na
tentativa run12 inicial, revertida). Orçamento da espera limitado a 13 ms para
preservar o período de 60 Hz. Resultado: commit→present p95 caiu de 28,75 ms
(run10, reprovado) para **11,12 ms** (run12, aprovado).

A segunda varredura Wayland pós-pump (experimento run11) piorou as métricas e foi
revertida; não faz parte do código atual.

### Contrato de frame dos placements (reconciliação)

O placement é carimbado com o frame corrente da página (`stats.frame`) e o Rust o
aplica após a latência do canal RPC (~19,4 ms ≈ 1,16 frame, medida). O roteador
aceita `frame_id ∈ [current_frame-2, current_frame]`: nunca retroativo (rejeita
`frame_id > current`, `future_rejected`) e expira deterministicamente 2 frames
após o carimbo (`begin_frame` faz `retain(frame_id+2 >= current)`). A janela de
2 frames é a tolerância que cobre a latência medida do canal (~1 frame); o
opt-in nunca afeta um frame anterior ao seu carimbo. Isso satisfaz o requisito de
"frame atual" do SPEC 5.2: só placements correntes/recentes afetam o hit-test, e
os obsoletos expiram. A latência do canal é medida no lado Rust (`rpc_apply_us` =
instante em que o RPC chega à fila → instante em que `apply_web_commands` o aplica
na thread principal), registrada em `run12.txt`: 19,3–19,6 ms nos 6 placements.
(O probe de RTT da página em `placement-stats.json` voltou vazio nesta run porque
o `evaluate_javascript` não aguarda a Promise de `place()`; a medição autoritativa
do canal é o `rpc_apply_us` no Rust, não o RTT da página.)

## Gates

| Gate | Resultado | Evidência |
|---|---|---|
| `cargo fmt --check -p shellkit-web` | EXIT=0 | `FMT_CLEAN` (aplicado `cargo fmt`) |
| `cargo test --workspace -j 2` | EXIT=0 | `cargo-test-run12.log`, `cargo-test-run12-exit.txt` |
| `cargo clippy --workspace --all-targets -j 2` | EXIT=0 | `clippy-run12.log`, `clippy-run12-exit.txt` |
| `tools/api-check.sh --verify-ledger` | 221 ok, 95 avisos informativos, **0 falhas** | `api-check-run12.log`, `api-check-run12-exit.txt` |
| `no-readback` estático + runtime gleam/glow | EXIT=0, VERDE | `no-readback-run12.log` |
| Controle negativo runtime (selftest) | 2 detecções (gleam+glow) | `no-readback-selftest-run12.log` |
| Trace runtime 10 s | 0 leituras, status=0 | `no-readback-runtime-trace-run12.log` |
| Controle negativo estático (`cfg(not(dev-screenshot))`) | EXIT=1 esperado, VERMELHO | `no-readback-static-negative-run12.log` |
| Testes `@shellkit/core` (`node --test`) | 10/10 | `core-test-run12.log` |
| `npm run typecheck` | EXIT=0 | `core-typecheck-run12.log` |
| `npm run typecheck:bad` (gate negativo) | EXIT=2, 4 erros | `core-typecheck-bad-run12.log` |

O binário de trace foi recompilado do código final **sem** `dev-screenshot`
(`.target/release/examples/s6-harness-trace`); o gate runtime usa o wrapper
`glReadPixels` nos loaders gleam/glow. A exceção estreita do gate estático para a
sonda de runtime foi estendida de `g3-harness.rs` para `s6-harness.rs`
(`tools/evidence/no-readback.sh`): são as duas linhas da sonda, não leitura.

## Auto-verificação final (integridade)

Evidência: `docs/evidence/S6/integrity-run12.txt`.

- **(a) Sem matriz CSS hardcoded no hit-test:** `input_router.rs` só aplica o mapa
  `output_to_local` recebido; a única menção a `DOMMatrix.inverse()` é comentário
  (linha 72). As constantes de matriz nas linhas 494/521 estão em `#[cfg(test)]`.
- **(b) Sem patch novo no Servo:** `git -C third_party/servo diff --shortstat
  b58f3fe6cd1 HEAD -- '*.rs'` = **590 insertions(+), 36 deletions(-)**; HEAD
  `6dbc35c7173`; árvore de trabalho limpa (0 modificações). ADR-0013 cumprido.
- **(c) `surface_placements` é o único opt-in:** é o único método que insere em
  `placements`; `set_geometry` só altera a geometria lógica. Nenhum outro caminho
  altera o hit-test transformado.

## Correções do aceite visual (2026-12-08, run13)

O aceite visual do usuário revelou dois problemas, corrigidos sem novo patch no
Servo (ADR-0013 mantido, 590/600):

1. **Digitação embaralhada (web e foot).** Causa raiz: o `key_code()` do backend
   winit do Smithay já retorna keycode **XKB (evdev+8)**
   (`referecias/smithay/src/backend/winit/input.rs:72`, `(self.key + 8)`, onde
   `self.key` é o scancode evdev de `physical_key.to_scancode()`,
   `vendor/winit/src/platform/scancode.rs` — "Wayland/X11: keycode subtracted by
   8"). O harness tratava esse valor como evdev e somava **+8 de novo**
   (`Keycode::new(code+8)`) e detectava modificadores por evdev sobre um valor
   já+8. Correção: subtrair 8 na entrada do host
   (`u32::from(event.key_code()).saturating_sub(8)`) para obter evdev; o roteador,
   `code_for_evdev` e o `Keycode` do Smithay voltam a casar. O mapa
   `key_for_evdev`/`code_for_evdev` foi expandido para o layout US completo
   (letras/dígitos/símbolos/teclas nomeadas) para a digitação na web. O foot usa o
   próprio keymap XKB sobre o keycode correto. O teste sintético já passava porque
   injetava evdev real direto, mascarando o bug no caminho do host.

2. **Ctrl+Alt+F9 deixava a sessão GNOME principal em tela preta.** A família
   Ctrl+Alt+F* é interceptada pelo GNOME/logind como troca de VT, antes do
   aplicativo aninhado. Decisão humana (2026-12-08): emergência passa a
   **Ctrl+Shift+E** (`RestartShell`, evdev 18) e **Ctrl+Shift+U**
   (`ShowEmergencyUi`, evdev 22), fora da faixa de conflito. Continua fixa no Rust
   (a web não sobrescreve). Testes do roteador e fase keyboard atualizados.

3. **Click-to-focus.** Clicar num cliente entregava o clique mas não movia o foco
   de teclado (a digitação continuava na web). Helper `focus_target` aplica o alvo
   no roteador + mecanismo (teclado Smithay + `WebView`), reusado pelo comando
   `windows.focus` e pelo pressionar do botão (cliente ou web).

4. **Repetição de tecla (segurar a tecla).** O harness enviava press+release juntos
   (um "tap"), então nem o foot nem a web repetiam. Correção: encaminhar o press e o
   release do host **separados** ao mesmo alvo (`pressed_keys`). O cliente (foot)
   repete **nativamente** enquanto a tecla está pressionada (modelo Wayland;
   `add_keyboard` com repeat_delay=500 ms / repeat_rate=30). A web precisa de
   repetição por software: o backend winit do Smithay filtra os eventos `repeat` do
   host (`... if !is_synthetic && !event.repeat`) e o Servo não auto-repete, então o
   harness emite keydown `repeat=true` periódico (`tick_webview_repeat`) enquanto a
   tecla está pressionada com alvo web. O Servo insere texto a cada keydown
   independentemente do flag `repeat`
   (`document_event_handler.rs:1851-1930` não pula a inserção por repeat).

5. **Efeito visível da emergência no aninhado.** O acorde já era reconhecido
   (`atalho-global code=18 action=RestartShell`), mas sem efeito visível. Agora, no
   modo interativo, `RestartShell` recarrega o shell (`WebView::reload`,
   webview.rs:560) e `ShowEmergencyUi` alterna um overlay de emergência. No modo
   scripted a ação apenas registra (não perturba as fases de evidência). O restart
   de produção continua sendo responsabilidade do `shellkitd`/P1; a tela preta era
   exclusivamente o conflito de VT do GNOME.

Evidência da revalidação: `docs/evidence/S6/run14.txt` (`EXIT=0`): erro 0,00 px,
`atalho-emergência ações=[Workspace(2), RestartShell]` via Ctrl+Shift+E (sem reload
no modo scripted), input→present p95=13,44 ms, commit→present p95=12,44 ms (n=510),
foot 3→26. Testes do roteador 8/8; gates fmt/clippy/api-check/test/no-readback
re-rodados (run14). APIs novas no ledger: `WebView::reload`, `Seat::add_keyboard`,
`KeyboardKeyEvent::key_code`, `PhysicalKeyExtScancode::to_scancode`.

## Restrições de arquitetura

- Sem hole-punch: janelas de clientes são texturas no display list do WebRender
  (canvases `data-shellkit-external-image`), sob CSS.
- Sem readback no caminho de apresentação: gate estático + runtime VERDE com
  controle negativo; capturas só sob `dev-screenshot`.
- Mecanismo no Rust (hit-test, foco, atalhos, entrega de teclado); política na web
  (`windows.focus`, `windows.setGeometry`, `surface_placements`). O Rust nunca
  espera o JS para decidir entrega de teclado.
- Sem contato upstream (ADR-0010); patches locais em `third_party/servo`.

## Ressalvas / próximo passo

- O fps medido na janela de métricas é ~52–60 Hz (a espera do paint adiciona
  overhead ocasional); os percentis de latência, que são o gate, passam com folga.
  O jitter com vsync físico e a revalidação T2 ficam para o M4 (ADR-0003).
- A latência commit→present p99 (15,52 ms) está abaixo de 1 frame; p95 (11,12 ms)
  é o critério do SPEC 6.3 e passa.
- Próximo: **P1 (esqueleto andante)**, depois M4 (DRM, multi-saída).