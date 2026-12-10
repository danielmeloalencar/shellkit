# Viabilidade do modelo CSS-autoritativo no Servo pinado

Data: 2026-12-10 (UTC) · Consulta R1/R9, somente leitura · Motor: **Servo + Smithay**, sem Chromium.

Fontes: `referecias/servo @ b58f3fe6cd17713d80fa1d04bc96c9d4e8072039`,
`third_party/servo @ 6dbc35c717385135a91c72ba4a5d889565484018`, WebRender
0.70.1 (`Cargo.lock:8416-8419`, `vendor/webrender/Cargo.toml:2-3`).

## Veredito da consulta

O WebRender 0.70.1 tem propriedades dinâmicas de transform e o Servo já usa
isso para pinch-zoom: `Painter::add_dynamic_properties_to_transaction`
(`components/paint/painter.rs:648-669`) chama `reset_dynamic_properties()` e
`append_dynamic_properties` com a chave de pinch-zoom; o reference frame raiz
usa `PropertyBinding::Binding(key, transform)` (`painter.rs:681-711`) e a
transação é enviada em `painter.rs:786-808`. WebRender resolve o valor por
frame sem nova display list (`vendor/webrender/src/render_backend.rs:467-475,1545-1548`;
`vendor/webrender_api/src/lib.rs:455-499,550-575`;
`vendor/webrender/src/render_api.rs:409-417,1278-1285`).

**Por WebView inteira** é viável expor um transform visual ao embedder via
`PaintProxy::send` → `PaintMessage` → `Painter`/`WebViewRenderer`, compondo-o em
`root_transform`. Estimativa: ~45–60 linhas de Rust no Servo. Com a topologia T2
(uma WebView cobrindo todos os monitores, ADR-0003), isso move o desktop
inteiro, não uma janela: não resolve o caso.

**Por janela/cliente** exigiria um binding por elemento: `push_reference_frame`
recebe hoje um `LayoutTransform` concreto
(`components/layout/display_list/stacking_context.rs:319-338`, chamada em
`:762-770`); o único outro binding em layout é a cor do caret
(`components/layout/display_list/mod.rs:1617-1624`, transportado em
`components/shared/paint/display_list.rs:1083`). Seria preciso tocar `layout`
e `script`, com gancho análogo ao do canvas
(`third_party/servo/components/script/dom/html/embedded_content/htmlcanvaselement.rs:144-149,780-813`)
e uma ponte de caixa→binding até `paint`. Estimativa: +120–200 linhas além da
opção por WebView. Isto é permitido pelo ADR-0015 (custo aberto), mas **não é o
modelo do Chromium/cc**: é uma extensão nova do Servo.

## Ponte caixa CSS → configure

Não existe notificação automática “layout calculou a nova caixa” no Servo
pinado. `EmbedderMsg` só tem `MoveTo`/`ResizeTo` como mensagens explícitas
(`components/shared/embedder/lib.rs:481-514`); `window.resizeTo` é ignorado fora
de *auxiliary browsing context* (`components/script/dom/window/window.rs:2287-2291`).
A ponte real é o RPC do JS: `windows.setGeometry` → `apply_web_commands`
(`crates/shellkitd/src/main.rs:515-543`) → `configure_toplevel`. Portanto
“CSS-autoritativo” neste motor significa CSS calculando a caixa no JS e
publicando-a por RPC, não o engine convertendo layout em configure sozinho.

## Custo de escrever CSS

`CSSStyleDeclaration::set_property` (`components/script/dom/css/cssstyledeclaration.rs:310-324`)
marca o nó sujo (`components/script/dom/node/node.rs:952-978`) e o reflow roda
em `ReflowGoal::UpdateTheRendering`
(`components/script/dom/window/window.rs:2794-2830`). `left/top/width/height` e
`transform` reconstruem a display list que contém o `push_image`
(`components/layout/display_list/mod.rs:958-967`). O próprio Servo documenta
que **todas** as animações/transições CSS exigem layout hoje
(`components/paint/web_content_animation.rs:26-31`).

Consequência: A (transform direto no DOM) e B (CSS left/top) têm caminhos
diferentes, mas nenhum dos dois é “sem reflow interno do Servo” por construção.
O que pode ser afirmado com medição é: A não escreve geometria CSS durante o
grab; B escreve e, por isso, paga reflow. O gate runtime não tem marcador de
reflow; essa parte permanece NÃO VERIFICADA.

## Implicação para o spike

- Para comparar os dois modelos sem importar Chromium, B é implementado como
  `left/top` por pointermove + RPC de geometria com configure paced; A como
  `translate3d` + push same-frame + sem configure para `x/y` puro.
- O mecanismo de propriedade dinâmica do WebRender continua documentado como
  **possibilidade de patch futuro**, não como coisa usada nesta prova. Não
  mudamos autoridade nem reescrevemos o Servo sem ver os números.
- Se B não superar A em offset/p95/ausência de slide, o ADR de autoridade
  permanece com o Rust autoritativo.
