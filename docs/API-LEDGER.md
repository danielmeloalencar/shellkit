# API-LEDGER

Entradas no formato da SPEC seção 14: `| símbolo | projeto@SHA | arquivo | assinatura normalizada | linha (informativa) | consulta (ferramenta e comando) | verificado em (data) |`.

Chave: arquivo + símbolo (+ assinatura normalizada). A coluna linha é
informativa; `tools/api-check.sh --verify-ledger` confere e imprime correções.
Células não contêm `|` (o parser do api-check separa por `|`).

SHA abreviado: servo `b58f3fe6`, smithay `57e69728` (cheios em `docs/PINS.md`).
Registry do cargo: `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/`.

## Servo@b58f3fe6 — verificados em 2026-12-05 (grep -n / codegraph explore / leitura direta)

| símbolo | projeto@SHA | arquivo | assinatura normalizada | linha | consulta | verificado em |
|---|---|---|---|---|---|---|
| `trait RenderingContext` | servo@b58f3fe6 | referecias/servo/components/shared/paint/rendering_context.rs | `pub trait RenderingContext` | 34 | grep -n | 2026-12-05 |
| `RenderingContext::read_to_image` | servo@b58f3fe6 | referecias/servo/components/shared/paint/rendering_context.rs | `fn read_to_image(&self, source_rectangle: DeviceIntRect) -> Option<RgbaImage>` | 45 | grep -n | 2026-12-05 |
| `RenderingContext::gleam_gl_api` | servo@b58f3fe6 | referecias/servo/components/shared/paint/rendering_context.rs | `fn gleam_gl_api(&self) -> Rc<dyn gleam::gl::Gl>` | 63 | grep -n | 2026-12-05 |
| `RenderingContext::glow_gl_api` | servo@b58f3fe6 | referecias/servo/components/shared/paint/rendering_context.rs | `fn glow_gl_api(&self) -> Arc<glow::Context>` | 65 | grep -n | 2026-12-05 |
| `RenderingContext::create_texture` | servo@b58f3fe6 | referecias/servo/components/shared/paint/rendering_context.rs | `fn create_texture(&self, _surface: Surface) -> Option<(SurfaceTexture, u32, UntypedSize2D<i32>)>` (default `None`) | 68 | grep -n + leitura | 2026-12-05 |
| `RenderingContext::refresh_driver` | servo@b58f3fe6 | referecias/servo/components/shared/paint/rendering_context.rs | `fn refresh_driver(&self) -> Option<Rc<dyn RefreshDriver>>` (default `None`) | 84 | grep -n | 2026-12-05 |
| `PaintAPI::generate_image_key_blocking` | servo@b58f3fe6 | referecias/servo/components/shared/paint/lib.rs | `pub fn generate_image_key_blocking(&self, webview_id: WebViewId) -> Option<ImageKey>` | 372 | grep -n + codegraph explore | 2026-12-05 |
| `PaintAPI::add_image` | servo@b58f3fe6 | referecias/servo/components/shared/paint/lib.rs | `pub fn add_image(&self, key: ImageKey, descriptor: ImageDescriptor, data: SerializableImageData, is_animated_image: bool)` | 392 | grep -n + codegraph explore | 2026-12-05 |
| `trait WebRenderExternalImageApi` | servo@b58f3fe6 | referecias/servo/components/shared/paint/lib.rs | `fn lock(&mut self, id: u64) -> (ExternalImageSource<'_>, UntypedSize2D<i32>)` e `fn unlock(&mut self, id: u64)` | 553 | grep -n + codegraph explore (fonte verbatim) | 2026-12-05 |
| `enum WebRenderImageHandlerType` | servo@b58f3fe6 | referecias/servo/components/shared/paint/lib.rs | variantes `WebGl`, `Media`, `WebGpu` (conjunto fechado) | 560 | grep -n + codegraph explore | 2026-12-05 |
| `WebRenderExternalImageIdManager::next_id` | servo@b58f3fe6 | referecias/servo/components/shared/paint/lib.rs | `pub fn next_id(&mut self, handler_type: WebRenderImageHandlerType) -> ExternalImageId` | 581 | grep -n + codegraph explore | 2026-12-05 |
| `enum SerializableImageData` | servo@b58f3fe6 | referecias/servo/components/shared/paint/lib.rs | variantes `Raw(GenericSharedMemory)` e `External(ExternalImageData)` | 755 (variant External em 761) | grep -n | 2026-12-05 |
| `WebRenderExternalImageHandlers::set_handler` | servo@b58f3fe6 | referecias/servo/components/shared/paint/lib.rs | `pub fn set_handler(&mut self, handler: Box<dyn WebRenderExternalImageApi>, handler_type: WebRenderImageHandlerType)` | 626 | codegraph explore (fonte verbatim) | 2026-12-05 |
| `Servo::initialize_gl_accelerated_media` | servo@b58f3fe6 | referecias/servo/components/servo/servo.rs | `pub fn initialize_gl_accelerated_media(display: NativeDisplay, api: GlApi, context: GlContext)` | 1167 | grep -n + leitura | 2026-12-05 |
| `Servo::spin_event_loop` | servo@b58f3fe6 | referecias/servo/components/servo/servo.rs | `pub fn spin_event_loop(&self)` | 1176 | grep -n | 2026-12-05 |
| `reexport do crate servo WindowRenderingContext` | servo@b58f3fe6 | referecias/servo/components/servo/lib.rs | `pub use paint_api::rendering_context::{OffscreenRenderingContext, RenderingContext, SoftwareRenderingContext, WindowRenderingContext};` (bloco 82-84; sem acesso do embedder a handlers externos) | 82 | grep -n + leitura | 2026-12-05 |
| `Painter::update_images` | servo@b58f3fe6 | referecias/servo/components/paint/painter.rs | `ImageUpdate::AddImage(key, description, data, is_animated_image) => txn.add_image(...)` | 1165 | grep -n + leitura | 2026-12-05 |
| `Painter::new` | servo@b58f3fe6 | referecias/servo/components/paint/painter.rs | `external_image_handlers.set_handler(image_handler, WebRenderImageHandlerType::WebGl)` etc.; `webrender_renderer.set_external_image_handler(external_image_handlers)` | 155 (handlers 165-186, set_external_image_handler 270) | grep -n + leitura | 2026-12-05 |
| `impl WebRenderExternalImageApi for WebGLExternalImages` | servo@b58f3fe6 | referecias/servo/components/paint/webrender_external_images.rs | `fn lock(&mut self, id: u64) -> (ExternalImageSource<'_>, Size2D<i32>)` retorna `ExternalImageSource::NativeTexture(texture_id)`; `lock_swap_chain` (:42) usa `swap_chains.get(id).take_surface()` + `rendering_context.create_texture(front_buffer)` (importa surfman `SurfaceTexture` como textura GL) | 82 | grep -n + codegraph explore (fonte verbatim) | 2026-12-05 |
| `impl WebRenderExternalImageApi for GLPlayerExternalImages` | servo@b58f3fe6 | referecias/servo/components/media/media-thread/lib.rs | (bridge com GLPlayerThread; impl inerente em :205) | 214 | grep -n | 2026-12-05 |
| `impl WebRenderExternalImageApi for WebGpuExternalImages` | servo@b58f3fe6 | referecias/servo/components/webgpu/canvas_context.rs | (bridge com webgpu_image_map; impl inerente em :314) | 323 | grep -n | 2026-12-05 |
| `WindowGLContext::initialize_image_handler` | servo@b58f3fe6 | referecias/servo/components/media/media-thread/lib.rs | `pub fn initialize_image_handler(external_image_handlers: &mut WebRenderExternalImageHandlers)` (registra handler Media) | 146 | codegraph explore (fonte verbatim) | 2026-12-05 |
| `display_list::visit_image` | servo@b58f3fe6 | referecias/servo/components/layout/display_list/mod.rs | `fn visit_image(...)`; usa `fragment.image_key` e chama `self.wr().push_image(...)` | 933 (push em 959) | grep -n | 2026-12-05 |
| `ImageFragment.image_key` | servo@b58f3fe6 | referecias/servo/components/layout/fragment_tree/fragment.rs | `pub image_key: Option<ImageKey>` | 150 | grep -n | 2026-12-05 |
| `CanvasInfo::source` | servo@b58f3fe6 | referecias/servo/components/layout/replaced.rs | `pub source: Option<ImageKey>` (struct CanvasInfo em :129) | 130 | grep -n | 2026-12-05 |
| `VideoInfo::image_key` | servo@b58f3fe6 | referecias/servo/components/layout/replaced.rs | `pub image_key: Option<ImageKey>` (struct VideoInfo em :147) | 149 | grep -n | 2026-12-05 |
| `LayoutNode::as_canvas` / `as_video` | servo@b58f3fe6 | referecias/servo/components/layout/dom.rs | `fn as_canvas(&self) -> Option<(CanvasInfo, PhysicalSize<f64>)>` / `fn as_video(&self) -> Option<(VideoInfo, Option<PhysicalSize<f64>>)>` | 650 / 633 | grep -n + leitura | 2026-12-05 |
| `HTMLCanvasElement` | servo@b58f3fe6 | referecias/servo/components/script/dom/html/embedded_content/htmlcanvaselement.rs | `let get_image_key = \|\| self.owner_window().image_cache().get_image_key();` … `rendering_context.set_image_key(image_key);` | 208-222 | grep -n + leitura | 2026-12-05 |
| `MediaFrameRenderer` | servo@b58f3fe6 | referecias/servo/components/script/dom/html/embedded_content/media_elements/media_frame_renderer.rs | struct em :72; registro externo de frames com `self.paint_api.generate_image_key_blocking(self.webview_id)` e `SerializableImageData::External(ExternalImageData { id: ExternalImageId(glplayer_id), channel_index: 0, image_type: ExternalImageType::TextureHandle(texture_target), normalized_uvs: false })` em :274, :297, :322, :345 | 72 | grep -n + codegraph explore | 2026-12-05 |
| `webgl_thread::external_image_data` | servo@b58f3fe6 | referecias/servo/components/webgl/webgl_thread.rs | `ExternalImageData { id: ExternalImageId(context_id.0), channel_index: 0, image_type: ExternalImageType::TextureHandle(image_buffer_kind), normalized_uvs: false }`; `handle_set_image_key` chama `paint_api.add_image` | 1005 (handler 1031) | grep -n + leitura | 2026-12-05 |

## webrender_api@0.70.0 (registry; versão do `Cargo.lock` do servo :12134) — verificados em 2026-12-05

| símbolo | projeto@SHA | arquivo | assinatura normalizada | linha | consulta | verificado em |
|---|---|---|---|---|---|---|
| `struct ImageKey` | webrender_api@0.70.0 | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/webrender_api-0.70.0/src/image.rs | `pub struct ImageKey(pub IdNamespace, pub u32)` | 25 | grep -n | 2026-12-05 |
| `struct ExternalImageId` | webrender_api@0.70.0 | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/webrender_api-0.70.0/src/image.rs | `pub struct ExternalImageId(pub u64)` | 93 | grep -n | 2026-12-05 |
| `enum ExternalImageSource` | webrender_api@0.70.0 | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/webrender_api-0.70.0/src/image.rs | `RawData(&'a [u8])`, `NativeTexture(u32)`, `Invalid` | 96 | grep -n + leitura | 2026-12-05 |
| `trait ExternalImageHandler` | webrender_api@0.70.0 | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/webrender_api-0.70.0/src/image.rs | `fn lock(&mut self, key: ExternalImageId, channel_index: u8, is_composited: bool) -> ExternalImage` e `fn unlock(&mut self, key: ExternalImageId, channel_index: u8)` | 124 | grep -n + leitura | 2026-12-05 |
| `enum ImageBufferKind` | webrender_api@0.70.0 | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/webrender_api-0.70.0/src/image.rs | `Texture2D = 0`, `TextureRect = 1`, `TextureExternal = 2`, `TextureExternalBT709 = 3` | 137 | grep -n + leitura | 2026-12-05 |
| `enum ExternalImageType` | webrender_api@0.70.0 | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/webrender_api-0.70.0/src/image.rs | `TextureHandle(ImageBufferKind)`, `Buffer` | 161 | grep -n + leitura | 2026-12-05 |
| `struct ExternalImageData` | webrender_api@0.70.0 | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/webrender_api-0.70.0/src/image.rs | `pub id: ExternalImageId`, `pub channel_index: u8`, `pub image_type: ExternalImageType`, `pub normalized_uvs: bool` | 171 | grep -n + leitura | 2026-12-05 |
| `DisplayListBuilder::push_image` | webrender_api@0.70.0 | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/webrender_api-0.70.0/src/display_list.rs | `pub fn push_image(&mut self, common: &di::CommonItemProperties, bounds: LayoutRect, image_rendering: di::ImageRendering, alpha_type: di::AlphaType, key: ImageKey, color: ColorF)` → `DisplayItem::Image(ImageDisplayItem { image_key, ... })` | 1195 | grep -n + leitura | 2026-12-05 |

## Pendentes de reconferência (linhas lidas na SPEC 3.4/3.5 em 2026-12-04)

Entradas da SPEC ainda **não reconferidas** no checkout (não usar em código
antes de reconferir + registrar aqui): `ServoBuilder`, `Servo::build`,
`WebViewBuilder`, `WebView` (paint/resize/load/notify_input_event/…),
`UserContentManager`/`UserScript`, `trait WebViewDelegate`, `trait
ProtocolHandler`, `ProtocolRegistry::register`, `trait RefreshDriver`,
`InputEvent::Ime`/`ImeEvent`, acessibilidade (`forward_accessibility_action`,
`set_accessibility_active`), e todas as entradas Smithay (`EGLContext::new_shared`,
`GlesRenderer::new`, `ImportDma`, `Bind`, `GlesTexture::from_raw`, `ExportMem`,
`Dmabuf`, `ForeignToplevelListState`, `IdleNotifierState`,
`SessionLockManagerState`, `IdleInhibitManagerState`, `WlrLayerShellState`,
`XdgActivationState`).

Spot-checks de hoje corroboraram as linhas da SPEC onde conferidas
(bloco `RenderingContext` em rendering_context.rs 34/45/63/65/84;
paint/lib.rs 372/392/553/560/581/761; servo.rs 1167/1176) — nenhuma
divergência encontrada até agora. Reconferência completa fica para
`tools/api-check.sh --verify-ledger` + leitura dedicada antes do primeiro
código (M1).
## Entradas adicionais do S4a (2026-12-05)

| símbolo | projeto@SHA | arquivo | assinatura normalizada | linha | consulta | verificado em |
|---|---|---|---|---|---|---|
| `webrender renderer NativeTexture` | webrender@0.70.1 | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/webrender-0.70.1/src/renderer/external_image.rs | `ExternalImageSource::NativeTexture(texture_id)` vira `ExternalTexture::new(texture_id, texture_target, ...)` após `device.reset_state()` — o id GL é usado no contexto GL do próprio renderBackend do WebRender (precisa estar no mesmo grupo de compartilhamento) | 45 | grep -n + leitura | 2026-12-05 |
| `smithay EGLDisplay has_import_dmabuf` | smithay@57e69728 | referecias/smithay/src/backend/egl/display.rs | `has_import_dmabuf = extensions.iter().any(\|s\| s == "EGL_EXT_image_dma_buf_import")`; uso em `import_dmabuf`-like (:747-:895) | 135 | grep -n + leitura | 2026-12-05 |
| `smithay glow ImportDmaWl` | smithay@57e69728 | referecias/smithay/src/backend/renderer/glow.rs | `use crate::backend::renderer::{ImportDmaWl, ImportMemWl};` (trait de importação de buffers Wayland no renderer GL) | 7 | grep -n | 2026-12-05 |

FATO NEGATIVO (fora da tabela, pois não é símbolo): surfman 0.14.0 **não**
importa dmabuf — `grep -rli "dmabuf\|ImportDma\|import_dma"` em todo
`~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/surfman-0.14.0/src/`
não retorna arquivo (verificado em 2026-12-05). Relevante para a rota B do
S4a e para o plano B do S3.
