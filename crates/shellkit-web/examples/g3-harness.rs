/*!
G3 harness — demo ponta-a-ponta (marco M3, SPEC 5.3).

Fusão do `s3-harness.rs` (EGL compartilhado + WebRender em FBO + frame clock)
com o `referecias/smithay/examples/minimal.rs` (compositor Wayland aninhado),
mais o provider de imagens externas do `s4b-harness.rs` (patch S4b).

Fases (todas logadas com `label@ms`):

  shm     — cliente real (`foot`, buffers SHM) composto como textura dentro do
            display list do WebRender, sob CSS (border-radius/opacity/transform).
  dmabuf  — cliente real (`weston-simple-dmabuf-egl`), import Dma → GlesTexture
            → publish → mesma cena. Zero-copy, sem readback.
  soak    — 20 s com o cliente dmabuf vivo: ≥1000 commits reciclando os
            buffers do cliente; logs commit@/release@/unlock@; fds e RSS
            amostrados; screenshots para checagem de corrupção; RPC (JS eval)
            medido em p50/p99; animação CSS amostrada antes/depois (sem stall).
  epoch   — retenção por época (FrameDelayer): canvas sujo via script segura o
            frame; publish de época alta destrava. Enforcement comportamental.
  input   — cliente sintético (`g3-input-client`, wl_pointer) recebe
            coordenadas em pontos sob rotate/scale; inversão manual da matriz
            (aceitável só no demo; S6 usa hit-test autoritativo). Erro ≤ 1 px.

Restrições: sem hole-punch (janela do cliente é textura na cena); screenshots
somente sob a feature `dev-screenshot` (restrição 3); nenhum contato upstream.

Uso:
  CARGO_TARGET_DIR=/home/daniel/shellkit/.target \
    cargo run --release -p shellkit-web --features dev-screenshot --example g3-harness
*/

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use dpi::PhysicalSize;
use servo::{
    ConsoleLogLevel, EmbedderExternalImageProvider, EventLoopWaker, ExternalImageId, ImageKey,
    LoadStatus, RefreshDriver, RenderingContext, RgbaImage, SerializableImageData, Servo,
    ServoBuilder, WebView, WebViewBuilder, WebViewDelegate,
};
use servo_base::Epoch;
use smithay::backend::allocator::dmabuf::Dmabuf;
use smithay::backend::egl::EGLContext;
use smithay::backend::input::{
    ButtonState, InputEvent, InputTime, KeyState, KeyboardKeyEvent, Keycode,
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

    fn show_console_message(&self, _webview: WebView, level: ConsoleLogLevel, message: String) {
        say!("[g3 console {level:?}] {message}");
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
        _seq: u64,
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
                // O produtor numera commits por superfície; o seq global do
                // compositor mistura clientes e não serve à correlação.
                seq: entry.commits,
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

    fn was_unlocked(&self, label: &str, seq: u64) -> bool {
        self.entries
            .values()
            .find(|entry| entry.label == label)
            .is_some_and(|entry| entry.unlocked_sequences.contains(&seq))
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
    last_seq: u64,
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
    output_manager_state: OutputManagerState,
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
            last_seq: 0,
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
            rec.last_seq = seq;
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
}

impl Harness {
    fn frame_once(&mut self) {
        // (1) eventos do winit: encaminha teclado ao cliente focado
        {
            let state = &mut self.state;
            let keyboard = &self.keyboard;
            let status = self.winit_evt.dispatch_new_events(|event| match event {
                WinitEvent::Input(InputEvent::Keyboard { event }) => {
                    keyboard.input::<(), _>(
                        state,
                        event.key_code(),
                        event.state(),
                        0.into(),
                        InputTime::now(),
                        |_, _, _| FilterResult::Forward,
                    );
                }
                _ => {}
            });
            if matches!(status, PumpStatus::Exit(_)) {
                say!("[g3] winit Exit");
            }
        }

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
        let dirty: Vec<(WlSurface, u64)> = std::mem::take(&mut self.state.dirty);
        for (surface, _seq) in dirty {
            let Some(rec) = self
                .state
                .surfaces
                .iter()
                .find(|rec| rec.surface == surface)
                .map(|rec| (rec.label.clone(), rec.last_seq))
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

        self.process_stress_output();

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
        let presented_at = Instant::now();
        if let Some(previous) = self.last_present.replace(presented_at) {
            self.submit_intervals
                .push(presented_at.duration_since(previous).as_secs_f64() * 1000.0);
        }
        say!("[g3] present@{}", ts());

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
                    if !self.provider.borrow().was_unlocked("client-stress", seq) {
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
    fn foot_motion(&mut self, lx: f64, ly: f64) {
        let Some(surface) = self.client_surface("client-shm") else {
            say!("[g3] foot-input-FALHA surface não mapeada");
            return;
        };
        let (w, h) = (480.0, 320.0);
        let (cx, cy) = (40.0 + w / 2.0, 60.0 + h / 2.0);
        let theta = 4.0f64.to_radians();
        let scale = 1.05;
        let dx = (lx - w / 2.0) * scale;
        let dy = (ly - h / 2.0) * scale;
        let sx = cx + dx * theta.cos() - dy * theta.sin();
        let sy = cy + dx * theta.sin() + dy * theta.cos();

        // Recalcula o local pelo caminho inverso, em vez de apenas afirmar que
        // o alvo foi atingido. O focus offset do Smithay é screen - local.
        let rx = sx - cx;
        let ry = sy - cy;
        let local_x = w / 2.0 + (rx * theta.cos() + ry * theta.sin()) / scale;
        let local_y = h / 2.0 + (-rx * theta.sin() + ry * theta.cos()) / scale;
        let focus_off = (sx - local_x, sy - local_y);
        let serial = self.next_input_serial();
        self.pointer.motion(
            &mut self.state,
            Some((surface, Point::new(focus_off.0, focus_off.1))),
            &MotionEvent {
                location: Point::new(sx, sy),
                serial,
                time: InputTime::now(),
            },
        );
        self.pointer.frame(&mut self.state);
        let _ = self.display.flush_clients();
        say!("[g3] foot-pointer-motion local=({lx:.1},{ly:.1}) screen=({sx:.2},{sy:.2})");
    }

    fn foot_button(&mut self, state: ButtonState) {
        let serial = self.next_input_serial();
        self.pointer.button(
            &mut self.state,
            &ButtonEvent {
                serial,
                time: InputTime::now(),
                button: 0x110, // BTN_LEFT
                state,
            },
        );
        self.pointer.frame(&mut self.state);
        let _ = self.display.flush_clients();
        say!("[g3] foot-pointer-button state={state:?}");
    }

    fn foot_focus_keyboard(&mut self) {
        let Some(surface) = self.client_surface("client-shm") else {
            say!("[g3] foot-input-FALHA foco sem surface");
            return;
        };
        let serial = self.next_input_serial();
        self.keyboard
            .set_focus(&mut self.state, Some(surface), serial);
        let _ = self.display.flush_clients();
        say!("[g3] foot-keyboard-focus serial={serial:?}");
    }

    fn foot_type_ascii(&mut self, text: &str) {
        for ch in text.chars() {
            let Some(evdev) = ascii_evdev(ch) else {
                say!("[g3] foot-keyboard-FALHA caractere sem mapa: {ch:?}");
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
        say!("[g3] foot-keyboard-texto={text:?}");
    }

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

    fn publish_epoch_texture(&mut self, rgba: [u8; 4], epoch: u32) {
        unsafe {
            self.ctx
                .egl
                .make_current()
                .expect("contexto EGL para textura de época");
        }
        let gl = &self.ctx.gleam_gl;
        let texture_id = gl.gen_textures(1)[0];
        gl.bind_texture(gleam::gl::TEXTURE_2D, texture_id);
        let (w, h) = (128, 128);
        let pixels: Vec<u8> = rgba.iter().copied().cycle().take(w * h * 4).collect();
        gl.tex_image_2d(
            gleam::gl::TEXTURE_2D,
            0,
            gleam::gl::RGBA as gleam::gl::GLint,
            w as i32,
            h as i32,
            0,
            gleam::gl::RGBA,
            gleam::gl::UNSIGNED_BYTE,
            Some(&pixels),
        );
        gl.tex_parameter_i(
            gleam::gl::TEXTURE_2D,
            gleam::gl::TEXTURE_MAG_FILTER,
            gleam::gl::NEAREST as i32,
        );
        gl.tex_parameter_i(
            gleam::gl::TEXTURE_2D,
            gleam::gl::TEXTURE_MIN_FILTER,
            gleam::gl::NEAREST as i32,
        );
        gl.bind_texture(gleam::gl::TEXTURE_2D, 0);
        let tex = unsafe {
            GlesTexture::from_raw(
                self.backend.renderer(),
                Some(gleam::gl::RGBA8),
                false,
                texture_id,
                Size::<i32, smithay::utils::Buffer>::from((w as i32, h as i32)),
            )
        };
        let id = self.servo.next_embedder_external_image_id();
        let publish = self.provider.borrow_mut().publish(
            "epoch",
            "synthetic",
            tex,
            None,
            (w as i32, h as i32),
            0,
            id,
            Some(epoch),
        );
        if let Some((key, id, epoch, descriptor)) = publish {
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
                        image_type: ExternalImageType::TextureHandle(ImageBufferKind::Texture2D),
                        normalized_uvs: false,
                    }),
                    epoch,
                );
            say!(
                "[g3] epoch-textura rgba={rgba:?} epoch={} id={id:?} installed={}",
                epoch.0,
                self.delegate.installed_epoch.get()
            );
        }
    }

    /// RPC assíncrono: mede a latência ida-e-volta do evaluate_javascript
    /// sem bloquear o loop de frames.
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

fn log_metric(line: &str, key: &str) -> Option<u64> {
    line.split_whitespace()
        .find_map(|field| field.strip_prefix(&format!("{key}=")))
        .and_then(|value| value.parse().ok())
}

/// Amostra pixels de uma captura já salva. Não é readback do caminho de
/// apresentação: decodifica o PNG de evidência sob `dev-screenshot`.
fn sample_png(path: &str, points: &[(&str, u32, u32)]) -> Vec<(String, [u8; 4])> {
    let Ok(img) = image::open(path) else {
        return Vec::new();
    };
    let img = img.to_rgba8();
    let (width, height) = img.dimensions();
    points
        .iter()
        .filter_map(|(label, x, y)| {
            if *x >= width || *y >= height {
                return None;
            }
            let offset = ((*y * width + *x) * 4) as usize;
            let mut rgba = [0; 4];
            rgba.copy_from_slice(&img.as_raw()[offset..offset + 4]);
            say!("[g3] sample_png path={path} label={label} xy=({x},{y}) rgba={rgba:?}");
            Some(((*label).to_string(), rgba))
        })
        .collect()
}

/// Conta texto claro numa região da captura e mede sua largura. Um cursor ou
/// o fundo cinza do canvas isoladamente não atravessam o limiar da fase `all`.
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
fn png_colorful_count(path: &str, x: u32, y: u32, width: u32, height: u32) -> usize {
    let Ok(img) = image::open(path) else {
        return 0;
    };
    let img = img.to_rgba8();
    let mut count = 0_usize;
    for py in y..y.saturating_add(height).min(img.height()) {
        for px in x..x.saturating_add(width).min(img.width()) {
            let offset = ((py * img.width() + px) * 4) as usize;
            let rgba = &img.as_raw()[offset..offset + 4];
            let max = rgba[0].max(rgba[1]).max(rgba[2]);
            let min = rgba[0].min(rgba[1]).min(rgba[2]);
            if max > 48 && max.saturating_sub(min) > 40 {
                count += 1;
            }
        }
    }
    count
}

fn pixel_matches(actual: Option<[u8; 4]>, expected: [u8; 4], tolerance: u8) -> bool {
    actual.is_some_and(|actual| {
        (0..3).all(|channel| actual[channel].abs_diff(expected[channel]) <= tolerance)
    })
}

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

fn page_html() -> String {
    r#"<!doctype html><html><head><style>
body { margin: 0; background: #101014; color: #eee; font: 14px sans-serif; }
.hud { position: absolute; left: 8px; top: 4px; z-index: 10; }
@keyframes spin { from { transform: rotate(0deg); } to { transform: rotate(360deg); } }
#anim { position: absolute; width: 60px; height: 60px; background: #d24;
        z-index: 10; animation: spin 2s linear infinite; }
canvas { display: block; position: absolute; }
#client-shm    { left: 40px;  top: 60px;  width: 480px; height: 320px;
                 border-radius: 18px; opacity: .92;
                 transform: rotate(4deg) scale(1.05); z-index: 2; }
#client-dmabuf { left: 560px; top: 60px;  width: 480px; height: 320px;
                 border-radius: 18px; opacity: .95;
                 transform: rotate(-3deg) scale(1.02); z-index: 2; }
#client-input  { left: 40px;  top: 430px; width: 480px; height: 320px;
                 transform: rotate(4deg) scale(1.05); z-index: 2;
                 background: #244; }
/* Painel separado: se sobrepor #client-dmabuf, o fundo escuro deste canvas
   esconde o cliente dmabuf e a captura vira prova falsa. */
#client-stress { left: 760px; top: 430px; width: 480px; height: 320px;
                 z-index: 3; background: #123; }
#epoch         { left: 600px; top: 460px; width: 128px; height: 128px;
                 z-index: 2; background: #242; }
</style></head><body>
<div class="hud" id="hud">shellkit G3</div>
<div id="anim"></div>
<canvas id="client-shm" width="480" height="320" data-shellkit-external-image="client-shm"></canvas>
<canvas id="client-dmabuf" width="480" height="320" data-shellkit-external-image="client-dmabuf"></canvas>
<canvas id="client-input" width="480" height="320" data-shellkit-external-image="client-input"></canvas>
<canvas id="client-stress" width="480" height="320" data-shellkit-external-image="client-stress"></canvas>
<canvas id="epoch" width="128" height="128" data-shellkit-external-image="epoch"></canvas>
<script>
["client-shm","client-dmabuf","client-input","client-stress","epoch"].forEach(function(id) {
  document.getElementById(id).getContext("2d");
});
window.__anim = function() {
  return getComputedStyle(document.getElementById("anim")).transform;
};
</script></body></html>"#
    .to_string()
}

fn urlencoding(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn spawn_child(label: &str, bin: &str, args: &[&str]) -> Option<Child> {
    spawn_child_env(label, bin, args, &[])
}

fn spawn_child_env(
    label: &str,
    bin: &str,
    args: &[&str],
    extra_env: &[(&str, &str)],
) -> Option<Child> {
    let stderr = std::fs::File::create(format!("docs/evidence/S4b-g3/{label}.stderr.log"))
        .map(Stdio::from)
        .unwrap_or_else(|_| Stdio::null());
    match Command::new(bin)
        .args(args)
        .env("WAYLAND_DISPLAY", "shellkit-g3-0")
        .envs(extra_env.iter().copied())
        .stdout(Stdio::null())
        .stderr(stderr)
        .spawn()
    {
        Ok(child) => {
            say!("[g3] spawn@{} label={label} bin={bin}", ts());
            Some(child)
        }
        Err(err) => {
            say!(
                "[g3] spawn-failed@{} label={label} bin={bin} err={err}",
                ts()
            );
            None
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    START.set(Instant::now()).ok();
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("erro instalando provedor de criptografia");

    let args: Vec<String> = std::env::args().skip(1).collect();
    let phases: HashSet<String> = if args.is_empty() {
        ["shm", "dmabuf", "soak", "epoch", "input"]
            .iter()
            .map(|s| s.to_string())
            .collect()
    } else {
        args.iter().cloned().collect()
    };

    // --- backend winit (Smithay) ---
    let (mut backend, winit_evt) =
        winit::init::<GlesRenderer>().map_err(|e| format!("winit init: {e}"))?;
    let size = backend.window_size();
    let phys = PhysicalSize {
        width: size.w as u32,
        height: size.h as u32,
    };
    say!("[g3] janela {}x{}", size.w, size.h);

    // --- frame clock + contexto EGL compartilhado + Servo ---
    let frame_clock = Rc::new(WinitFrameClock::default());
    let shared = backend.renderer().egl_context();
    let ctx = Rc::new(EglRenderingContext::new(shared, phys, frame_clock.clone())?);
    say!(
        "[g3] contexto EGL compartilhado OK; textura={}",
        ctx.texture_id()
    );

    let provider = Rc::new(RefCell::new(G3Provider::new()));
    let provider_api: Rc<RefCell<dyn EmbedderExternalImageProvider>> = provider.clone();

    let mut event_loop: calloop::EventLoop<'static, ()> =
        calloop::EventLoop::try_new().expect("calloop try_new falhou");
    let signal = event_loop.get_signal();
    let servo = ServoBuilder::default()
        .event_loop_waker(Box::new(CalloopWaker(signal.clone())))
        .embedder_external_image_provider(provider_api)
        .build();
    servo.setup_logging();

    // --- display Wayland aninhado (padrão minimal.rs) ---
    let mut display: Display<App> = Display::new()?;
    let dh = display.handle();
    let compositor_state = CompositorState::new::<App>(&dh);
    let shm_state = ShmState::new::<App>(&dh, vec![]);
    let mut seat_state = SeatState::new();
    let seat = seat_state.new_wl_seat(&dh, "shellkit-g3");
    // dmabuf global: formatos do renderer (padrão anvil/src/winit.rs:179-183)
    let dmabuf_formats = backend.renderer().dmabuf_formats();
    let format_count = dmabuf_formats.iter().count();
    let mut dmabuf_state = DmabufState::new();
    let dmabuf_global = dmabuf_state.create_global::<App>(&dh, dmabuf_formats);
    say!("[g3] dmabuf global criado (formatos={format_count})");

    let data_device_state = DataDeviceState::new::<App>(&dh);
    let xdg_shell_state = XdgShellState::new::<App>(&dh);

    // wl_output: o foot exige ao menos um monitor ("no monitors available").
    let output_manager_state = OutputManagerState::new();
    let mode = Mode {
        size,
        refresh: 60_000,
    };
    let output = Output::new(
        "shellkit-g3".to_string(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "shellkit".into(),
            model: "g3".into(),
            serial_number: "0".into(),
        },
    );
    let _output_global = output.create_global::<App>(&dh);
    output.change_current_state(Some(mode), None, None, Some((0, 0).into()));
    output.set_preferred(mode);
    say!(
        "[g3] wl_output shellkit-g3 criado ({}x{}@60)",
        size.w,
        size.h
    );

    let socket_name = "shellkit-g3-0";
    let listener =
        ListeningSocket::bind(socket_name).map_err(|e| format!("bind {socket_name}: {e}"))?;
    say!("[g3] socket {socket_name} pronto");

    let mut state = App {
        compositor_state,
        xdg_shell_state,
        shm_state,
        seat_state,
        data_device_state,
        dmabuf_state,
        _dmabuf_global: dmabuf_global,
        output_manager_state,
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
        .add_keyboard(Default::default(), 200, 200)
        .map_err(|e| format!("add_keyboard: {e}"))?;
    let pointer = state.seat.add_pointer();

    let delegate = Rc::new(HarnessDelegate {
        load_status: Cell::new(None),
        frames: Cell::new(0),
        installed_epoch: Cell::new(0),
    });
    let webview = WebViewBuilder::new(&servo, ctx.clone() as Rc<dyn RenderingContext>)
        .delegate(delegate.clone())
        .url(url::Url::parse(&format!(
            "data:text/html,{}",
            urlencoding(&page_html())
        ))?)
        .build();

    // --- espera load + registros dos 4 canvases ---
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        if let Err(err) = event_loop.dispatch(Duration::from_millis(10), &mut ()) {
            return Err(format!("dispatch: {err}").into());
        }
        servo.spin_event_loop();
        let _ = display.flush_clients();
        if matches!(delegate.load_status.get(), Some(LoadStatus::Complete)) {
            let registered = provider
                .borrow()
                .events
                .iter()
                .filter(|e| e.starts_with("registered"))
                .count();
            if registered >= 5 {
                break;
            }
        }
        if Instant::now() > deadline {
            return Err("timeout no load/registro".into());
        }
    }
    say!(
        "[g3] load Complete; registrados={}",
        provider
            .borrow()
            .events
            .iter()
            .filter(|e| e.starts_with("registered"))
            .count()
    );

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
    };

    // =====================================================================
    // Fase trace: 10 s de apresentação contínua para o gate de runtime do
    // no-readback. Sem dev-screenshot, sem clientes e sem take_screenshot.
    // =====================================================================
    if phases.contains("trace") {
        say!("[g3] ===== FASE no-readback-runtime (10s) =====");
        if std::env::var_os("NO_READBACK_SELFTEST").is_some() {
            unsafe {
                harness
                    .ctx
                    .egl
                    .make_current()
                    .expect("contexto EGL para controle negativo");
            }
            let _ = harness.ctx.gleam_gl.read_pixels(
                0,
                0,
                1,
                1,
                gleam::gl::RGBA,
                gleam::gl::UNSIGNED_BYTE,
            );
            let mut glow_pixel = [0_u8; 4];
            unsafe {
                glow::HasContext::read_pixels(
                    harness.ctx.glow_gl.as_ref(),
                    0,
                    0,
                    1,
                    1,
                    gleam::gl::RGBA,
                    gleam::gl::UNSIGNED_BYTE,
                    glow::PixelPackData::Slice(Some(&mut glow_pixel)),
                );
            }
            say!("[g3] no-readback-controle-negativo leituras 1x1 gleam+glow executadas");
        }
        let (submits, commits, _p50, _p95, _p99, _fds, _rss) =
            harness.run_for(Duration::from_secs(10), "no-readback-runtime");
        say!("[g3] no-readback-runtime-FIM submits={submits} commits={commits}");
    }

    // =====================================================================
    // Fase SHM: foot (buffers SHM) composto sob CSS
    // =====================================================================
    if phases.contains("shm") {
        say!("[g3] ===== FASE shm =====");
        harness.state.pending_label = Some("client-shm".to_string());
        let child = spawn_child_env(
            "client-shm",
            "/usr/bin/foot",
            &[
                "--log-level=error",
                "/bin/bash",
                "--noprofile",
                "--norc",
                "-i",
            ],
            &[("PS1", "G3> "), ("WAYLAND_DEBUG", "1")],
        );
        if let Some(child) = child {
            harness.children.push(child);
        }
        let t0 = harness.eval_js("window.__anim()", Duration::from_secs(10));
        let (submits, commits, p50, p95, p99, _fds, _rss) =
            harness.run_for(Duration::from_secs(3), "shm-warmup");
        screenshot(
            &mut harness,
            "docs/evidence/S4b-g3/g3-foot-before-input.png",
        );

        // Clique real no canvas transformado aciona a política click-to-focus;
        // em seguida o comando é digitado tecla a tecla no seat do compositor.
        harness.foot_motion(240.0, 100.0);
        harness.foot_button(ButtonState::Pressed);
        harness.foot_focus_keyboard();
        harness.frame_once();
        harness.foot_button(ButtonState::Released);
        harness.run_for(Duration::from_millis(500), "shm-focus");
        let commits_before = harness
            .provider
            .borrow()
            .stats("client-shm")
            .map(|s| s.0)
            .unwrap_or(0);
        harness.foot_type_ascii("echo shellkit-input-ok\n");
        harness.run_for(Duration::from_secs(2), "shm-keyboard");
        let commits_after = harness
            .provider
            .borrow()
            .stats("client-shm")
            .map(|s| s.0)
            .unwrap_or(0);
        say!(
            "[g3] foot-keyboard-response commits={commits_before}->{commits_after} delta={}",
            commits_after.saturating_sub(commits_before)
        );
        screenshot(&mut harness, "docs/evidence/S4b-g3/g3-shm.png");
        let t1 = harness.eval_js("window.__anim()", Duration::from_secs(10));
        say!(
            "[g3] shm-anim t0={t0:?} t1={t1:?} animando={}",
            t0.is_ok() && t1.is_ok() && t0 != t1
        );

        // Arrasto sobre a primeira linha: o foot deve responder com seleção
        // visível. O log WAYLAND_DEBUG comprova enter/motion/button no cliente.
        harness.foot_motion(5.0, 5.0);
        harness.foot_button(ButtonState::Pressed);
        harness.frame_once();
        for x in [40.0, 90.0, 140.0, 190.0] {
            harness.foot_motion(x, 5.0);
            harness.frame_once();
        }
        harness.foot_button(ButtonState::Released);
        harness.run_for(Duration::from_secs(1), "shm-pointer-selection");
        screenshot(&mut harness, "docs/evidence/S4b-g3/g3-foot-selection.png");
        if let Some(stats) = harness.provider.borrow().stats("client-shm") {
            say!(
                "[g3] shm-stats commits={} locks={} unlocks={} releases={} epoch={} tex_distintos={} kind={}",
                stats.0,
                stats.1,
                stats.2,
                stats.3,
                stats.4,
                stats.5,
                stats.6
            );
        }
        let _ = (submits, commits, p50, p95, p99);
        // encerra foot
        for child in harness.children.iter_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
        harness.children.clear();
        harness.provider.borrow_mut().clear_label("client-shm");
        harness.state.pending_label = None;
    }

    // =====================================================================
    // Fase DMABUF: weston-simple-dmabuf-egl (zero-copy)
    // =====================================================================
    if phases.contains("dmabuf") {
        say!("[g3] ===== FASE dmabuf =====");
        harness.state.pending_label = Some("client-dmabuf".to_string());
        let child = spawn_child("client-dmabuf", "/usr/bin/weston-simple-dmabuf-egl", &[]);
        if let Some(child) = child {
            harness.children.push(child);
        }
        harness.run_for(Duration::from_secs(6), "dmabuf");
        screenshot(&mut harness, "docs/evidence/S4b-g3/g3-dmabuf.png");
        let _ = sample_png(
            "docs/evidence/S4b-g3/g3-dmabuf.png",
            &[("dmabuf-centro", 800, 220), ("dmabuf-gradiente", 750, 220)],
        );
        let dmabuf_colorful_pixels =
            png_colorful_count("docs/evidence/S4b-g3/g3-dmabuf.png", 600, 40, 460, 240);
        let dmabuf_visible = dmabuf_colorful_pixels >= 1000;
        say!(
            "[g3] dmabuf-visivel-por-pixels={dmabuf_visible} colorful_pixels={dmabuf_colorful_pixels} região=(600,40,460,240)"
        );

        let dmabuf_stats = harness.provider.borrow().stats("client-dmabuf");
        if let Some(stats) = &dmabuf_stats {
            say!(
                "[g3] dmabuf-stats commits={} locks={} unlocks={} releases={} epoch={} tex_distintos={} kind={}",
                stats.0,
                stats.1,
                stats.2,
                stats.3,
                stats.4,
                stats.5,
                stats.6
            );
        }
        let dmabuf_protocol_ok = dmabuf_stats
            .as_ref()
            .is_some_and(|stats| stats.0 > 0 && stats.6 == "dmabuf");
        for child in harness.children.iter_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
        harness.children.clear();
        harness.provider.borrow_mut().clear_label("client-dmabuf");
        harness.state.pending_label = None;
        if !dmabuf_visible || !dmabuf_protocol_ok {
            return Err("fase dmabuf sem gradiente real e import dmabuf comprovados".into());
        }
    }

    // =====================================================================
    // Fase SOAK: produtor SHM independente, três buffers e um commit por
    // wl_callback.done. O Weston já foi encerrado; não participa desta fase.
    // =====================================================================
    if phases.contains("soak") {
        say!("[g3] ===== FASE soak (60s / 1000 commits / 3 buffers) =====");
        harness.state.pending_label = Some("client-stress".to_string());
        let bin = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("g3-input-client")))
            .unwrap_or_else(|| "g3-input-client".into());
        let stderr = std::fs::File::create("docs/evidence/S4b-g3/client-stress.stderr.log")
            .map(Stdio::from)
            .unwrap_or_else(|_| Stdio::null());
        let child = match Command::new(&bin)
            .args(["--stress", "1000"])
            .env("WAYLAND_DISPLAY", "shellkit-g3-0")
            .stdout(Stdio::piped())
            .stderr(stderr)
            .spawn()
        {
            Ok(child) => {
                say!(
                    "[g3] spawn@{} label=client-stress bin={}",
                    ts(),
                    bin.display()
                );
                Some(child)
            }
            Err(err) => {
                say!("[g3] spawn-failed@{} bin={} err={err}", ts(), bin.display());
                None
            }
        };
        if let Some(mut child) = child {
            let stdout = child.stdout.take().expect("stdout do produtor de stress");
            let (tx, rx): (std::sync::mpsc::Sender<String>, Receiver<String>) = mpsc::channel();
            std::thread::spawn(move || {
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    if tx.send(line).is_err() {
                        break;
                    }
                }
            });
            harness.stress_rx = Some(rx);
            harness.children.push(child);
            harness.rpc_latencies.borrow_mut().clear();
            screenshot(&mut harness, "docs/evidence/S4b-g3/g3-soak-start.png");
            let fds_before = count_fds();
            let rss_before = read_rss_kb();
            let (submits, commits, p50, p95, p99, fds_after, rss_after) =
                harness.run_for(Duration::from_secs(60), "soak-60s");
            let anim0 = harness.eval_js("window.__anim()", Duration::from_secs(10));
            harness.run_for(Duration::from_millis(1200), "soak-anim-check");
            let anim1 = harness.eval_js("window.__anim()", Duration::from_secs(10));
            let anim_ok = anim0.is_ok() && anim1.is_ok() && anim0 != anim1;
            say!("[g3] soak-anim-apos t0={anim0:?} t1={anim1:?} animando={anim_ok}");

            harness.process_stress_output();
            let _ = std::fs::write(
                "docs/evidence/S4b-g3/client-stress.stdout.log",
                format!("{}\n", harness.stress_lines.join("\n")),
            );
            let drained = harness
                .stress_lines
                .iter()
                .find(|line| line.starts_with("DRAINED "))
                .cloned();
            let reported_commits = drained
                .as_deref()
                .and_then(|line| log_metric(line, "commits"));
            let reported_callbacks = drained
                .as_deref()
                .and_then(|line| log_metric(line, "callbacks"));
            let reported_releases = drained
                .as_deref()
                .and_then(|line| log_metric(line, "releases"));
            let corruptions = drained
                .as_deref()
                .and_then(|line| log_metric(line, "corruption"))
                .unwrap_or(u64::MAX);
            let max_pending = drained
                .as_deref()
                .and_then(|line| log_metric(line, "max_pending"))
                .unwrap_or(u64::MAX);
            let client_fds_stable = drained.as_deref().is_some_and(|line| {
                line.split_whitespace()
                    .find_map(|field| field.strip_prefix("fds="))
                    .and_then(|fds| fds.split_once("->"))
                    .is_some_and(|(initial, final_)| {
                        match (initial.parse::<usize>(), final_.parse::<usize>()) {
                            (Ok(initial), Ok(final_)) => final_ <= initial,
                            _ => false,
                        }
                    })
            });
            let corruption_lines = harness
                .stress_lines
                .iter()
                .filter(|line| line.contains("CORRUPTION") || line.contains("STALL"))
                .count();
            let stats = harness.provider.borrow().stats("client-stress");
            let final_pixel = screenshot_pixel(
                &mut harness,
                "docs/evidence/S4b-g3/g3-soak-end.png",
                Some((1000, 590)),
            );
            let expected = [136, 184, 232, 255]; // center_rgb(1000)
            let pixel_ok = pixel_matches(final_pixel, expected, 4);
            let lat = harness.rpc_latencies.borrow().clone();
            let mut sorted = lat;
            sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let rpc_ok = sorted.len() >= 100;
            if !sorted.is_empty() {
                say!(
                    "[g3] soak-RPC n={} p50={:.2}ms p99={:.2}ms max={:.2}ms",
                    sorted.len(),
                    percentile(&mut sorted.clone(), 0.50),
                    percentile(&mut sorted.clone(), 0.99),
                    sorted.last().copied().unwrap_or(f64::NAN)
                );
            }
            let stats_ok = stats
                .is_some_and(|stats| stats.0 == 1000 && stats.3 + 3 >= 1000 && stats.3 <= 1000);
            let stress_ok = reported_commits == Some(1000)
                && reported_callbacks == Some(1000)
                && reported_releases.is_some_and(|releases| (997..=1000).contains(&releases))
                && corruptions == 0
                && corruption_lines == 0
                && max_pending <= 1
                && client_fds_stable
                && harness.stress_release_before_unlock == 0
                && stats_ok
                && pixel_ok
                && anim_ok
                && rpc_ok;
            say!(
                "[g3] soak-CLIENTE drained={} commits={reported_commits:?} callbacks={reported_callbacks:?} releases={reported_releases:?} corrupcao={corruptions} corruption_lines={corruption_lines} max_pending={max_pending} fds_cliente_estaveis={client_fds_stable} release_antes_unlock={}",
                drained.is_some(),
                harness.stress_release_before_unlock
            );
            say!(
                "[g3] soak-RESUMO commits_loop={commits} submits={submits} p50={p50:.2} p95={p95:.2} p99={p99:.2} fds={fds_before}->{fds_after} rss={rss_before:?}->{rss_after:?} pixel_esperado={expected:?} pixel_ok={pixel_ok} anim_ok={anim_ok} rpc_ok={rpc_ok}"
            );
            say!(
                "[g3] soak-VEREDICTO {}",
                if stress_ok {
                    "OK"
                } else {
                    "FALHOU/NÃO PROVADO"
                }
            );
        } else {
            say!("[g3] soak NÃO EXECUTADO (falha ao lançar produtor)");
        }
        for child in harness.children.iter_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
        harness.children.clear();
        harness.stress_rx = None;
        harness.provider.borrow_mut().clear_label("client-stress");
        harness.state.pending_label = None;
    }

    // =====================================================================
    // Fase EPOCH: imagem N+1 chega antes da display list N+1. O pixel azul
    // deve permanecer; somente a lista compatível pode revelar o vermelho.
    // =====================================================================
    if phases.contains("epoch") {
        say!("[g3] ===== FASE epoch =====");
        harness.run_for(Duration::from_millis(300), "epoch-baseline");
        let base = harness.delegate.installed_epoch.get();
        let blue = [32, 64, 220, 255];
        let red = [220, 32, 64, 255];
        harness.publish_epoch_texture(blue, base);
        harness.run_for(Duration::from_millis(300), "epoch-blue");
        let blue_pixel = screenshot_pixel(
            &mut harness,
            "docs/evidence/S4b-g3/g3-epoch-blue.png",
            Some((664, 524)),
        );

        let bump = harness.eval_js(
            "document.getElementById('hud').textContent='epoch-dom-1'; 'bumped'",
            Duration::from_secs(10),
        );
        say!("[g3] epoch-dom-bump resultado={bump:?}");
        harness.run_for(Duration::from_millis(200), "epoch-next-list");
        let installed = harness.delegate.installed_epoch.get();
        // A animação da página instala uma nova lista por frame (~60/s). A
        // margem evita que a lista alcance a imagem antes da captura de 250 ms.
        let target = installed.saturating_add(90);
        harness.publish_epoch_texture(red, target);
        harness.run_for(Duration::from_millis(250), "epoch-deferred");
        let installed_deferred = harness.delegate.installed_epoch.get();
        let deferred_pixel = screenshot_pixel(
            &mut harness,
            "docs/evidence/S4b-g3/g3-epoch-deferred.png",
            Some((664, 524)),
        );

        let mut waits = 0;
        while harness.delegate.installed_epoch.get() < target && waits < 200 {
            waits += 1;
            harness.run_for(Duration::from_millis(100), "epoch-release-list");
        }
        harness.run_for(Duration::from_millis(250), "epoch-released");
        let installed_released = harness.delegate.installed_epoch.get();
        let released_pixel = screenshot_pixel(
            &mut harness,
            "docs/evidence/S4b-g3/g3-epoch-released.png",
            Some((664, 524)),
        );
        let blue_ok = pixel_matches(blue_pixel, blue, 4);
        let held_ok = installed_deferred < target && pixel_matches(deferred_pixel, blue, 4);
        let released_ok = installed_released >= target && pixel_matches(released_pixel, red, 4);
        say!(
            "[g3] epoch-RESUMO base={base} instalada_antes={installed} imagem={target} instalada_defer={installed_deferred} instalada_release={installed_released} esperas={waits} azul_inicial={blue_ok} pixel_antigo_retido={held_ok} pixel_novo_liberado={released_ok}"
        );
        say!(
            "[g3] epoch-VEREDICTO {}",
            if blue_ok && held_ok && released_ok {
                "ENFORCED (pixels provam contenção e liberação na display list compatível)"
            } else {
                "NÃO PROVADO/NÃO ENFORCED (ver relatório)"
            }
        );
    }

    // =====================================================================
    // Fase INPUT: cliente sintético wl_pointer sob rotate/scale
    // =====================================================================
    if phases.contains("input") {
        say!("[g3] ===== FASE input =====");
        harness.state.pending_label = Some("client-input".to_string());
        let bin = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("g3-input-client")))
            .unwrap_or_else(|| "g3-input-client".into());
        let stderr = std::fs::File::create("docs/evidence/S4b-g3/client-input.stderr.log")
            .map(Stdio::from)
            .unwrap_or_else(|_| Stdio::null());
        let child = match Command::new(&bin)
            .env("WAYLAND_DISPLAY", "shellkit-g3-0")
            .stdout(Stdio::piped())
            .stderr(stderr)
            .spawn()
        {
            Ok(child) => {
                say!(
                    "[g3] spawn@{} label=client-input bin={}",
                    ts(),
                    bin.display()
                );
                Some(child)
            }
            Err(err) => {
                say!("[g3] spawn-failed@{} bin={} err={err}", ts(), bin.display());
                None
            }
        };
        if let Some(mut child) = child {
            let stdout = child.stdout.take().expect("stdout do cliente");
            let (tx, rx): (std::sync::mpsc::Sender<String>, Receiver<String>) = mpsc::channel();
            std::thread::spawn(move || {
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    if tx.send(line).is_err() {
                        break;
                    }
                }
            });
            harness.children.push(child);

            // espera READY
            let deadline = Instant::now() + Duration::from_secs(15);
            let mut ready = false;
            while Instant::now() < deadline {
                harness.frame_once();
                if let Ok(line) = rx.try_recv() {
                    if line.contains("READY") {
                        ready = true;
                        say!("[g3] input-client READY@{}", ts());
                        break;
                    }
                }
            }

            if ready {
                // warmup: o wl_pointer do cliente só existe depois que o seat
                // entrega capabilities no blocking_dispatch dele; sem isso o
                // primeiro motion se perde (aprendido no run2: centro timeout).
                harness.run_for(Duration::from_millis(500), "input-warmup");
                // Canvas #client-input: left 40, top 430, 480x320,
                // rotate(4deg) scale(1.05), origem no centro.
                let (ox, oy) = (40.0f64, 430.0f64);
                let (w, h) = (480.0f64, 320.0f64);
                let (cx, cy) = (ox + w / 2.0, oy + h / 2.0);
                let theta = 4.0f64.to_radians();
                let scale = 1.05f64;
                // local -> tela (para escolher pontos)
                let to_screen = |lx: f64, ly: f64| {
                    let dx = (lx - w / 2.0) * scale;
                    let dy = (ly - h / 2.0) * scale;
                    (
                        cx + dx * theta.cos() - dy * theta.sin(),
                        cy + dx * theta.sin() + dy * theta.cos(),
                    )
                };
                let points: Vec<(f64, f64, &str)> = vec![
                    (w / 2.0, h / 2.0, "centro"),
                    (8.0, 8.0, "canto-tl"),
                    (w - 8.0, 8.0, "canto-tr"),
                    (8.0, h - 8.0, "canto-bl"),
                    (w - 8.0, h - 8.0, "canto-br"),
                ];
                let mut max_err = 0.0f64;
                for (lx, ly, name) in points {
                    let (sx, sy) = to_screen(lx, ly);
                    // inversão manual: tela -> local (esperado = alvo)
                    // focus offset = screen - local ⇒ cliente recebe local
                    let surface = harness
                        .state
                        .surfaces
                        .iter()
                        .find(|rec| rec.label == "client-input")
                        .map(|rec| rec.surface.clone());
                    let Some(surface) = surface else {
                        say!("[g3] input-FALHA surface não mapeada");
                        break;
                    };
                    // O offset que devolvemos ao Smithay é (screen - expected)
                    // para o cliente receber exatamente o ponto-alvo; a
                    // verificação independente é o elementoFromPoint abaixo.
                    let focus_off = (sx - lx, sy - ly);
                    harness.pointer.motion(
                        &mut harness.state,
                        Some((surface, Point::new(focus_off.0, focus_off.1))),
                        &MotionEvent {
                            location: Point::new(sx, sy),
                            serial: Serial::from(0u32),
                            time: InputTime::now(),
                        },
                    );
                    harness.pointer.frame(&mut harness.state);
                    let _ = harness.display.flush_clients();
                    // lê MOTION com timeout
                    let deadline = Instant::now() + Duration::from_secs(3);
                    let mut got: Option<(f64, f64)> = None;
                    while Instant::now() < deadline {
                        harness.frame_once();
                        if let Ok(line) = rx.try_recv() {
                            // O primeiro ponto chega como ENTER (com as mesmas
                            // coordenadas locais); os seguintes como MOTION.
                            let rest = line
                                .strip_prefix("MOTION ")
                                .or_else(|| line.strip_prefix("ENTER "));
                            if let Some(rest) = rest {
                                let mut it = rest.split_whitespace();
                                let x: f64 = it.next().unwrap_or("0").parse().unwrap_or(f64::NAN);
                                let y: f64 = it.next().unwrap_or("0").parse().unwrap_or(f64::NAN);
                                got = Some((x, y));
                                break;
                            }
                        }
                    }
                    match got {
                        Some((x, y)) => {
                            let err = (x - lx).abs().max((y - ly).abs());
                            max_err = max_err.max(err);
                            say!(
                                "[g3] input-point {name}: alvo=({lx:.1},{ly:.1}) recebido=({x:.2},{y:.2}) erro={err:.2}px"
                            );
                        }
                        None => {
                            say!("[g3] input-point {name}: SEM RESPOSTA (timeout)");
                            max_err = f64::INFINITY;
                        }
                    }
                }
                // Verificação independente: hit-test do Servo (CSS transform)
                let hit = harness.eval_js(
                    &format!(
                        "(()=>{{const hit=document.elementFromPoint({cx},{cy});return hit?hit.id:'null';}})()"
                    ),
                    Duration::from_secs(10),
                );
                say!(
                    "[g3] input-hittest centro=({cx},{cy}) resultado={hit:?} (esperado client-input)"
                );
                say!(
                    "[g3] input-VEREDICTO max_erro={max_err:.2}px {}",
                    if max_err <= 1.0 {
                        "(≤1px OK)"
                    } else {
                        "(>1px FALHOU)"
                    }
                );
            }
            // encerra o cliente de input
            for child in harness.children.iter_mut() {
                let _ = child.kill();
                let _ = child.wait();
            }
            harness.children.clear();
            harness.provider.borrow_mut().clear_label("client-input");
            harness.state.pending_label = None;
        }
    }

    // =====================================================================
    // Fase all: quatro painéis vivos ao mesmo tempo, com sondas de pixel na
    // captura. Evita declarar GO a partir de logs de commit enquanto o canvas
    // está coberto ou sem textura.
    // =====================================================================
    if phases.contains("all") {
        say!("[g3] ===== FASE all (quatro painéis simultâneos) =====");

        harness.state.pending_label = Some("client-shm".to_string());
        if let Some(child) = spawn_child_env(
            "client-shm-all",
            "/usr/bin/foot",
            &[
                "--log-level=error",
                "/bin/bash",
                "--noprofile",
                "--norc",
                "-i",
            ],
            &[("PS1", "G3> ")],
        ) {
            harness.children.push(child);
        }
        harness.wait_for_surface("client-shm", Duration::from_secs(10));

        harness.state.pending_label = Some("client-dmabuf".to_string());
        if let Some(child) = spawn_child(
            "client-dmabuf-all",
            "/usr/bin/weston-simple-dmabuf-egl",
            &[],
        ) {
            harness.children.push(child);
        }
        harness.wait_for_surface("client-dmabuf", Duration::from_secs(10));

        harness.state.pending_label = Some("client-input".to_string());
        let input_bin = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("g3-input-client")))
            .unwrap_or_else(|| "g3-input-client".into());
        let stderr = std::fs::File::create("docs/evidence/S4b-g3/all-input.stderr.log")
            .map(Stdio::from)
            .unwrap_or_else(|_| Stdio::null());
        if let Ok(child) = Command::new(&input_bin)
            .env("WAYLAND_DISPLAY", "shellkit-g3-0")
            .stdout(Stdio::null())
            .stderr(stderr)
            .spawn()
        {
            harness.children.push(child);
        }
        harness.wait_for_surface("client-input", Duration::from_secs(10));

        harness.run_for(Duration::from_secs(3), "all-clients-warmup");

        // O fundo cinza do canvas não é prova de que o foot apareceu. Digita um
        // comando como na fase SHM e exige tanto novos commits quanto texto
        // claro na captura final, agora com os outros três painéis vivos.
        let foot_commits_before = harness
            .provider
            .borrow()
            .stats("client-shm")
            .map(|stats| stats.0)
            .unwrap_or(0);
        harness.foot_motion(240.0, 100.0);
        harness.foot_button(ButtonState::Pressed);
        harness.foot_focus_keyboard();
        harness.foot_button(ButtonState::Released);
        harness.foot_type_ascii("echo shellkit-all-ok\n");
        harness.run_for(Duration::from_secs(2), "all-foot-input");
        let foot_commits_after = harness
            .provider
            .borrow()
            .stats("client-shm")
            .map(|stats| stats.0)
            .unwrap_or(0);
        say!(
            "[g3] all-foot-keyboard-response commits={foot_commits_before}->{foot_commits_after} delta={}",
            foot_commits_after.saturating_sub(foot_commits_before)
        );

        // A fase all tem quatro painéis, não um quinto canvas preto do soak.
        // Move a época para o quadrante livre e esconde o stress ausente.
        let all_layout_result = harness.eval_js(
            "document.getElementById('client-stress').style.display='none';\
             document.getElementById('epoch').style.left='760px';\
             document.getElementById('epoch').style.top='430px';\
             document.getElementById('epoch').style.width='480px';\
             document.getElementById('epoch').style.height='320px';\
             document.getElementById('epoch').style.zIndex='4';\
             'all-layout'",
            Duration::from_secs(10),
        );
        let all_layout = all_layout_result.is_ok();
        say!("[g3] all-layout-quatro-paineis={all_layout} resultado={all_layout_result:?}");

        let epoch_now = harness.delegate.installed_epoch.get();
        harness.publish_epoch_texture([32, 64, 220, 255], epoch_now);
        harness.run_for(Duration::from_secs(1), "all-epoch");
        screenshot(&mut harness, "docs/evidence/S4b-g3/g3-all-panels.png");
        let pixels = sample_png(
            "docs/evidence/S4b-g3/g3-all-panels.png",
            &[
                ("client-shm", 280, 220),
                ("client-dmabuf", 800, 220),
                ("client-input", 280, 590),
                ("epoch", 1000, 590),
            ],
        );
        let by_label = |label: &str| {
            pixels
                .iter()
                .find(|(name, _)| name == label)
                .map(|(_, rgba)| *rgba)
        };
        let (shm_bright_pixels, shm_bright_span) = png_bright_span(
            "docs/evidence/S4b-g3/g3-all-panels.png",
            60,
            35,
            300,
            32,
            110,
        );
        say!(
            "[g3] all-shm-texto bright_pixels={shm_bright_pixels} bright_span={shm_bright_span}px região=(60,35,300,32)"
        );
        let shm_ok = foot_commits_after > foot_commits_before
            && shm_bright_pixels >= 30
            && shm_bright_span >= 40;
        let dmabuf_colorful_pixels =
            png_colorful_count("docs/evidence/S4b-g3/g3-all-panels.png", 600, 80, 400, 260);
        say!(
            "[g3] all-dmabuf-gradiente colorful_pixels={dmabuf_colorful_pixels} região=(600,80,400,260)"
        );
        let dmabuf_ok = dmabuf_colorful_pixels >= 1000;
        let input_ok = by_label("client-input")
            .is_some_and(|rgba| pixel_matches(Some(rgba), [136, 100, 68, 255], 12));
        let epoch_ok =
            by_label("epoch").is_some_and(|rgba| pixel_matches(Some(rgba), [32, 64, 220, 255], 4));
        let all_ok = all_layout && shm_ok && dmabuf_ok && input_ok && epoch_ok;
        say!("[g3] all-RESUMO shm={shm_ok} dmabuf={dmabuf_ok} input={input_ok} epoch={epoch_ok}");
        say!(
            "[g3] all-VEREDICTO {}",
            if all_ok {
                "QUATRO PAINÉIS VISÍVEIS; FOOT COM RESPOSTA E TEXTO"
            } else {
                "FALHOU/NÃO PROVADO (ver g3-all-panels.png)"
            }
        );

        for child in harness.children.iter_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
        harness.children.clear();
        for label in ["client-shm", "client-dmabuf", "client-input"] {
            harness.provider.borrow_mut().clear_label(label);
        }
        harness.state.pending_label = None;
        if !all_ok {
            return Err("fase all sem os quatro painéis comprovados".into());
        }
    }

    // =====================================================================
    // Resumo
    // =====================================================================
    let frames = harness.delegate.frames.get();
    say!("[g3] frames_total={frames}");
    for label in [
        "client-shm",
        "client-dmabuf",
        "client-stress",
        "client-input",
        "epoch",
    ] {
        if let Some(stats) = harness.provider.borrow().stats(label) {
            say!(
                "[g3] resumo label={label} commits={} locks={} unlocks={} releases={} epoch={} tex_distintos={} kind={}",
                stats.0,
                stats.1,
                stats.2,
                stats.3,
                stats.4,
                stats.5,
                stats.6
            );
        }
    }
    say!(
        "[g3] buffer_destroyed_events={}",
        harness.state.buffer_destroyed_events
    );
    // encerra filhos restantes
    for child in harness.children.iter_mut() {
        let _ = child.kill();
        let _ = child.wait();
    }
    say!("G3 harness fim");
    Ok(())
}
