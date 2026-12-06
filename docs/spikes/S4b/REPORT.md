# S4b — patch local: mecanismo de imagem externa do embedder (rota A)

Veredito: **PARCIAL** — mecanismo (partes a+b) entregue, compila e a série
aplica na base pinada; gancho canvas (parte c) adiado com análise registrada;
invariantes da SPEC 5.3 e demo ponta-a-ponta ficam para o próximo incremento.

- Data: 2026-12-06 (UTC) · Sessão 7
- Tarefa: S4b (`docs/STATE.md`), M3 — patches locais da rota A (ADR-0001/0010)
- Orçamento (restrição 2, ≤ 400 linhas): **144 inserções / 6 remoções, 7
  arquivos** (`git diff --stat b58f3fe6cd1..HEAD`; evidência
  `docs/evidence/S4b/patch-commit.txt`) — folga de 256 linhas para a parte c.

## O que foi entregue (partes a+b)

Mecanismo: o embedder fornece texturas GL que **já existem no grupo de
compartilhamento do contexto de render** (ex.: buffers de clientes Wayland
importados como dmabuf — sem readback) e o WebRender as compõe na cena por um
handler de imagem externa novo, `Embedder`.

Commit no clone de trabalho: `third_party/servo` (branch `shellkit/patches`,
base `b58f3fe6cd1` = pin), commit `5f99059866e68655f7a9a6b28add9ab6fd0f4bbc`.
Série exportada: `patches/servo/0001-paint-add-embedder-external-image-handler-for-client.patch`
(sha256 `220a4de6…9fd`; evidência `docs/evidence/S4b/series-export.txt`).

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
5. **Orçamento** — `patch-commit.txt`: 144 inserções ≤ 400 (restrição 2).

## Invariantes da SPEC 5.3 (critérios de saída do S4b/M3)

| Invariante | Estado neste incremento |
|---|---|
| Input ≤ 1 px sob transform | **Não demonstrado** — exige parte c + roteamento de input (S6); o mecanismo não toca input |
| Release só após unlock | **Ganho estrutural** — `unlock` é chamado pelo WebRender após o último uso; falta demo com cliente real + sincronização com fences (risco S3) |
| `image_epoch <= display_list_epoch` | **Não implementado** — rastreamento de época é do lado do embedder (provider); o mecanismo não impõe política |
| Frame callbacks após present | **Não implementado** — integração com o frame clock do compositor (M3) |

Ou seja: o mecanismo é pré-requisito, não prova. Os critérios de saída do M3
(gate G3) provam-se na demo ponta-a-ponta, no incremento seguinte.

## Parte (c) — gancho canvas: análise e adiamento

Objetivo: casar a imagem externa do embedder com um nó do DOM (canvas-reuse —
preferência do ADR-0001) para que o display list a compova.

**Bloqueio identificado:** o `ImageKey` do canvas é gerado em `script`
(`image_cache().get_image_key()`; `htmlcanvaselement.rs:208-222`) e vive em
`layout` (`CanvasInfo::source`; `replaced.rs:130`; consumo em
`display_list::visit_image`). O embedder não tem rota pública para obtê-lo:

- via JS: `ImageKey` não é exposto a script;
- via PaintAPI: `generate_image_key_blocking` gera uma chave **nova**, mas
  nenhum nó do display list a referencia → nada compõe;
- via handler WebGL: é a rota B do S4a — **NO-GO** (surfman 0.14.0 não
  importa dmabuf; ledger, "Entradas adicionais do S4a").

Opções para (c) — ambas dentro do ADR-0001 (exceção `script`/`layout` ≤ 400
linhas; orçamento atual: 144 usados):

1. **Gancho mínimo script/layout** (preferido pelo ADR-0001): expor o
   `ImageKey` do canvas ao embedder (ex.: nova paint message, ou consulta
   embedder→script na criação/atualização do elemento canvas). Exige ADR?
   Não — o ADR-0001 já aprovou explicitamente esta exceção, limitada ao
   orçamento; exceder 400 linhas exigiria revisão do ADR.
2. **Elemento dedicado**: o ADR-0001 manda **parar e pedir aprovação de
   orçamento ao humano** — só se a opção 1 se mostrar insuficiente.

**Decisão desta sessão:** adiar (c) para o próximo incremento (R4 — uma tarefa
por vez). (a)+(b) formam um incremento coerente, compilável e exportável;
(c) exige desenhar a ponte embedder↔`ImageKey` (toque em `script`, área que o
ADR aprova mas que merece atenção dedicada e evidência própria). Fazer (c)
meia-boca nesta sessão arriscaria violar R3/R7. A análise acima fica registrada
para a próxima sessão não repeating o trabalho.

## Próximos passos (em ordem)

1. **S4b parte (c):** desenhar + implementar o gancho canvas-reuse mínimo
   (opção 1 acima; ≤ 400 linhas no total do patch set).
2. **Demo ponta-a-ponta:** cliente Wayland real (ex.: `foot`) → import dmabuf
   → textura no grupo compartilhado → canvas → composição; medir os invariantes
   5.3 (input ≤ 1 px, release/unlock, época, frame callbacks) — critérios do
   gate G3.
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