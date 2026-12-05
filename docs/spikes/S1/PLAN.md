# Spike S1: React roda no Servo e o que falta?

Status: **PLANO** (sessão 2, 2026-12-05) · Orçamento R10: 150 chamadas ou 4h

## Pergunta (SPEC seção 11, linha S1)

Bundle único (Vite) de React renderiza num `WebView` com
`SoftwareRenderingContext`? O que falta para o shellkit: integração do loop
com calloop, IME, reinício após crash? Matriz de suporte CSS/JS medida.

Critérios de saída (SPEC): renderiza; `notify_input_event` e IME funcionam; o
loop integra; o reinício recupera a UI; matriz publicada (OK, PARCIAL, FALHA)
com medições. Lacunas viram restrições de design; só bloqueia se o layout
básico ou o loop falharem.

## Regras deste spike

- **R1 antes de código:** nenhuma API entra no harness sem reconferência no
  checkout pinado + registro no ledger. A lista de pendências está em
  `docs/API-LEDGER.md` (seção "Pendentes de reconferência").
- `take_screenshot` apenas como verificação de desenvolvimento (restrição 3:
  fora do caminho de apresentação; no S1 não há composição real, só prova de
  render).
- Sem fork do Servo: S1 usa só a API de embedding pública. Se faltar algo,
  registrar como lacuna (não patchar).
- R8: tudo dentro do repositório (harness + bundle versionados).

## Passo 1 — Reconferir e registrar APIs (pré-código)

Confirmar no checkout `servo@b58f3fe6` e registrar no ledger:

| Símbolo | Esperado em | Uso no S1 |
|---|---|---|
| `ServoBuilder`, `Servo::build` | `components/servo/servo.rs` | criar instância do Servo |
| `WebViewBuilder`, `WebView::*` | `components/servo/webview.rs` | paint/resize/load/notify_input_event/set_focused/show |
| `SoftwareRenderingContext::new` (+ `_with_refresh_driver`) | `components/shared/paint/rendering_context.rs:296/307` | contexto do S1 (sem GPU) |
| `trait WebViewDelegate` (`notify_crashed`, `notify_new_frame_ready`, `request_navigation`, `load_web_resource`, `show_console_message`) | `components/servo/webview_delegate.rs` | loop de eventos + reinício (c) |
| `trait RefreshDriver` | `components/shared/embedder/lib.rs:289` | gancho de frame (básico no S1; completo no S3) |
| `InputEvent::Ime` / `ImeEvent` | `components/shared/embedder/lib.rs` | IME em campo de busca (b) |
| `Servo::spin_event_loop` | já no ledger (servo.rs:1176) | passo do loop mestre |
| `EventLoopWaker` | `components/shared/embedder/lib.rs` | acordar o loop a partir de outra thread |
| Wake do calloop 0.14.5 | fonte do calloop (registry) | **NÃO VERIFICADO** — confirmar como o waker acorda calloop (padrão servoshell: winit; shellkit: calloop) |
| `ProtocolRegistry::register` / `trait ProtocolHandler` | `components/shared/content-security` ou `net` (localizar) | não bloqueia S1 (ponte é S2), mas registrar se trivial |

## Passo 2 — Estrutura proposta (decidir no início do código; registrar no STATE)

```
crates/shellkit-web/        # embedding do Servo (nasce no S1, cresce no S3)
  src/lib.rs                # Servo instance + WebView + delegate mínimo
  examples/s1-harness.rs    # binário do spike: janela/loop + WebView
spikes/s1-web/              # bundle React de teste (Vite)
  package.json, vite.config.ts, src/main.tsx, index.html
```

- Bundle: **único** (`vite build`), servido via `file://` ou protocolo
  custom registrado (decidir no código; registrar fonte).
- Toolchain Rust do workspace: 1.99.1 (decisão do S0). `Cargo.toml` raiz com
  workspace member novo; dependência do crate `servo` por caminho
  (`referecias/servo` é somente leitura — usar como dep de caminho é leitura,
  permitido; confirmar que o build não escreve lá: `CARGO_TARGET_DIR` externo,
  padrão já em `docs/PINS.md`).
- Ambiente JS já verificado (2026-12-05): node v26.14.0, npm 11.21.3 (+ bun,
  pnpm, yarn).

## Passo 3 — Render básico + matriz de suporte

Página de teste com um componente por feature; screenshot de desenvolvimento
(`dev-screenshot` ou chamada direta de `take_screenshot` no harness, nunca em
caminho de produção) + dump do DOM/JS via `evaluate_javascript`. Matriz:

grid, flex, custom properties, transform, opacity, border-radius,
backdrop-filter, animações (CSS + Web Animations?), fontes (@font-face /
fontes do sistema), `ResizeObserver`.

Saída por item: **OK / PARCIAL / FALHA** com evidência (screenshot + log).

## Passo 4 — (a) Loop com calloop

Implementar o padrão: `EventLoopWaker::wake` chama de outra thread; o handler
do calloop chama `spin_event_loop`. Confirmar na fonte do calloop 0.14.5 o
mecanismo de acordar (ping/canal) e registrar. Evidência: log de frames
disparados sem bloquear o loop.

## Passo 5 — (b) IME

Campo de busca na página de teste; enviar `InputEvent::Ime` (preedit + commit)
via `notify_input_event`; verificar texto composto. Evidência: log + screenshot.

## Passo 6 — (c) Reinício após `notify_crashed`

Simular crash (matar o processo de conteúdo? — confirmar mecanismo na fonte;
senão, `evaluate_javascript` que dispara abort proposital se houver rota
documentada); delegate `notify_crashed` recria o `WebView` com estado
reidratado (estado mínimo: URL + valor do campo de busca). Evidência: log de
recriação + UI recuperada.

## Passo 7 — Relatório

`docs/spikes/S1/REPORT.md`: veredito (GO/PARCIAL/NO-GO por critério), matriz
publicada, lacunas → restrições de design, evidência bruta em
`docs/evidence/S1/` (logs, screenshots, comandos). Atualizar STATE + tabela
do ROADMAP (M1) no commit de fechamento.

## Riscos conhecidos

- `SoftwareRenderingContext` usa surfman (ledger): sem GPU real no caminho —
  ok para S1 (S3 mede o caminho GL).
- Bundle servido via protocolo custom pode esbarrar em CSP/CORS — registrar
  se ocorrer.
- Crash simulation pode não ter rota limpa sem tocar internals — nesse caso,
  documentar e marcar o critério (c) como PARCIAL com justificativa (R2/R3:
  nunca fingir teste).