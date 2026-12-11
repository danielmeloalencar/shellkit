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
antes de reconferir + registrar aqui): ~~`ServoBuilder`, `Servo::build`,
`WebViewBuilder`, `WebView` (paint/resize/load/notify_input_event/…),
`trait WebViewDelegate`, `trait ProtocolHandler`, `ProtocolRegistry::register`~~
(**reconferidos em 2026-12-05, pré-código do S1 — ver seção
"Reconferência pré-código do S1"**), `UserContentManager`/`UserScript`,
`trait RefreshDriver` (**reconferido no S1**), `InputEvent::Ime`/`ImeEvent`
(**reconferido no S1**), acessibilidade (`forward_accessibility_action`,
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

## Reconferência pré-código do S1 (2026-12-05)

Todas conferidas no checkout pinado (servo@b58f3fe6) ou na fonte do crate no
registry, na versão do lock de quem usa (calloop-0.14.5, presente no cache
conforme `docs/PINS.md`). Consulta: codegraph MCP (fonte verbatim) +
`grep -n`/`sed` para linha exata.

| símbolo | projeto@SHA | arquivo | assinatura normalizada | linha | consulta | verificado em |
|---|---|---|---|---|---|---|
| `struct Servo` | servo@b58f3fe6 | referecias/servo/components/servo/servo.rs | `pub struct Servo(Rc<ServoInner>)` (`Clone`) | 995 | codegraph explore | 2026-12-05 |
| `struct ServoBuilder` | servo@b58f3fe6 | referecias/servo/components/servo/servo.rs | `pub struct ServoBuilder { opts: Option<Box<Opts>>, preferences: Option<Box<Preferences>>, event_loop_waker: Box<dyn EventLoopWaker>, protocol_registry: ProtocolRegistry }`; `Default` em :1564 | 1557 | codegraph explore | 2026-12-05 |
| `ServoBuilder::build` | servo@b58f3fe6 | referecias/servo/components/servo/servo.rs | `pub fn build(self) -> Servo` | 1576 | codegraph explore | 2026-12-05 |
| `ServoBuilder::event_loop_waker` | servo@b58f3fe6 | referecias/servo/components/servo/servo.rs | `pub fn event_loop_waker(mut self, event_loop_waker: Box<dyn EventLoopWaker>) -> Self` | 1590 | codegraph explore | 2026-12-05 |
| `ServoBuilder::protocol_registry` | servo@b58f3fe6 | referecias/servo/components/servo/servo.rs | `pub fn protocol_registry(mut self, protocol_registry: ProtocolRegistry) -> Self` | 1595 | codegraph explore | 2026-12-05 |
| `ServoBuilder::opts` / `preferences` | servo@b58f3fe6 | referecias/servo/components/servo/servo.rs | `pub fn opts(mut self, opts: Opts) -> Self` (:1580); `pub fn preferences(mut self, preferences: Preferences) -> Self` (:1585) | 1580 | codegraph explore | 2026-12-05 |
| `struct WebView` | servo@b58f3fe6 | referecias/servo/components/servo/webview.rs | `pub struct WebView(Rc<RefCell<WebViewInner>>)` (`Clone`, `PartialEq`) | 87 | codegraph explore + grep -n | 2026-12-05 |
| `WebView::set_focused` | servo@b58f3fe6 | referecias/servo/components/servo/webview.rs | `pub fn set_focused(&self, focused: bool)` | 437 | grep -n + sed | 2026-12-05 |
| `WebView::resize` | servo@b58f3fe6 | referecias/servo/components/servo/webview.rs | `pub fn resize(&self, new_size: PhysicalSize<u32>)` | 473 | grep -n + sed | 2026-12-05 |
| `WebView::show` / `hide` | servo@b58f3fe6 | referecias/servo/components/servo/webview.rs | `pub fn show(&self)` (:508); `pub fn hide(&self)` (:516) | 508 | grep -n | 2026-12-05 |
| `WebView::notify_theme_change` | servo@b58f3fe6 | referecias/servo/components/servo/webview.rs | `pub fn notify_theme_change(&self, theme: Theme)` | 524 | grep -n | 2026-12-05 |
| `WebView::load` | servo@b58f3fe6 | referecias/servo/components/servo/webview.rs | `pub fn load(&self, url: Url)` | 537 | grep -n + sed | 2026-12-05 |
| `WebView::notify_scroll_event` | servo@b58f3fe6 | referecias/servo/components/servo/webview.rs | `pub fn notify_scroll_event(&self, scroll: Scroll, point: WebViewPoint)` | 622 | grep -n | 2026-12-05 |
| `WebView::notify_input_event` | servo@b58f3fe6 | referecias/servo/components/servo/webview.rs | `pub fn notify_input_event(&self, event: InputEvent) -> InputEventId` | 634 | grep -n + sed | 2026-12-05 |
| `WebView::paint` | servo@b58f3fe6 | referecias/servo/components/servo/webview.rs | `pub fn paint(&self)` (chama `servo().paint().render(self.id())`) | 739 | grep -n + sed | 2026-12-05 |
| `WebView::evaluate_javascript` | servo@b58f3fe6 | referecias/servo/components/servo/webview.rs | `pub fn evaluate_javascript<T: ToString>(&self, script: T, callback: impl FnOnce(Result<JSValue, JavaScriptEvaluationError>) + 'static)` | 750 | grep -n + sed | 2026-12-05 |
| `WebView::take_screenshot` | servo@b58f3fe6 | referecias/servo/components/servo/webview.rs | `pub fn take_screenshot(&self, rect: Option<WebViewRect>, callback: impl FnOnce(Result<RgbaImage, ScreenshotCaptureError>) + 'static)` — só dev (restrição 3) | 779 | grep -n + sed | 2026-12-05 |
| `struct WebViewBuilder` | servo@b58f3fe6 | referecias/servo/components/servo/webview.rs | `pub struct WebViewBuilder` (:1132); `new(servo: &Servo, rendering_context: Rc<dyn RenderingContext>) -> Self` (:1151); `delegate(Rc<dyn WebViewDelegate>)` (:1179); `url(Url)` (:1185); `hidpi_scale_factor(Scale<f32, DeviceIndependentPixel, DevicePixel>)` (:1191); `user_content_manager(Rc<UserContentManager>)` (:1202); `build(self) -> WebView` (:1233) | 1132 | codegraph explore | 2026-12-05 |
| `trait WebViewDelegate` | servo@b58f3fe6 | referecias/servo/components/servo/webview_delegate.rs | `pub trait WebViewDelegate` (:931): `screen_geometry(&self, WebView) -> Option<ScreenGeometry>` (:935), `notify_cursor_changed(&self, WebView, Cursor)` (:957), `notify_new_frame_ready(&self, WebView)` (:962), `notify_crashed(&self, WebView, reason: String, backtrace: Option<String>)` (:985), `request_navigation(&self, WebView, NavigationRequest)` (:998), `load_web_resource(&self, WebView, WebResourceLoad)` (:1080), `show_notification(&self, WebView, Notification)` (:1083), `show_console_message(&self, WebView, ConsoleLogLevel, String)` (:1087) | 931 | grep -n + sed | 2026-12-05 |
| `struct SoftwareRenderingContext` | servo@b58f3fe6 | referecias/servo/components/shared/paint/rendering_context.rs | `pub struct SoftwareRenderingContext` (:296); `new(size: PhysicalSize<u32>) -> Result<Self, Error>` (:303); `new_with_refresh_driver(size, refresh_driver: Rc<dyn RefreshDriver>) -> Result<Self, Error>` (:307); usa surfman (campo `surfman_rendering_info`) | 296 | codegraph explore + sed | 2026-12-05 |
| `trait EventLoopWaker` | servo@b58f3fe6 | referecias/servo/components/shared/embedder/lib.rs | `pub trait EventLoopWaker: 'static + Send + Sync` (:241); `fn wake(&self)` (:249) | 241 | grep -n | 2026-12-05 |
| `trait RefreshDriver` | servo@b58f3fe6 | referecias/servo/components/shared/embedder/lib.rs | `pub trait RefreshDriver` (:289); `fn observe_next_frame(&self, start_frame_callback: Box<dyn Fn() + Send + 'static>)` (:296) | 289 | grep -n | 2026-12-05 |
| `enum InputEvent` | servo@b58f3fe6 | referecias/servo/components/shared/embedder/input_events.rs | `pub enum InputEvent` (:53); variante `Ime(ImeEvent)` (:57) | 53 | grep -n + sed | 2026-12-05 |
| `enum ImeEvent` | servo@b58f3fe6 | referecias/servo/components/shared/embedder/input_events.rs | `pub enum ImeEvent` (:431): `Update(String, Option<(usize, usize)>)` (preedit + seleção), `Commit(String)`, `DeleteSurrounding { before: usize, after: usize }`, `Dismissed`; `is_terminating(&self) -> bool` | 431 | grep -n + sed | 2026-12-05 |
| reexport do crate servo (embedder) | servo@b58f3fe6 | referecias/servo/components/servo/lib.rs | `pub use embedder_traits::{submit_resource_reader, *};` (:70 — traz `EventLoopWaker`, `InputEvent`, `ImeEvent`, `RefreshDriver`, `InputEventId` etc.); `pub use crate::servo::{Servo, ServoBuilder};` (:118); `pub use crate::webview::{WebView, WebViewBuilder};` (:122); bloco com `WebViewDelegate` (:127). servoshell importa tudo de `servo::{...}` (ports/servoshell/running_app_state.rs:30-38) | 70 | grep -n + leitura | 2026-12-05 |
| `struct ProtocolRegistry` | servo@b58f3fe6 | referecias/servo/components/net/protocols/mod.rs | `pub struct ProtocolRegistry` (:76); `register(&mut self, scheme: &str, handler: impl ProtocolHandler + 'static) -> Result<(), ProtocolRegisterError>` (:104) — recusa `FORBIDDEN_SCHEMES` (http/https/chrome/about etc.) | 76 | grep -n + sed | 2026-12-05 |
| `trait ProtocolHandler` | servo@b58f3fe6 | referecias/servo/components/net/protocols/mod.rs | `pub trait ProtocolHandler: Send + Sync` | 38 | grep -n + sed | 2026-12-05 |
| calloop `make_ping` | calloop@0.14.5 | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/calloop-0.14.5/src/sources/ping.rs | `pub fn make_ping() -> std::io::Result<(Ping, PingSource)>` (:42); `Ping` cloneável pinga o loop, `PingSource` entra no loop; doc: "simple way of waking up the event loop from an other part of your program" (:7); é o que embasa o `LoopSignal` (:8) | 42 | grep -n + leitura | 2026-12-05 |
| calloop `LoopSignal` | calloop@0.14.5 | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/calloop-0.14.5/src/loop_logic.rs | `#[derive(Clone)] pub struct LoopSignal` (:819); `pub fn stop(&self)` (:838); `pub fn wakeup(&self)` (:848 — "sends a dummy event ... making the wait return early") | 819 | grep -n + sed | 2026-12-05 |

Nota do S1 (passo 4): o mecanismo de acordar o calloop a partir de outra
thread é `Ping`/`make_ping` (ou `LoopSignal::wakeup`, que o usa por baixo) —
confirmado na fonte do calloop 0.14.5, item antes NÃO VERIFICADO na SPEC
(seção 3.x, linha do `shellkitd`). O `EventLoopWaker` do Servo recebe um
`Box<dyn EventLoopWaker>` cujo `wake` pode chamar `Ping::ping`/`LoopSignal::
wakeup` (ambos `Send + Sync`/`Clone`).

**Correção de caminho (aprendida no código do S1):** o módulo `sources` é
privado; o glob `pub use self::sources::*;` (calloop-0.14.5 lib.rs:153)
expõe `ping` na RAIZ: o caminho público é `calloop::ping::make_ping`, não
`calloop::sources::ping::make_ping` (compiler E0603).

## S1 passos 4–6 (2026-12-05)

APIs adicionalmente usadas pelo harness (calloop como loop mestre, IME,
reinício). Todas conferidas na fonte do crate/checkout na versão do lock.

| `calloop EventLoop::try_new` | calloop@0.14.5 | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/calloop-0.14.5/src/loop_logic.rs | `impl<'l, Data> EventLoop<'l, Data> { pub fn try_new() -> crate::Result<Self> }` (:404-407); `EventLoop<'l, Data>` tem parâmetro de vida (bound `+ 'l` em `insert_source`, :101-108) | 404 | grep -n + sed | 2026-12-05 |
| `calloop EventLoop::handle` | calloop@0.14.5 | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/calloop-0.14.5/src/loop_logic.rs | `pub fn handle(&self) -> LoopHandle<'l, Data>` (:434) | 434 | grep -n | 2026-12-05 |
| `calloop LoopHandle::insert_source` | calloop@0.14.5 | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/calloop-0.14.5/src/loop_logic.rs | `pub fn insert_source<S, F>(&self, source: S, callback: F) -> Result<RegistrationToken, InsertError<S>> where S: EventSource + 'l, F: FnMut(S::Event, &mut S::Metadata, &mut Data) -> S::Ret + 'l` (:101-108) — callback pode BORRAR (bound `'l`, não `'static`) | 101 | grep -n + sed | 2026-12-05 |
| `calloop EventLoop::dispatch` | calloop@0.14.5 | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/calloop-0.14.5/src/loop_logic.rs | `pub fn dispatch<D: Into<Option<Duration>>>(&mut self, timeout: D, data: &mut Data) -> crate::Result<()>` (:627-635); doc: "waiting at most `timeout` every time" — timeout POR dispatch, não orçamento total | 627 | grep -n + sed | 2026-12-05 |
| `calloop EventLoop::run` | calloop@0.14.5 | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/calloop-0.14.5/src/loop_logic.rs | `pub fn run<F, D: Into<Option<Duration>>>(&mut self, timeout: D, data: &mut Data, cb: F) -> crate::Result<()> where F: FnMut(&mut Data)` (:657-672); LAÇO: `while !stop { dispatch(timeout); cb(); }` — com eventos frequentes o `run` NÃO retorna; o S1 usa `dispatch` em ciclo com deadline próprio (lição registrada no REPORT) | 657 | grep -n + sed | 2026-12-05 |
| `calloop EventLoop::get_signal` | calloop@0.14.5 | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/calloop-0.14.5/src/loop_logic.rs | `pub fn get_signal(&self) -> LoopSignal` (:641-645); exemplo do próprio crate: `struct EventLoopWaker(LoopSignal)` (:692) | 641 | grep -n + sed | 2026-12-05 |
| calloop `Ping::ping` | calloop@0.14.5 | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/calloop-0.14.5/src/sources/ping/eventfd.rs | `impl Ping { pub fn ping(&self) }` (:177-183 — impl Linux/eventfd; não há `send()`, método é `ping`) | 177 | grep -rn + sed | 2026-12-05 |
| gatilho de `notify_crashed` | servo@b58f3fe6 | referecias/servo/components/servo/servo.rs | `ConstellationToEmbedderMsg::Panic(webview_id, reason, backtrace)` ⇒ `webview.delegate().notify_crashed(webview, reason, backtrace)` (:939-945); único gatilho — em processo único não há rota pública limpa para dispará-lo | 939 | grep -rn + sed | 2026-12-05 |
| rustls provider default | rustls@0.23.46 (lock do Servo) | referecias/servo/ports/servoshell/lib.rs | `rustls::crypto::aws_lc_rs::default_provider().install_default()` (:44-48, `init_crypto`); obrigatório antes de `Servo::build` porque `prewarm_tls` acessa o conector, que panifica sem provider (components/net/connector.rs:400-411) | 44 | grep -n + sed | 2026-12-05 |

## S2 reconferência pré-código (2026-12-05)

Métodos do `ProtocolHandler` e tipos de request/response usados pela ponte
`shell://`. Todos no checkout pinado (servo@b58f3fe6), conferidos com
`grep -n` + `sed`.

| `ProtocolHandler::load` | servo@b58f3fe6 | referecias/servo/components/net/protocols/mod.rs | `fn load<'a>(&'a self, request: &'a mut Request, done_chan: &mut DoneChannel, context: &FetchContext) -> FutureResponse<'a>` (:51-57); `type FutureResponse<'a> = Pin<Box<dyn Future<Output = Response> + Send + 'a>>` (:32) | 51 | grep -n + sed | 2026-12-05 |
| `ProtocolHandler::is_fetchable` | servo@b58f3fe6 | referecias/servo/components/net/protocols/mod.rs | `fn is_fetchable(&self) -> bool` (:61-63; default `false` — doc: permite `fetch()` sem no-cors) | 61 | grep -n + sed | 2026-12-05 |
| `ProtocolHandler::is_secure` | servo@b58f3fe6 | referecias/servo/components/net/protocols/mod.rs | `fn is_secure(&self) -> bool` (:70-72; default `false`; só bypass de mixed content) | 70 | grep -n + sed | 2026-12-05 |
| template handler `data:` | servo@b58f3fe6 | referecias/servo/components/net/protocols/data.rs | handler mínimo: `Response::new(url, ResourceFetchTiming::new(request.timing_type()))` + `*response.body.lock() = ResponseBody::Done(bytes)` + header Content-Type + `HttpStatus::default()`; `is_fetchable -> true` | 20 | leitura integral | 2026-12-05 |
| `struct Request` (campos) | servo@b58f3fe6 | referecias/servo/components/shared/net/request.rs | `pub struct Request` (:852): `pub method: Method` (:859), `pub headers: HeaderMap` (:863), `pub body: Option<RequestBody>` (:867); `pub fn current_url(&self) -> ServoUrl` (:1004) | 852 | grep -n + sed | 2026-12-05 |
| `struct RequestBody` | servo@b58f3fe6 | referecias/servo/components/shared/net/request.rs | `pub struct RequestBody` (:369): stream IPC — `pub fn clone_stream(&self) -> Arc<Mutex<Option<IpcSender<BodyChunkRequest>>>>`; `enum BodySource { Null, Object }` (:331) | 369 | grep -n + sed | 2026-12-05 |
| `enum BodyChunkRequest` / `BodyChunkResponse` | servo@b58f3fe6 | referecias/servo/components/shared/net/request.rs | `BodyChunkRequest { Connect(IpcSender<BodyChunkResponse>), Extract(IpcReceiver<BodyChunkRequest>), Chunk }` (:354-361); `BodyChunkResponse { Chunk(GenericSharedMemory), Done, Error }` (:339-347 — `Error` existe: stream falhou, terminar fetch) | 354 | grep -n + sed | 2026-12-05 |

## S3 — zero-copy, frame clock, topologia (adicionado em 2026-12-05)

> Fontes externas (`gleam`/`glow`/`surfman`) consultadas no checkout materializado por `cargo vendor --locked vendor` em `vendor/` (versões do `Cargo.lock`: gleam 0.15.1, glow 0.17.0, surfman 0.14.0). Consulta R9.5; `vendor/` é gerado/ignorado.

| `EGLContext::new_shared` | smithay@1a14fbc4 | referecias/smithay/src/backend/egl/context.rs | `pub fn new_shared(display: &EGLDisplay, share: &EGLContext) -> Result<EGLContext, Error>` (configless, compartilha recursos com `share`; SAFE) | 168 | sed -n | 2026-12-05 |
| `EGLContext::make_current` | smithay@1a14fbc4 | referecias/smithay/src/backend/egl/context.rs | `pub unsafe fn make_current(&self) -> Result<(), MakeCurrentError>` (torna current sem surface; usado para criar/carregar GL no thread atual) | 373 | sed -n | 2026-12-05 |
| `EGLContext::display` | smithay@1a14fbc4 | referecias/smithay/src/backend/egl/context.rs | `pub fn display(&self) -> &Arc<EGLDisplayHandle>` | 445 | rg -n "pub fn display" | 2026-12-05 |
| `EGLContext::config_id` | smithay@1a14fbc4 | referecias/smithay/src/backend/egl/context.rs | `pub fn config_id(&self) -> ffi::egl::types::EGLConfig` | 440 | rg -n "pub fn config_id" | 2026-12-05 |
| `EGLContext::pixel_format` | smithay@1a14fbc4 | referecias/smithay/src/backend/egl/context.rs | `pub fn pixel_format(&self) -> PixelFormat` | 469 | rg -n "pub fn pixel_format" | 2026-12-05 |
| `egl::get_proc_address` | smithay@1a14fbc4 | referecias/smithay/src/backend/egl/mod.rs | `pub fn get_proc_address(symbol: &str) -> *const c_void` (proc loader EGL) | 84 | sed -n | 2026-12-05 |
| `GlesRenderer::egl_context` | smithay@1a14fbc4 | referecias/smithay/src/backend/renderer/gles/mod.rs | `pub fn egl_context(&self) -> &EGLContext` (acesso ao EGLContext do renderer) | 1967 | rg -n "pub fn egl_context" | 2026-12-05 |
| `GlesRenderer::with_context` | smithay@1a14fbc4 | referecias/smithay/src/backend/renderer/gles/mod.rs | `pub fn with_context<F, R>(&mut self, func: F) -> Result<R, GlesError> where F: FnOnce(&Arc<Gles2>, &mut GlesTextureBindingCache) -> R` (acesso ao GL + torna contexto current internamente) | 562 | sed -n | 2026-12-05 |
| `GlesTexture::from_raw` | smithay@1a14fbc4 | referecias/smithay/src/backend/renderer/gles/texture.rs | `pub unsafe fn from_raw(renderer: &GlesRenderer, internal_format: Option<ffi::types::GLenum>, opaque: bool, tex: ffi::types::GLuint, size: Size<i32, BufferCoord>) -> GlesTexture` (importa textura GL externa; posse via destruction_callback do renderer — NÃO liberar a textura por fora) | 23 | sed -n | 2026-12-05 |
| `GlesFrame::render_texture_from_to` | smithay@1a14fbc4 | referecias/smithay/src/backend/renderer/gles/mod.rs | `fn render_texture_from_to(...) -> Result<(), GlesError>` (desenha textura para destino; via trait Frame) | 2768 | rg -n "fn render_texture_from_to" | 2026-12-05 |
| `WinitGraphicsBackend::renderer` | smithay@1a14fbc4 | referecias/smithay/src/backend/winit/mod.rs | `pub fn renderer(&mut self) -> &mut R` (aninhado; R=GlesRenderer no harness; acesso ao renderer/GL) | 309 | rg -n "pub fn renderer" | 2026-12-05 |
| `WinitGraphicsBackend::bind` | smithay@1a14fbc4 | referecias/smithay/src/backend/winit/mod.rs | `pub fn bind(&mut self) -> Result<... , SwapBuffersError>` (inicia frame) | 107 | rg -n "pub fn bind" | 2026-12-05 |
| `WinitGraphicsBackend::window_size` | smithay@1a14fbc4 | referecias/smithay/src/backend/winit/mod.rs | `pub fn window_size(&self) -> WindowSize` (`physical_size`, `scale_factor`) | 229 | rg -n "pub fn window_size" | 2026-12-05 |
| `gles2::ffi` (tipos GL) | smithay@1a14fbc4 | referecias/smithay/src/backend/egl/ffi.rs | módulo `ffi` reexporta tipos EGL/GLES (`types::GLuint`, `RGBA8`, etc.) usado por gles renderer | 1 | sed -n | 2026-12-05 |
| `gleam::gl::GlesFns::load_with` | gleam@0.15.1 | vendor/gleam/src/gles_fns.rs | `pub unsafe fn load_with<'a, F>(loadfn: F) -> Rc<dyn Gl> where F: FnMut(&str) -> *const c_void` (carrega GLES via proc loader) | 15 | sed -n vendor/gleam/src/gles_fns.rs | 2026-12-05 |
| `gleam::gl::GlFns::load_with` | gleam@0.15.1 | vendor/gleam/src/gl_fns.rs | `pub unsafe fn load_with<'a, F>(loadfn: F) -> Rc<dyn Gl> where F: FnMut(&str) -> *const c_void` | 15 | sed -n | 2026-12-05 |
| `glow::Context::from_loader_function` | glow@0.17.0 | vendor/glow/src/native.rs | `pub unsafe fn from_loader_function<F>(mut loader_function: F) -> Self where F: FnMut(&str) -> *const c_void` (GL context nativo; requer contexto current) | 117 | sed -n | 2026-12-05 |
| `glow::Context::from_loader_function_cstr` | glow@0.17.0 | vendor/glow/src/native.rs | `pub unsafe fn from_loader_function_cstr<F>(mut loader_function: F) -> Self where F: FnMut(&CStr) -> *const c_void` | 55 | sed -n | 2026-12-05 |
| `glow::HasContext::read_pixels` | glow@0.17.0 | vendor/glow/src/lib.rs | `unsafe fn read_pixels(&self, x: i32, y: i32, width: i32, height: i32, format: u32, gltype: u32, pixels: PixelPackData)`; implementação nativa chama `gl.ReadPixels` (:4327-4351); uso restrito ao controle negativo do gate, nunca à apresentação | 1882 | grep + sed -n nas fontes vendorizadas do lock | 2026-12-07 |
| `glow::PixelPackData::Slice` | glow@0.17.0 | vendor/glow/src/lib.rs | `pub enum PixelPackData<'a> { BufferOffset(u32), Slice(Option<&'a mut [u8]>) }` (:109-112) | 109 | sed -n na fonte vendorizada do lock | 2026-12-07 |
| `WinitEventLoop::dispatch_new_events` | smithay@1a14fbc4 | referecias/smithay/src/backend/winit/mod.rs | `pub fn dispatch_new_events<F>(&mut self, callback: F) -> PumpStatus where F: FnMut(WinitEvent)` (retorna `PumpStatus::Exit(i32)` quando a janela foi fechada; `Continue` caso contrário) | 475 | sed -n | 2026-12-05 |
| `winit::event_loop::pump_events::PumpStatus` | winit@0.31.0-beta.4 | vendor/winit-core/src/event_loop/pump_events.rs | `pub enum PumpStatus { Continue, Exit(i32) }` (:112-117); reexportado via `winit::event_loop` (`pub use winit_core::event_loop::*`, vendor/winit/src/event_loop.rs:17) | 112 | grep -rn vendor/ | 2026-12-05 |
| `Servo::RenderingContext` (uso real) | servo@b58f3fe6 | referecias/servo/components/shared/paint/rendering_context.rs | trait objeto de render (prepare_for_rendering/reset_framebuffer/size; `gl_api/gl_type`); implementações: `OffscreenRenderingContext`, `WindowRenderingContext` — S3 precisa de impl custom | 72 | sed -n | 2026-12-05 |
| `obtain_response_setup_router_callback` (dreno do corpo) | servo@b58f3fe6 | referecias/servo/components/net/http_loader.rs | `obtain_response_setup_router_callback` (:763-800): `Connect(body_chan)` + `Chunk`, depois recebe `BodyChunkResponse::Chunk(bytes)` no port; variante menor em `fetch/methods.rs` `handle_allowcert_request` (:1061-1098, recv único) | 763 | grep -rn + sed | 2026-12-05 |
| `struct Response` / campo body | servo@b58f3fe6 | referecias/servo/components/shared/net/response.rs | `pub struct Response` (:97); `pub body: Arc<Mutex<ResponseBody>>` (:109) — **compartilhável**: outro thread pode dar push no corpo; `Response::new(url, resource_timing)` (:140); `Response::network_error(e)` (:174) | 97 | grep -n + sed | 2026-12-05 |
| `enum ResponseBody` | servo@b58f3fe6 | referecias/servo/components/shared/net/response.rs | `Empty \| Receiving(Vec<u8>) \| Done(Vec<u8>)` (:47-53); `Receiving` = corpo ainda recebível (push posterior) | 47 | grep -n + sed | 2026-12-05 |
| `filemanager_thread` (streaming em partes) | servo@b58f3fe6 | referecias/servo/components/net/filemanager_thread.rs | handler blob retorna `ResponseBody::Receiving(vec![])` (`protocols/blob.rs:67`) e o filemanager dá push incrementais em `*res_body.lock()` num loop até `Done` (`:213-235`, `res_body: Arc<Mutex<ResponseBody>>` :213) — resposta a "ProtocolHandler entrega corpo em partes?" = SIM (fonte; validar empiricamente no S2) | 213 | grep -rn + sed | 2026-12-05 |
| `struct HttpStatus` | servo@b58f3fe6 | referecias/servo/components/shared/net/http_status.rs | `pub struct HttpStatus { code: u16, message: Vec<u8> }` (:17); `HttpStatus::new(code: StatusCode, message)` (:24); `HttpStatus::new_raw(code: u16, message)` (:33, panifica fora de 100..=599) — p/ 403: `new_raw(403, b"Forbidden".to_vec())` | 17 | grep -n + sed | 2026-12-05 |
| `WebViewDelegate::request_navigation` | servo@b58f3fe6 | referecias/servo/components/servo/webview_delegate.rs | `fn request_navigation(&self, _webview: WebView, _navigation_request: NavigationRequest)` (:998, default no-op); disparado por `ConstellationToEmbedderMsg::AllowNavigationRequest` (servo/servo.rs:873-886) | 998 | grep -n + sed | 2026-12-05 |
| `struct NavigationRequest` | servo@b58f3fe6 | referecias/servo/components/servo/webview_delegate.rs | `pub struct NavigationRequest { pub url: Url, .. }` (:32); `pub fn allow(mut self)` (:41); `pub fn deny(mut self)` (:51); Drop sem resposta ⇒ allow (:61-71) — SEMPRE responder | 32 | grep -n + sed | 2026-12-05 |
| `ProtocolRegistry::with_internal_protocols` | servo@b58f3fe6 | referecias/servo/components/net/protocols/mod.rs | `pub fn with_internal_protocols() -> Self` (:87-97): registry pré-populado com data/blob/file; ponto de partida recomendado para embutir handlers próprios (o S2 usa e registra `shell` sobre ele) | 87 | grep -n + sed | 2026-12-05 |
| ts-rs (gerador TS) | ts-rs@11.0.1 / 12.0.1 (registry local) | ~/.cargo/registry/cache/*/ts-rs-11.0.1.crate, ts-rs-12.0.1.crate | proc-macro `#[derive(TS)]` + `ts::export_to_file`/`export_as_str`; gera TS em compile time (offline, determinístico); alternativas no cache: schemars 0.9/1.2 (+ json-schema-to-typescript exigiria npm), specta ausente | ? | ls registry cache | 2026-12-05 |

## M1 — store do `@shellkit/core` (API própria; fonte = arquivo versionado, não referência externa)

| símbolo | projeto@SHA | arquivo | assinatura normalizada | linha | consulta (ferramenta e comando) | verificado em |
|---|---|---|---|---|---|---|
| `ShellStore` | shellkit@local | packages/core/src/store.ts | `export class ShellStore` com `getSnapshot`/`subscribe` para useSyncExternalStore | 190 | codegraph explore + leitura direta | 2026-12-05 |
| `ShellStore.getSnapshot` | shellkit@local | packages/core/src/store.ts | `getSnapshot = (): ShellState => this.#current` (identidade estável) | 203 | leitura direta | 2026-12-05 |
| `ShellStore.consume` | shellkit@local | packages/core/src/store.ts | `consume(event: ShellEvent): void` (seq, lacunas e patches) | 266 | leitura direta | 2026-12-05 |
| `StatePatch` | shellkit@local | packages/core/src/store.ts | `export type StatePatch` (3 variantes: replace, set, remove) | 40 | leitura direta | 2026-12-05 |
| `patchFromEvent` | shellkit@local | packages/core/src/store.ts | `export function patchFromEvent(event: ShellEvent): StatePatch or null` | 154 | leitura direta | 2026-12-05 |
| `StoreError` | shellkit@local | packages/core/src/store.ts | `export class StoreError extends Error` (`code`, `message`) | 51 | leitura direta | 2026-12-05 |

## Trilha JS — SDK-DX v2 (contrato próprio; adicionado antes da implementação)

| símbolo | projeto@SHA | arquivo | assinatura normalizada | linha | consulta (ferramenta e comando) | verificado em |
|---|---|---|---|---|---|---|
| `useRecentApps` | shellkit@local | docs/SDK-DX.md | `useRecentApps()` — hook reativo de recentes/rodando sobre o mesmo core/store de `getRecentApps()`/`getRunningApps()` | 39 | codegraph explore (`useRecentApps getRunningApps getRecentApps`: ausência no código + leitura do contrato) | 2026-12-08 |
| `shellActions` | shellkit@local | packages/core/src/actions.ts | `shellActions(shell: ShellHandle): ShellActions` — mesmas ações tipadas do catálogo, estáveis por handle e sem resolver o shell padrão; necessário para providers independentes | 280 | codegraph explore (`catalog.ts provider.ts hooks.ts ShellHandle`) + contrato `docs/SDK-DX.md` §1/§3 | 2026-12-08 |
| `asChild` | shellkit@local | docs/SDK-DX.md | `asChild` — customização headless dos presets, sem tornar componente o único acesso à capacidade | 113 | leitura do contrato §4 + Context7 React (`cloneElement`) | 2026-12-08 |
| `Desktop` | shellkit@local | docs/SDK-DX.md | preset opcional `<Desktop>` sobre os hooks/capacidades públicas | 109 | leitura do contrato §4 | 2026-12-08 |
| `QuickSettings` | shellkit@local | docs/SDK-DX.md | preset opcional `<QuickSettings>` | 109 | leitura do contrato §4 | 2026-12-08 |
| `NotificationCenter` | shellkit@local | docs/SDK-DX.md | preset opcional `<NotificationCenter>` | 109 | leitura do contrato §4 | 2026-12-08 |
| `Tray` | shellkit@local | docs/SDK-DX.md | preset opcional `<Tray>` | 110 | leitura do contrato §4 | 2026-12-08 |
| `AltTab` | shellkit@local | docs/SDK-DX.md | preset opcional `<AltTab>` | 110 | leitura do contrato §4 | 2026-12-08 |
| `LockScreen` | shellkit@local | docs/SDK-DX.md | preset opcional `<LockScreen>` | 110 | leitura do contrato §4 | 2026-12-08 |
| `OSD` | shellkit@local | docs/SDK-DX.md | preset opcional `<OSD>` | 110 | leitura do contrato §4 | 2026-12-08 |
| `cloneElement` | @types/react@19.3.3 (lock npm) | packages/react/node_modules/@types/react/index.d.ts | `function cloneElement<P>(element: ReactElement<P>, props?: Partial<P> & Attributes, ...children: ReactNode[]): ReactElement<P>` | 533 | Context7 `/reactjs/react.dev` + grep -n + leitura da versão instalada | 2026-12-08 |
| `isValidElement` | @types/react@19.3.3 (lock npm) | packages/react/node_modules/@types/react/index.d.ts | `function isValidElement<P>(object: {} \| null \| undefined): object is ReactElement<P>` | 722 | Context7 `/reactjs/react.dev` + grep -n + leitura da versão instalada | 2026-12-08 |

## S4b — patch local: mecanismo de imagem externa do embedder (adicionado em 2026-12-06)

> Fonte = árvore de trabalho `third_party/servo` (branch `shellkit/patches`,
> base `b58f3fe6cd1` = pin, commit do patch `5f99059866e`; ADR-0004/0010).
> Consulta: leitura do diff de `git -C third_party/servo show 5f99059866e` +
> `grep -n` na árvore patchada; todos os símbolos verificados por
> `cargo check` (0 erros; nenhum warning do código novo —
> `docs/evidence/S4b/cargo-check.log`). A série
> `patches/servo/0001-paint-add-embedder-external-image-handler-for-client.patch`
> aplica na base pinada (`git apply --check`; evidência
> `docs/evidence/S4b/series-export.txt`). A coluna linha é informativa e
> refere-se à árvore patchada (não à referência somente leitura).

| símbolo | projeto@SHA | arquivo | assinatura normalizada | linha | consulta | verificado em |
|---|---|---|---|---|---|---|
| `trait EmbedderExternalImageProvider` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/shared/paint/lib.rs | `fn lock(&mut self, id: u64) -> Option<(u32, UntypedSize2D<i32>)>` (id da textura GL + tamanho, ou `None` quando indisponível) e `fn unlock(&mut self, id: u64)` (só após este o embedder pode reciclar o buffer do cliente) | 576 | diff + grep -n | 2026-12-06 |
| `enum WebRenderImageHandlerType` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/shared/paint/lib.rs | variantes `WebGl`, `Media`, `WebGpu`, `Embedder` (Embedder é nova do S4b; na árvore de referência pinada o conjunto era fechado) | 560 | diff + grep -n | 2026-12-06 |
| `struct EmbedderExternalImages` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/paint/embedder_external_images.rs | bridge WebRender↔embedder; campo `provider: Rc<RefCell<dyn EmbedderExternalImageProvider>>` | 15 | diff | 2026-12-06 |
| `impl WebRenderExternalImageApi for EmbedderExternalImages` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/paint/embedder_external_images.rs | `fn lock(&mut self, id: u64) -> (ExternalImageSource<'_>, Size2D<i32>)` → `ExternalImageSource::NativeTexture(texture_id)` quando o provider devolve Some; placeholder 0x0 (`NativeTexture(0)`, sem panic) quando None; `fn unlock(&mut self, id: u64)` delega ao provider | 19 (trait impl em 25) | diff | 2026-12-06 |
| `EmbedderExternalImages::new` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/paint/embedder_external_images.rs | `pub fn new(provider: Rc<RefCell<dyn EmbedderExternalImageProvider>>) -> Self` | 20 | diff | 2026-12-06 |
| `Paint::embedder_external_image_provider` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/paint/paint.rs | getter devolvendo `Option<Rc<RefCell<dyn EmbedderExternalImageProvider>>>` (clone do campo; `None` = embedder não informou provider) | 371 | diff + grep -n | 2026-12-06 |
| `InitialPaintState::embedder_external_image_provider` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/paint/lib.rs | campo `pub embedder_external_image_provider: Option<Rc<RefCell<dyn EmbedderExternalImageProvider>>>` (ServoBuilder → Paint) | 58 | diff | 2026-12-06 |
| `ServoBuilder::embedder_external_image_provider` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/servo/servo.rs | método de builder; recebe `provider: Rc<RefCell<dyn EmbedderExternalImageProvider>>`; default `None` deixa o handler não registrado | 1750 | diff + grep -n | 2026-12-06 |
| `Servo::paint_proxy` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/servo/servo.rs | `pub fn paint_proxy(&self) -> &PaintProxy` — o embedder registra imagens pelo canal PaintProxy (add_image/update_image/delete_image) | 1337 | diff + grep -n | 2026-12-06 |
| reexport `EmbedderExternalImageProvider` `PaintProxy` `SerializableImageData` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/servo/lib.rs | `pub use paint_api::{EmbedderExternalImageProvider, PaintProxy, SerializableImageData};` | 90 | grep -n | 2026-12-06 |

Registro condicional do handler (comportamento, não API nova): em
`third_party/servo/components/paint/painter.rs:189-195`, `Painter::new`
registra `EmbedderExternalImages` como handler `Embedder` somente quando
`paint.embedder_external_image_provider()` devolve Some — sem provider, o
estado é idêntico ao da árvore pinada.

## S4b parte (c) — gancho `canvas-reuse` (2026-12-06)

> Fonte = árvore de trabalho `third_party/servo` (branch `shellkit/patches`,
> base `b58f3fe6cd1`); consulta com `grep -n`/leitura direta e validação por
> `cargo check`. A coluna linha é informativa. `LocalName::from(&str)` segue o
> uso já existente em `components/script/dom/document/document.rs:6155`.
> Nenhuma API de `style`/`layout` foi acrescentada: o display list continua
> consumindo o `ImageKey` do canvas exatamente como antes.

| símbolo | projeto@SHA | arquivo | assinatura normalizada | linha | consulta | verificado em |
|---|---|---|---|---|---|---|
| `Element::get_attribute_string_value` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/script/dom/element/attributes/accessors.rs | `pub(crate) fn get_attribute_string_value(&self, local_name: &LocalName) -> Option<String>` | 104 | grep -n + leitura | 2026-12-06 |
| `Window::webview_id` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/script/dom/window/window.rs | `pub(crate) fn webview_id(&self) -> WebViewId` | 537 | grep -n | 2026-12-06 |
| `Window::image_cache` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/script/dom/window/window.rs | `pub(crate) fn image_cache(&self) -> Arc<dyn ImageCache>` | 666 | grep -n | 2026-12-06 |
| `Window::send_to_embedder` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/script/dom/window/window.rs | `pub(crate) fn send_to_embedder(&self, msg: EmbedderMsg)` | 3924 | grep -n | 2026-12-06 |
| `ImageCache::get_image_key` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/shared/net/image_cache.rs | `fn get_image_key(&self) -> Option<ImageKey>` | 222 | grep -n | 2026-12-06 |
| `VirtualMethods::bind_to_tree` / `unbind_from_tree` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/script/dom/node/virtualmethods.rs | `fn bind_to_tree(&self, cx: &mut JSContext, context: &BindContext)` e `fn unbind_from_tree(&self, cx: &mut JSContext, context: &UnbindContext)` | 151 / 160 | grep -n + leitura | 2026-12-06 |
| `BindContext` / `UnbindContext` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/script/dom/node/context.rs | structs com campo `tree_connected: bool` | 8 / 58 | grep -n + leitura | 2026-12-06 |
| `AttributeMutation::is_removal` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/script/dom/element/element.rs | `pub(crate) fn is_removal(&self) -> bool` | 6118 | grep -n | 2026-12-06 |
| `EmbedderMsg::CanvasExternalImage` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/shared/embedder/lib.rs | `CanvasExternalImage(WebViewId, ImageKey, String, DeviceIntSize)` | 578 | grep -n | 2026-12-06 |
| `EmbedderMsg::UnregisterCanvasExternalImage` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/shared/embedder/lib.rs | `UnregisterCanvasExternalImage(WebViewId, ImageKey)` | 580 | grep -n | 2026-12-06 |
| `EmbedderExternalImageProvider::registered` / `unregistered` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/shared/paint/lib.rs | `fn registered(&mut self, id: ExternalImageId, key: ImageKey, size: DeviceIntSize, label: &str)` e `fn unregistered(&mut self, id: ExternalImageId, key: ImageKey)` (defaults vazios) | 585 / 594 | grep -n + leitura | 2026-12-06 |
| `CrossProcessPaintApi::update_image` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/shared/paint/lib.rs | `pub fn update_image(&self, key: ImageKey, descriptor: ImageDescriptor, data: SerializableImageData, epoch: Option<Epoch>)` | 411 | grep -n | 2026-12-06 |
| `PaintProxy.cross_process_paint_api` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/shared/paint/lib.rs | campo `pub cross_process_paint_api: CrossProcessPaintApi` | 58 | grep -n | 2026-12-06 |
| `Paint::webrender_external_image_id_manager` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/paint/paint.rs | `pub fn webrender_external_image_id_manager(&self) -> WebRenderExternalImageIdManager` | 366 | grep -n | 2026-12-06 |
| `Servo::register_canvas_external_image` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/servo/servo.rs | `pub fn register_canvas_external_image(&self, image_key: ImageKey, size: DeviceIntSize, label: &str) -> Result<ExternalImageId, ()>` | 1342 | grep -n + leitura | 2026-12-06 |
| `Servo::unregister_canvas_external_image` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/servo/servo.rs | `pub fn unregister_canvas_external_image(&self, image_key: ImageKey)` | 1353 | grep -n | 2026-12-06 |
| `ServoBuilder::embedder_external_image_provider` | servo@b58f3fe6 (patch S4b) | third_party/servo/components/servo/servo.rs | `pub fn embedder_external_image_provider(mut self, provider: Rc<RefCell<dyn EmbedderExternalImageProvider>>) -> Self` | 1750 | grep -n + leitura | 2026-12-06 |
| reexport `ExternalImageId` do crate servo | servo@b58f3fe6 (patch S4b) | third_party/servo/components/servo/lib.rs | `pub use webrender_api::{ExternalImageData, ExternalImageId, ImageDescriptor, ImageKey};` | 115 | grep -n | 2026-12-06 |
| `euclid::default::Size2D` | euclid@0.22.14 (lock do Servo :1530) | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/euclid-0.22.14/src/lib.rs | `pub type Size2D<T> = Size2D<T, UnknownUnit>` | 105 | grep -n | 2026-12-06 |
| `ImageFormat` | webrender_api@0.70.0 | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/webrender_api-0.70.0/src/image.rs | `pub enum ImageFormat` (BGRA8/RGBA8) | 186 | grep -n | 2026-12-06 |
| `DeviceIntSize` | webrender_api@0.70.0 | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/webrender_api-0.70.0/src/units.rs | `pub type DeviceIntSize = Size2D<i32, DevicePixel>` | 32 | grep -n | 2026-12-06 |
| `ExternalImageId` | webrender_api@0.70.0 | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/webrender_api-0.70.0/src/image.rs | `pub struct ExternalImageId(pub u64)` | 93 | grep -n | 2026-12-06 |

## S6 — input/foco de produção (adicionado em 2026-12-07, antes do código)

Fontes pinadas: Servo `b58f3fe6cd17713d80fa1d04bc96c9d4e8072039`, Smithay
`57e69728632a5bff49a1f278d5fc1559e847e57e` e crates externos na versão do
`Cargo.lock`, consultados em `vendor/`/registry local. Consulta primária por
codegraph; `rg`/`sed` apenas para a linha exata. O código S6 usa o clone de
trabalho `third_party/servo`, cuja série permanece inalterada em 590 inserções.

| símbolo | projeto@SHA/versão | arquivo | assinatura normalizada | linha | consulta | verificado em |
|---|---|---|---|---|---|---|
| `InputEvent` | servo@b58f3fe6 | referecias/servo/components/shared/embedder/input_events.rs | `pub enum InputEvent { Keyboard(KeyboardEvent), MouseButton(MouseButtonEvent), MouseMove(MouseMoveEvent), ... }` | 48-66 | codegraph + sed | 2026-12-07 |
| `KeyboardEvent::new_without_event` | servo@b58f3fe6 | referecias/servo/components/shared/embedder/input_events.rs | `pub fn new_without_event(state: KeyState, key: Key, code: Code, location: Location, modifiers: Modifiers, repeat: bool, is_composing: bool) -> Self` | 165-174 | codegraph + sed | 2026-12-07 |
| `MouseButtonEvent::new` | servo@b58f3fe6 | referecias/servo/components/shared/embedder/input_events.rs | `pub fn new(action: MouseButtonAction, button: MouseButton, point: WebViewPoint) -> Self` | 206 | codegraph | 2026-12-07 |
| `MouseMoveEvent::new` | servo@b58f3fe6 | referecias/servo/components/shared/embedder/input_events.rs | `pub fn new(point: WebViewPoint) -> Self` | 293 | codegraph | 2026-12-07 |
| `MouseButton` / `MouseButtonAction` | servo@b58f3fe6 | referecias/servo/components/shared/embedder/input_events.rs | `MouseButton::{Primary, Auxiliary, Secondary, Back, Forward, Other(u16)}`; `MouseButtonAction::{Down, Up}` | 234-243, 276-281 | codegraph | 2026-12-07 |
| `WebViewPoint` | servo@b58f3fe6 | referecias/servo/components/shared/embedder/lib.rs | `pub enum WebViewPoint { Device(DevicePoint), Page(Point2D<f32, CSSPixel>) }`; `From<Point2D<f32, CSSPixel>>` | 63-66, 91-95 | codegraph + sed | 2026-12-07 |
| reexports Servo de teclado/CSS | servo@b58f3fe6 | referecias/servo/components/servo/lib.rs | `pub use keyboard_types::{Code, Key, KeyState, Location, Modifiers, NamedKey}; pub use style_traits::CSSPixel; pub use embedder_traits::*` | 70-72, 110 | rg + sed | 2026-12-07 |
| `WebView::notify_input_event` | servo@b58f3fe6 | referecias/servo/components/servo/webview.rs | `pub fn notify_input_event(&self, event: InputEvent) -> InputEventId` | 634 | codegraph | 2026-12-07 |
| `WebView::set_focused` | servo@b58f3fe6 | referecias/servo/components/servo/webview.rs | `pub fn set_focused(&self, focused: bool)` | 437 | codegraph | 2026-12-07 |
| `WebViewDelegate::notify_cursor_changed` | servo@b58f3fe6 | referecias/servo/components/servo/webview_delegate.rs | `fn notify_cursor_changed(&self, _webview: WebView, _cursor: Cursor) {}` | 957 | codegraph + rg | 2026-12-07 |
| `Cursor` | servo@b58f3fe6 | referecias/servo/components/shared/embedder/lib.rs | `pub enum Cursor { None, Default, Pointer, ContextMenu, Help, Progress, Wait, Cell, Crosshair, Text, VerticalText, Alias, Copy, Move, NoDrop, NotAllowed, Grab, Grabbing, ... }` | 198-231 | rg + sed | 2026-12-07 |
| `WinitGraphicsBackend::window` | smithay@57e69728 | referecias/smithay/src/backend/winit/mod.rs | `pub fn window(&self) -> &dyn WinitWindow` | 303 | codegraph + sed | 2026-12-07 |
| `winit::window::Window::set_cursor` | winit-core@0.31.0-beta.4 | vendor/winit-core/src/window.rs | `fn set_cursor(&self, cursor: Cursor)` (trait `Window`) | 1511 | rg + sed no crate do lock | 2026-12-07 |
| `winit::cursor::Cursor` / `CursorIcon` | winit-core@0.31.0-beta.4 + cursor-icon@1.2.0 | vendor/winit-core/src/cursor.rs | `pub use cursor_icon::CursorIcon`; `pub enum Cursor { Icon(CursorIcon), Custom(CustomCursor) }`; `From<CursorIcon> for Cursor` | 10, 20-35 | rg + sed no crate do lock | 2026-12-07 |
| `PointerHandle::motion/button/frame` | smithay@57e69728 | referecias/smithay/src/input/pointer/mod.rs | `motion(&self, data: &mut D, focus: Option<(<D as SeatHandler>::PointerFocus, Point<f64, Logical>)>, event: &MotionEvent)`; `button(&self, data: &mut D, event: &ButtonEvent)`; `frame(&self, data: &mut D)` | 266, 309, 509 | codegraph (reconferência S6) | 2026-12-07 |
| `KeyboardHandle::set_focus/input` | smithay@57e69728 | referecias/smithay/src/input/keyboard/mod.rs | `set_focus(&self, data: &mut D, focus: Option<...>, serial: Serial)`; `input(&self, data: &mut D, keycode: Keycode, state: KeyState, serial: Serial, time: u32, filter: F)` | 421, 571 | codegraph (reconferência S6) | 2026-12-07 |
| `WebView::reload` | servo@b58f3fe6 | referecias/servo/components/servo/webview.rs | `pub fn reload(&self)` (envia `EmbedderToConstellationMessage::Reload`) | 560-565 | rg + sed (S6 emergência) | 2026-12-08 |
| `Seat::add_keyboard` | smithay@57e69728 | referecias/smithay/src/input/mod.rs | `add_keyboard(&mut self, xkb_config: XkbConfig<'_>, repeat_delay: i32, repeat_rate: i32) -> Result<KeyboardHandle<D>, KeyboardError>` | 597-608 | rg + sed (S6 repeat) | 2026-12-08 |
| `KeyboardKeyEvent::key_code` (winit) | smithay@57e69728 | referecias/smithay/src/backend/winit/input.rs | `fn key_code(&self) -> Keycode { (self.key + 8).into() }` — já é keycode XKB (evdev+8); `self.key` = scancode evdev | 72-74 | rg + sed (S6 fix teclado) | 2026-12-08 |
| `PhysicalKeyExtScancode::to_scancode` | winit@0.31.0-beta.4 | vendor/winit/src/platform/scancode.rs | `fn to_scancode(self) -> Option<u32>`; Wayland/X11: "linux scancode = X11/Wayland keycode subtracted by 8" (evdev) | 14-32 | rg + sed (S6 fix teclado) | 2026-12-08 |
| `ShellState::register_method` | shellkit@S2 | crates/shellkit-web/src/shell_protocol.rs | `pub fn register_method(&self, name: &str, f: RpcFn)`; callback `Fn(&ShellState, Value) -> RpcResult + Send + Sync` | 41, 81-83 | codegraph | 2026-12-07 |
| `ProtocolRegistry::with_internal_protocols/register` + `ServoBuilder::protocol_registry` | servo@b58f3fe6 | crates/shellkit-web/examples/s2-harness.rs | `let mut registry = ProtocolRegistry::with_internal_protocols(); registry.register("shell", ShellProtocolHandler { state })?; ServoBuilder::default().protocol_registry(registry).build()` | 217-230 | codegraph, caminho já verificado no S2 | 2026-12-07 |

## G3 — demo ponta-a-ponta (adicionado em 2026-12-06, antes do código)

> Fonte = `referecias/smithay` @ pin `57e69728632a5bff49a1f278d5fc1559e847e57e`
> (somente leitura) + `referecias/smithay/examples/minimal.rs` (exemplo canônico
> do compositor aninhado, compila no S0) + `third_party/servo` @ patch S4b.
> Consulta: `codegraph explore` + `grep -n` + leitura direta (R9.1/R9.2).
> Nenhuma API nova em `third_party/`; as assinaturas abaixo são as que o
> `g3-harness.rs` usa. A coluna linha é informativa.

### Smithay — compositor aninhado (padrão `minimal.rs`)

| símbolo | projeto@SHA | arquivo | assinatura normalizada | linha | consulta | verificado em |
|---|---|---|---|---|---|---|
| `Display::new` / `Display::handle` | smithay@57e69728 (reexport) | referecias/smithay/examples/minimal.rs | `let mut display: Display<App> = Display::new()?; let dh = display.handle();` (chamadas exatas do exemplo) | 143-144 | leitura do exemplo pinado | 2026-12-06 |
| `CompositorState::new` | smithay@57e69728 | referecias/smithay/examples/minimal.rs | `CompositorState::new::<App>(&dh)` | 146 | leitura | 2026-12-06 |
| `ShmState::new` | smithay@57e69728 | referecias/smithay/examples/minimal.rs | `ShmState::new::<App>(&dh, vec![])` | 147 | leitura | 2026-12-06 |
| `SeatState::new` / `new_wl_seat` | smithay@57e69728 | referecias/smithay/examples/minimal.rs | `SeatState::new()`; `seat_state.new_wl_seat(&dh, "winit")` | 148-149 | leitura | 2026-12-06 |
| `XdgShellState::new` | smithay@57e69728 | referecias/smithay/examples/minimal.rs | `XdgShellState::new::<App>(&dh)` | 154 | leitura | 2026-12-06 |
| `DataDeviceState::new` | smithay@57e69728 | referecias/smithay/examples/minimal.rs | `DataDeviceState::new::<App>(&dh)` | 157 | leitura | 2026-12-06 |
| `ListeningSocket::bind` / `accept` | smithay@57e69728 (reexport) | referecias/smithay/examples/minimal.rs | `ListeningSocket::bind("wayland-5")?`; `listener.accept()?` | 162 / 239 | leitura | 2026-12-06 |
| `Display::insert_client` | smithay@57e69728 (reexport) | referecias/smithay/examples/minimal.rs | `display.handle().insert_client(stream, Arc::new(ClientState::default()))?` | 242-245 | leitura | 2026-12-06 |
| `Display::dispatch_clients` / `flush_clients` | smithay@57e69728 (reexport) | referecias/smithay/examples/minimal.rs | `display.dispatch_clients(&mut state)?`; `display.flush_clients()?` | 249-250 | leitura | 2026-12-06 |
| traits `CompositorHandler`/`ShmHandler`/`XdgShellHandler`/`SeatHandler`/`DataDeviceHandler`/`BufferHandler` | smithay@57e69728 | referecias/smithay/examples/minimal.rs | implementações exatas do exemplo (`compositor_state`, `client_compositor_state`, `commit`, `shm_state`, `xdg_shell_state`, `new_toplevel`, `seat_state`, `focus_changed`, `cursor_image`, `data_device_state`, `buffer_destroyed`) | 44-120 | leitura | 2026-12-06 |
| `on_commit_buffer_handler` | smithay@57e69728 | referecias/smithay/examples/minimal.rs | `on_commit_buffer_handler::<Self>(surface)` | 97 | leitura | 2026-12-06 |
| `with_surface_tree_downward` / `send_frames_surface_tree` | smithay@57e69728 | referecias/smithay/examples/minimal.rs | `with_surface_tree_downward(surface, (), |...|, |surf, states, ()| { for cb in states.cached_state.get::<SurfaceAttributes>().current().frame_callbacks.drain(..) { cb.done(time); } }, |...| true)` | 259-279 | leitura | 2026-12-06 |
| `Seat::add_keyboard` / `KeyboardHandle::input` / `set_focus` | smithay@57e69728 | referecias/smithay/examples/minimal.rs | `seat.add_keyboard(Default::default(), 200, 200)?`; `keyboard.input::<(), _>(&mut state, key_code, state, 0.into(), InputTime::now(), \|_,_,_\| FilterResult::Forward)`; `keyboard.set_focus(&mut state, Some(surface), 0.into())` | 169 / 179-189 / 194 | leitura | 2026-12-06 |
| `WinitEvent::Input` / `InputEvent` | smithay@57e69728 | referecias/smithay/examples/minimal.rs | match em `InputEvent::Keyboard { event }` e `InputEvent::PointerMotionAbsolute { .. }` | 176-198 | leitura | 2026-12-06 |
| `smithay::reexports::{wayland_server, wayland_protocols}` | smithay@57e69728 | referecias/smithay/src/reexports.rs | `pub use wayland_server;` (e `wayland_protocols` ) | 29 / 23 | grep -n | 2026-12-06 |

### Smithay — dmabuf e textura

| símbolo | projeto@SHA | arquivo | assinatura normalizada | linha | consulta | verificado em |
|---|---|---|---|---|---|---|
| `DmabufState::new` | smithay@57e69728 | referecias/smithay/src/wayland/dmabuf/mod.rs | `pub fn new() -> DmabufState` | 584 | codegraph + leitura | 2026-12-06 |
| `DmabufState::create_global` | smithay@57e69728 | referecias/smithay/src/wayland/dmabuf/mod.rs | `pub fn create_global<D>(&mut self, display: &DisplayHandle, formats: impl IntoIterator<Item = Format>) -> DmabufGlobal where D: GlobalDispatch<..., DmabufGlobalData> + BufferHandler + DmabufHandler + 'static` | 594-606 | codegraph + leitura | 2026-12-06 |
| `trait DmabufHandler` | smithay@57e69728 | referecias/smithay/src/wayland/dmabuf/mod.rs | `fn dmabuf_state(&mut self) -> &mut DmabufState`; `fn dmabuf_imported(&mut self, global: &DmabufGlobal, dmabuf: Dmabuf, notifier: ImportNotifier)` | 990-1000 | codegraph + leitura | 2026-12-06 |
| `get_dmabuf` | smithay@57e69728 | referecias/smithay/src/wayland/dmabuf/mod.rs | `pub fn get_dmabuf(buffer: &wl_buffer::WlBuffer) -> Result<&Dmabuf, UnmanagedResource>` | 1025-1027 | codegraph + leitura | 2026-12-06 |
| `trait ImportDma` | smithay@57e69728 | referecias/smithay/src/backend/renderer/mod.rs | `fn import_dmabuf(&mut self, dmabuf: &Dmabuf, damage: Option<&[Rectangle<i32, BufferCoord>]>) -> Result<Self::TextureId, Self::Error>`; `fn dmabuf_formats(&self) -> FormatSet` | 665-669 / 645-647 | codegraph + leitura | 2026-12-06 |
| `impl ImportDma for GlesRenderer` | smithay@57e69728 | referecias/smithay/src/backend/renderer/gles/mod.rs | `fn import_dmabuf(...) -> Result<GlesTexture, GlesError>` — usa `create_image_from_dmabuf` + `import_egl_image`, cacheia em `dmabuf_cache` | 1277-1325 | codegraph + leitura | 2026-12-06 |
| `GlesTexture::tex_id` | smithay@57e69728 | referecias/smithay/src/backend/renderer/gles/texture.rs | `pub fn tex_id(&self) -> ffi::types::GLuint` — inválida quando o wrapper é dropped | 46-48 | codegraph + leitura | 2026-12-06 |
| `RendererSurfaceState::buffer` | smithay@57e69728 | referecias/smithay/src/backend/renderer/utils/wayland.rs | `pub fn buffer(&self) -> Option<&Buffer>` | 316-318 | codegraph + leitura | 2026-12-06 |
| `Buffer` (release) | smithay@57e69728 | referecias/smithay/src/backend/renderer/utils/wayland.rs | `#[derive(Clone)] pub struct Buffer` com `Arc<InnerBuffer>`; `impl Drop for InnerBuffer { self.buffer.release(); }` — soltar o último clone emite `wl_buffer.release` | 59-84 | codegraph + leitura | 2026-12-06 |
| `DmabufState::create_global_with_default_feedback` | smithay@57e69728 | referecias/smithay/src/wayland/dmabuf/mod.rs | `pub fn create_global_with_default_feedback<D>(&mut self, display: &DisplayHandle, default_feedback: &DmabufFeedback) -> DmabufGlobal where D: GlobalDispatch<..., DmabufGlobalData> + BufferHandler + DmabufHandler + 'static` — global **v4** com feedback (`main_device`); receita anvil/src/winit.rs:171-177. Nota: `create_global` (v3, sem device) faz o Mesa do cliente cair para llvmpipe — comentário anvil winit.rs:170 | 641-653 | codegraph + leitura | 2026-12-11 |
| `DmabufFeedbackBuilder::new` | smithay@57e69728 | referecias/smithay/src/wayland/dmabuf/mod.rs | `pub fn new(main_device: libc::dev_t, formats: impl IntoIterator<Item = Format>) -> Self` | 319-335 | codegraph + leitura | 2026-12-11 |
| `DmabufFeedbackBuilder::build` | smithay@57e69728 | referecias/smithay/src/wayland/dmabuf/mod.rs | `pub fn build(self) -> Result<DmabufFeedback, std::io::Error>` | 395-429 | codegraph + leitura | 2026-12-11 |
| `EGLDevice::device_for_display` | smithay@57e69728 | referecias/smithay/src/backend/egl/device.rs | `pub fn device_for_display(display: &EGLDisplay) -> Result<EGLDevice, Error>` | 91 | grep -n | 2026-12-11 |
| `EGLDevice::try_get_render_node` | smithay@57e69728 | referecias/smithay/src/backend/egl/device.rs | `pub fn try_get_render_node(&self) -> Result<Option<DrmNode>, Error>` (`#[cfg(feature = "backend_drm")]`) — render node direto, ou drm_path convertido com `node_with_type(NodeType::Render)` | 215-236 | codegraph + leitura | 2026-12-11 |
| `DrmNode::dev_id` | drm@0.14.1 (Cargo.lock; registry index.crates.io-1949cf8c6b5b557f) | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/drm-0.14.1/src/node/mod.rs | `pub fn dev_id(&self) -> dev_t` — reexportado por smithay `backend::drm::DrmNode` (src/backend/drm/mod.rs:94) | 67 | grep -n | 2026-12-11 |

### Reuso já verificado (S3/S4b, não repetir consulta)

- `GlesRenderer`/`backend::winit::{init, WinitGraphicsBackend, WinitEventLoop, WinitEvent}`,
  `backend.bind()/submit/window_size/renderer`, `GlesRenderer::egl_context`,
  `EGLContext::new_shared/make_current/display`, `GlesTexture::from_raw`,
  `Frame::render_texture_from_to`, `RefreshDriver::observe_next_frame`,
  `RenderingContext` — ledger "S3" (2026-12-05).
- `EmbedderExternalImageProvider::{lock,unlock,registered,unregistered}`,
  `ServoBuilder::embedder_external_image_provider`, `Servo::paint_proxy`,
  `CrossProcessPaintApi::update_image`, `Servo::register_canvas_external_image`,
  atributo `data-shellkit-external-image` — ledger "S4b"/"S4b parte (c)" (2026-12-06).

### G3 — reconferência de execução (2026-12-06, antes do g3-harness)

| símbolo | projeto@SHA | arquivo | assinatura normalizada | linha | consulta | verificado em |
|---|---|---|---|---|---|---|
| `trait ImportAll::import_buffer` | smithay@57e69728 | referecias/smithay/src/backend/renderer/mod.rs | `fn import_buffer(&mut self, buffer: &WlBuffer, surface: Option<&SurfaceData>, damage: &[Rectangle<i32, BufferCoord>]) -> Option<Result<Self::TextureId, Self::Error>>` — impl para `R: Renderer + ImportMemWl + ImportEgl + ImportDmaWl` sob `wayland_frontend + backend_egl + use_system_lib`; despacha Shm/Egl/Dma por `buffer_type` | 705-726 | leitura | 2026-12-06 |
| `buffer_type` / `BufferType` | smithay@57e69728 | referecias/smithay/src/backend/renderer/mod.rs | `pub fn buffer_type(buffer: &WlBuffer) -> Option<BufferType>`; `pub enum BufferType { Shm, Egl, Dma }` | 887 / 904 | leitura | 2026-12-06 |
| `ImportMemWl::import_shm_buffer` | smithay@57e69728 | referecias/smithay/src/backend/renderer/mod.rs | `fn import_shm_buffer(&mut self, buffer: &WlBuffer, surface: Option<&SurfaceData>, damage: &[Rectangle<i32, BufferCoord>]) -> Result<Self::TextureId, Self::Error>`; damage `&[]` permite NÃO atualizar a textura — passar retângulo cheio | 495-501 | leitura | 2026-12-06 |
| `with_renderer_surface_state` | smithay@57e69728 | referecias/smithay/src/backend/renderer/utils/wayland.rs | `pub fn with_renderer_surface_state<F, T>(surface: &WlSurface, cb: F) -> Option<T> where F: FnOnce(&mut RendererSurfaceState) -> T` | 476 | leitura | 2026-12-06 |
| `RendererSurfaceState::buffer_size` | smithay@57e69728 | referecias/smithay/src/backend/renderer/utils/wayland.rs | `pub fn buffer_size(&self) -> Option<Size<i32, Logical>>` | 290 | grep -n | 2026-12-06 |
| `Buffer: Deref<Target = WlBuffer>` | smithay@57e69728 | referecias/smithay/src/backend/renderer/utils/wayland.rs | `impl Deref for Buffer { type Target = WlBuffer }` — `&buffer` coage para `&WlBuffer` | 120-127 | leitura | 2026-12-06 |
| `ImportNotifier::successful` | smithay@57e69728 | referecias/smithay/src/wayland/dmabuf/mod.rs | `pub fn successful<D>(mut self) -> Result<WlBuffer, InvalidId>`; alternativa `failed()` | 879 | grep -n | 2026-12-06 |
| `FormatSet: IntoIterator<Item = Format>` | smithay@57e69728 | referecias/smithay/src/backend/allocator/format.rs | `impl IntoIterator for FormatSet` — `create_global::<App>(&dh, renderer.dmabuf_formats())` (padrão anvil/src/winit.rs:179-183) | 434 | grep -n + anvil | 2026-12-06 |
| `Seat::add_pointer` / `PointerHandle::motion` / `PointerHandle::frame` | smithay@57e69728 | referecias/smithay/src/input/pointer/mod.rs | `pub fn add_pointer(&mut self) -> PointerHandle<D>`; `pub fn motion(&self, data: &mut D, focus: Option<(<D as SeatHandler>::PointerFocus, Point<f64, Logical>)>, event: &MotionEvent)`; `pub fn frame(&self, data: &mut D)` | 464 / 274 / 342 | leitura | 2026-12-06 |
| `pointer::MotionEvent` | smithay@57e69728 | referecias/smithay/src/input/pointer/mod.rs | `pub struct MotionEvent { pub location: Point<f64, Logical>, pub serial: Serial, pub time: InputTime }` | 922-928 | leitura | 2026-12-06 |
| `wayland-client` (cliente sintético) | wayland-client@0.31.15 | Cargo.lock do workspace shellkit | `name = "wayland-client" version = "0.31.15"` — já no lock; usado só nos examples g3 | 8133-8135 | grep -n no lock | 2026-12-06 |
| `ExternalImageData` / `ExternalImageType` / `ImageBufferKind` | webrender_api@0.70.0 (registry) | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/webrender_api-0.70.0/src/image.rs | `pub struct ExternalImageData { id: ExternalImageId, channel_index: u8, image_type: ExternalImageType, normalized_uvs: bool }`; `ExternalImageType::TextureHandle(ImageBufferKind::Texture2D)` | 137-181 | leitura | 2026-12-06 |
| `ImageDescriptor` | webrender_api@0.70.0 (registry) | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/webrender_api-0.70.0/src/image.rs | `pub struct ImageDescriptor { format: ImageFormat, size: DeviceIntSize, stride: Option<i32>, offset: i32, flags: ImageDescriptorFlags, .. }` | 281-299 | leitura | 2026-12-06 |
| `WebView::take_screenshot` | servo@b58f3fe6 (árvore patchada) | third_party/servo/components/servo/webview.rs | `pub fn take_screenshot(&self, rect: Option<WebViewRect>, callback: impl FnOnce(Result<RgbaImage, ScreenshotCaptureError>) + 'static)` — aguarda frames pendentes; uso sob `dev-screenshot` (restrição 3) | 779-790 | leitura | 2026-12-06 |
| `FrameDelayer` (semântica) | servo@b58f3fe6 (árvore patchada) | third_party/servo/components/paint/painter.rs | `add_delay(pipeline, canvas_epoch, keys)` segura o GenerateFrame até `image_epochs[key] >= canvas_epoch`; `update_image(key, epoch)` registra época e destrava se `pending <= epoch`; `needs_new_frame = pending_frame && pending_canvas_images.is_empty()`; `update_images` só gera frame se havia frame pendente (página estática + commit externo NÃO gera frame sozinho) | 1617-1680 / 1213 | leitura | 2026-12-06 |

### G3 — ajustes de compilação do harness (2026-12-06)

| símbolo | projeto@SHA | arquivo | assinatura normalizada | linha | consulta | verificado em |
|---|---|---|---|---|---|---|
| `servo_base::Epoch` | servo@b58f3fe6 (árvore patchada) | third_party/servo/components/shared/base/lib.rs | `pub struct Epoch(pub u32)` — **distinto** de `webrender_api::Epoch`; é o tipo de `update_image(..., Option<Epoch>)` e do `FrameDelayer`. Nova dep de caminho `servo-base` em shellkit-web (package `servo-base`, components/shared/base/Cargo.toml) | 91 | erro E0308 do rustc + leitura | 2026-12-06 |
| `PointerConstraintsHandler` | smithay@57e69728 | referecias/smithay/src/wayland/seat/pointer.rs | `impl PointerConstraintsHandler for App {}` (impl vazia, padrão minimal.rs:120) exigida por `PointerTarget<D> for WlSurface` | 267 | erro do rustc + minimal.rs | 2026-12-06 |
| `wayland_server::Resource::id` | wayland-server@0.31.14 (registry do lock) | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/wayland-server-0.31.14/src/lib.rs | `trait Resource { fn id(&self) -> ObjectId }` — import necessário para `WlSurface::id()` | — | help do rustc | 2026-12-06 |
| `WinitGraphicsBackend::renderer` | smithay@57e69728 | referecias/smithay/src/backend/winit/mod.rs | `pub fn renderer(&mut self) -> &mut R` — **não existe** `renderer_mut`; `renderer()` já devolve `&mut R` | 308 | grep -n | 2026-12-06 |
| `ImageDescriptor::new` | webrender_api@0.70.0 (registry) | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/webrender_api-0.70.0/src/image.rs | `pub fn new(width: i32, height: i32, format: ImageFormat, flags: ImageDescriptorFlags) -> Self` (stride=None, offset=0) | 303-316 | leitura | 2026-12-06 |

## M4 — backend `session` DRM/KMS (verificado em 2026-12-10, antes da entrega)

> Fonte primária: `referecias/smithay` @ `57e69728632a5bff49a1f278d5fc1559e847e57e`,
> especialmente `anvil/src/udev.rs`; crates externos conferidos no registry na
> versão do `Cargo.lock` (`drm 0.14.1`, `gbm 0.18.0`). Consultas com
> `codegraph_codegraph_explore` no índice do Smithay e leitura direta/grep no
> registry. Nenhuma alteração em `referecias/` e nenhum patch Smithay/Servo.

| símbolo | projeto@SHA | arquivo | assinatura normalizada | linha | consulta | verificado em |
|---|---|---|---|---|---|---|
| `LibSeatSession::new` / `Session::{seat,open,change_vt,is_active}` / `SessionEvent` | smithay@57e69728 | referecias/smithay/src/backend/session/libseat.rs | `LibSeatSession::new() -> Result<(LibSeatSession, LibSeatSessionNotifier)>`; `open(&mut self, path, OFlags) -> Result<RawFd>`; `change_vt(&mut self, vt: i32)`; eventos `PauseSession` e `ActivateSession` | 62 / 118-182 | codegraph explore | 2026-12-10 |
| `primary_gpu` / `all_gpus` / `UdevBackend::new` / `UdevEvent` | smithay@57e69728 | referecias/smithay/src/backend/udev.rs | `primary_gpu(seat) -> io::Result<Option<PathBuf>>`; `all_gpus(seat) -> io::Result<Vec<PathBuf>>`; `UdevBackend::new(seat) -> io::Result<UdevBackend>`; `Added`, `Changed`, `Removed` | 92 / 245-319 | codegraph explore | 2026-12-10 |
| `DrmDevice::new` / `create_surface` / `pause` / `activate` / `reset_state` / `DrmEvent` | smithay@57e69728 | referecias/smithay/src/backend/drm/device/mod.rs | `DrmDevice::new(fd, disable_connectors: bool)`; `create_surface(crtc, mode, connectors)`; `pause(&mut self)` evita chamadas ao fd inclusive no drop e libera master; `activate(&mut self, disable_connectors: bool)` readquire master e, se estava inativo com `disable_connectors=true`, chama `reset_state()` para rearmar conectores/planos/superfícies; `VBlank(crtc)` e `Error` | 108 / 181 / 310 / 409-479 | codegraph explore (revisão do ciclo OQ-7) | 2026-12-11 |
| `EventMetadata` / `Time` | smithay@57e69728 | referecias/smithay/src/backend/drm/device/mod.rs | metadata do evento contém `sequence: u32` e `time: Time`; tempo `Realtime(SystemTime)` ou `Monotonic(Duration)`; reexportados como `DrmEventMetadata`/`DrmEventTime` em drm/mod.rs:91-92 | 490-515 | codegraph explore + leitura | 2026-12-10 |
| `DrmDeviceFd::new` | smithay@57e69728 | referecias/smithay/src/backend/drm/device/fd.rs | `DrmDeviceFd::new(DeviceFd) -> DrmDeviceFd`; usado com o fd aberto pela sessão | 69 | codegraph explore | 2026-12-10 |
| `DrmNode::from_path` | drm@0.14.1 (registry do lock) | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/drm-0.14.1/src/node/mod.rs | `pub fn from_path<A: AsRef<Path>>(path: A) -> Result<DrmNode, CreateDrmNodeError>` | 30-33 | leitura do registry | 2026-12-10 |
| `connector::Info::{handle,interface,interface_id,modes}` | drm@0.14.1 (registry do lock) | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/drm-0.14.1/src/control/connector.rs | getters do conector usados para nome, ordem, handle e modos KMS | 71-104 | grep no registry | 2026-12-10 |
| `Mode::{size,vrefresh,mode_type}` / `ModeTypeFlags::PREFERRED` | drm@0.14.1 (registry do lock) | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/drm-0.14.1/src/control/mod.rs | `size() -> (u16,u16)`; `vrefresh() -> u32` **em Hz** (não mHz); `mode_type() -> ModeTypeFlags`; seleção do modo preferido. `smithay::output::Mode::refresh` é separado e está em mHz (referecias/smithay/src/output.rs:80-97) | 1274-1304 | grep no registry + leitura de output.rs | 2026-12-10 |
| `DrmScanner::new` / `scan_connectors` / `DrmScanEvent::Connected` / `SimpleCrtcMapper` | smithay-drm-extras@57e69728 | referecias/smithay/smithay-drm-extras/src/drm_scanner.rs | scanner de conectores com mapeador simples de CRTC; evento conectado carrega `connector` e `crtc: Option<crtc::Handle>` | 38 / 106 / 218 | codegraph explore | 2026-12-10 |
| `GbmDevice::new` | gbm@0.18.0 (registry do lock) | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/gbm-0.18.0/src/device.rs | `pub fn new(fd: T) -> IoResult<Device<T>>`; reexportado por Smithay como `GbmDevice` | 77 | grep no registry | 2026-12-10 |
| `GbmAllocator::new` / `GbmBufferFlags` | smithay@57e69728 | referecias/smithay/src/backend/allocator/gbm.rs | `GbmAllocator::new(device, GbmBufferFlags::RENDERING + GbmBufferFlags::SCANOUT)` | 177 | codegraph explore | 2026-12-10 |
| `EGLDisplay::new` / `EGLContext::new` / `dmabuf_render_formats` | smithay@57e69728 | referecias/smithay/src/backend/egl/display.rs | `unsafe EGLDisplay::new(gbm)`; `EGLContext::new(&display)`; `dmabuf_render_formats() -> &FormatSet` usado nos formatos do swapchain | 243 / 626 | codegraph explore (display.rs + context.rs) | 2026-12-10 |
| `GbmBufferedSurface::new` / `next_buffer` / `queue_buffer` / `frame_submitted` | smithay@57e69728 | referecias/smithay/src/backend/drm/surface/gbm.rs | `next_buffer() -> Result<(Dmabuf,u8)>`; `queue_buffer(sync, damage, user_data)`; `frame_submitted() -> Result<Option<U>>` promove pending→current e devolve o `user_data` do page flip | 58 / 253 / 290 / 325 | codegraph explore | 2026-12-10 |
| `LibinputInputBackend::new` / `LibinputSessionInterface` | smithay@57e69728 | referecias/smithay/src/backend/libinput/mod.rs | backend de eventos calloop sobre `input::Libinput`; interface de sessão construída de `LibSeatSession`; `suspend()`/`resume()` na pausa/ativação da VT | 26-49 / 585-589 | codegraph explore + anvil/src/udev.rs | 2026-12-10 |
| `KeyboardKeyEvent::key_code` / `PointerButtonEvent::button_code` / `PointerMotionEvent::delta` | smithay@57e69728 | referecias/smithay/src/backend/libinput/mod.rs | `key_code()` retorna evdev+8 (por isso o backend subtrai 8); `button_code() -> u32`; movimento relativo por `delta()` | 113-121 / 254-260 | codegraph explore | 2026-12-10 |
| `AbsolutePositionEvent::position_transformed` | smithay@57e69728 | referecias/smithay/src/backend/input/mod.rs | `fn position_transformed(&self, coordinate_space: Size<i32, Logical>) -> Point<f64, Logical>`; movimento absoluto transformado ao espaço lógico total | 499-525 | codegraph explore | 2026-12-10 |
| `Libinput::udev_assign_seat` | input@0.10.0 (registry do lock) | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/input-0.10.0/src/context.rs | `pub fn udev_assign_seat(&mut self, seat_id: &str) -> Result<(), ()>`; associa dispositivos udev ao seat antes de `LibinputInputBackend::new` | 285 | grep no registry + anvil/src/udev.rs | 2026-12-10 |
| `Transform::{invert,transform_size,transform_point_in,transform_rect_in}` | smithay@57e69728 | referecias/smithay/src/utils/geometry.rs | `invert` inverte 90°/270°; `transform_size` troca largura/altura em rotações de 90°; `transform_point_in(point, area)` mapeia ponto/hotspot; `transform_rect_in(rect, area)` mapeia cada pixel sem readback; usados para dst e cursor DRM | 1886-1964 | codegraph explore no projeto pinado `referecias/smithay` | 2026-12-11 |
| `CursorTheme::load` / `load_icon` | xcursor@0.3.12 (registry do lock) | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/xcursor-0.3.12/src/lib.rs | `CursorTheme::load(name) -> CursorTheme`; `load_icon(icon_name) -> Option<PathBuf>` procura no tema e nos temas herdados, com ciclo evitado; `XCURSOR_PATH`, XDG e caminhos padrão são respeitados | 45-75 / 138-215 / 237-295 | leitura do registry + comparação com Domicile | 2026-12-11 |
| `parse_xcursor` / `parser::Image` | xcursor@0.3.12 (registry do lock) | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/xcursor-0.3.12/src/parser.rs | `parse_xcursor(content) -> Option<Vec<Image>>`; `Image { size, width, height, xhot, yhot, delay, pixels_rgba, pixels_argb }`; pixels RGBA preservados na ordem do arquivo | 18-44 / 143-169 | leitura do registry + anvil/cursor.rs | 2026-12-11 |
| `CursorIcon::{name,alt_names}` | cursor-icon@1.2.0 (registry do lock) | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/cursor-icon-1.2.0/src/lib.rs | `name() -> &'static str` retorna o nome W3C; `alt_names() -> &[&'static str]` retorna aliases legados de temas XCursor; `CursorIcon` implementa `Copy + Eq + Hash` | 125-128 / 269-385 | leitura do registry | 2026-12-11 |
| `ImportMem::import_memory` / `Fourcc::Argb8888` | smithay@57e69728 | referecias/smithay/src/backend/renderer/gles/mod.rs | `import_memory(data, format, size, flipped) -> Result<GlesTexture, GlesError>` importa bitmap sem readback; `Argb8888` está entre os formatos suportados; Anvil usa `pixels_rgba` e as dimensões do frame para o cursor XCursor | 1027-1130 | codegraph explore + leitura de renderer/mod.rs e anvil/src/udev.rs | 2026-12-11 |
| `LoadXCursorTheme` / `ParseXCursorFile` | domicile@ec602506 | referecias/domicile/platform/core/engine/src/ui/base/cursor/domicile/xcursor_theme.cc | referência de comportamento: busca no tema e herança, frame de tamanho nominal mais próximo, hotspot e delay | 128-199 / 234-264 | codegraph explore (revisão pedida pelo dono) | 2026-12-11 |
| `DrmCursorFactory::GetTurnedDefaultCursor` | domicile@ec602506 | referecias/domicile/platform/core/engine/src/ui/ozone/platform/drm/domicile/drm_cursor_factory.cc | referência de comportamento: factory escolhe o tamanho por escala, preserva frames animados e aplica a rotação ao bitmap e ao hotspot | 54-137 | codegraph explore | 2026-12-11 |
| `UprightDeskCursorImage` | domicile@ec602506 | referecias/domicile/platform/core/engine/src/ui/base/cursor/domicile/desk_cursor_image.cc | referência de comportamento: desfaz quarter-turns nos pixels CPU já carregados e transforma o hotspot; o shellkit segue essa rota sem readback de GPU | 47-98 | codegraph explore | 2026-12-11 |
| `GlesTexture::from_raw` (orientação) | smithay@57e69728 | referecias/smithay/src/backend/renderer/gles/texture.rs | importação raw fixa `y_inverted: false`; o terceiro argumento é `opaque`, não orientação. O FBO GL inferior-esquerdo do Servo precisa correção explícita na amostragem | 23-40 | codegraph explore após reteste TTY com imagem espelhada em Y | 2026-12-11 |
| `Transform::Flipped180` | smithay@57e69728 | referecias/smithay/src/backend/renderer/mod.rs | variante com matriz `[1,0,0,-1]`; usada somente na textura do Servo, não no input ou cursor; o mapeamento por `transform_point_in` está registrado na entrada `Transform::{invert,transform_size,transform_point_in,transform_rect_in}` | 179-193 | codegraph explore | 2026-12-11 |
| `build_texture_mat` | smithay@57e69728 | referecias/smithay/src/backend/renderer/gles/mod.rs | aplica a transformação e translação `Flipped180` às coordenadas UV antes do recorte `src`; confirma que o argumento de `render_texture_from_to` corrige a origem sem alterar a projeção da saída | 3303-3343 | codegraph explore | 2026-12-11 |
| `DrmCanvas::PresentCanvas` | domicile@ec602506 | referecias/domicile/platform/core/engine/src/ui/ozone/platform/drm/domicile/drm_canvas.cc | referência comparada: o caminho software copia regiões do `SkPixmap` top-left para dumb buffers e faz flip KMS; não há importação de um FBO Servo equivalente ao do shellkit para reutilizar | 79-114 | codegraph explore | 2026-12-11 |

| `Output::new` / `create_global` / `change_current_state` / `set_preferred` | smithay@57e69728 | referecias/smithay/src/output.rs | `Output::new(name: String, PhysicalProperties { size, subpixel, make, model, serial_number })`; `output.create_global::<App>(&dh) -> GlobalId`; `output.change_current_state(Some(Mode { size, refresh: 60_000 }), None, None, Some((0,0).into()))`; `output.set_preferred(mode)` — exigência do foot ("no monitors available") | 115-127 / 213 | leitura do anvil pinado | 2026-12-06 |
| `OutputManagerState::new` / `OutputHandler` | smithay@57e69728 | referecias/smithay/src/wayland/output/mod.rs | `pub fn new() -> Self` (sem xdg); `pub trait OutputHandler { fn output_bound(...) {} }` — impl vazia basta (`impl OutputHandler for App {}`, anvil state.rs:254); dispatch coberto por `delegate_dispatch2!` | 124-133 / 254 | leitura | 2026-12-06 |
| `smithay::output::{Mode, Output, PhysicalProperties, Subpixel}` | smithay@57e69728 | referecias/smithay/anvil/src/winit.rs | módulo de alto nível `smithay::output` (distinto de `wayland::output`, que tem `OutputManagerState`/`OutputHandler`) | 31 | leitura | 2026-12-06 |
| `GlesTexture::is_y_inverted` | smithay@57e69728 | referecias/smithay/src/backend/renderer/gles/texture.rs | `pub fn is_y_inverted(&self) -> bool` — metadado da orientação da textura importada; import SHM constrói `y_inverted: false` (gles/mod.rs:952) | 51-53 | leitura direta após falha visual run5 | 2026-12-06 |
| `WebRenderExternalImageHandlers::lock` (UV Embedder) | servo@b58f3fe6 + patches locais | third_party/servo/components/shared/paint/lib.rs ; vendor/webrender/src/renderer/external_image.rs | ramo `Embedder` produz `ExternalImage { uv: TexelRect, source }`; `normalized_uvs: false` significa UV em pixels (webrender_api image.rs:105-110,174-180); WebGL usa `(0,h)→(w,0)`, mas textura Wayland/Smithay top-left exige `(0,0)→(w,h)` | 686-738 / 34-50 | leitura + captura `g3-shm-run5-y-inverted.png` | 2026-12-06 |
| `PointerHandle::button` / `ButtonEvent` | smithay@57e69728 | referecias/smithay/src/input/pointer/mod.rs | `pub fn button(&self, data: &mut D, event: &ButtonEvent)`; `ButtonEvent { serial: Serial, time: InputTime, button: u32, state: ButtonState }`; BTN_LEFT=`0x110` | 304-325 / 944-961 | codegraph + leitura | 2026-12-07 |
| `ButtonState` / `KeyState` | smithay@57e69728 | referecias/smithay/src/backend/input/mod.rs | enums `Pressed`/`Released`; `KeyState` alimenta `KeyboardHandle::input` | 123-131 / 180-187 | codegraph + leitura | 2026-12-07 |
| `Keycode::new` | smithay@57e69728 ; xkbcommon@0.9.0 | referecias/smithay/src/input/keyboard/mod.rs | backend winit converte `(self.key + 8).into()`; para input sintético, `Keycode::new(evdev + 8)`; `KeyboardHandle::input(data, Keycode, KeyState, Serial, InputTime, filter)` | 72-73 / 56-61 ; keyboard/mod.rs:1110-1123 | leitura da fonte pinada/vendor do lock | 2026-12-07 |
| `wl_surface.frame` / `wl_callback.done` / `wl_buffer.release` | wayland-client@0.31.15 ; smithay@57e69728 | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/wayland-client-0.31.15/wayland.xml | `surface.frame(qh, user_data) -> WlCallback`; `done { callback_data: u32 }` é destructor; `release` permite reutilizar o buffer; cliente solicita no máximo um callback por commit e só produz o próximo em `done` | XML 180-194,551-557,1628-1647 / Rust 75-112 | fonte do lock + cliente pinado; `EventQueue::blocking_dispatch` faz `conn.flush` (event_queue.rs:398-405) | 2026-12-07 |
| `wl_surface.damage_buffer` | smithay@57e69728 | referecias/smithay/test_clients/src/lib.rs | `wl_surface.damage_buffer(0, 0, width as i32, height as i32)` antes de `frame`/attach/commit | 102-111 | leitura da fonte pinada | 2026-12-07 |

### G3 — correção local de ordem de época (enforced por pixels no run8b)

| símbolo | projeto@SHA | arquivo | assinatura normalizada | linha | consulta | verificado em |
|---|---|---|---|---|---|---|
| `CrossProcessPaintApi::delay_new_frame_for_external_image` | servo@b58f3fe6 (patch local `f8e6d6f0555`) | third_party/servo/components/shared/paint/lib.rs | `pub fn delay_new_frame_for_external_image(&self, webview_id: WebViewId, pipeline_id: PipelineId, image_epoch: Epoch, image_key: ImageKey)` encaminha para `delay_new_frame_for_canvas` | 316 | diff do commit + `cargo check -j 2` | 2026-12-06 |
| `HTMLCanvasElement::update_rendering` (external hook) | servo@b58f3fe6 (patch local `f8e6d6f0555`) | third_party/servo/components/script/dom/html/embedded_content/htmlcanvaselement.rs | com hook ativo chama `paint_api().delay_new_frame_for_external_image(..., epoch, image_key)` antes do retorno; integração de commits externos recorrentes ainda NÃO PROVADA | 480 | diff do commit + `cargo check -j 2` | 2026-12-06 |
| `CrossProcessPaintApi::update_external_image` | servo@b58f3fe6 + patches locais | third_party/servo/components/shared/paint/lib.rs | `pub fn update_external_image(&self, webview_id: WebViewId, key: ImageKey, descriptor: ImageDescriptor, data: SerializableImageData, epoch: Epoch)`; cria `ImageUpdate::UpdateExternalImage` | 436-454 | leitura da implementação local + `cargo check --release -p servo-paint` exit 0 | 2026-12-07 |
| `ImageUpdate::UpdateExternalImage` | servo@b58f3fe6 + patches locais | third_party/servo/components/shared/paint/lib.rs | variante `(WebViewId, ImageKey, ImageDescriptor, SerializableImageData, Epoch)` específica para imagem do embedder; demais variantes inalteradas | 801-808 | leitura da implementação local + cargo check | 2026-12-07 |
| `PipelineDetails::installed_display_list_epoch` | servo@b58f3fe6 + patches locais | third_party/servo/components/paint/pipeline_details.rs | `Option<Epoch>` separado da época otimista anunciada por `update_epoch`; só avança ao instalar a lista na transação | 69-76 | leitura de `document.rs:3481-3514`, `painter.rs` e `screenshot.rs:105-137` + cargo check | 2026-12-07 |
| `Painter::root_display_list_has_reached` / `apply_deferred_external_images` | servo@b58f3fe6 + patches locais | third_party/servo/components/paint/painter.rs | consulta a raiz do `WebViewId`; update futuro fica em `deferred_external_images`; updates elegíveis entram na mesma `Transaction` da display list raiz | 1186-1225 | leitura da implementação local + `cargo check --release -p servo-paint` exit 0 | 2026-12-07 |
| `Painter::take_installed_root_epochs` | servo@b58f3fe6 + patches locais | third_party/servo/components/paint/painter.rs | `pub(crate) fn take_installed_root_epochs(&mut self) -> Vec<(WebViewId, u32)>`; drena épocas de listas raiz já instaladas, sem usar a época otimista de screenshot | 1675 | leitura da implementação local + cargo check | 2026-12-07 |
| `Paint::take_installed_root_epochs` | servo@b58f3fe6 + patches locais | third_party/servo/components/paint/paint.rs | agrega `take_installed_root_epochs` dos painters após `perform_updates`, antes de chamar delegates sem borrow reentrante | 399-405 | leitura da implementação local + cargo check | 2026-12-07 |
| `WebViewDelegate::notify_display_list_installed` | servo@b58f3fe6 + patches locais | third_party/servo/components/servo/webview_delegate.rs | `fn notify_display_list_installed(&self, _webview: WebView, _epoch: u32) {}`; notificação default para sincronização de imagens do embedder | 964 | leitura da implementação local + `run8b-epoch.log` | 2026-12-07 |
| `Servo::next_embedder_external_image_id` | servo@b58f3fe6 + patches locais | third_party/servo/components/servo/servo.rs | `pub fn next_embedder_external_image_id(&self) -> ExternalImageId`; usa o manager compartilhado com `WebRenderImageHandlerType::Embedder`, permitindo um ID por geração de textura | 1349-1356 | leitura de `shared/paint/lib.rs:632-670` + cargo check e run8b | 2026-12-07 |

## P1 — esqueleto andante (adicionado em 2026-12-08, antes do código do shellkitd)

Extração `shellkit-web/render.rs` + `external_images.rs`: sem APIs novas (reuso
das seções S3/S4b/G3/S6). Novidades abaixo são do `shellkit-compositor`
(metadados de toplevel, configure/close, estados) e dos testes headless.

| símbolo | projeto@SHA | arquivo | assinatura normalizada | linha | consulta | verificado em |
|---|---|---|---|---|---|---|
| `XdgShellHandler::title_changed` / `app_id_changed` | smithay@57e69728 | referecias/smithay/src/wayland/shell/xdg/mod.rs | `fn title_changed(&mut self, surface: ToplevelSurface) {}`; `fn app_id_changed(&mut self, surface: ToplevelSurface) {}` — sem valor no parâmetro; ler dos atributos do role | 1204 / 1207 | grep -n + leitura | 2026-12-08 |
| `XdgToplevelSurfaceData` (attrs `title`/`app_id`) | smithay@57e69728 | referecias/smithay/src/wayland/shell/xdg/mod.rs | `pub type XdgToplevelSurfaceData = Mutex<XdgToplevelSurfaceRoleAttributes>`; `pub title: Option<String>`, `pub app_id: Option<String>`; acesso: `compositor::with_states(&wl, \|states\| states.data_map.get::<XdgToplevelSurfaceData>())`. **NÃO** estão em `ToplevelState` (with_pending_state) — E0609 no build | 368 / 378 / ~393 | leitura + erro de build corrigido | 2026-12-08 |
| `ToplevelState` (campos reais) | smithay@57e69728 | referecias/smithay/src/wayland/shell/xdg/mod.rs | `pub size: Option<Size<i32, Logical>>`, `pub states: ToplevelStateSet`, `bounds`, `fullscreen_output`, `decoration_mode`, `capabilities` — sem title/app_id | 870 / 879 | erro de build (E0609) + leitura | 2026-12-08 |
| `ToplevelStateSet::contains` / `set` / `unset` | smithay@57e69728 | referecias/smithay/src/wayland/shell/xdg/mod.rs | `pub fn contains(&self, state: xdg_toplevel::State) -> bool`; `pub fn set(&mut self, state) -> bool`; `pub fn unset(&mut self, state) -> bool`; `into_filtered_states` filtra por versão do cliente | 915-975 | leitura | 2026-12-08 |
| `ToplevelSurface::send_close` / `send_configure` / `wl_surface` / `with_pending_state` | smithay@57e69728 | referecias/smithay/src/wayland/shell/xdg/mod.rs | `pub fn send_close(&self)`; `pub fn send_configure(&self) -> Serial`; `pub fn wl_surface(&self) -> &wl_surface::WlSurface`; `pub fn with_pending_state<F, T>(&self, f: F) -> T` | 1678 / 1489 / 1684 / 1700 | grep -n + leitura | 2026-12-08 |
| `xdg_toplevel::State::Suspended` (e ausência de estado "minimized") | wayland-protocols@0.32.13 (vendor do lock) | vendor/wayland-protocols/protocols/stable/xdg-shell/xdg-shell.xml | `<entry name="suspended" value="9" since="6">`; **não existe estado de configure "minimized"** — há o request `set_minimized` (cliente→compositor) e a capability `minimize=4`; minimizar = esconder a superfície na cena + `Suspended` | 909-910 / 1131 / 1217 | grep no XML do vendor + E0599 no build | 2026-12-08 |
| `smithay::backend::allocator::Format` | smithay@57e69728 | referecias/smithay/src/backend/allocator/mod.rs | `pub use drm_fourcc::{DrmFormat as Format, DrmFourcc as Fourcc, DrmModifier as Modifier, ...}` — o caminho `allocator::format::Format` é PRIVADO (E0603 no build) | 38-41 | erro de build + leitura | 2026-12-08 |
| `UserDataMap::get` | smithay@57e69728 | referecias/smithay/src/utils/user_data.rs | `pub fn get<T: 'static>(&self) -> Option<&T>` (data_map; `UserData::get` análogo na :78) | 126 | grep -n + leitura | 2026-12-08 |
| `wayland_server::Resource::from_id` (teste) | wayland-server@0.31.14 (vendor do lock) | vendor/wayland-server/src/lib.rs | `fn from_id(dh: &DisplayHandle, id: ObjectId) -> Result<Self, InvalidId>` — aceita id nulo (recurso nulo válido); usado só em teste headless | 192 | grep + teste | 2026-12-08 |
| `wayland_server::backend::ObjectId::null` (teste) | wayland-backend@0.3.17 (vendor do lock) | vendor/wayland-backend/src/server_api.rs | `pub fn null() -> ObjectId` — id nulo nunca foi válido; `from_id` com ele cria recurso nulo (não Err) | 160 | leitura + teste | 2026-12-08 |
| `CreateShellOptions.autoPoll` | shellkit@local | packages/core/src/shell.ts | `autoPoll?: boolean` — default `true` com `window`; após `shell.hello`, inicia `pollEvents` no mesmo handle e reidrata por handshake em lacuna/erro | 36 | codegraph explore (`createShell installPush pollEvents`) + ADR-0006 | 2026-12-08 |
| `ShellHandle.close` | shellkit@local | packages/core/src/shell.ts | `close(): void` — encerra o long-poll do handle; `ShellProvider` fecha apenas handles que ele próprio criou | 29 | codegraph explore + teste `transport.test.mjs` | 2026-12-08 |
| `ShellClient.pollEvents` (deduplicação) | shellkit@local | packages/core/src/client.ts | eventos `seq <= client.seq` são ignorados (push pode vencer o poll pendente); apenas seq futuro com lacuna chama `onGap` | 147 | codegraph explore + teste de duplicata push/poll | 2026-12-08 |
| `ShellState::new_embedded` | shellkit@local | crates/shellkit-web/src/shell_protocol.rs | `pub fn new_embedded(index: &'static str, expected_password: &str) -> Arc<Self>` — assets `app` limitados a `/` e `/index.html`, bytes embutidos, sem fallback de disco | 70 | codegraph explore (`ShellProtocolHandler load resolve_asset`) + `cargo test -p shellkitd --bin shellkitd` | 2026-12-08 |
| `shellkitd::parse_args` / `Cli` | shellkit@local | crates/shellkitd/src/main.rs | `--desktop <dist>` canônico com `index.html`, comum a nested/session/trace; sem args = welcome; `session` recusado até M4 | 1690 | leitura do contrato SPEC 6.1 + 3 testes CLI | 2026-12-08 |
| `ShellDelegate::request_navigation` | shellkit@local | crates/shellkitd/src/main.rs | implementa o hook pinado `WebViewDelegate::request_navigation`: `NavigationRequest::allow()` só para scheme `shell`, demais `deny()`; contador `navigation_denied` para prova runtime | 142 | codegraph explore + fonte Servo já registrada no S2 (`webview_delegate.rs`) | 2026-12-08 |
| `BuildOptions.lib` / `LibraryOptions` | vite@6.4.6 | examples/minimal/node_modules/vite/dist/node/index.d.ts | `lib?: LibraryOptions | false`; `entry`, `name`, `formats?: LibraryFormats[]`, `fileName?: string | ((format, entryName) => string)`; usado com `formats:['iife']` e `shell.js` | 2653 / 2699-2719 | Context7 (`build.lib`/IIFE e `build.rollupOptions`) + tipos instalados + build/gate do IIFE | 2026-12-08 |
| `desktop_entries` | freedesktop-desktop-entry@0.8.4 (Cargo.lock) | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/freedesktop-desktop-entry-0.8.4/src/lib.rs | `pub fn desktop_entries(locales: &[String]) -> Vec<DesktopEntry>`; usa `Iter::new(default_paths())` e `DesktopEntry::from_path` | 25 | fonte do registry na versão recém-fixada no lock; Context7 consultado, sem entrada para este crate | 2026-12-08 |
| `Iter::new` | freedesktop-desktop-entry@0.8.4 (Cargo.lock) | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/freedesktop-desktop-entry-0.8.4/src/iter.rs | `pub fn new<I: Iterator<Item = PathBuf>>(directories_to_walk: I) -> Self`; ordem dos caminhos preserva precedência XDG | 21 | leitura da fonte pinada + testes de fixture | 2026-12-08 |
| `DesktopEntry::from_path` | freedesktop-desktop-entry@0.8.4 (Cargo.lock) | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/freedesktop-desktop-entry-0.8.4/src/decoder.rs | `pub fn from_path<L>(path: impl Into<PathBuf>, locales: Option<&[L]>) -> Result<DesktopEntry, DecodeError>` | 212 | leitura da assinatura na fonte pinada | 2026-12-08 |
| `DesktopEntry::id` / `name` / `comment` / `icon` / `exec` | freedesktop-desktop-entry@0.8.4 (Cargo.lock) | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/freedesktop-desktop-entry-0.8.4/src/lib.rs | `id()->&str`; `name`/`comment` localizados retornam `Option<Cow<str>>`; `icon`/`exec` retornam `Option<&str>` | 233 / 276-305 | leitura da fonte pinada + construção real de `AppEntry` | 2026-12-08 |
| `DesktopEntry::categories` / `hidden` / `no_display` / `terminal` / `path` / `type_` | freedesktop-desktop-entry@0.8.4 (Cargo.lock) | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/freedesktop-desktop-entry-0.8.4/src/lib.rs | `categories()->Option<Vec<&str>>`; flags retornam `bool`; `path` e `type_` retornam `Option<&str>` | 322 / 349-417 | leitura da fonte pinada + filtros testados | 2026-12-08 |
| `DesktopEntry::parse_exec` | freedesktop-desktop-entry@0.8.4 (Cargo.lock) | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/freedesktop-desktop-entry-0.8.4/src/exec.rs | `pub fn parse_exec(&self) -> Result<Vec<String>, ExecError>`; expande field codes com lista de URIs vazia, sem shell | 21 | leitura da fonte pinada + teste `foot --title=shellkit-proof` → argv | 2026-12-08 |
| `AppCatalog::discover` / `launch` / `spawn_app` | shellkit@local | crates/shellkitd/src/apps.rs | varredura XDG e snapshot real; `launch(&self,id)->Result<LaunchSpec,RpcErr>`; `spawn_app(&LaunchSpec,&str)->Result<Child,RpcErr>` aplica ambiente Wayland, identidade do usuário sudo e stderr herdado | 28 / 266 / 153 | codegraph + `cargo test -p shellkitd --bin shellkitd` (27/27) | 2026-12-11 |
| `setpriv --reuid --regid --init-groups` | util-linux local (`/usr/bin/setpriv`) | docs/evidence/M4/client-launch-setpriv-help-20261211.txt | `--reuid <uid>` define UID real+efetivo; `--regid <gid>` define GID real+efetivo; `--init-groups` inicializa grupos suplementares; `--` separa opções do programa | 9-17 | `setpriv --help` executado; saída bruta versionada; sem `--no-sandbox` | 2026-12-11 |
| `std::os::unix::fs::chown` | Rust 1.99.1 (toolchain pinada) | crates/shellkitd/src/apps.rs | `chown(path, Some(uid), Some(gid)) -> io::Result<()>`; usada somente no socket Wayland da sessão elevada | 140 | sonda `/tmp/opencode/shellkit-chown-probe.rs` compilada por `rustc 1.99.1`, exit 0; não altera o diretório de runtime | 2026-12-11 |
| `ConfigFile.define` (`process.env.NODE_ENV`) | vite@6.4.6 | examples/minimal/node_modules/vite/dist/node/index.d.ts | `define?: Record<string, any>`; em library mode, `process.env.*` não é substituído por padrão; `define: { 'process.env.NODE_ENV': '"production"' }` faz substituição estática para o bundle browser | tipo local / docs `guide/build.md` e `config/shared-options.md` | Context7 `/vitejs/vite` 6.4.x + build IIFE e gate que rejeita `process.env.NODE_ENV` residual | 2026-12-09 |
| `JSValue` | servo@b58f3fe6 | referecias/servo/components/shared/embedder/lib.rs | `pub enum JSValue { Undefined, Null, Boolean(bool), Number(f64), String(String), ... }`; reexportado por `components/servo/lib.rs:70` (`pub use embedder_traits::{submit_resource_reader, *}`); necessário para asserções tipadas da prova P1 | 1063-1077 | codegraph explore no checkout pinado + grep da reexportação | 2026-12-09 |
| `euclid::rect` | euclid@0.22.14 (Cargo.lock) | ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/euclid-0.22.14/src/rect.rs | `pub const fn rect<T, U>(x: T, y: T, w: T, h: T) -> Rect<T, U>`; convertido em `DeviceIntRect` para a captura de desenvolvimento | 687 | leitura da fonte da versão travada no lock + erro E0308 do compilador | 2026-12-09 |
| `Node::textContent` (`GetTextContent`) | servo@b58f3fe6 | referecias/servo/components/script/dom/node/node.rs | `fn GetTextContent(&self) -> Option<DOMString>`; em `Element` concatena os descendentes e em `Document` retorna `None` — por isso a sonda usa `document.body.textContent`, não `document.textContent` | 4072-4087 | codegraph explore no checkout pinado; `innerText` não produziu a asserção no welcome | 2026-12-09 |

## Move interativo / handoff SSD / pacing (2026-12-09)

| símbolo | Projeto@SHA ou versão | Arquivo | Assinatura / comportamento verificado | Linha | Fonte da consulta | Data |
|---|---|---|---|---|---|---|
| `XdgShellHandler::move_request` / `resize_request` | smithay@57e69728 | referecias/smithay/src/wayland/shell/xdg/mod.rs | `fn move_request(&mut self, surface: ToplevelSurface, seat: wl_seat::WlSeat, serial: Serial)`; `fn resize_request(..., serial: Serial, edges: xdg_toplevel::ResizeEdge)` | 1110-1121 | codegraph explore + leitura | 2026-12-09 |
| `XdgShellHandler::ack_configure` / `Configure::Toplevel` | smithay@57e69728 | referecias/smithay/src/wayland/shell/xdg/mod.rs | `fn ack_configure(&mut self, surface: WlSurface, configure: Configure)`; variante `Toplevel(ToplevelConfigure)` | 1161-1162 / 2158-2168 | codegraph explore + leitura | 2026-12-09 |
| `ToplevelSurface::send_configure` / `send_pending_configure` | smithay@57e69728 | referecias/smithay/src/wayland/shell/xdg/mod.rs | `send_configure() -> Serial`; `send_pending_configure() -> Option<Serial>` só envia se `has_pending_changes`; serial fica pendente de ack no Smithay | 1464-1489 / 1523-1562 | leitura da fonte pinada | 2026-12-09 |
| `PointerHandle::has_grab` / `grab_start_data` / `unset_grab` | smithay@57e69728 | referecias/smithay/src/input/pointer/mod.rs | `has_grab(serial) -> bool`; `grab_start_data() -> Option<GrabStartData<D>>`; `unset_grab(&self, data, serial, time)` remove o grab sem sintetizar release | 191-220 | codegraph explore + leitura | 2026-12-09 |
| `PointerHandle::motion` | smithay@57e69728 | referecias/smithay/src/input/pointer/mod.rs | após remover o ClickGrab, `motion(data, None, &MotionEvent)` faz a notificação normal de leave; o release posterior com foco vazio não volta ao cliente | 107 | codegraph explore + leitura da implementação de `ClickGrab` em `grab.rs:359-433` | 2026-12-09 |
| `PointerHandle::button` | smithay@57e69728 | referecias/smithay/src/input/pointer/mod.rs | `button` atualiza `pressed_buttons` mesmo quando o grab intercepta e não encaminha; release sem foco limpa o estado sem entregar release ao cliente | 111 | leitura da fonte pinada | 2026-12-09 |
| `Element::SetPointerCapture` / `ReleasePointerCapture` | servo@b58f3fe6 | referecias/servo/components/script/dom/element/element.rs | `SetPointerCapture(i32) -> ErrorResult`; sem ponteiro ativo retorna `Ok(())` sem capturar; `ReleasePointerCapture` exige ponteiro ativo; por isso o handoff estabelece o press no WebView antes de iniciar o controlador | 4718 | codegraph explore + grep + leitura | 2026-12-09 |
| Pointer events React | react@19 (projeto `^19.0.0`) | docs/TOOLS.md | `onPointerDown/Move/Up/Cancel`, `event.currentTarget.setPointerCapture(event.pointerId)`; atualização direta de `ref.current.style.transform` evita state React por movimento | 105 | Context7 resolve + query-docs em `/reactjs/react.dev`, seções `learn/updating-objects-in-state` e `reference/react-dom/components/common`; registro local em TOOLS.md | 2026-12-09 |
| `XdgToplevel::_move` / `resize` (cliente de prova) | wayland-client@0.31.15 + wayland-protocols@0.32.13 | vendor/wayland-scanner/src/client_gen.rs + protocolos/stable/xdg-shell/xdg-shell.xml | requests `move(seat,serial)` e `resize(seat,serial,edges)`; o scanner prefixa keywords com `_` (`format_ident!("{}{}", if is_keyword { "_" }, request.name)`), logo `_move(&WlSeat, Serial/u32)`; `resize` preserva o nome | client_gen.rs:183-219; util.rs:15-44 | leitura do scanner/XML no vendor + erro E0599 corrigido | 2026-12-09 |
| `InputRouter::set_titlebar_height` | shellkit@local | crates/shellkit-web/src/input_router.rs | `set_titlebar_height(&mut self, id: &str, height: f64) -> Result<(), String>` rejeita altura negativa/não finita; `hit_test` entrega a faixa `y < rect.y + height` ao WebView e o restante ao cliente; altura é medida pela página, não fixa no Rust | 246 | codegraph explore + `grep -n` na fonte do workspace | 2026-12-10 |
| `InputRouter::clear_titlebar_height` | shellkit@local | crates/shellkit-web/src/input_router.rs | `clear_titlebar_height(&mut self, id: &str)` remove a medida quando a janela morre | 254 | codegraph explore + `grep -n` na fonte do workspace | 2026-12-10 |
| `windows.setTitlebarHeight` | shellkit@local | crates/shellkitd/src/main.rs | RPC tokenizado registrado em `ShellState`; parâmetros `{id, height}` viram `WebCommand::TitlebarHeight`, aplicados ao roteador antes do hit-test; erro `invalid_params` sem `height` | 558 | codegraph explore + `grep -n` na fonte do workspace | 2026-12-10 |
| `nextMoveRect` / `useMoveDrag` | shellkit@local | packages/react/src/window-drag.ts | helper puro `nextMoveRect(start,x,y,startX,startY)` preserva tamanho; hook liga titlebar, captura, `translate3d`, RPC `windows.setGeometry`, handoff e limpeza no release | 42 / 68 | `grep -n` na fonte do workspace + `npm --prefix packages/react run typecheck` | 2026-12-10 |
