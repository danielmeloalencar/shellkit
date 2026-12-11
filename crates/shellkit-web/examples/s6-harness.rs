/*!
S6 harness — input e foco de produção (marco M3, SPEC 5.2/7.2, gate 6.3).

Reusa a infraestrutura do G3 (EGL compartilhado + WebRender em FBO + frame
clock + compositor Wayland aninhado + provider de imagens externas), mas o
hit-test é a GEOMETRIA LÓGICA autoritativa do Rust (`input_router.rs`). Nenhuma
inversão manual de matriz CSS: a página calcula `DOMMatrix.inverse()` e o Rust
apenas aplica o mapa output→local recebido pelo canal `surface_placements`
(`visualOnly:false`, carimbado por frame). Sem novos patches no Servo (ADR-0013).

Fases (selecionadas por `S6_PHASES`, todas logadas com `label@ms`):

  trace       — runtime do no-readback (gleam/glow) por 10 s, sem dev-screenshot
                no caminho de apresentação; controle negativo à parte.
  coordinates — erro de coordenadas ≤ 1 px nos cantos/centro pela geometria
                lógica, com transform CSS ativo mas sem opt-in.
  optin       — `surface_placements`: visualOnly:true ignorado; opt-in aplica o
                mapa já invertido; latência do canal medida; expira por frame.
  keyboard    — foco por `windows.focus`, atalhos por tabela no Rust, emergência
                fixa, acorde desconhecido passa ao foco, cursor e grab implícito.
  foot        — cliente real (`foot`) composto e respondendo a teclado/ponteiro.
  metrics     — latência release/60 Hz: input→present e commit→present
                (p50/p95/p99), perdas/coalescência, soak curto de fds/RSS.

O present espera o WebRender pintar cada imagem recém-publicada (unlock durante
o paint) para que commit→present não ganhe um frame de textura atrasada.

Restrições: sem hole-punch (janela do cliente é textura na cena); screenshots
somente sob a feature `dev-screenshot` (restrição 3); nenhum contato upstream.

Uso:
  CARGO_TARGET_DIR=/home/daniel/shellkit/.target \
    cargo run --release -p shellkit-web --features dev-screenshot --example s6-harness
*/

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
#[cfg(not(feature = "dev-screenshot"))]
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use cursor_icon::CursorIcon;
use dpi::PhysicalSize;
use euclid::Point2D;
use servo::protocol_handler::ProtocolRegistry;
use servo::{
    CSSPixel, Code, ConsoleLogLevel, Cursor, EmbedderExternalImageProvider, EventLoopWaker,
    ExternalImageId, ImageKey, InputEvent as ServoInputEvent, Key, KeyState as ServoKeyState,
    KeyboardEvent as ServoKeyboardEvent, LoadStatus, Location, Modifiers, MouseButton,
    MouseButtonAction, MouseButtonEvent, MouseMoveEvent, RefreshDriver, RenderingContext,
    RgbaImage, SerializableImageData, Servo, ServoBuilder, WebView, WebViewBuilder,
    WebViewDelegate, WebViewPoint,
};
use servo_base::Epoch;
use shellkit_protocol::RpcErr;
use shellkit_web::input_router::{
    GlobalAction, InputRouter, KeyModifiers, KeyboardRoute, LogicalRect, LogicalWindow,
    OutputPoint, PointerRoute, Shortcut, SurfacePlacement,
};
use shellkit_web::shell_protocol::{ShellProtocolHandler, ShellState};
use smithay::backend::allocator::dmabuf::Dmabuf;
use smithay::backend::egl::EGLContext;
use smithay::backend::input::{
    AbsolutePositionEvent, ButtonState, InputEvent, InputTime, KeyState, KeyboardKeyEvent, Keycode,
    PointerButtonEvent,
};
use smithay::backend::renderer::gles::{GlesRenderer, GlesTexture};
use smithay::backend::renderer::utils::{
    on_commit_buffer_handler, with_renderer_surface_state, Buffer as SurfaceBuffer,
};
use smithay::backend::renderer::{buffer_type, BufferType, Frame, ImportAll, ImportDma, Renderer};
use smithay::backend::winit::{self, WinitEvent};
use smithay::input::keyboard::{FilterResult, KeyboardHandle};
use smithay::input::pointer::{ButtonEvent, MotionEvent, PointerHandle};
use smithay::input::{Seat, SeatHandler, SeatState};
use smithay::output::{Mode, Output, PhysicalProperties, Subpixel};
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel;
use smithay::reexports::wayland_server::backend::{ClientData, ClientId, DisconnectReason};
use smithay::reexports::wayland_server::protocol::{wl_buffer, wl_seat, wl_surface::WlSurface};
use smithay::reexports::wayland_server::{Client, Display, ListeningSocket, Resource};
use smithay::utils::{Physical, Point, Rectangle, Serial, Size, Transform};
use smithay::wayland::buffer::BufferHandler;
use smithay::wayland::compositor::{
    with_states, with_surface_tree_downward, CompositorClientState, CompositorHandler,
    CompositorState, SurfaceAttributes, TraversalAction,
};
use smithay::wayland::dmabuf::{DmabufGlobal, DmabufHandler, DmabufState, ImportNotifier};
use smithay::wayland::output::{OutputHandler, OutputManagerState};
use smithay::wayland::pointer_constraints::PointerConstraintsHandler;
use smithay::wayland::selection::data_device::{
    DataDeviceHandler, DataDeviceState, WaylandDndGrabHandler,
};
use smithay::wayland::selection::SelectionHandler;
use smithay::wayland::shell::xdg::{
    PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState,
};
use smithay::wayland::shm::{ShmHandler, ShmState};
use surfman::Error as SurfmanError;
// `::winit` (não `winit`): o nome `winit` está sombreado pelo
// `use smithay::backend::winit;` deste harness.
use ::winit::event_loop::pump_events::PumpStatus;
use webrender_api::{ExternalImageData, ExternalImageType, ImageBufferKind};

macro_rules! say {
    ($($arg:tt)*) => {{
        println!($($arg)*);
        let _ = std::io::stdout().flush();
    }};
}

static START: OnceLock<Instant> = OnceLock::new();

fn ts() -> u128 {
    START.get().map(|t| t.elapsed().as_millis()).unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Frame clock (padrão S3)
// ---------------------------------------------------------------------------

#[derive(Default)]
struct WinitFrameClock {
    pending: std::sync::Mutex<Vec<Box<dyn Fn() + Send + 'static>>>,
    ticks: std::sync::atomic::AtomicU64,
}

impl WinitFrameClock {
    fn tick(&self) {
        let callbacks: Vec<Box<dyn Fn() + Send + 'static>> = {
            let mut pending = self.pending.lock().unwrap();
            std::mem::take(&mut *pending)
        };
        self.ticks
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        for callback in callbacks {
            callback();
        }
    }
}

impl RefreshDriver for WinitFrameClock {
    fn observe_next_frame(&self, start_frame_callback: Box<dyn Fn() + Send + 'static>) {
        self.pending.lock().unwrap().push(start_frame_callback);
    }
}

// ---------------------------------------------------------------------------
// RenderingContext sobre EGL compartilhado (padrão S3, verbatim)
// ---------------------------------------------------------------------------

// Instrumentação do gate de runtime da restrição 3. Só existe no binário sem
// dev-screenshot: nas capturas de evidência a leitura é permitida e não deve
// ser contada como violação do caminho de apresentação.
#[cfg(not(feature = "dev-screenshot"))]
static TRACED_READ_PIXELS_REAL: AtomicPtr<()> = AtomicPtr::new(std::ptr::null_mut());

#[cfg(not(feature = "dev-screenshot"))]
extern "system" fn traced_gl_read_pixels(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    format: u32,
    type_: u32,
    pixels: *mut std::ffi::c_void,
) {
    eprintln!("[no-readback-trace] glReadPixels chamado");
    let real = TRACED_READ_PIXELS_REAL.load(Ordering::Relaxed);
    if real.is_null() {
        return;
    }
    let real: unsafe extern "system" fn(i32, i32, i32, i32, u32, u32, *mut std::ffi::c_void) =
        unsafe { std::mem::transmute(real) };
    unsafe { real(x, y, width, height, format, type_, pixels) }
}

#[cfg(not(feature = "dev-screenshot"))]
fn trace_gl_loader(symbol: &str) -> *const std::ffi::c_void {
    let real = unsafe { smithay::backend::egl::get_proc_address(symbol) };
    // Substituição ativa apenas no binário sem dev-screenshot.
    if symbol == "glReadPixels" {
        TRACED_READ_PIXELS_REAL.store(real as *mut (), Ordering::Relaxed);
        return traced_gl_read_pixels as *const std::ffi::c_void;
    }
    real
}

struct EglRenderingContext {
    size: Cell<PhysicalSize<u32>>,
    egl: EGLContext,
    gleam_gl: Rc<dyn gleam::gl::Gl>,
    glow_gl: Arc<glow::Context>,
    fbo: Cell<u32>,
    texture: Cell<u32>,
    depth_rb: Cell<u32>,
    refresh_driver: Option<Rc<dyn RefreshDriver>>,
}

impl EglRenderingContext {
    fn new(
        shared: &EGLContext,
        size: PhysicalSize<u32>,
        refresh_driver: Rc<dyn RefreshDriver>,
    ) -> Result<Self, String> {
        let display = shared.display().clone();
        let egl = EGLContext::new_shared(&display, shared)
            .map_err(|e| format!("EGLContext::new_shared: {e}"))?;
        unsafe {
            egl.make_current()
                .map_err(|e| format!("make_current: {e}"))?;
        }
        #[cfg(not(feature = "dev-screenshot"))]
        let gleam_gl = unsafe { gleam::gl::GlesFns::load_with(trace_gl_loader) };
        #[cfg(feature = "dev-screenshot")]
        let gleam_gl = unsafe {
            gleam::gl::GlesFns::load_with(|s| {
                smithay::backend::egl::get_proc_address(s) as *const _
            })
        };
        #[cfg(not(feature = "dev-screenshot"))]
        let glow_gl = unsafe { glow::Context::from_loader_function(trace_gl_loader) };
        #[cfg(feature = "dev-screenshot")]
        let glow_gl = unsafe {
            glow::Context::from_loader_function(|s| {
                smithay::backend::egl::get_proc_address(s) as *const _
            })
        };
        let ctx = Self {
            size: Cell::new(size),
            egl,
            gleam_gl: gleam_gl.clone(),
            glow_gl: Arc::new(glow_gl),
            fbo: Cell::new(0),
            texture: Cell::new(0),
            depth_rb: Cell::new(0),
            refresh_driver: Some(refresh_driver),
        };
        ctx.allocate_framebuffer(size);
        Ok(ctx)
    }

    fn allocate_framebuffer(&self, size: PhysicalSize<u32>) {
        let gl = &self.gleam_gl;
        let fbos = gl.gen_framebuffers(1);
        let fbo = fbos[0];
        gl.bind_framebuffer(gleam::gl::FRAMEBUFFER, fbo);

        let texture = if self.texture.get() != 0 {
            gl.bind_texture(gleam::gl::TEXTURE_2D, self.texture.get());
            self.texture.get()
        } else {
            let texs = gl.gen_textures(1);
            let tex = texs[0];
            gl.bind_texture(gleam::gl::TEXTURE_2D, tex);
            tex
        };
        gl.tex_image_2d(
            gleam::gl::TEXTURE_2D,
            0,
            gleam::gl::RGBA as gleam::gl::GLint,
            size.width as gleam::gl::GLsizei,
            size.height as gleam::gl::GLsizei,
            0,
            gleam::gl::RGBA,
            gleam::gl::UNSIGNED_BYTE,
            None,
        );
        gl.tex_parameter_i(
            gleam::gl::TEXTURE_2D,
            gleam::gl::TEXTURE_MAG_FILTER,
            gleam::gl::NEAREST as gleam::gl::GLint,
        );
        gl.tex_parameter_i(
            gleam::gl::TEXTURE_2D,
            gleam::gl::TEXTURE_MIN_FILTER,
            gleam::gl::NEAREST as gleam::gl::GLint,
        );
        gl.framebuffer_texture_2d(
            gleam::gl::FRAMEBUFFER,
            gleam::gl::COLOR_ATTACHMENT0,
            gleam::gl::TEXTURE_2D,
            texture,
            0,
        );

        let depth_rb = if self.depth_rb.get() != 0 {
            gl.bind_renderbuffer(gleam::gl::RENDERBUFFER, self.depth_rb.get());
            self.depth_rb.get()
        } else {
            let rbs = gl.gen_renderbuffers(1);
            let rb = rbs[0];
            gl.bind_renderbuffer(gleam::gl::RENDERBUFFER, rb);
            rb
        };
        gl.renderbuffer_storage(
            gleam::gl::RENDERBUFFER,
            gleam::gl::DEPTH_COMPONENT24 as gleam::gl::GLenum,
            size.width as gleam::gl::GLsizei,
            size.height as gleam::gl::GLsizei,
        );
        gl.framebuffer_renderbuffer(
            gleam::gl::FRAMEBUFFER,
            gleam::gl::DEPTH_ATTACHMENT,
            gleam::gl::RENDERBUFFER,
            depth_rb,
        );

        gl.bind_texture(gleam::gl::TEXTURE_2D, 0);
        gl.bind_renderbuffer(gleam::gl::RENDERBUFFER, 0);
        gl.bind_framebuffer(gleam::gl::FRAMEBUFFER, 0);

        let old_fbo = self.fbo.replace(fbo);
        if old_fbo != 0 && old_fbo != fbo {
            gl.delete_framebuffers(&[old_fbo]);
        }
        self.texture.set(texture);
        self.depth_rb.set(depth_rb);
    }

    fn texture_id(&self) -> u32 {
        self.texture.get()
    }
}

impl RenderingContext for EglRenderingContext {
    fn prepare_for_rendering(&self) {
        self.gleam_gl
            .bind_framebuffer(gleam::gl::FRAMEBUFFER, self.fbo.get());
    }

    /// Readback SÓ sob `dev-screenshot` (restrição 3: verificação de
    /// desenvolvimento; nunca no caminho de apresentação). Espelha
    /// `Framebuffer::read_framebuffer_to_image` do Servo
    /// (components/shared/paint/rendering_context.rs:719-760).
    #[cfg(feature = "dev-screenshot")]
    fn read_to_image(&self, source_rectangle: servo::DeviceIntRect) -> Option<RgbaImage> {
        unsafe {
            let _ = self.egl.make_current();
        }
        let gl = &self.gleam_gl;
        gl.bind_framebuffer(gleam::gl::FRAMEBUFFER, self.fbo.get());
        gl.bind_vertex_array(0);
        let mut pixels = gl.read_pixels(
            source_rectangle.min.x,
            source_rectangle.min.y,
            source_rectangle.width(),
            source_rectangle.height(),
            gleam::gl::RGBA,
            gleam::gl::UNSIGNED_BYTE,
        );
        // flip vertical (a textura está de cabeça para baixo)
        let source_rectangle = source_rectangle.to_usize();
        let stride = source_rectangle.width() * 4;
        let height = source_rectangle.height();
        for y in 0..height / 2 {
            let (top, bottom) = pixels.split_at_mut((height - y - 1) * stride);
            top[y * stride..(y + 1) * stride].swap_with_slice(&mut bottom[..stride]);
        }
        RgbaImage::from_raw(
            source_rectangle.width() as u32,
            source_rectangle.height() as u32,
            pixels,
        )
    }

    /// Sem readback de pixels fora do modo dev (restrição 3).
    #[cfg(not(feature = "dev-screenshot"))]
    fn read_to_image(&self, _source_rectangle: servo::DeviceIntRect) -> Option<RgbaImage> {
        None
    }

    fn size(&self) -> PhysicalSize<u32> {
        self.size.get()
    }

    fn resize(&self, size: PhysicalSize<u32>) {
        assert!(size.width > 0 && size.height > 0, "size inválida: {size:?}");
        if self.size.get() == size {
            return;
        }
        self.size.set(size);
        unsafe {
            let _ = self.egl.make_current();
        }
        self.allocate_framebuffer(size);
    }

    fn present(&self) {}

    fn make_current(&self) -> Result<(), SurfmanError> {
        unsafe { self.egl.make_current() }.map_err(|_| SurfmanError::Failed)
    }

    fn gleam_gl_api(&self) -> Rc<dyn gleam::gl::Gl> {
        self.gleam_gl.clone()
    }

    fn glow_gl_api(&self) -> Arc<glow::Context> {
        self.glow_gl.clone()
    }

    fn refresh_driver(&self) -> Option<Rc<dyn RefreshDriver>> {
        self.refresh_driver.clone()
    }
}

// ---------------------------------------------------------------------------
// Waker do calloop (padrão S1/S2)
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct CalloopWaker(calloop::LoopSignal);

impl EventLoopWaker for CalloopWaker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(CalloopWaker(self.0.clone()))
    }
    fn wake(&self) {
        self.0.wakeup();
    }
}

fn pump(event_loop: &mut calloop::EventLoop<'_, ()>, servo: &Servo, timeout: Duration) {
    let deadline = Instant::now() + timeout;
    loop {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        if let Err(err) = event_loop.dispatch(deadline - now, &mut ()) {
            eprintln!("[g3] FALHA: calloop dispatch: {err}");
            std::process::exit(1);
        }
        servo.spin_event_loop();
    }
}

// ---------------------------------------------------------------------------
// Delegate
// ---------------------------------------------------------------------------

struct HarnessDelegate {
    load_status: Cell<Option<LoadStatus>>,
    frames: Cell<u64>,
    installed_epoch: Cell<u32>,
    cursor: Cell<Cursor>,
}

impl WebViewDelegate for HarnessDelegate {
    fn notify_display_list_installed(&self, _webview: WebView, epoch: u32) {
        self.installed_epoch.set(epoch);
    }

    fn notify_new_frame_ready(&self, webview: WebView) {
        self.frames.set(self.frames.get() + 1);
        webview.paint();
    }

    fn notify_load_status_changed(&self, _webview: WebView, status: LoadStatus) {
        say!("[g3] load_status: {status:?}");
        self.load_status.set(Some(status));
    }

    fn notify_crashed(&self, _webview: WebView, reason: String, _backtrace: Option<String>) {
        eprintln!("[g3] notify_crashed: {reason}");
        std::process::exit(1);
    }

    fn notify_cursor_changed(&self, _webview: WebView, cursor: Cursor) {
        self.cursor.set(cursor);
        say!("[s6] cursor@{} {:?}", ts(), cursor);
    }

    fn show_console_message(&self, _webview: WebView, level: ConsoleLogLevel, message: String) {
        say!("[s6 console {level:?}] {message}");
    }
}

// ---------------------------------------------------------------------------
// Provider de imagens externas (lado embedder)
// ---------------------------------------------------------------------------

/// Estado de uma imagem externa registrada (uma por canvas com
/// `data-shellkit-external-image`). `buffer`/`held` implementam o ciclo de
/// vida do invariante 5.3: o `SurfaceBuffer` (clone que detém `wl_buffer`) é
/// retido até o `unlock` do WebRender; é solto **dentro** do unlock seguinte
/// ⇒ `release` só depois do unlock do último frame que usou o buffer.
struct FrameImage {
    tex: GlesTexture,
    buffer: Option<SurfaceBuffer>,
    buf_size: (i32, i32),
    seq: u64,
    retire_after: u32,
    locks_pending: u64,
}

struct ImageEntry {
    label: String,
    key: ImageKey,
    id: ExternalImageId,
    buf_size: (i32, i32),
    frames: HashMap<u64, FrameImage>,
    installed_epoch: u32,
    epoch: u32,
    kind: &'static str,
    commits: u64,
    locks: u64,
    unlocks: u64,
    releases: u64,
    tex_ids_seen: HashSet<u32>,
    unlocked_sequences: HashSet<u64>,
}

struct G3Provider {
    // A chave é o ID registrado pelo canvas; aliases cobrem cada geração.
    entries: HashMap<u64, ImageEntry>,
    aliases: HashMap<u64, u64>,
    events: Vec<String>,
}

impl G3Provider {
    fn new() -> Self {
        Self {
            entries: HashMap::new(),
            aliases: HashMap::new(),
            events: Vec::new(),
        }
    }

    fn entry_by_label(&mut self, label: &str) -> Option<&mut ImageEntry> {
        self.entries.values_mut().find(|e| e.label == label)
    }

    /// Cada geração tem um ExternalImageId próprio. Assim uma display list
    /// antiga continua amostrando a textura antiga mesmo quando o update novo
    /// está retido pelo gate de época do Servo.
    fn publish(
        &mut self,
        label: &str,
        kind: &'static str,
        tex: GlesTexture,
        buffer: Option<SurfaceBuffer>,
        buf_size: (i32, i32),
        producer_seq: u64,
        new_id: ExternalImageId,
        explicit_epoch: Option<u32>,
    ) -> Option<(
        ImageKey,
        ExternalImageId,
        Epoch,
        webrender_api::ImageDescriptor,
    )> {
        let root = self
            .entries
            .iter()
            .find(|(_, entry)| entry.label == label)
            .map(|(id, _)| *id)?;
        self.aliases.insert(new_id.0, root);
        let entry = self.entries.get_mut(&root)?;
        entry.commits += 1;
        entry.kind = kind;
        entry.tex_ids_seen.insert(tex.tex_id());
        entry.epoch = explicit_epoch.unwrap_or(entry.epoch + 1);
        let epoch = Epoch(entry.epoch);
        if let Some(previous) = entry.frames.get_mut(&entry.id.0) {
            previous.retire_after = entry.epoch;
        }
        entry.id = new_id;
        entry.buf_size = buf_size;
        entry.frames.insert(
            new_id.0,
            FrameImage {
                tex,
                buffer,
                buf_size,
                // Sequência de commits desta superfície, não o contador global
                // do compositor: é a chave de correlação commit→present do S6.
                seq: producer_seq,
                retire_after: u32::MAX,
                locks_pending: 0,
            },
        );
        let descriptor = webrender_api::ImageDescriptor::new(
            buf_size.0,
            buf_size.1,
            webrender_api::ImageFormat::BGRA8,
            webrender_api::ImageDescriptorFlags::empty(),
        );
        Some((entry.key, entry.id, epoch, descriptor))
    }

    fn note_installed_epoch(&mut self, epoch: u32) {
        for entry in self.entries.values_mut() {
            entry.installed_epoch = entry.installed_epoch.max(epoch);
        }
    }

    /// Cliente desconectado: a geração atual fica elegível à destruição, mas
    /// somente o unlock correspondente solta textura e buffer.
    fn clear_label(&mut self, label: &str) {
        if let Some(entry) = self.entry_by_label(label) {
            if let Some(frame) = entry.frames.get_mut(&entry.id.0) {
                frame.retire_after = entry.installed_epoch;
            }
            say!("[g3] clear@{} label={label}", ts());
        }
    }

    fn unlocked_sequences(&self, label: &str) -> Vec<u64> {
        self.entries
            .values()
            .find(|entry| entry.label == label)
            .map(|entry| entry.unlocked_sequences.iter().copied().collect())
            .unwrap_or_default()
    }

    fn was_unlocked(&self, label: &str, seq: u64) -> bool {
        self.entries
            .values()
            .find(|entry| entry.label == label)
            .is_some_and(|entry| entry.unlocked_sequences.contains(&seq))
    }

    /// Zera o histórico de unlocks de um rótulo na fronteira do warmup, para
    /// que seqs antigos não sejam re-carimbados com um present novo e contaminem
    /// a medição de latência com amostras invertidas (zero por saturating_sub).
    fn reset_measurement(&mut self, label: &str) {
        if let Some(entry) = self.entries.values_mut().find(|entry| entry.label == label) {
            entry.unlocked_sequences.clear();
        }
    }

    fn stats(&self, label: &str) -> Option<(u64, u64, u64, u64, u32, usize, String)> {
        self.entries.values().find(|e| e.label == label).map(|e| {
            (
                e.commits,
                e.locks,
                e.unlocks,
                e.releases,
                e.epoch,
                e.tex_ids_seen.len(),
                e.kind.to_string(),
            )
        })
    }
}

impl EmbedderExternalImageProvider for G3Provider {
    fn lock(&mut self, id: u64) -> Option<(u32, euclid::default::Size2D<i32>)> {
        let root = *self.aliases.get(&id)?;
        let entry = self.entries.get_mut(&root)?;
        entry.locks += 1;
        let frame = entry.frames.get_mut(&id)?;
        frame.locks_pending += 1;
        let tex_id = frame.tex.tex_id();
        let (w, h) = frame.buf_size;
        say!(
            "[g3] lock@{} label={} id={id} epoch={} tex={tex_id}",
            ts(),
            entry.label,
            entry.epoch,
        );
        Some((tex_id, euclid::default::Size2D::new(w, h)))
    }

    fn unlock(&mut self, id: u64) {
        let Some(root) = self.aliases.get(&id).copied() else {
            return;
        };
        let Some(entry) = self.entries.get_mut(&root) else {
            return;
        };
        entry.unlocks += 1;
        say!(
            "[g3] unlock@{} label={} id={id} epoch={} n_unlock={}",
            ts(),
            entry.label,
            entry.epoch,
            entry.unlocks
        );
        if let Some(frame) = entry.frames.get_mut(&id) {
            frame.locks_pending = frame.locks_pending.saturating_sub(1);
            // O unlock fecha o uso desta textura pelo WebRender. Registrar aqui
            // (e não só no release) permite correlacionar o frame apresentado
            // mesmo quando o buffer anterior ainda está aguardando retire.
            entry.unlocked_sequences.insert(frame.seq);
        }
        // Com um ID por geração, a geração antiga pode ter tido seu último
        // unlock antes do publish seguinte. Ela só é solta quando a display
        // list compatível foi instalada e nenhum lock dela ficou pendente.
        let eligible: Vec<u64> = entry
            .frames
            .iter()
            .filter(|(_, frame)| {
                frame.locks_pending == 0 && frame.retire_after <= entry.installed_epoch
            })
            .map(|(frame_id, _)| *frame_id)
            .collect();
        for retired_id in eligible {
            let Some(frame) = entry.frames.remove(&retired_id) else {
                continue;
            };
            let seq = frame.seq;
            drop(frame.tex);
            if let Some(buffer) = frame.buffer {
                entry.unlocked_sequences.insert(seq);
                drop(buffer); // o cliente confirma o wl_buffer.release real
                entry.releases += 1;
                say!(
                    "[g3] release@{} label={} seq={seq} n_release={}",
                    ts(),
                    entry.label,
                    entry.releases
                );
            }
        }
    }

    fn registered(
        &mut self,
        id: ExternalImageId,
        key: ImageKey,
        size: servo::DeviceIntSize,
        label: &str,
    ) {
        let event = format!(
            "registered|{id:?}|{key:?}|{}x{}|{label}",
            size.width, size.height
        );
        self.events.push(event.clone());
        self.aliases.insert(id.0, id.0);
        self.entries.insert(
            id.0,
            ImageEntry {
                label: label.to_string(),
                key,
                id,
                buf_size: (size.width, size.height),
                frames: HashMap::new(),
                installed_epoch: 0,
                epoch: 0,
                kind: "none",
                commits: 0,
                locks: 0,
                unlocks: 0,
                releases: 0,
                tex_ids_seen: HashSet::new(),
                unlocked_sequences: HashSet::new(),
            },
        );
        say!("[g3] registered@{} {event}", ts());
    }

    fn unregistered(&mut self, id: ExternalImageId, key: ImageKey) {
        self.events.push(format!("unregistered|{id:?}|{key:?}"));
        say!("[g3] unregistered@{} id={id:?} key={key:?}", ts());
    }
}

// ---------------------------------------------------------------------------
// Compositor aninhado (padrão minimal.rs + dmabuf + ciclo de vida G3)
// ---------------------------------------------------------------------------

struct SurfaceRec {
    surface: WlSurface,
    label: String,
    commit_count: u64,
}

#[derive(Default)]
struct ClientState {
    compositor_state: CompositorClientState,
}

impl ClientData for ClientState {
    fn initialized(&self, _client_id: ClientId) {}

    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}

struct App {
    compositor_state: CompositorState,
    xdg_shell_state: XdgShellState,
    shm_state: ShmState,
    seat_state: SeatState<Self>,
    data_device_state: DataDeviceState,
    dmabuf_state: DmabufState,
    _dmabuf_global: DmabufGlobal,
    _output_manager_state: OutputManagerState,
    _output: Output,
    seat: Seat<Self>,

    pending_label: Option<String>,
    surfaces: Vec<SurfaceRec>,
    dirty: Vec<(WlSurface, u64)>,
    commit_seq: u64,
    buffer_destroyed_events: u64,
}

impl BufferHandler for App {
    fn buffer_destroyed(&mut self, _buffer: &wl_buffer::WlBuffer) {
        self.buffer_destroyed_events += 1;
    }
}

impl XdgShellHandler for App {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        let label = self
            .pending_label
            .clone()
            .unwrap_or_else(|| "unknown".to_string());
        self.surfaces.push(SurfaceRec {
            surface: surface.wl_surface().clone(),
            label: label.clone(),
            commit_count: 0,
        });
        say!("[g3] toplevel@{} label={label}", ts());
        surface.with_pending_state(|state| {
            state.states.set(xdg_toplevel::State::Activated);
            // 480x320 lógico: o canvas do shell é 480x320 CSS px.
            state.size = Some(Size::<i32, smithay::utils::Logical>::from((480, 320)));
        });
        surface.send_configure();
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        let wl = surface.wl_surface().clone();
        self.surfaces.retain(|rec| rec.surface != wl);
        self.dirty.retain(|(s, _)| *s != wl);
        say!("[g3] toplevel-destroyed@{}", ts());
    }

    fn new_popup(&mut self, _surface: PopupSurface, _positioner: PositionerState) {}

    fn grab(&mut self, _surface: PopupSurface, _seat: wl_seat::WlSeat, _serial: Serial) {}

    fn reposition_request(
        &mut self,
        _surface: PopupSurface,
        _positioner: PositionerState,
        _token: u32,
    ) {
    }
}

impl SelectionHandler for App {
    type SelectionUserData = ();
}

impl DataDeviceHandler for App {
    fn data_device_state(&mut self) -> &mut DataDeviceState {
        &mut self.data_device_state
    }
}

impl WaylandDndGrabHandler for App {}

impl CompositorHandler for App {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        &client.get_data::<ClientState>().unwrap().compositor_state
    }

    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
        self.commit_seq += 1;
        let seq = self.commit_seq;
        if let Some(rec) = self.surfaces.iter_mut().find(|rec| &rec.surface == surface) {
            rec.commit_count += 1;
        }
        say!("[g3] commit@{} surface={:?} seq={seq}", ts(), surface.id());
        if !self.dirty.iter().any(|(s, _)| s == surface) {
            self.dirty.push((surface.clone(), seq));
        }
    }
}

impl ShmHandler for App {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

impl SeatHandler for App {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seat_state
    }

    fn focus_changed(&mut self, _seat: &Seat<Self>, _focused: Option<&WlSurface>) {}
    fn cursor_image(
        &mut self,
        _seat: &Seat<Self>,
        _image: smithay::input::pointer::CursorImageStatus,
    ) {
    }
}

impl DmabufHandler for App {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.dmabuf_state
    }

    /// Aceita o dmabuf (padrão mínimo); a validação real acontece no commit,
    /// via `ImportAll::import_buffer` no `GlesRenderer` — se falhar lá, é
    /// logada como falha de import (e o invariante dmabuf NÃO é dado por
    /// provado).
    fn dmabuf_imported(
        &mut self,
        _global: &DmabufGlobal,
        _dmabuf: Dmabuf,
        notifier: ImportNotifier,
    ) {
        let _ = notifier.successful::<App>();
    }
}

impl PointerConstraintsHandler for App {}

impl OutputHandler for App {}

smithay::delegate_dispatch2!(App);

// ---------------------------------------------------------------------------
// Harness: loop fundido winit + calloop + servo + compositor
// ---------------------------------------------------------------------------

#[derive(Debug)]
enum HostInput {
    Key { code: u32, state: KeyState },
    Motion { x: f64, y: f64 },
    Button { code: u32, state: ButtonState },
}

/// Alvo que recebeu um key-press do host, para encaminhar o release ao mesmo
/// alvo (o foco pode mudar entre press e release).
#[derive(Debug, Clone)]
enum PressedTarget {
    Client(String),
    WebView,
}

#[derive(Debug)]
enum WebCommand {
    Focus(Option<String>),
    Geometry(String, LogicalRect),
    Placement(SurfacePlacement, u128),
}

struct Harness {
    backend: winit::WinitGraphicsBackend<GlesRenderer>,
    winit_evt: winit::WinitEventLoop,
    event_loop: calloop::EventLoop<'static, ()>,
    servo: Servo,
    webview: WebView,
    delegate: Rc<HarnessDelegate>,
    provider: Rc<RefCell<G3Provider>>,
    frame_clock: Rc<WinitFrameClock>,
    ctx: Rc<EglRenderingContext>,
    listener: ListeningSocket,
    display: Display<App>,
    state: App,
    keyboard: KeyboardHandle<App>,
    pointer: PointerHandle<App>,
    smithay_tex: Option<GlesTexture>,
    children: Vec<Child>,
    rpc_latencies: Rc<RefCell<Vec<f64>>>,
    submit_intervals: Vec<f64>,
    last_present: Option<Instant>,
    input_serial: u32,
    stress_rx: Option<Receiver<String>>,
    stress_lines: Vec<String>,
    stress_release_before_unlock: u64,
    router: InputRouter,
    commands: Arc<std::sync::Mutex<Vec<WebCommand>>>,
    host_inputs: Vec<HostInput>,
    output_rx: Option<Receiver<String>>,
    client_lines: Vec<String>,
    client_points: BTreeMap<u64, (f64, f64)>,
    expected_input_seq: u64,
    sent_inputs: VecDeque<(u64, u128)>,
    commits: BTreeMap<u64, (u128, u64)>,
    presented: BTreeSet<u64>,
    presented_at: BTreeMap<u64, u128>,
    measured_commits: BTreeSet<u64>,
    input_latencies: Vec<f64>,
    commit_latencies: Vec<f64>,
    inverted_samples: u64,
    inputs_sent: u64,
    inputs_received: u64,
    inputs_coalesced: u64,
    frames_presented: u64,
    placements_active: bool,
    modifiers: KeyModifiers,
    global_actions: Vec<GlobalAction>,
    last_pointer: Option<OutputPoint>,
    synthetic_inputs_only: bool,
    /// Imagens externas publicadas neste frame (label, seq). O present só
    /// ocorre depois de o WebRender pintar cada uma (unlock durante o paint),
    /// para que a textura apresentada já contenha o commit mais recente.
    published_this_frame: Vec<(String, u64)>,
    /// Teclas do host pressionadas (evdev → alvo). O release é encaminhado ao
    /// mesmo alvo do press. Cliente repete nativamente enquanto a tecla está
    /// pressionada (modelo Wayland); a web precisa de repetição por software.
    pressed_keys: HashMap<u32, PressedTarget>,
    /// Última tecla pressionada com alvo web, para repetição por software
    /// (o Smithay filtra os eventos `repeat` do host e o Servo não auto-repete).
    repeat_key: Option<(u32, KeyModifiers)>,
    repeat_next: Instant,
}

impl Harness {
    fn frame_once(&mut self) {
        // (1) eventos do winit são enfileirados e entregues ao roteador S6
        {
            let host_inputs = &mut self.host_inputs;
            let window_size = self.backend.window_size();
            let status = self.winit_evt.dispatch_new_events(|event| {
                if let WinitEvent::Input(event) = event {
                    match event {
                        InputEvent::Keyboard { event } => host_inputs.push(HostInput::Key {
                            // key_code() do Smithay já é keycode XKB (evdev+8);
                            // o roteador e code_for_evdev esperam evdev, então
                            // subtrai 8. Sem isto a digitação sai embaralhada
                            // (dupla soma de 8 e modificadores detectados errados).
                            code: u32::from(event.key_code()).saturating_sub(8),
                            state: event.state(),
                        }),
                        InputEvent::PointerMotionAbsolute { event } => {
                            let logical_size = Size::<i32, smithay::utils::Logical>::from((
                                window_size.w,
                                window_size.h,
                            ));
                            let point = event.position_transformed(logical_size);
                            host_inputs.push(HostInput::Motion {
                                x: point.x,
                                y: point.y,
                            });
                        }
                        InputEvent::PointerButton { event } => {
                            host_inputs.push(HostInput::Button {
                                code: event.button_code(),
                                state: event.state(),
                            });
                        }
                        _ => {}
                    }
                }
            });
            if matches!(status, PumpStatus::Exit(_)) {
                say!("[s6] winit Exit");
            }
        }
        let inputs = std::mem::take(&mut self.host_inputs);
        for input in inputs {
            self.handle_host_input(input);
        }
        self.apply_web_commands();
        self.tick_webview_repeat();

        // (2) aceita clientes novos
        if let Ok(Some(stream)) = self.listener.accept() {
            say!("[g3] client-connected@{}", ts());
            let _ = self
                .display
                .handle()
                .insert_client(stream, Arc::new(ClientState::default()));
        }

        // (3) dispatch/flush do display Wayland (commits chegam aqui)
        if let Err(err) = self.display.dispatch_clients(&mut self.state) {
            eprintln!("[g3] FALHA: dispatch_clients: {err}");
            std::process::exit(1);
        }
        let _ = self.display.flush_clients();

        // (4) drena commits: importa buffers e publica no Servo
        self.published_this_frame.clear();
        let dirty: Vec<(WlSurface, u64)> = std::mem::take(&mut self.state.dirty);
        for (surface, _seq) in dirty {
            let Some(rec) = self
                .state
                .surfaces
                .iter()
                .find(|rec| rec.surface == surface)
                .map(|rec| (rec.label.clone(), rec.commit_count))
            else {
                continue;
            };
            self.import_and_publish(&surface, &rec.0, rec.1);
        }

        // (5) pump do Servo (lição S1/S2: a cada dispatch, sem sleep)
        pump(&mut self.event_loop, &self.servo, Duration::from_millis(1));
        self.provider
            .borrow_mut()
            .note_installed_epoch(self.delegate.installed_epoch.get());

        // (5b) Espera o WebRender pintar as imagens recém-publicadas antes de
        // apresentar. O unlock da imagem externa ocorre dentro do paint()
        // (Painter::render → Renderer::render), logo unlock(seq) ⇒ a textura
        // FBO já contém este commit. Sem esta espera, o present mostraria a
        // textura do frame anterior e commit→present ganharia ~1 frame.
        // Orçamento limitado para preservar o período de 60 Hz.
        if !self.published_this_frame.is_empty() {
            let deadline = Instant::now() + Duration::from_millis(13);
            loop {
                let pending = self
                    .published_this_frame
                    .iter()
                    .any(|(label, seq)| !self.provider.borrow().was_unlocked(label, *seq));
                if !pending || Instant::now() >= deadline {
                    break;
                }
                // O frame clock dirige a animação que pede o próximo display
                // list; sem tick dentro da espera, o frame com a nova imagem
                // não é gerado e o unlock não chega (a espera estouraria o
                // orçamento e derrubaria o fps).
                self.frame_clock.tick();
                pump(&mut self.event_loop, &self.servo, Duration::from_millis(1));
                self.provider
                    .borrow_mut()
                    .note_installed_epoch(self.delegate.installed_epoch.get());
            }
        }

        self.process_stress_output();
        self.process_client_lines();

        // (6) apresentação: textura do Servo como quad na saída winit
        let tick_start = Instant::now();
        {
            let size = self.backend.window_size();
            let damage = [Rectangle::from_size(size)];
            let (renderer, mut fb) = self.backend.bind().unwrap();
            if self.smithay_tex.is_none() {
                let tex = unsafe {
                    GlesTexture::from_raw(
                        renderer,
                        Some(gleam::gl::RGBA8),
                        false,
                        self.ctx.texture_id(),
                        Size::<i32, smithay::utils::Buffer>::from((
                            self.ctx.size().width as i32,
                            self.ctx.size().height as i32,
                        )),
                    )
                };
                self.smithay_tex = Some(tex);
            }
            let mut frame = renderer
                .render(&mut fb, size, Transform::Normal)
                .map_err(|e| e.to_string())
                .unwrap();
            frame
                .clear(
                    [0.05, 0.05, 0.07, 1.0].into(),
                    &[Rectangle::from_size(size)],
                )
                .unwrap();
            let tex = self.smithay_tex.as_ref().unwrap().clone();
            let dst = Rectangle::<i32, Physical>::from_size(Size::from((size.w, size.h)));
            let src = Rectangle::<f64, smithay::utils::Buffer>::from_size(Size::from((
                self.ctx.size().width as f64,
                self.ctx.size().height as f64,
            )));
            frame
                .render_texture_from_to(
                    &tex,
                    src,
                    dst,
                    &damage,
                    &[],
                    Transform::Normal,
                    1.0,
                    None,
                    &[],
                )
                .unwrap();
            drop(frame);
            drop(fb);
        }
        let damage_all = [Rectangle::from_size(self.backend.window_size())];
        self.backend.submit(Some(&damage_all)).unwrap();
        let presented_us = now_micros();
        let presented_at = Instant::now();
        if let Some(previous) = self.last_present.replace(presented_at) {
            self.submit_intervals
                .push(presented_at.duration_since(previous).as_secs_f64() * 1000.0);
        }
        self.frames_presented += 1;
        self.sync_cursor();
        self.note_present(presented_us);
        self.router.begin_frame(self.frames_presented);
        if self.placements_active {
            let frame = self.frames_presented;
            self.webview
                .evaluate_javascript(&format!("window.__s6.onFrame({frame})"), |_| {});
        }
        say!("[s6] present@{} frame={}", ts(), self.frames_presented);

        // (7) frame callbacks DEPOIS do present (nunca no commit)
        for rec in &self.state.surfaces {
            let surface = rec.surface.clone();
            let mut done_count = 0u32;
            with_surface_tree_downward(
                &surface,
                (),
                |_, _, &()| TraversalAction::DoChildren(()),
                |_surf, states, &()| {
                    for callback in states
                        .cached_state
                        .get::<SurfaceAttributes>()
                        .current()
                        .frame_callbacks
                        .drain(..)
                    {
                        callback.done(ts() as u32);
                        done_count += 1;
                    }
                },
                |_, _, &()| true,
            );
            if done_count > 0 {
                say!(
                    "[g3] frame_done@{} label={} callbacks={done_count}",
                    ts(),
                    rec.label
                );
            }
        }

        let _ = self.display.flush_clients();

        // (8) frame clock do Servo (RefreshDriver)
        self.frame_clock.tick();

        // pacing ~60 Hz
        const PERIOD: Duration = Duration::from_nanos(16_666_667);
        let elapsed = tick_start.elapsed();
        if elapsed < PERIOD {
            std::thread::sleep(PERIOD - elapsed);
        }
    }

    fn run_for(
        &mut self,
        duration: Duration,
        label: &str,
    ) -> (u64, u64, f64, f64, f64, usize, u64) {
        self.submit_intervals.clear();
        self.last_present = None;
        let start = Instant::now();
        let mut late = 0u64;
        let mut rpc_timer = Instant::now();
        let mut sample_timer = Instant::now();
        let commits0 = self.total_commits();
        let fds0 = count_fds();
        let rss0 = read_rss_kb();

        while start.elapsed() < duration {
            self.frame_once();
            if rpc_timer.elapsed() >= Duration::from_millis(500) {
                rpc_timer = Instant::now();
                self.rpc_async("1+1");
            }
            if sample_timer.elapsed() >= Duration::from_secs(1) {
                sample_timer = Instant::now();
                say!(
                    "[g3] sample@{} fds={} rss_kb={:?}",
                    ts(),
                    count_fds(),
                    read_rss_kb()
                );
            }
        }

        // jitter vs 60 Hz
        let mut sorted = self.submit_intervals.clone();
        self.submit_intervals.clear();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        for iv in &sorted {
            if *iv > 25.0 {
                late += 1;
            }
        }
        let p50 = percentile(&mut sorted.clone(), 0.50) - 16.667;
        let p95 = percentile(&mut sorted.clone(), 0.95) - 16.667;
        let p99 = percentile(&mut sorted.clone(), 0.99) - 16.667;
        let submits = sorted.len() as u64;
        let commits = self.total_commits() - commits0;
        say!(
            "[g3] FASE {label}: submits={submits} commits={commits} p50={p50:.2}ms p95={p95:.2}ms p99={p99:.2}ms tardios={late} fds={fds0}->{}, rss={rss0:?}->{:?}",
            count_fds(),
            read_rss_kb()
        );
        (
            submits,
            commits,
            p50,
            p95,
            p99,
            count_fds(),
            read_rss_kb().unwrap_or(0),
        )
    }

    fn process_stress_output(&mut self) {
        let mut lines = Vec::new();
        if let Some(rx) = self.stress_rx.as_ref() {
            while let Ok(line) = rx.try_recv() {
                lines.push(line);
            }
        }
        for line in lines {
            if let Some(rest) = line.strip_prefix("RELEASE ") {
                if let Some(seq) = rest
                    .split_whitespace()
                    .find_map(|field| field.strip_prefix("seq="))
                    .and_then(|seq| seq.parse::<u64>().ok())
                {
                    if !self
                        .provider
                        .borrow()
                        .unlocked_sequences("client-stress")
                        .contains(&seq)
                    {
                        self.stress_release_before_unlock += 1;
                        say!("[g3] stress-FALHA release_antes_unlock seq={seq}");
                    }
                }
            }
            if line.contains("CORRUPTION") || line.contains("STALL") {
                say!("[g3] stress-cliente {line}");
            }
            self.stress_lines.push(line);
        }
    }

    fn next_input_serial(&mut self) -> Serial {
        let serial = Serial::from(self.input_serial);
        self.input_serial = self.input_serial.wrapping_add(1);
        serial
    }

    fn client_surface(&self, label: &str) -> Option<WlSurface> {
        self.state
            .surfaces
            .iter()
            .find(|rec| rec.label == label)
            .map(|rec| rec.surface.clone())
    }

    /// `pending_label` vale para a PRÓXIMA superfície. Sem esperar o toplevel
    /// mapping, um cliente que conecta tarde rouba o rótulo do seguinte.
    fn wait_for_surface(&mut self, label: &str, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if self.client_surface(label).is_some() {
                return true;
            }
            self.frame_once();
        }
        say!("[g3] wait_for_surface TIMEOUT label={label}");
        false
    }

    /// Move o ponteiro para um ponto local do canvas #client-shm. A inversão
    /// manual de rotate/scale é exclusiva do demo; S6 usará hit-test real.
    fn total_commits(&self) -> u64 {
        self.provider
            .borrow()
            .entries
            .values()
            .map(|e| e.commits)
            .sum()
    }

    /// Importa o buffer do commit e publica no Servo com época nova.
    fn import_and_publish(&mut self, surface: &WlSurface, label: &str, seq: u64) {
        let Some((buffer, buf_size)) = with_renderer_surface_state(surface, |state| {
            (state.buffer().cloned(), state.buffer_size())
        }) else {
            return;
        };
        let (Some(buffer), Some(size)) = (buffer, buf_size) else {
            return;
        };
        let kind = match buffer_type(&buffer) {
            Some(BufferType::Dma) => "dmabuf",
            Some(BufferType::Shm) => "shm",
            _ => "other",
        };
        let damage = [Rectangle::<i32, smithay::utils::Buffer>::from_size(
            Size::from((size.w, size.h)),
        )];
        let imported = with_states(surface, |states| {
            let renderer = self.backend.renderer();
            renderer.import_buffer(&buffer, Some(states), &damage)
        });
        match imported {
            Some(Ok(tex)) => {
                let tex_id = tex.tex_id();
                let y_inverted = tex.is_y_inverted();
                say!(
                    "[g3] {kind}-imported@{} label={label} tex_id={tex_id} seq={seq} size={}x{} y_inverted={y_inverted}",
                    ts(),
                    size.w,
                    size.h
                );
                let new_id = self.servo.next_embedder_external_image_id();
                let publish = self.provider.borrow_mut().publish(
                    label,
                    kind,
                    tex,
                    Some(buffer),
                    (size.w, size.h),
                    seq,
                    new_id,
                    None,
                );
                if let Some((key, id, epoch, descriptor)) = publish {
                    self.published_this_frame.push((label.to_string(), seq));
                    self.servo
                        .paint_proxy()
                        .cross_process_paint_api
                        .update_external_image(
                            self.webview.id(),
                            key,
                            descriptor,
                            SerializableImageData::External(ExternalImageData {
                                id,
                                channel_index: 0,
                                image_type: ExternalImageType::TextureHandle(
                                    ImageBufferKind::Texture2D,
                                ),
                                normalized_uvs: false,
                            }),
                            epoch,
                        );
                    say!(
                        "[g3] publish@{} label={label} epoch={} kind={kind}",
                        ts(),
                        epoch.0
                    );
                }
            }
            Some(Err(err)) => {
                say!(
                    "[g3] import-failed@{} label={label} kind={kind} err={err}",
                    ts()
                );
            }
            None => {
                say!(
                    "[g3] import-unclassified@{} label={label} kind={kind}",
                    ts()
                );
            }
        }
    }

    fn rpc_async(&self, js: &str) {
        let t0 = Instant::now();
        let lat = self.rpc_latencies.clone();
        self.webview.evaluate_javascript(js, move |_result| {
            lat.borrow_mut().push(t0.elapsed().as_secs_f64() * 1000.0);
        });
    }

    fn eval_js(&mut self, js: &str, timeout: Duration) -> Result<String, String> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.webview.evaluate_javascript(js, move |result| {
            let _ = tx.send(result);
        });
        let deadline = Instant::now() + timeout;
        loop {
            pump(&mut self.event_loop, &self.servo, Duration::from_millis(20));
            match rx.try_recv() {
                Ok(Ok(value)) => return Ok(format!("{value:?}")),
                Ok(Err(err)) => return Err(format!("{err:?}")),
                Err(_) if Instant::now() > deadline => return Err("timeout".to_string()),
                Err(_) => std::thread::sleep(Duration::from_millis(1)),
            }
        }
    }
}

/// Mapa evdev mínimo para o comando ASCII digitado no foot (layout US).
fn ascii_evdev(ch: char) -> Option<u32> {
    Some(match ch {
        'a' => 30,
        'c' => 46,
        'e' => 18,
        'h' => 35,
        'i' => 23,
        'k' => 37,
        'l' => 38,
        'n' => 49,
        'o' => 24,
        'p' => 25,
        's' => 31,
        't' => 20,
        'u' => 22,
        '-' => 12,
        ' ' => 57,
        '\n' => 28,
        _ => return None,
    })
}

fn png_bright_span(
    path: &str,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    threshold: u8,
) -> (usize, u32) {
    let Ok(img) = image::open(path) else {
        return (0, 0);
    };
    let img = img.to_rgba8();
    let mut count = 0_usize;
    let mut min_x = u32::MAX;
    let mut max_x = 0_u32;
    for py in y..y.saturating_add(height).min(img.height()) {
        for px in x..x.saturating_add(width).min(img.width()) {
            let offset = ((py * img.width() + px) * 4) as usize;
            let rgba = &img.as_raw()[offset..offset + 4];
            if rgba[0] > threshold && rgba[1] > threshold && rgba[2] > threshold {
                count += 1;
                min_x = min_x.min(px);
                max_x = max_x.max(px);
            }
        }
    }
    let span = if count == 0 { 0 } else { max_x - min_x + 1 };
    (count, span)
}

/// Conta pixels coloridos na região do cliente dmabuf. O gradiente é animado;
/// um ponto isolado pode cair numa transição acinzentada mesmo com o cliente
/// perfeitamente visível.
fn percentile(sorted: &mut [f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let idx = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[idx]
}

fn count_fds() -> usize {
    std::fs::read_dir("/proc/self/fd")
        .map(|d| d.count())
        .unwrap_or(0)
}

fn read_rss_kb() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            return rest.trim().trim_end_matches("kB").trim().parse().ok();
        }
    }
    None
}

#[cfg(feature = "dev-screenshot")]
fn screenshot(harness: &mut Harness, path: &str) {
    // Nunca deixe uma captura de uma execução anterior servir como evidência
    // caso a captura atual falhe ou exceda o tempo limite.
    let _ = std::fs::remove_file(path);
    let _ = screenshot_pixel(harness, path, None);
}

#[cfg(feature = "dev-screenshot")]
fn screenshot_pixel(
    harness: &mut Harness,
    path: &str,
    probe: Option<(u32, u32)>,
) -> Option<[u8; 4]> {
    let (tx, rx) = std::sync::mpsc::channel();
    harness.webview.take_screenshot(None, move |result| {
        let _ = tx.send(result);
    });
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        harness.frame_once();
        match rx.try_recv() {
            Ok(Ok(img)) => {
                let save = image::save_buffer(
                    path,
                    img.as_raw(),
                    img.width() as u32,
                    img.height() as u32,
                    image::ColorType::Rgba8,
                )
                .is_ok();
                let (sum, nonblack) = img.as_raw().chunks(4).fold((0u64, 0u64), |(s, n), px| {
                    let v = px[0] as u64 + px[1] as u64 + px[2] as u64;
                    (s + v, n + u64::from(v > 6))
                });
                let n = (img.as_raw().len() / 4) as u64;
                say!(
                    "[g3] screenshot@{} path={path} saved={save} mean_rgb={:.1} nonblack={nonblack}/{n}",
                    ts(),
                    sum as f64 / n as f64 / 3.0
                );
                let pixel = probe.and_then(|(x, y)| {
                    if x >= img.width() as u32 || y >= img.height() as u32 {
                        return None;
                    }
                    let offset = ((y * img.width() as u32 + x) * 4) as usize;
                    let mut rgba = [0; 4];
                    rgba.copy_from_slice(&img.as_raw()[offset..offset + 4]);
                    say!("[g3] pixel path={path} xy=({x},{y}) rgba={rgba:?}");
                    Some(rgba)
                });
                return pixel;
            }
            Ok(Err(err)) => {
                say!("[g3] screenshot@{} path={path} ERRO {err:?}", ts());
                return None;
            }
            Err(_) if Instant::now() > deadline => {
                say!("[g3] screenshot@{} path={path} TIMEOUT", ts());
                return None;
            }
            Err(_) => std::thread::sleep(Duration::from_millis(1)),
        }
    }
}

#[cfg(not(feature = "dev-screenshot"))]
fn screenshot(_harness: &mut Harness, path: &str) {
    let _ = std::fs::remove_file(path);
    say!("[g3] screenshot NÃO EXECUTADO (build sem feature dev-screenshot)");
}

#[cfg(not(feature = "dev-screenshot"))]
#[allow(dead_code)]
fn screenshot_pixel(
    _harness: &mut Harness,
    _path: &str,
    _probe: Option<(u32, u32)>,
) -> Option<[u8; 4]> {
    None
}

// ---------------------------------------------------------------------------
// Página: canvases com CSS em cima das texturas dos clientes
// ---------------------------------------------------------------------------

fn spawn_child_env(
    label: &str,
    bin: &str,
    args: &[&str],
    extra_env: &[(&str, &str)],
) -> Option<Child> {
    let stderr = std::fs::File::create(format!("docs/evidence/S6/{label}.stderr.log"))
        .map(Stdio::from)
        .unwrap_or_else(|_| Stdio::null());
    match Command::new(bin)
        .args(args)
        .env("WAYLAND_DISPLAY", "shellkit-s6-0")
        .envs(extra_env.iter().copied())
        .stdout(Stdio::null())
        .stderr(stderr)
        .spawn()
    {
        Ok(child) => {
            say!("[s6] spawn@{} label={label} bin={bin}", ts());
            Some(child)
        }
        Err(err) => {
            say!(
                "[s6] spawn-failed@{} label={label} bin={bin} err={err}",
                ts()
            );
            None
        }
    }
}

fn parse_js_number(value: &str) -> Result<f64, Box<dyn std::error::Error>> {
    let value = value.trim();
    let value = value
        .strip_prefix("String(\"")
        .and_then(|v| v.strip_suffix("\")"))
        .unwrap_or(value);
    let value = value
        .strip_prefix("Float(")
        .and_then(|v| v.strip_suffix(')'))
        .unwrap_or(value);
    Ok(value.trim().parse::<f64>()?)
}

fn now_micros() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("wall clock")
        .as_micros()
}

fn percentile_ms(samples: &mut [f64]) -> (f64, f64, f64) {
    if samples.is_empty() {
        return (f64::NAN, f64::NAN, f64::NAN);
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let at = |p: f64| sorted[((sorted.len() - 1) as f64 * p).round() as usize];
    (at(0.5), at(0.95), at(0.99))
}

impl Harness {
    fn apply_web_commands(&mut self) {
        let commands: Vec<WebCommand> = {
            match self.commands.lock() {
                Ok(mut queue) => queue.drain(..).collect(),
                Err(poisoned) => poisoned.into_inner().drain(..).collect(),
            }
        };
        for command in commands {
            match command {
                WebCommand::Focus(id) => {
                    self.focus_target(id.as_deref());
                    say!("[s6] foco-por-comando-web id={id:?}");
                }
                WebCommand::Geometry(id, rect) => match self.router.set_geometry(&id, rect) {
                    Ok(()) => say!(
                        "[s6] geometria-logica id={id} rect=({},{},{},{})",
                        rect.x,
                        rect.y,
                        rect.width,
                        rect.height
                    ),
                    Err(err) => say!("[s6] geometria falhou: {err}"),
                },
                WebCommand::Placement(placement, sent_us) => {
                    let accepted = self.router.surface_placements(placement.clone());
                    let applied_us = now_micros();
                    say!(
                        "[s6] surface_placements id={} visualOnly={} frame={} rpc_apply_us={} map={:?} accepted={accepted:?}",
                        placement.window_id, placement.visual_only, placement.frame_id,
                        applied_us.saturating_sub(sent_us), placement.output_to_local
                    );
                }
            }
        }
    }

    fn sync_cursor(&self) {
        let cursor = self.delegate.cursor.get();
        let window = self.backend.window();
        if let Cursor::None = cursor {
            window.set_cursor_visible(false);
            return;
        }
        window.set_cursor_visible(true);
        let icon = match cursor {
            Cursor::Pointer => CursorIcon::Pointer,
            Cursor::ContextMenu => CursorIcon::ContextMenu,
            Cursor::Help => CursorIcon::Help,
            Cursor::Progress => CursorIcon::Progress,
            Cursor::Wait => CursorIcon::Wait,
            Cursor::Cell => CursorIcon::Cell,
            Cursor::Crosshair => CursorIcon::Crosshair,
            Cursor::Text | Cursor::VerticalText => CursorIcon::Text,
            Cursor::Alias => CursorIcon::Alias,
            Cursor::Copy => CursorIcon::Copy,
            Cursor::Move => CursorIcon::Move,
            Cursor::NoDrop => CursorIcon::NoDrop,
            Cursor::NotAllowed => CursorIcon::NotAllowed,
            Cursor::Grab => CursorIcon::Grab,
            Cursor::Grabbing => CursorIcon::Grabbing,
            Cursor::EResize => CursorIcon::EResize,
            Cursor::NResize => CursorIcon::NResize,
            Cursor::NeResize => CursorIcon::NeResize,
            Cursor::NwResize => CursorIcon::NwResize,
            Cursor::SResize => CursorIcon::SResize,
            Cursor::SeResize => CursorIcon::SeResize,
            Cursor::SwResize => CursorIcon::SwResize,
            Cursor::WResize => CursorIcon::WResize,
            Cursor::EwResize => CursorIcon::EwResize,
            Cursor::NsResize => CursorIcon::NsResize,
            Cursor::NeswResize => CursorIcon::NeswResize,
            Cursor::NwseResize => CursorIcon::NwseResize,
            Cursor::ColResize => CursorIcon::ColResize,
            Cursor::RowResize => CursorIcon::RowResize,
            Cursor::AllScroll => CursorIcon::AllScroll,
            Cursor::ZoomIn => CursorIcon::ZoomIn,
            Cursor::ZoomOut => CursorIcon::ZoomOut,
            _ => CursorIcon::Default,
        };
        window.set_cursor(icon.into());
    }

    fn handle_host_input(&mut self, input: HostInput) {
        match input {
            HostInput::Key { code, state } => {
                let press = state == KeyState::Pressed;
                if press {
                    match code {
                        29 | 97 => self.modifiers.ctrl = true,
                        56 | 100 => self.modifiers.alt = true,
                        42 | 54 => self.modifiers.shift = true,
                        125 | 126 => self.modifiers.logo = true,
                        _ => {}
                    }
                } else {
                    match code {
                        29 | 97 => self.modifiers.ctrl = false,
                        56 | 100 => self.modifiers.alt = false,
                        42 | 54 => self.modifiers.shift = false,
                        125 | 126 => self.modifiers.logo = false,
                        _ => {}
                    }
                }
                if press {
                    self.host_key_press(code);
                } else {
                    self.host_key_release(code);
                }
            }
            HostInput::Motion { x, y } if !self.synthetic_inputs_only => {
                let output = OutputPoint::new(x, y);
                self.last_pointer = Some(output);
                let route = self.router.pointer_motion(output);
                self.dispatch_pointer(route, output, None);
            }
            HostInput::Button { code, state } if !self.synthetic_inputs_only => {
                let pressed = state == ButtonState::Pressed;
                let point = self.last_pointer.unwrap_or_default();
                let route = self.router.pointer_button(point, code, pressed);
                self.dispatch_pointer(route, point, Some(pressed));
            }
            HostInput::Motion { .. } | HostInput::Button { .. } => {}
        }
    }

    fn keyboard_input(&mut self, code: u32, modifiers: KeyModifiers) {
        let route = self.router.keyboard(code, modifiers);
        match route {
            KeyboardRoute::Global(action) => {
                say!("[s6] atalho-global code={code} action={action:?} (sem JS)");
                self.global_actions.push(action);
            }
            KeyboardRoute::Client(id) => {
                let Some(surface) = self.client_surface(&id) else {
                    return;
                };
                if self.router.focused_client() != Some(id.as_str()) {
                    let _ = self.router.focus_client(&id);
                }
                self.webview.set_focused(false);
                let serial = self.next_input_serial();
                self.keyboard
                    .set_focus(&mut self.state, Some(surface), serial);
                let serial = self.next_input_serial();
                self.keyboard.input::<(), _>(
                    &mut self.state,
                    Keycode::new(code + 8),
                    KeyState::Pressed,
                    serial,
                    InputTime::now(),
                    |_, _, _| FilterResult::Forward,
                );
                let serial = self.next_input_serial();
                self.keyboard.input::<(), _>(
                    &mut self.state,
                    Keycode::new(code + 8),
                    KeyState::Released,
                    serial,
                    InputTime::now(),
                    |_, _, _| FilterResult::Forward,
                );
                let _ = self.display.flush_clients();
            }
            KeyboardRoute::WebView => {
                let focus_serial = self.next_input_serial();
                self.keyboard.set_focus(&mut self.state, None, focus_serial);
                self.webview.set_focused(true);
                let key = key_for_evdev(code);
                let key_code = code_for_evdev(code);
                let event = ServoKeyboardEvent::new_without_event(
                    ServoKeyState::Down,
                    key.clone(),
                    key_code,
                    Location::Standard,
                    servo_modifiers(modifiers),
                    false,
                    false,
                );
                self.webview
                    .notify_input_event(ServoInputEvent::Keyboard(event));
                let event = ServoKeyboardEvent::new_without_event(
                    ServoKeyState::Up,
                    key,
                    key_code,
                    Location::Standard,
                    servo_modifiers(modifiers),
                    false,
                    false,
                );
                self.webview
                    .notify_input_event(ServoInputEvent::Keyboard(event));
                say!("[s6] teclado-webview code={code}");
            }
            KeyboardRoute::Dropped => say!("[s6] teclado-descartado code={code}"),
        }
    }

    /// Aplica o alvo de foco (cliente ou web) no roteador e no mecanismo
    /// (teclado Smithay + `WebView`). Usada pelo comando web `windows.focus` e
    /// pelo click-to-focus no pressionar do botão.
    fn focus_target(&mut self, id: Option<&str>) {
        if let Some(id) = id {
            if let Err(err) = self.router.focus_client(id) {
                say!("[s6] focus falhou: {err}");
                return;
            }
        } else {
            self.router.focus_webview();
        }
        let surface = id.and_then(|id| self.client_surface(id));
        self.webview.set_focused(surface.is_none());
        let serial = self.next_input_serial();
        self.keyboard.set_focus(&mut self.state, surface, serial);
        let _ = self.display.flush_clients();
    }

    /// Key-press do host: roteia pela tabela no Rust e encaminha ao alvo. O
    /// cliente recebe o press sem release imediato e repete nativamente enquanto
    /// a tecla está pressionada (modelo Wayland); a web recebe keydown e entra em
    /// repetição por software.
    fn host_key_press(&mut self, code: u32) {
        match self.router.keyboard(code, self.modifiers) {
            KeyboardRoute::Global(action) => self.trigger_global_action(action),
            KeyboardRoute::Client(id) => {
                if self.client_surface(&id).is_some() {
                    let serial = self.next_input_serial();
                    self.keyboard.input::<(), _>(
                        &mut self.state,
                        Keycode::new(code + 8),
                        KeyState::Pressed,
                        serial,
                        InputTime::now(),
                        |_, _, _| FilterResult::Forward,
                    );
                    let _ = self.display.flush_clients();
                    self.pressed_keys.insert(code, PressedTarget::Client(id));
                }
            }
            KeyboardRoute::WebView => {
                self.webview.set_focused(true);
                let event = ServoKeyboardEvent::new_without_event(
                    ServoKeyState::Down,
                    key_for_evdev(code),
                    code_for_evdev(code),
                    Location::Standard,
                    servo_modifiers(self.modifiers),
                    false,
                    false,
                );
                self.webview
                    .notify_input_event(ServoInputEvent::Keyboard(event));
                self.pressed_keys.insert(code, PressedTarget::WebView);
                self.repeat_key = Some((code, self.modifiers));
                self.repeat_next = Instant::now() + Duration::from_millis(400);
            }
            KeyboardRoute::Dropped => {}
        }
    }

    /// Key-release do host: encaminha ao mesmo alvo que recebeu o press.
    fn host_key_release(&mut self, code: u32) {
        if let Some(target) = self.pressed_keys.remove(&code) {
            match target {
                PressedTarget::Client(id) => {
                    if self.client_surface(&id).is_some() {
                        let serial = self.next_input_serial();
                        self.keyboard.input::<(), _>(
                            &mut self.state,
                            Keycode::new(code + 8),
                            KeyState::Released,
                            serial,
                            InputTime::now(),
                            |_, _, _| FilterResult::Forward,
                        );
                        let _ = self.display.flush_clients();
                    }
                }
                PressedTarget::WebView => {
                    let event = ServoKeyboardEvent::new_without_event(
                        ServoKeyState::Up,
                        key_for_evdev(code),
                        code_for_evdev(code),
                        Location::Standard,
                        servo_modifiers(self.modifiers),
                        false,
                        false,
                    );
                    self.webview
                        .notify_input_event(ServoInputEvent::Keyboard(event));
                }
            }
        }
        if self.repeat_key.is_some_and(|(c, _)| c == code) {
            self.repeat_key = None;
        }
    }

    /// Ação global da tabela no Rust. No modo interativo tem efeito visível
    /// (RestartShell recarrega o shell; ShowEmergencyUi alterna um overlay); no
    /// modo scripted apenas registra, para não perturbar as fases de evidência.
    fn trigger_global_action(&mut self, action: GlobalAction) {
        say!("[s6] atalho-global action={action:?} (sem JS)");
        self.global_actions.push(action);
        if self.synthetic_inputs_only {
            return;
        }
        match action {
            GlobalAction::QuitShell => say!("[s6] saída solicitada (registrada no harness)"),
            GlobalAction::RestartShell => {
                say!("[s6] EMERGÊNCIA: reiniciando o shell (reload)");
                self.webview.reload();
            }
            GlobalAction::ShowEmergencyUi => {
                say!("[s6] EMERGÊNCIA: alternando UI de emergência");
                self.webview.evaluate_javascript(
                    "(() => { const d = document.getElementById('s6-emergency'); if (d) { d.remove(); return; } const e = document.createElement('div'); e.id = 's6-emergency'; e.style.cssText = 'position:fixed;inset:0;background:#a00;color:#fff;font:32px sans-serif;display:flex;align-items:center;justify-content:center;z-index:9999'; e.textContent = 'UI DE EMERGÊNCIA — shellkit (Ctrl+Shift+U alterna)'; document.body.appendChild(e); })()",
                    |_| {},
                );
            }
            GlobalAction::Workspace(n) => say!("[s6] workspace {n}"),
            GlobalAction::VTSwitch(vt) => say!("[s6] VT switch solicitado para VT{vt}"),
        }
    }

    /// Repetição por software da tecla web pressionada: o Servo não auto-repete e
    /// o backend winit do Smithay filtra os eventos `repeat` do host. O cliente
    /// não passa por aqui (repete nativamente enquanto a tecla está pressionada).
    fn tick_webview_repeat(&mut self) {
        let Some((code, modifiers)) = self.repeat_key else {
            return;
        };
        if Instant::now() < self.repeat_next || self.router.focused_client().is_some() {
            return;
        }
        let event = ServoKeyboardEvent::new_without_event(
            ServoKeyState::Down,
            key_for_evdev(code),
            code_for_evdev(code),
            Location::Standard,
            servo_modifiers(modifiers),
            true,
            false,
        );
        self.webview
            .notify_input_event(ServoInputEvent::Keyboard(event));
        self.repeat_next = Instant::now() + Duration::from_millis(35);
    }

    fn dispatch_pointer(&mut self, route: PointerRoute, output: OutputPoint, button: Option<bool>) {
        match route {
            PointerRoute::Client {
                window_id,
                local,
                focus_offset,
            } => {
                let Some(surface) = self.client_surface(&window_id) else {
                    return;
                };
                // Click-to-focus: pressionar sobre um cliente move o foco de
                // teclado para ele (senão o clique chega mas a digitação não).
                if button == Some(true) {
                    self.focus_target(Some(&window_id));
                }
                let serial = self.next_input_serial();
                self.pointer.motion(
                    &mut self.state,
                    Some((surface, Point::new(focus_offset.x, focus_offset.y))),
                    &MotionEvent {
                        location: Point::new(output.x, output.y),
                        serial,
                        time: InputTime::now(),
                    },
                );
                if let Some(pressed) = button {
                    let serial = self.next_input_serial();
                    self.pointer.button(
                        &mut self.state,
                        &ButtonEvent {
                            serial,
                            time: InputTime::now(),
                            button: 0x110,
                            state: if pressed {
                                ButtonState::Pressed
                            } else {
                                ButtonState::Released
                            },
                        },
                    );
                }
                self.pointer.frame(&mut self.state);
                let _ = self.display.flush_clients();
                say!(
                    "[s6] ponteiro-cliente id={window_id} local=({:.2},{:.2}) botao={button:?}",
                    local.x,
                    local.y
                );
            }
            PointerRoute::WebView { output } => {
                if button == Some(true) {
                    self.focus_target(None);
                }
                let point = WebViewPoint::Page(Point2D::<f32, CSSPixel>::new(
                    output.x as f32,
                    output.y as f32,
                ));
                self.webview
                    .notify_input_event(ServoInputEvent::MouseMove(MouseMoveEvent::new(point)));
                if let Some(pressed) = button {
                    let action = if pressed {
                        MouseButtonAction::Down
                    } else {
                        MouseButtonAction::Up
                    };
                    self.webview
                        .notify_input_event(ServoInputEvent::MouseButton(MouseButtonEvent::new(
                            action,
                            MouseButton::Primary,
                            point,
                        )));
                }
                say!("[s6] ponteiro-webview ({:.1},{:.1})", output.x, output.y);
            }
        }
    }

    fn note_present(&mut self, presented_us: u128) {
        // Registra o instante do present mesmo se a linha COMMIT ainda não
        // chegou pelo pipe. Ela pode chegar no frame seguinte; relê-la como
        // se fosse o instante do desenho inflaria a latência em um frame.
        let unlocked = self.provider.borrow().unlocked_sequences("client-input");
        for seq in unlocked {
            if self.presented.insert(seq) {
                self.presented_at.insert(seq, presented_us);
            }
        }
        let ready: Vec<(u64, u128, u64, u128)> = self
            .commits
            .iter()
            .filter(|(seq, _)| !self.measured_commits.contains(*seq))
            .filter_map(|(seq, (commit_us, input_seq))| {
                self.presented_at
                    .get(seq)
                    .map(|present_us| (*seq, *commit_us, *input_seq, *present_us))
            })
            .collect();
        for (seq, commit_us, input_seq, present_us) in ready {
            self.measured_commits.insert(seq);
            // Presente anterior ao commit é fisicamente impossível: artefato de
            // fronteira do warmup (commit disparado por release que cruza a
            // janela). Descarta e conta, em vez de contaminar os percentis com
            // zero do saturating_sub. Ocorrências são reportadas no resumo.
            if present_us < commit_us {
                self.inverted_samples += 1;
                say!("[s6] amostra-invertida-descartada seq={seq} (fronteira do warmup)");
                continue;
            }
            let commit_ms = (present_us - commit_us) as f64 / 1000.0;
            self.commit_latencies.push(commit_ms);
            if input_seq > 0 {
                if let Some(pos) = self
                    .sent_inputs
                    .iter()
                    .position(|(sent_seq, _)| *sent_seq == input_seq)
                {
                    let Some((_, sent_us)) = self.sent_inputs.remove(pos) else {
                        continue;
                    };
                    let input_ms = present_us.saturating_sub(sent_us) as f64 / 1000.0;
                    self.input_latencies.push(input_ms);
                    say!(
                        "[s6] latencia-seq seq={seq} input={input_seq} commit_ms={commit_ms:.2} input_ms={input_ms:.2}"
                    );
                }
            }
        }
    }

    fn process_client_lines(&mut self) {
        let mut lines = Vec::new();
        if let Some(rx) = self.output_rx.as_ref() {
            while let Ok(line) = rx.try_recv() {
                lines.push(line);
            }
        }
        for line in lines {
            if let Some(rest) = line.strip_prefix("POINT ") {
                let mut fields = rest.split_whitespace();
                let seq = fields
                    .next()
                    .and_then(|v| v.strip_prefix("seq="))
                    .and_then(|v| v.parse::<u64>().ok());
                let x = fields
                    .find_map(|v| v.strip_prefix("x="))
                    .and_then(|v| v.parse::<f64>().ok());
                let y = self
                    .client_lines
                    .last()
                    .and_then(|_| line.split_whitespace().find_map(|v| v.strip_prefix("y=")))
                    .and_then(|v| v.parse::<f64>().ok());
                if let (Some(seq), Some(x), Some(y)) = (seq, x, y) {
                    self.client_points.insert(seq, (x, y));
                    self.inputs_received = self.inputs_received.max(seq);
                }
            } else if let Some(rest) = line.strip_prefix("COMMIT ") {
                let seq = rest
                    .split_whitespace()
                    .find_map(|v| v.strip_prefix("seq="))
                    .and_then(|v| v.parse::<u64>().ok());
                let input = rest
                    .split_whitespace()
                    .find_map(|v| v.strip_prefix("input="))
                    .and_then(|v| v.parse::<u64>().ok());
                let commit_us = rest
                    .split_whitespace()
                    .find_map(|v| v.strip_prefix("commit_us="))
                    .and_then(|v| v.parse::<u128>().ok());
                if let (Some(seq), Some(input), Some(commit_us)) = (seq, input, commit_us) {
                    self.commits.insert(seq, (commit_us, input));
                }
            } else if let Some(rest) = line.strip_prefix("COALESCED ") {
                self.inputs_coalesced = rest
                    .split_whitespace()
                    .find_map(|v| v.strip_prefix("n="))
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(self.inputs_coalesced + 1);
            }
            if line.contains("CORRUPTION") || line.contains("STALL") {
                say!("[s6] cliente: {line}");
            }
            self.client_lines.push(line);
        }
    }

    fn send_motion(&mut self, output: OutputPoint) {
        self.expected_input_seq += 1;
        self.inputs_sent += 1;
        let sent_us = now_micros();
        self.sent_inputs
            .push_back((self.expected_input_seq, sent_us));
        let route = self.router.pointer_motion(output);
        self.last_pointer = Some(output);
        self.dispatch_pointer(route, output, None);
    }

    fn wait_point(&mut self, seq: u64, expected: (f64, f64), label: &str) -> f64 {
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            self.frame_once();
            if let Some((x, y)) = self.client_points.get(&seq).copied() {
                let error = (x - expected.0).abs().max((y - expected.1).abs());
                say!(
                    "[s6] ponto {label}: seq={seq} alvo=({:.2},{:.2}) recebido=({x:.2},{y:.2}) erro={error:.2}px",
                    expected.0, expected.1
                );
                return error;
            }
        }
        say!("[s6] ponto {label}: SEM RESPOSTA seq={seq}");
        f64::INFINITY
    }

    fn type_client(&mut self, text: &str, label: &str) {
        for ch in text.chars() {
            let Some(evdev) = ascii_evdev(ch) else {
                say!("[s6] teclado sem mapa para {ch:?}");
                continue;
            };
            for key_state in [KeyState::Pressed, KeyState::Released] {
                let serial = self.next_input_serial();
                self.keyboard.input::<(), _>(
                    &mut self.state,
                    Keycode::new(evdev + 8),
                    key_state,
                    serial,
                    InputTime::now(),
                    |_, _, _| FilterResult::Forward,
                );
            }
            let _ = self.display.flush_clients();
            self.frame_once();
        }
        say!("[s6] teclado-cliente {label}={text:?}");
    }
}

fn servo_modifiers(modifiers: KeyModifiers) -> Modifiers {
    let mut result = Modifiers::empty();
    if modifiers.ctrl {
        result.insert(Modifiers::CONTROL);
    }
    if modifiers.alt {
        result.insert(Modifiers::ALT);
    }
    if modifiers.shift {
        result.insert(Modifiers::SHIFT);
    }
    if modifiers.logo {
        result.insert(Modifiers::META);
    }
    result
}

/// Caractere base (sem shift) do layout US para o keycode evdev. O Servo aplica
/// os modificadores recebidos para produzir o texto final (shift → maiúscula).
fn base_char_for_evdev(code: u32) -> Option<char> {
    Some(match code {
        2..=11 => b"1234567890"[(code - 2) as usize] as char,
        16 => 'q',
        17 => 'w',
        18 => 'e',
        19 => 'r',
        20 => 't',
        21 => 'y',
        22 => 'u',
        23 => 'i',
        24 => 'o',
        25 => 'p',
        30 => 'a',
        31 => 's',
        32 => 'd',
        33 => 'f',
        34 => 'g',
        35 => 'h',
        36 => 'j',
        37 => 'k',
        38 => 'l',
        44 => 'z',
        45 => 'x',
        46 => 'c',
        47 => 'v',
        48 => 'b',
        49 => 'n',
        50 => 'm',
        12 => '-',
        13 => '=',
        26 => '[',
        27 => ']',
        39 => ';',
        40 => '\'',
        41 => '`',
        43 => '\\',
        51 => ',',
        52 => '.',
        53 => '/',
        57 => ' ',
        _ => return None,
    })
}

fn key_for_evdev(code: u32) -> Key {
    if let Some(c) = base_char_for_evdev(code) {
        return Key::Character(c.to_string().into());
    }
    match code {
        1 => Key::Named(servo::NamedKey::Escape),
        14 => Key::Named(servo::NamedKey::Backspace),
        15 => Key::Named(servo::NamedKey::Tab),
        28 => Key::Named(servo::NamedKey::Enter),
        58 => Key::Named(servo::NamedKey::CapsLock),
        _ => Key::default(),
    }
}

fn code_for_evdev(code: u32) -> Code {
    match code {
        2 => Code::Digit1,
        3 => Code::Digit2,
        4 => Code::Digit3,
        5 => Code::Digit4,
        6 => Code::Digit5,
        7 => Code::Digit6,
        8 => Code::Digit7,
        9 => Code::Digit8,
        10 => Code::Digit9,
        11 => Code::Digit0,
        16 => Code::KeyQ,
        17 => Code::KeyW,
        18 => Code::KeyE,
        19 => Code::KeyR,
        20 => Code::KeyT,
        21 => Code::KeyY,
        22 => Code::KeyU,
        23 => Code::KeyI,
        24 => Code::KeyO,
        25 => Code::KeyP,
        30 => Code::KeyA,
        31 => Code::KeyS,
        32 => Code::KeyD,
        33 => Code::KeyF,
        34 => Code::KeyG,
        35 => Code::KeyH,
        36 => Code::KeyJ,
        37 => Code::KeyK,
        38 => Code::KeyL,
        44 => Code::KeyZ,
        45 => Code::KeyX,
        46 => Code::KeyC,
        47 => Code::KeyV,
        48 => Code::KeyB,
        49 => Code::KeyN,
        50 => Code::KeyM,
        12 => Code::Minus,
        13 => Code::Equal,
        26 => Code::BracketLeft,
        27 => Code::BracketRight,
        39 => Code::Semicolon,
        40 => Code::Quote,
        41 => Code::Backquote,
        43 => Code::Backslash,
        51 => Code::Comma,
        52 => Code::Period,
        53 => Code::Slash,
        57 => Code::Space,
        1 => Code::Escape,
        14 => Code::Backspace,
        15 => Code::Tab,
        28 => Code::Enter,
        58 => Code::CapsLock,
        _ => Code::Unidentified,
    }
}

fn spawn_s6_client(commands: Arc<std::sync::Mutex<Vec<WebCommand>>>) -> Option<Receiver<String>> {
    let bin = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("s6-input-client")))
        .unwrap_or_else(|| "s6-input-client".into());
    let stderr = std::fs::File::create("docs/evidence/S6/client.stderr.log").map(Stdio::from);
    let child = Command::new(&bin)
        .args(["--latency"])
        .env("WAYLAND_DISPLAY", "shellkit-s6-0")
        .stdout(Stdio::piped())
        .stderr(stderr.unwrap_or_else(|_| Stdio::null()))
        .spawn();
    match child {
        Ok(mut child) => {
            say!("[s6] cliente-latencia spawnado bin={}", bin.display());
            let stdout = child.stdout.take().expect("stdout do cliente");
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let _ = commands;
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    if tx.send(line).is_err() {
                        break;
                    }
                }
            });
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            Some(rx)
        }
        Err(err) => {
            say!("[s6] cliente-latencia FALHOU: {err}");
            None
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    START.set(Instant::now()).ok();
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("erro instalando provedor de criptografia");
    // Fases por argumento posicional (convenção do g3, usada pelo gate
    // no-readback: `s6-harness trace`), ou `S6_PHASES`, ou o padrão.
    let args: Vec<String> = std::env::args().skip(1).collect();
    let phase_spec = if args.is_empty() {
        std::env::var("S6_PHASES")
            .unwrap_or_else(|_| "trace,coordinates,optin,keyboard,foot,metrics".into())
    } else {
        args.join(",")
    };
    let phases: HashSet<String> = phase_spec
        .split(',')
        .map(str::trim)
        .filter(|phase| !phase.is_empty())
        .map(str::to_string)
        .collect();
    let evidence_dir = "docs/evidence/S6";
    std::fs::create_dir_all(evidence_dir)?;
    let assets = "crates/shellkit-web/examples/s6-page";
    let commands: Arc<std::sync::Mutex<Vec<WebCommand>>> =
        Arc::new(std::sync::Mutex::new(Vec::new()));

    let shell_state = ShellState::new(assets, "hunter2");
    {
        let queue = commands.clone();
        shell_state.register_method(
            "windows.focus",
            std::sync::Arc::new(move |_state, params| {
                let id = params
                    .get("id")
                    .and_then(|v| v.as_str())
                    .map(str::to_string);
                queue
                    .lock()
                    .expect("fila de comandos")
                    .push(WebCommand::Focus(id));
                Ok(serde_json::json!({ "accepted": true }))
            }),
        );
    }
    {
        let queue = commands.clone();
        shell_state.register_method(
            "windows.setGeometry",
            std::sync::Arc::new(move |_state, params| {
                let id = params
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string();
                let rect = params.get("rect").cloned().unwrap_or_default();
                let geometry = LogicalRect::new(
                    rect.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    rect.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    rect.get("width").and_then(|v| v.as_f64()).unwrap_or(1.0),
                    rect.get("height").and_then(|v| v.as_f64()).unwrap_or(1.0),
                );
                queue
                    .lock()
                    .expect("fila de comandos")
                    .push(WebCommand::Geometry(id, geometry));
                Ok(serde_json::json!({ "accepted": true }))
            }),
        );
    }
    {
        let queue = commands.clone();
        shell_state.register_method(
            "surface_placements",
            std::sync::Arc::new(move |_state, params| {
                let matrix: Vec<f64> = params
                    .get("outputToLocal")
                    .and_then(|v| v.as_array())
                    .map(|values| values.iter().filter_map(|v| v.as_f64()).take(6).collect())
                    .unwrap_or_default();
                let array: [f64; 6] = matrix
                    .try_into()
                    .map_err(|_| RpcErr::new("bad_placement", "matriz inválida"))?;
                let placement = SurfacePlacement {
                    window_id: params
                        .get("id")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                    visual_only: params
                        .get("visualOnly")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(true),
                    frame_id: params.get("frame_id").and_then(|v| v.as_u64()).unwrap_or(0),
                    output_to_local: array,
                };
                queue
                    .lock()
                    .expect("fila de comandos")
                    .push(WebCommand::Placement(placement, now_micros()));
                Ok(serde_json::json!({ "queued": true }))
            }),
        );
    }

    let (mut backend, winit_evt) =
        winit::init::<GlesRenderer>().map_err(|err| format!("winit init: {err}"))?;
    let window_size = backend.window_size();
    let size = PhysicalSize {
        width: window_size.w as u32,
        height: window_size.h as u32,
    };
    let frame_clock = Rc::new(WinitFrameClock::default());
    let ctx = Rc::new(EglRenderingContext::new(
        backend.renderer().egl_context(),
        size,
        frame_clock.clone(),
    )?);
    say!("[s6] EGL compartilhado OK; texture={}", ctx.texture_id());

    let provider = Rc::new(RefCell::new(G3Provider::new()));
    let provider_api: Rc<RefCell<dyn EmbedderExternalImageProvider>> = provider.clone();
    let mut event_loop: calloop::EventLoop<'static, ()> =
        calloop::EventLoop::try_new().expect("calloop");
    let signal = event_loop.get_signal();
    let mut registry = ProtocolRegistry::with_internal_protocols();
    registry
        .register(
            "shell",
            ShellProtocolHandler {
                state: shell_state.clone(),
            },
        )
        .expect("registro shell://");
    let servo = ServoBuilder::default()
        .event_loop_waker(Box::new(CalloopWaker(signal.clone())))
        .embedder_external_image_provider(provider_api)
        .protocol_registry(registry)
        .build();
    servo.setup_logging();

    let mut display: Display<App> = Display::new()?;
    let dh = display.handle();
    let compositor_state = CompositorState::new::<App>(&dh);
    let shm_state = ShmState::new::<App>(&dh, vec![]);
    let mut seat_state = SeatState::new();
    let seat = seat_state.new_wl_seat(&dh, "shellkit-s6");
    let dmabuf_formats = backend.renderer().dmabuf_formats();
    let mut dmabuf_state = DmabufState::new();
    let dmabuf_global = dmabuf_state.create_global::<App>(&dh, dmabuf_formats);
    let data_device_state = DataDeviceState::new::<App>(&dh);
    let xdg_shell_state = XdgShellState::new::<App>(&dh);
    let output_manager_state = OutputManagerState::new();
    let output_size = Size::<i32, Physical>::from((size.width as i32, size.height as i32));
    let mode = Mode {
        size: output_size,
        refresh: 60_000,
    };
    let output = Output::new(
        "shellkit-s6".to_string(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "shellkit".into(),
            model: "s6".into(),
            serial_number: "0".into(),
        },
    );
    let _output_global = output.create_global::<App>(&dh);
    output.change_current_state(Some(mode), None, None, Some((0, 0).into()));
    output.set_preferred(mode);
    let socket_name = "shellkit-s6-0";
    let listener =
        ListeningSocket::bind(socket_name).map_err(|err| format!("bind {socket_name}: {err}"))?;
    let mut state = App {
        compositor_state,
        xdg_shell_state,
        shm_state,
        seat_state,
        data_device_state,
        dmabuf_state,
        _dmabuf_global: dmabuf_global,
        _output_manager_state: output_manager_state,
        _output: output,
        seat,
        pending_label: None,
        surfaces: Vec::new(),
        dirty: Vec::new(),
        commit_seq: 0,
        buffer_destroyed_events: 0,
    };
    let keyboard = state
        .seat
        // repeat_delay=500 ms, repeat_rate=30 caracteres/s (valores usuais);
        // o cliente (foot) repete nativamente enquanto a tecla está pressionada.
        .add_keyboard(Default::default(), 500, 30)
        .map_err(|err| format!("add_keyboard: {err}"))?;
    let pointer = state.seat.add_pointer();

    let delegate = Rc::new(HarnessDelegate {
        load_status: Cell::new(None),
        frames: Cell::new(0),
        installed_epoch: Cell::new(0),
        cursor: Cell::new(Cursor::Default),
    });
    let webview = WebViewBuilder::new(&servo, ctx.clone() as Rc<dyn RenderingContext>)
        .delegate(delegate.clone())
        .url(url::Url::parse("shell://app/index.html")?)
        .build();

    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        if let Err(err) = event_loop.dispatch(Duration::from_millis(10), &mut ()) {
            return Err(format!("dispatch: {err}").into());
        }
        servo.spin_event_loop();
        let _ = display.flush_clients();
        if matches!(delegate.load_status.get(), Some(LoadStatus::Complete)) {
            break;
        }
        if Instant::now() > deadline {
            return Err("timeout no load de shell://app/index.html".into());
        }
    }
    say!("[s6] load Complete");

    let mut router = InputRouter::default();
    router
        .compile_shortcuts(&[(
            Shortcut::new(
                16, // Q com Ctrl+Alt: acorde desconhecido deve seguir ao foco
                KeyModifiers {
                    ctrl: true,
                    alt: true,
                    ..KeyModifiers::default()
                },
            ),
            GlobalAction::Workspace(2),
        )])
        .expect("tabela de atalhos compilada");
    // Fase trace: prova de runtime do no-readback sem dev-screenshot.
    let mut harness = Harness {
        backend,
        winit_evt,
        event_loop,
        servo,
        webview,
        delegate,
        provider,
        frame_clock,
        ctx,
        listener,
        display,
        state,
        keyboard,
        pointer,
        smithay_tex: None,
        children: Vec::new(),
        rpc_latencies: Rc::new(RefCell::new(Vec::new())),
        submit_intervals: Vec::new(),
        last_present: None,
        input_serial: 1,
        stress_rx: None,
        stress_lines: Vec::new(),
        stress_release_before_unlock: 0,
        router,
        commands: commands.clone(),
        host_inputs: Vec::new(),
        output_rx: None,
        client_lines: Vec::new(),
        client_points: BTreeMap::new(),
        expected_input_seq: 0,
        sent_inputs: VecDeque::new(),
        commits: BTreeMap::new(),
        presented: BTreeSet::new(),
        presented_at: BTreeMap::new(),
        measured_commits: BTreeSet::new(),
        input_latencies: Vec::new(),
        commit_latencies: Vec::new(),
        inverted_samples: 0,
        inputs_sent: 0,
        inputs_received: 0,
        inputs_coalesced: 0,
        frames_presented: 0,
        placements_active: false,
        modifiers: KeyModifiers::default(),
        global_actions: Vec::new(),
        last_pointer: None,
        synthetic_inputs_only: true,
        published_this_frame: Vec::new(),
        pressed_keys: HashMap::new(),
        repeat_key: None,
        repeat_next: Instant::now(),
    };
    if phases.contains("trace") {
        harness.synthetic_inputs_only = false;
        say!("[s6] ===== no-readback-runtime (10s) =====");
        if std::env::var_os("NO_READBACK_SELFTEST").is_some() {
            unsafe {
                harness
                    .ctx
                    .egl
                    .make_current()
                    .expect("contexto para controle negativo");
            }
            let _ = harness.ctx.gleam_gl.read_pixels(
                0,
                0,
                1,
                1,
                gleam::gl::RGBA,
                gleam::gl::UNSIGNED_BYTE,
            );
            let mut pixel = [0_u8; 4];
            unsafe {
                glow::HasContext::read_pixels(
                    harness.ctx.glow_gl.as_ref(),
                    0,
                    0,
                    1,
                    1,
                    gleam::gl::RGBA,
                    gleam::gl::UNSIGNED_BYTE,
                    glow::PixelPackData::Slice(Some(&mut pixel)),
                );
            }
            say!("[s6] controle-negativo leituras 1x1 gleam+glow executadas");
        }
        let (submits, commits, _p50, _p95, _p99, _fds, _rss) =
            harness.run_for(Duration::from_secs(10), "s6-no-readback-runtime");
        say!("[s6] no-readback-runtime-FIM submits={submits} commits={commits}");
        harness.synthetic_inputs_only = true;
    }

    // Cliente sintético instrumentado: um commit por ponto recebido.
    harness.output_rx = spawn_s6_client(commands.clone());
    harness.state.pending_label = Some("client-input".to_string());
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut ready = false;
    while Instant::now() < deadline {
        harness.frame_once();
        let lines: Vec<String> = harness
            .output_rx
            .as_ref()
            .map(|rx| rx.try_iter().collect())
            .unwrap_or_default();
        harness.client_lines.extend(lines);
        if harness
            .client_lines
            .iter()
            .any(|line| line.contains("READY"))
        {
            ready = true;
            break;
        }
    }
    if !ready {
        say!("[s6] FALHA: cliente sintético não ficou pronto");
        return Err("cliente sintético não pronto".into());
    }
    harness.wait_for_surface("client-input", Duration::from_secs(10));
    harness.router.set_windows(vec![LogicalWindow {
        id: "client-input".into(),
        rect: LogicalRect::new(40.0, 430.0, 480.0, 320.0),
        z_index: 2,
    }]);
    harness.eval_js("window.__s6.hello()", Duration::from_secs(20))?;
    harness.run_for(Duration::from_millis(500), "s6-warmup");

    let mut max_error = 0.0_f64;
    if phases.contains("coordinates") {
        say!("[s6] ===== geometria lógica por padrão =====");
        for (lx, ly, label) in [
            (240.0, 160.0, "centro"),
            (8.0, 8.0, "canto-tl"),
            (472.0, 8.0, "canto-tr"),
            (8.0, 312.0, "canto-bl"),
            (472.0, 312.0, "canto-br"),
        ] {
            let output = OutputPoint::new(40.0 + lx, 430.0 + ly);
            harness.send_motion(output);
            max_error =
                max_error.max(harness.wait_point(harness.expected_input_seq, (lx, ly), label));
        }
        say!("[s6] geometria-padrão max_erro={max_error:.2}px (CSS tem transform ativo)");
    }

    if phases.contains("optin") {
        say!("[s6] ===== surface_placements: visualOnly e opt-in =====");
        harness.placements_active = true;
        let frame = harness.frames_presented;
        harness.eval_js(
            &format!("window.__s6.onFrame({frame})"),
            Duration::from_secs(10),
        )?;
        let matrix_info = harness.eval_js("window.__s6.matrixInfo()", Duration::from_secs(10))?;
        say!("[s6] matrix-info {matrix_info}");
        harness.eval_js(
            "window.__s6.place('client-input', true)",
            Duration::from_secs(10),
        )?;
        harness.run_for(Duration::from_millis(100), "s6-visual-only");
        harness.send_motion(OutputPoint::new(50.0, 440.0));
        let visual_error =
            harness.wait_point(harness.expected_input_seq, (10.0, 10.0), "visualOnly");
        say!("[s6] visualOnly=true erro={visual_error:.2}px");
        max_error = max_error.max(visual_error);

        let before = harness.inputs_sent;
        let mut optin_error = 0.0_f64;
        for (lx, ly, label) in [
            (240.0, 160.0, "centro-transform"),
            (8.0, 8.0, "canto-tl-transform"),
            (472.0, 8.0, "canto-tr-transform"),
            (8.0, 312.0, "canto-bl-transform"),
            (472.0, 312.0, "canto-br-transform"),
        ] {
            let frame = harness.frames_presented;
            harness.eval_js(
                &format!("window.__s6.onFrame({frame})"),
                Duration::from_secs(10),
            )?;
            harness.eval_js(
                "window.__s6.place('client-input', false)",
                Duration::from_secs(10),
            )?;
            let deadline = Instant::now() + Duration::from_secs(5);
            while harness.commands.lock().expect("fila").is_empty() && Instant::now() < deadline {
                pump(
                    &mut harness.event_loop,
                    &harness.servo,
                    Duration::from_millis(10),
                );
            }
            harness.apply_web_commands();
            let raw_x = harness.eval_js(
                &format!("String(window.__s6.toScreen('client-input',{lx},{ly}).x)"),
                Duration::from_secs(10),
            )?;
            let x = parse_js_number(&raw_x)?;
            let raw_y = harness.eval_js(
                &format!("String(window.__s6.toScreen('client-input',{lx},{ly}).y)"),
                Duration::from_secs(10),
            )?;
            let y = parse_js_number(&raw_y)?;
            harness.send_motion(OutputPoint::new(x, y));
            optin_error =
                optin_error.max(harness.wait_point(harness.expected_input_seq, (lx, ly), label));
        }
        say!(
            "[s6] opt-in transform max_erro={optin_error:.2}px eventos={}",
            harness.inputs_sent - before
        );
        max_error = max_error.max(optin_error);
        let stats = harness.router.placement_stats();
        say!(
            "[s6] placement-stats accepted={} visualIgnored={} stale={} future={} invalid={}",
            stats.accepted,
            stats.visual_only_ignored,
            stats.stale_rejected,
            stats.future_rejected,
            stats.invalid_rejected
        );
    }

    if phases.contains("keyboard") {
        say!("[s6] ===== foco e atalhos =====");
        harness.eval_js("window.__s6.focus('client-input')", Duration::from_secs(10))?;
        harness.run_for(Duration::from_millis(100), "s6-focus-client");
        let commits_before = harness
            .provider
            .borrow()
            .stats("client-input")
            .map(|stats| stats.0)
            .unwrap_or(0);
        harness.type_client("echo s6-teclado-ok\n", "cliente");
        let commits_after = harness
            .provider
            .borrow()
            .stats("client-input")
            .map(|stats| stats.0)
            .unwrap_or(0);
        say!("[s6] teclado-cliente resposta commits={commits_before}->{commits_after}");

        // Ctrl+Alt+Q está na tabela: vai para o workspace, não para o cliente.
        harness.global_actions.clear();
        harness.keyboard_input(
            16,
            KeyModifiers {
                ctrl: true,
                alt: true,
                ..KeyModifiers::default()
            },
        );
        say!("[s6] atalho-configurado ações={:?}", harness.global_actions);
        // Ctrl+Shift+E é fixo no Rust e não pode ser substituído pela web.
        harness.keyboard_input(
            18,
            KeyModifiers {
                ctrl: true,
                shift: true,
                ..KeyModifiers::default()
            },
        );
        say!("[s6] atalho-emergência ações={:?}", harness.global_actions);
        // Q sem modificadores passa ao cliente focado.
        harness.keyboard_input(16, KeyModifiers::default());

        harness.eval_js("window.__s6.focus('')", Duration::from_secs(10))?;
        harness.run_for(Duration::from_millis(100), "s6-focus-webview");
        let web_before = harness.eval_js("window.__s6.webKeys()", Duration::from_secs(10))?;
        harness.keyboard_input(31, KeyModifiers::default()); // S
        harness.keyboard_input(7, KeyModifiers::default()); // 6
        harness.run_for(Duration::from_millis(200), "s6-webview-keys");
        let web_after = harness.eval_js("window.__s6.webKeys()", Duration::from_secs(10))?;
        say!("[s6] webview-keys antes={web_before:?} depois={web_after:?}");
        let web_point = OutputPoint::new(100.0, 100.0);
        let web_route = harness.router.pointer_motion(web_point);
        harness.dispatch_pointer(web_route, web_point, None);
        harness.run_for(Duration::from_millis(200), "s6-webview-cursor");
        say!("[s6] webview-cursor={:?}", harness.delegate.cursor.get());
        harness.eval_js("window.__s6.focus('client-input')", Duration::from_secs(10))?;
    }

    if phases.contains("metrics") {
        say!("[s6] ===== métricas de produção (release, 60 Hz) =====");
        harness.send_motion(OutputPoint::new(280.0, 590.0));
        harness.run_for(Duration::from_millis(200), "s6-metrics-warmup");
        // Drena os commits em voo antes da fronteira de medição e zera o
        // histórico de unlocks do rótulo: assim nenhum seq do warmup é
        // re-carimbado com um present novo (amostra invertida → zero).
        harness.run_for(Duration::from_millis(500), "s6-metrics-drain-pre");
        harness
            .provider
            .borrow_mut()
            .reset_measurement("client-input");
        harness.input_latencies.clear();
        harness.commit_latencies.clear();
        harness.sent_inputs.clear();
        harness.inputs_sent = 0;
        let received0 = harness.inputs_received;
        harness.expected_input_seq = received0;
        let coalesced0 = harness.inputs_coalesced;
        harness.client_points.clear();
        harness.commits.clear();
        harness.presented.clear();
        harness.presented_at.clear();
        harness.measured_commits.clear();
        harness.inverted_samples = 0;
        let fds0 = count_fds();
        let rss0 = read_rss_kb().unwrap_or(0);
        let start = Instant::now();
        let mut sample = Instant::now();
        let mut index = 0_u64;
        while start.elapsed() < Duration::from_secs(10) {
            let lx = 20.0 + (index % 40) as f64 * 11.0;
            let ly = 20.0 + ((index / 40) % 20) as f64 * 14.0;
            harness.send_motion(OutputPoint::new(40.0 + lx, 430.0 + ly));
            if sample.elapsed() >= Duration::from_secs(1) {
                sample = Instant::now();
                say!(
                    "[s6] soak-sample@{} fds={} rss_kb={:?} sent={} received={} presented={} provider={}",
                    ts(), count_fds(), read_rss_kb(), harness.inputs_sent,
                    harness.inputs_received.saturating_sub(received0), harness.presented.len(),
                    harness.provider.borrow().stats("client-input").map(|s| s.0).unwrap_or(0)
                );
            }
            harness.frame_once();
            index += 1;
        }
        harness.run_for(Duration::from_secs(2), "s6-metrics-drain");
        let (ip50, ip95, ip99) = percentile_ms(&mut harness.input_latencies.clone());
        let (cp50, cp95, cp99) = percentile_ms(&mut harness.commit_latencies.clone());
        say!(
            "[s6] metricas input→present n={} p50={ip50:.2} p95={ip95:.2} p99={ip99:.2}ms",
            harness.input_latencies.len()
        );
        say!(
            "[s6] metricas commit→present n={} p50={cp50:.2} p95={cp95:.2} p99={cp99:.2}ms",
            harness.commit_latencies.len()
        );
        say!(
            "[s6] eventos enviados={} recebidos={} perdidos={} coalescidos={} fds={fds0}->{} rss={rss0}->{} presentations={}",
            harness.inputs_sent, harness.inputs_received.saturating_sub(received0),
            harness.inputs_sent.saturating_sub(harness.inputs_received.saturating_sub(received0)),
            harness.inputs_coalesced.saturating_sub(coalesced0), count_fds(), read_rss_kb().unwrap_or(0),
            harness.presented.len()
        );
        say!(
            "[s6] amostras-invertidas-descartadas={} (fronteira do warmup; não entram nos percentis)",
            harness.inverted_samples
        );
    }

    if phases.contains("foot") {
        say!("[s6] ===== cliente real foot =====");
        harness.state.pending_label = Some("client-shm".to_string());
        if let Some(child) = spawn_child_env(
            "client-shm",
            "/usr/bin/foot",
            &[
                "--log-level=error",
                "/bin/bash",
                "--noprofile",
                "--norc",
                "-i",
            ],
            &[("PS1", "S6> ")],
        ) {
            harness.children.push(child);
        }
        harness.wait_for_surface("client-shm", Duration::from_secs(10));
        harness.run_for(Duration::from_secs(1), "s6-foot-warmup");
        harness.router.set_windows(vec![
            LogicalWindow {
                id: "client-input".into(),
                rect: LogicalRect::new(40.0, 430.0, 480.0, 320.0),
                z_index: 2,
            },
            LogicalWindow {
                id: "client-shm".into(),
                rect: LogicalRect::new(600.0, 40.0, 480.0, 320.0),
                z_index: 3,
            },
        ]);
        harness.eval_js("window.__s6.focus('client-shm')", Duration::from_secs(10))?;
        harness.run_for(Duration::from_millis(200), "s6-foot-focus");
        harness.send_motion(OutputPoint::new(650.0, 100.0));
        let button = OutputPoint::new(650.0, 100.0);
        let route = harness.router.pointer_button(button, 0x110, true);
        harness.last_pointer = Some(button);
        harness.dispatch_pointer(route, button, Some(true));
        // Arrasto com botão pressionado continua no cliente mesmo fora da janela.
        let dragged = OutputPoint::new(1150.0, 500.0);
        harness.last_pointer = Some(dragged);
        let grab_route = harness.router.pointer_motion(dragged);
        harness.dispatch_pointer(grab_route, dragged, None);
        let route = harness.router.pointer_button(dragged, 0x110, false);
        harness.dispatch_pointer(route, dragged, Some(false));
        let foot_before = harness
            .provider
            .borrow()
            .stats("client-shm")
            .map(|stats| stats.0)
            .unwrap_or(0);
        harness.type_client("echo shellkit-input-ok\n", "foot");
        harness.run_for(Duration::from_secs(1), "s6-foot");
        let foot_commits = harness
            .provider
            .borrow()
            .stats("client-shm")
            .map(|stats| stats.0)
            .unwrap_or(0);
        say!("[s6] foot-commits={foot_before}->{foot_commits}");
        screenshot(&mut harness, &format!("{evidence_dir}/foot.png"));
        let bright = png_bright_span(&format!("{evidence_dir}/foot.png"), 620, 50, 400, 60, 110);
        say!(
            "[s6] foot-texto bright_pixels={} span={}",
            bright.0,
            bright.1
        );
        for child in harness.children.iter_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
        harness.children.clear();
        harness.provider.borrow_mut().clear_label("client-shm");
    }

    if phases.contains("interactive") {
        // Sessão aninhada aberta para aceite visual do usuário: foot real +
        // entrada real do host (teclado/ponteiro roteados pelo input_router).
        let secs: u64 = std::env::var("S6_INTERACTIVE_SECONDS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(600);
        say!("[s6] ===== sessão interativa ({secs}s) — digite/clique no foot e na web =====");
        harness.state.pending_label = Some("client-shm".to_string());
        if let Some(child) = spawn_child_env(
            "client-shm",
            "/usr/bin/foot",
            &[
                "--log-level=error",
                "/bin/bash",
                "--noprofile",
                "--norc",
                "-i",
            ],
            &[("PS1", "S6> ")],
        ) {
            harness.children.push(child);
        }
        harness.wait_for_surface("client-shm", Duration::from_secs(10));
        harness.router.set_windows(vec![
            LogicalWindow {
                id: "client-input".into(),
                rect: LogicalRect::new(40.0, 430.0, 480.0, 320.0),
                z_index: 2,
            },
            LogicalWindow {
                id: "client-shm".into(),
                rect: LogicalRect::new(600.0, 40.0, 480.0, 320.0),
                z_index: 3,
            },
        ]);
        harness.eval_js("window.__s6.focus('client-shm')", Duration::from_secs(10))?;
        harness.synthetic_inputs_only = false;
        harness.run_for(Duration::from_secs(secs), "s6-interactive");
        for child in harness.children.iter_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
        harness.children.clear();
    }

    let router_stats = harness.router.placement_stats();
    say!(
        "[s6] resumo final frames={} max_erro_px={:.2} placements={} ações-globais={:?}",
        harness.frames_presented,
        max_error,
        router_stats.accepted,
        harness.global_actions
    );
    let response = harness.eval_js("window.__s6.placementStats()", Duration::from_secs(10))?;
    let _ = std::fs::write(
        format!("{evidence_dir}/placement-stats.json"),
        format!("{response}\n"),
    );
    let lines = harness.client_lines.join("\n");
    let _ = std::fs::write(
        format!("{evidence_dir}/client.stdout.log"),
        format!("{lines}\n"),
    );
    say!("S6 harness fim");
    Ok(())
}
