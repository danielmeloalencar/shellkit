# S4b — patch local: mecanismo de imagem externa do embedder (rota A)

Veredito: **PARCIAL** — mecanismo (partes a+b) e gancho `canvas-reuse` (parte c)
entregues, compilam e a série aplica na base pinada; a demonstração
ponta-a-ponta com cliente Wayland real e os invariantes da SPEC 5.3 seguem
pendentes (gate G3).

- Data: 2026-12-06 (UTC) · Sessão 7
- Tarefa: S4b (`docs/STATE.md`), M3 — patches locais da rota A (ADR-0001/0010)
- Orçamento (restrição 2, ≤ 400 linhas de inserções): **395 inserções / 15
  remoções, 9 arquivos** (`git diff --numstat b58f3fe6cd1..HEAD`;
  `docs/evidence/S4b/series-apply-verify.txt`) — folga de 5 linhas.
  Nenhum elemento dedicado: a opção 1 do ADR-0001 bastou.

## O que foi entregue (partes a+b)

Mecanismo: o embedder fornece texturas GL que **já existem no grupo de
compartilhamento do contexto de render** (ex.: buffers de clientes Wayland
importados como dmabuf — sem readback) e o WebRender as compõe na cena por um
handler de imagem externa novo, `Embedder`.

Commit no clone de trabalho: `third_party/servo` (branch `shellkit/patches`,
base `b58f3fe6cd1` = pin), commits `5f99059866e68655f7a9a6b28add9ab6fd0f4bbc`
(a+b) e `f02d8868fb00a8304656246d6da84e03bb71b5eb` (c).
Série exportada, em ordem:
`patches/servo/0001-paint-add-embedder-external-image-handler-for-client.patch`
e `patches/servo/0002-script-hook-canvas-image-key-to-embedder-external.patch`
(sha256 em `docs/evidence/S4b/series-export-part-c.txt`; aplicação conferida
em clone temporário da base pinada em
`docs/evidence/S4b/series-apply-verify.txt`).

Por arquivo (diff `git show 5f99059866e`):

| Arquivo | O que faz |
|---|---|
| `components/shared/paint/lib.rs` (+32/−0) | variante `Embedder` em `WebRenderImageHandlerType`; trait `EmbedderExternalImageProvider` (`lock`→`Option<(id GL, tamanho)>`, `unlock`); campo `embedder_handler` em `WebRenderExternalImageHandlers` (lock/unlock espelhando WebGpu) |
| `components/paint/embedder_external_images.rs` (+39, novo) | bridge `EmbedderExternalImages`: `lock` → `ExternalImageSource::NativeTexture(id)` quando o provider devolve Some, placeholder 0x0 (`NativeTexture(0)`, sem panic) quando None; `unlock` delega ao provider |
| `components/paint/painter.rs` (+10/−0) | registro **condicional** do handler em `Painter::new` (:189-195): só quando o embedder informou provider; sem provider o estado é idêntico ao da árvore pinada |
| `components/paint/paint.rs` (+16/−2), `components/paint/lib.rs` (+8/−2) | provider propagado: campo em `InitialPaintState`, getter `Paint::embedder_external_image_provider` |
| `components/servo/servo.rs` (+38/−2) | `ServoBuilder::embedder_external_image_provider` (default `None`) e `Servo::paint_proxy()` (canal para `add_image`/`update_image`/`delete_image`) |
| `components/servo/lib.rs` (+7/−0) | reexports do embedder: `EmbedderExternalImageProvider`, `PaintProxy`, `SerializableImageData` |

Decisões de design registradas:

- `lock` devolve `Option`: textura indisponível vira placeholder 0x0 em vez de
  panic — o provider controla disponibilidade por frame (buffer do cliente
  ainda não importado, já reciclado etc.).
- `unlock` é o ponto de reciclagem: WebRender chama após o último uso da
  textura no frame (critério "release só após unlock" da SPEC 5.3 — o gancho
  existe; a demonstração ponta-a-ponta fica para o incremento seguinte).
- `Rc<RefCell<dyn …>>` (não `Send`): tipos do Servo vivem na thread principal
  (convenção do `AGENTS.md`); o embedder fornece o provider na thread principal.
- Áreas do patch: `components/shared/paint`, `components/paint`,
  `components/servo` — todas permitidas pela restrição 2; nada de
  `script`/`layout`/`style` neste incremento.

## Verificação (R7)

Comandos exatos e saída bruta em `docs/evidence/S4b/`:

1. **Compilação** — `cargo-check.log`: `cargo check -j 2` no workspace raiz
   (com `CARGO_TARGET_DIR=/home/daniel/shellkit/.target`,
   `LIBCLANG_PATH=/home/daniel/.cache/shellkit/lib`,
   `PATH=/usr/lib/llvm-19/bin:$PATH`): `Finished dev profile … in 7.08s`
   (cache quente; a run inicial pós-patch foi 1m10s), **exit=0, 0 erros**;
   nenhum warning do código novo (os ~70 warnings restantes são pré-existentes
   em servo-constellation/servo, inclusive o `unused_mut` em servo.rs:1052 —
   `devtools_sender`, feature devtools desligada).
2. **Integridade da série** — `series-export.txt`:
   `git -C referecias/servo apply --check --verbose <série>` → OK nos 7
   arquivos, isto é, a série aplica na base pinada `b58f3fe6cd1` (checkout de
   referência limpo, somente leitura).
3. **Ledger (R1)** — `api-check.txt`: 10 entradas novas na seção "S4b" de
   `docs/API-LEDGER.md`; `tools/api-check.sh --verify-ledger` → **124 ok, 0
   falhas** (45 avisos pré-existentes de assinatura multilinha; nenhuma entrada
   S4b com aviso).
4. **Restrição 3 (no-readback)** — `no-readback.txt`: gate estático VERDE
   (runtime pendente até `shellkitd`, como já registrado), varrendo código e
   `patches/**/*.patch`; a série não contém `read_to_image`/
   `read_framebuffer_to_image`/`glReadPixels`/`ExportMem`/`take_screenshot`.
   Um fixture temporário com `glReadPixels` em `patches/servo/` produziu FAIL
   e exit=1, confirmando que a série não depende mais de conferência manual.
5. **Orçamento** — `patch-commit.txt` (a+b) e `series-apply-verify.txt` (a+b+c):
   395 inserções ≤ 400 (restrição 2).
6. **Compilação da parte c** — `cargo-check-part-c.log`: `cargo check -j 2`
   no workspace raiz → `Finished dev profile ... in 42.62s`, **EXIT=0**;
   `rustfmt --check --edition 2024` limpo nos cinco arquivos patchados.
7. **Gancho ponta-a-ponta (sem cliente real)** — `s4b-harness.log`:
   `cargo run -p shellkit-web --example s4b-harness` com página real contendo
   `<canvas data-shellkit-external-image="client-1">` + `getContext("2d")`:
   `registered|ExternalImageId(1)|#1:91|320x200|client-1`, resize para
   `400x200` com o **mesmo** id, `unregistered` na remoção do atributo e
   re-registro com `ExternalImageId(2)`/`client-2` — **EXIT=0**. O harness
   prova a ponte script→embedder→provider; não prova os invariantes 5.3.
8. **Série completa** — `series-export-part-c.txt` (sha256 dos dois patches) e
   `series-apply-verify.txt`: os dois patches aplicam **em ordem** num clone
   limpo da base pinada (`git clone referecias/servo` + `git apply`), **EXIT=0**.
   `api-check --verify-ledger` com as entradas da parte c: **146 ok, 0 falhas**
   (`api-check.txt`); `no-readback.sh`: **VERDE**, incluindo `patches/**/*.patch`
   (`no-readback.txt`).

## Invariantes da SPEC 5.3 (critérios de saída do S4b/M3)

| Invariante | Estado neste incremento |
|---|---|
| Input ≤ 1 px sob transform | **Não demonstrado** — o gancho expõe o `ImageKey`; falta roteamento de input (S6) e cliente real instrumentado |
| Release só após unlock | **Ganho estrutural** — `unlock` é chamado pelo WebRender após o último uso; o id permanece no gerenciador até o fim do frame em voo (corrigido no harness); falta demo com cliente real + fences (risco S3) |
| `image_epoch <= display_list_epoch` | **Não implementado** — o provider publica epochs por `paint_proxy().update_image`; o gancho não impõe a ordem |
| Frame callbacks após present | **Não implementado** — integração com o frame clock do compositor (M3) |

Ou seja: mecanismo + gancho são pré-requisitos, não prova. Os critérios de saída
do M3 (gate G3) provam-se na demo ponta-a-ponta, incremento seguinte.

## Parte (c) — gancho `canvas-reuse` (entregue, opção 1 do ADR-0001)

Um atributo em `<canvas>` — `data-shellkit-external-image="rotulo"` — marca o
elemento. Nenhum elemento dedicado foi criado e `layout` não foi alterado:
o display list continua publicando o mesmo `ImageKey` que o canvas já usava.

Fluxo (pontas verificadas no harness `s4b-harness`):

1. `HTMLCanvasElement::set_rendering_context` cria o `ImageKey` como sempre. Com
   o atributo presente, **não** chama `rendering_context.set_image_key`: isso
   impede que o canvas sobrescreva o registro externo com pixels raw.
2. `Window::send_to_embedder` envia `EmbedderMsg::CanvasExternalImage` com
   `ImageKey`, rótulo e tamanho em pixels do dispositivo.
3. `ServoInner::register_canvas_external_image` aloca um `ExternalImageId`
   `Embedder`, registra o `ImageKey` no WebRender como
   `SerializableImageData::External` e notifica
   `EmbedderExternalImageProvider::registered(id, key, size, label)`.
4. O `image_key` permanece em `HTMLCanvasData` → `LayoutNode::as_canvas` →
   `display_list::visit_image`: a textura do cliente entra na cena pelo mesmo
   caminho de sempre, com `border-radius`/`opacity`/`transform` do CSS.
5. Remoção do atributo (ou `unbind_from_tree`) envia
   `UnregisterCanvasExternalImage`; o provedor é notificado e o caminho raw do
   canvas é restaurado com um `ImageKey` **novo** (evita add+delete da mesma
   chave no canvas thread). O `ExternalImageId` permanece no gerenciador
   porque o WebRender pode ainda fazer `unlock` de um frame em voo — removê-lo
   causava `Tried to get unknown external image` (bug encontrado e corrigido
   pelo harness).
6. `width`/`height` reafirmam o registro com o mesmo id e o novo tamanho
   (`CrossProcessPaintApi::update_image`).
7. `HTMLCanvasElement::update_rendering` não pede ao renderer que espere por
   upload raw enquanto o gancho está ativo — o conteúdo é do embedder, que
   deve publicar epochs pelo próprio `paint_proxy().update_image(...)`.

A ponte usa três mensagens novas em `EmbedderMsg` (serializáveis), dois
métodos default novos em `EmbedderExternalImageProvider` e duas APIs públicas
em `Servo` (`register_canvas_external_image`/`unregister_canvas_external_image`).
A rota B (handler WebGL) continua **NO-GO** e não foi reaproveitada como atalho.

## Próximos passos (em ordem)

1. ~~**S4b parte (c):** gancho canvas-reuse mínimo~~ — **FEITO** nesta sessão
   (opção 1; 395/400 linhas; sem elemento dedicado).
2. **Demo ponta-a-ponta:** cliente Wayland real (ex.: `foot`, presente em
   `/usr/bin/foot`; sessão `wayland-0` ativa) → import de buffer → textura no
   grupo compartilhado → canvas → composição; medir os invariantes 5.3
   (input ≤ 1 px, release/unlock, época, frame callbacks) — critérios do gate
   G3. Exige spike próprio: compositor Wayland mínimo + cliente instrumentado.
3. **Fences no scanout real** (risco herdado do S3; compositor real, M3/M4).

## Infraestrutura registrada junto

- `third_party/servo` é clone de trabalho **fora do git do shellkit**
  (`.gitignore`): recriável de `referecias/servo` @ pin + série (comandos em
  `docs/evidence/S4b/series-export.txt` e `docs/PINS.md`). O que sempre entra
  no git é `patches/servo/` (ADR-0004, decisão tomada no primeiro patch real —
  registrada em `docs/adr/0004-local-dos-patches.md` e `docs/STATE.md`).
- `crates/shellkit-web` passou a depender de `third_party/servo`
  (`servo` e `net_traits` — mesma árvore, para não colidir no lockfile).
- Nada upstream: sem issue/PR (ADR-0010). Patch local, upstreamável em forma.