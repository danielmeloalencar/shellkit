# ADR-0022: Drag-and-drop do desktop para apps (texto) — emenda ao ADR-0014

Status: ACEITO (decisão humana 2026-12-15: "quero fase B no mesmo trabalho.
arraste do desktop deve suportar no momento apenas texto").

Contexto: SPEC seção 1 pede "arrastar e soltar entre apps" (passo 7 do M5).
O mecanismo Wayland cliente↔cliente já existe (`WaylandDndGrabHandler` +
gate `tests/dnd_grab.rs`). O dono pediu também arraste **do desktop (web)
para apps**. ADR-0014 v2 mantinha drag-and-drop na lista [P] ("só entra no
contrato por novo ADR"). A referência domicile **não resolve** esse caminho:
`docs/KNOWN-GAPS.md:85-90` ("Drags don't cross between pages and native
windows, in either direction"); o desk do domicile roda arrastes dentro do
Chromium (`DeskDragHandler`, patch 0247), fora do `wl_data_device`. Não há
receita a copiar — é design próprio sobre o Smithay pinado (`57e6972`): a
trait `Source` (`referecias/smithay/src/input/dnd/mod.rs:54-86`) é pública e
implementável pelo compositor, e `DnDGrab::new_pointer` aceita um
`GrabStartData` sintetizado (`pointer/grab.rs:178-187`).

Decisão:

- **Desktop → app:** o `shellkitd` sintetiza o arraste. A web chama a
  capacidade `startDrag(text)` (RPC `dnd.startDrag`, payload `{ text }`); o
  comando vira `WebCommand::ServerDrag` e o loop principal instala um
  `DnDGrab` com uma fonte `Source` do próprio compositor (texto retido no
  Rust, ação `Copy`, MIME `text/plain`), `GrabStartData` com focus `None` e a
  posição atual do ponteiro. O alvo Wayland recebe `enter`/oferta reais e
  escreve no fd no drop — é um arraste Wayland de verdade, não simulação.
- **Gatilho físico honesto:** o arraste só instala com o botão esquerdo
  fisicamente pressionado (`pressed_buttons` do loop); sem botão, o comando é
  rejeitado com log (nunca grab zumbi). Release sobre o desktop encerra o
  grab sem alvo (cancel) — o Smithay chama `dropped(None, false)`.
- **Escopo do payload:** somente texto (`text/plain;charset=utf-8` +
  `text/plain`), decisão do dono. Arquivos/URI ficam fora (exigem portais e
  infraestrutura de arquivos — M5 passos seguintes).
- **Emenda ao ADR-0014:** drag-and-drop sai da lista [P] **apenas como a
  função imperativa `startDrag(text)`** (padrão `launchApp`/
  `copyToClipboard`: ação sem estado reativo, portanto sem hook; MockDesktop
  ganha paridade automática por ser genérico). continua vedado: componentes
  prontos de DnD, ícone de arraste e entrega de dados ao desktop (abaixo).
- **App → desktop (drop entregue à web):** FORA. Exige ler dados de fonte
  alheia (`Source::send` de `wl_data_source` de cliente) e publicar evento
  para a web — registrado em `docs/OPEN-QUESTIONS.md` (OQ-11). Provisão:
  drop sobre o desktop cancela (honesto, sem entrega).
- **Cursor/ícone:** sem estado novo (continua a política existente: limpeza
  de cursor é do shellkitd; ícone de cliente é ignorado, como no passo 7).

Alternativas rejeitadas:

- Bridge HTML5 do Servo → `wl_data_source` (não existe API de drag no
  embedding do Servo pinado; seria patch novo em Servo,vedado pelo ADR-0013
  sem decisão de orçamento).
- Copiar no clipboard e "soltar" lendo a seleção (não é arraste; o alvo nunca
  recebe `enter`/`leave` e apps não mostram affordance de drop).
- Imitar o `DeskDragHandler` do domicile (é código Chromium/aura; o desktop
  do shellkit é Servo, não aura).

Consequências:

- `@shellkit/core`/`@shellkit/react` ganham `startDrag(text)`; contrato
  testado em `catalog.test.mjs` e no teste RPC de `shellkitd` (chave `text`).
- `shellkit-compositor` ganha `Compositor::start_server_drag` e a fonte
  `DesktopTextSource`; gate estendido com dois clientes reais para o
  caminho sintetizado (mesmo padrão do `dnd_grab.rs` existente).
- Correções associadas do passo 7 (mesma trilha): `DndGrabHandler::cancelled`
  reseta `dnd_active`; release sobre o WebView durante `dnd_active` é
  encaminhado ao Smithay (senão o grab fica pendurado); instrumentação
  `[DEBUG-dnd]` removida.
- Teste físico (dono): arrastar o elemento demo do `examples/minimal` para
  um cliente real (foot) e colar. Nested não injeta input (evidência
  `docs/evidence/M5/dnd-nested-clientes-20261215.log`).
