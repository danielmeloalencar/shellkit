# Spike S4a: Rota A — janelas de clientes na cena web (viabilidade por leitura de fonte)

Veredito por rota (SPEC 5.1):

| Rota | Veredito | Resumo |
|---|---|---|
| A. Extensão pequena e upstreamável do embedding | **GO** (condicionado ao ADR-0001 e a patch mínimo em `script`/`layout`) | Mecanismo completo existe e tem precedente no próprio Servo; faltam (i) um handler de imagem do embedder e (ii) o gancho DOM mínimo |
| B. Reuso do caminho WebGL | **NO-GO** | O swap chain só aceita texturas da thread WebGL via surfman; surfman 0.14.0 não importa dmabuf (fato negativo no ledger); exigiria mudar `components/webgl` (área não permitida) |
| C. Reuso do caminho Media | **NO-GO** | Exigiria decoder falso em `components/media` (área não permitida) e traz semântica de vídeo errada (pacing/latência) |

Critério de parada da SPEC 5.1 **não** acionado (a rota A não é NO-GO).

## Pergunta

A rota A da seção 5 do spec é viável sem fork profundo do motor? Em
particular (SPEC 5.1): (1) quem pode registrar uma imagem externa hoje e o
que o embedder precisaria ver exposto; (2) como um `ImageKey` vira item de
display list e qual a menor mudança que exibiria uma imagem externa; (3) se
as rotas B e C dispensam tocar `script`.

## Fontes consultadas (todas em 2026-12-05, servo@b58f3fe6, smithay@57e69728)

Ferramenta primária: codegraph (MCP `codegraph_codegraph_explore` com
`projectPath` e CLI), complemento `grep -n`/leitura direta para texto exato
(R9). Entradas resultantes em `docs/API-LEDGER.md` (seções principais e
"Entradas adicionais do S4a").

## Método

Leitura de fonte sem compilar, mapeando: registro de imagem externa →
`ImageKey` → display list → consumo pelo WebRender; e a origem das
texturas em cada handler existente.

## Resposta (1): quem registra imagem externa hoje; o que falta expor

- Trait `WebRenderExternalImageApi` — `components/shared/paint/lib.rs:553`
  (`fn lock(&mut self, id: u64) -> (ExternalImageSource<'_>, UntypedSize2D<i32>)`,
  `fn unlock(&mut self, id: u64)`).
- Implementadores: **exatamente 3** —
  - `WebGLExternalImages` — `components/paint/webrender_external_images.rs:82`
  - `GLPlayerExternalImages` — `components/media/media-thread/lib.rs:214`
  - `WebGpuExternalImages` — `components/webgpu/canvas_context.rs:323`
- Registro: `Painter::new` (`components/paint/painter.rs:155-190`) chama
  `external_image_handlers.set_handler(...)` para cada um e passa o agregado
  ao WebRender (`set_external_image_handler`, `painter.rs:270`). O conjunto
  é um enum **fechado**: `WebRenderImageHandlerType { WebGl, Media, WebGpu }`
  (`components/shared/paint/lib.rs:560`).
- API pública de registro já existe: `PaintAPI::add_image(key, descriptor,
  SerializableImageData, is_animated_image)` — `components/shared/paint/lib.rs:392`;
  `SerializableImageData::External(ExternalImageData)` — `lib.rs:755/761`;
  ids via `WebRenderExternalImageIdManager::next_id` — `lib.rs:581`.
- **O que o embedder não vê hoje:** a fachada `components/servo/lib.rs:82`
  reexporta apenas os `*RenderingContext` do `paint_api`; não há API de
  imagem externa em `ServoBuilder`/`WebView`. O embedder hoje **não consegue**
  registrar handler nem `add_image` sem tocar os crates internos.

## Resposta (2): ImageKey → display list; menor mudança

Caminho verificado (canvas):

1. `HTMLCanvasElement` pede um `ImageKey` ao `image_cache` e o grava no
   `rendering_context` — `components/script/dom/html/embedded_content/htmlcanvaselement.rs:208-222`.
2. Layout puxa do DOM: `LayoutNode::as_canvas` — `components/layout/dom.rs:650`
   (vídeo: `as_video` :633) → `CanvasInfo.source: Option<ImageKey>` —
   `components/layout/replaced.rs:130` (vídeo: `VideoInfo.image_key` :149).
3. Fragmento carrega a chave: `replaced.rs:614-624` monta
   `ImageFragment { image_key: Some(image_key), ... }` —
   `components/layout/fragment_tree/fragment.rs:150`.
4. Display list: `visit_image` usa `fragment.image_key` e chama
   `self.wr().push_image(...)` — `components/layout/display_list/mod.rs:933/959`
   → `DisplayListBuilder::push_image` —
   `webrender_api-0.70.0/src/display_list.rs:1195`.
5. WebRender resolve a imagem externa: handler.lock → `ExternalImageSource`
   — `webrender-0.70.1/src/renderer/external_image.rs:45`:
   `NativeTexture(texture_id)` vira `ExternalTexture::new(...)` **no contexto
   GL do próprio WebRender** (após `device.reset_state()`); logo a textura
   GL precisa existir no mesmo grupo de compartilhamento do contexto de
   renderização do Servo.

Precedente direto de importação de textura externa (rota A já tem modelo no
próprio Servo): `WebGLExternalImages::lock_swap_chain` —
`webrender_external_images.rs:42-56` — importa a superfície surfman do swap
chain via `rendering_context.create_texture(front_buffer)` e devolve
`ExternalImageSource::NativeTexture(gl_texture_id)` (:83-85). O método
`RenderingContext::create_texture` existe com default `None`
(`components/shared/paint/rendering_context.rs:68`; implementado no contexto
surfman :405/:600).

Lado Smithay (origem dos pixels do cliente): importação de dmabuf EGL já
existe — `has_import_dmabuf` via `EGL_EXT_image_dma_buf_import`
(`referecias/smithay/src/backend/egl/display.rs:135`, uso :747-:895) e
`ImportDmaWl`/`ImportMemWl` no renderer GL
(`referecias/smithay/src/backend/renderer/glow.rs:7`). Buffers de cliente
Wayland (wl_dmabuf/zwlr_linux_dmabuf) fornecem fds que o contexto do shell
importa como `EGLImage`/textura — sem readback (restrição 3 preservada).

**Menor mudança que exibiria uma imagem externa do embedder:**

- (a) `components/shared/paint` (área **permitida**): novo handler
  genérico do embedder (implementa `WebRenderExternalImageApi`, delegando a
  um callback do shell que devolve um id GL) + variante
  `WebRenderImageHandlerType::Embedder` + registro em `Painter::new`.
  Estimativa: ~80-150 linhas.
- (b) `components/servo` (área **permitida**): API no `ServoBuilder`/`WebView`
  para o embedder registrar esse handler e chamadas
  `add_image`/`delete_image` tipadas. Estimativa: ~100-150 linhas.
- (c) Gancho DOM: **duas opções** —
  - reusar o caminho canvas (elemento `<canvas>` cujo `image_key` é
    preenchido a partir de um registro do embedder): muda pouco em
    `script`/`layout` (estimativa 0-50 linhas, possivelmente só
    `components/paint` se o handler WebGL aceitar fonte externa);
  - elemento/atributo mínimo dedicado (ex.: `<shell-window id="...">`):
    ~100-200 linhas em `script` + `layout`.
  Qualquer toque em `script`/`layout` **exige ADR** (restrição 2; orçamento
  orientativo 400 linhas — a soma (a)+(b)+(c) fica dentro se reusar canvas,
  no limite se for elemento dedicado).

## Resposta (3): rotas B e C tocam `script`?

- **Rota B (WebGL):** não tocaria `script`, mas é **NO-GO**: a textura do
  swap chain vem exclusivamente de `SwapChains::take_surface()` da thread
  WebGL (`webrender_external_images.rs:50`); injetar textura de cliente
  exigiria mudar `components/webgl` (não permitida) **e** o surfman — que na
  versão do lock (0.14.0) **não tem importação de dmabuf** (fato negativo:
  `grep -rli "dmabuf\|ImportDma\|import_dma"` vazio em todo `src/`,
  registrado no ledger).
- **Rota C (Media):** `Servo::initialize_gl_accelerated_media` existe
  (`components/servo/servo.rs:1167`) e o registro externo de frames está em
  `MediaFrameRenderer` (`media_frame_renderer.rs:72`, chamadas :274-:345),
  mas alimentá-lo com buffers de cliente exigiria um decoder falso em
  `components/media` (não permitida) e traria semântica de vídeo (pacing,
  latência) errada para janelas interativas. **NO-GO.**

## Tamanho estimado do patch (rota A) e plano de patch local (ADR-0010)

- Estimativa total: ~200-400 linhas de Rust (dentro do orçamento orientativo
  da restrição 2 se o gancho DOM reusar canvas; fora se for elemento
  dedicado — nesse caso o ADR-0001 precisa aprovar o excesso explicitamente).
- Plano (SPEC 5.1, item 3, emendado pelo ADR-0010): **patch local, sem
  submissão upstream** — é proibido abrir issue/PR ou qualquer contato
  upstream. A mudança vive em `third_party/servo` (branch `shellkit/patches`)
  e a série é exportada em `patches/servo/` (ADR-0004), upstreamável em
  forma. Histórico: uma issue foi aberta em 2026-12-05
  (servo/servo#50537) e **retirada na mesma data** por decisão humana
  (ADR-0010; evidência: `docs/evidence/S4a/issue-withdrawn.txt`, rascunho
  marcado como RETIRADA em `docs/spikes/S4a/upstream-issue.md`).
- Patches vivem em `third_party/servo` (branch `shellkit/patches`) e são
  exportados para `patches/servo/` (ADR-0004); `referecias/` nunca é
  editado.

## O que mudaria o veredito

- Se o WebRender exigir que a textura externa nasça **exatamente** no
  contexto GL do renderBackend (e não em contexto compartilhado), a rota A
  continua viável, mas o S3 (contexto EGL compartilhado) passa a ser
  pré-requisito bloqueante do S4b — risco já registrado no ROADMAP
  ("Compartilhar contexto GL entre Smithay e WebRender").
- Se a variante de handler não for viável como proposta, o plano B é patch
  local mantido em `third_party/` — e desde o ADR-0010 (2026-12-05) o patch
  local é o **único** plano: não há consulta upstream (sem issue/PR).

## Impacto no spec

- Confirma a leitura conservadora da restrição 1 como viável: informação
  para o ADR-0001 (gate G1). Nenhuma correção de spec necessária.
- S4b pode ser planejado (não iniciado) assim que o humano aprovar o
  ADR-0001.