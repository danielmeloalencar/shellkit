/*!
shellkitd — binário do shellkit (SPEC 4.2). P1: modo `nested` (winit).

Esqueleto andante: um WebView único (T2, ADR-0003) cobre a saída aninhada;
clientes Wayland reais entram como texturas na cena web (rota A, ADR-0001) via
`shellkit-compositor` + `ExternalImageProvider`. O hit-test é a geometria
lógica autoritativa do Rust (`input_router` do S6, reusado intacto); a política
(foco, geometria, stacking) chega da web por RPC tipado.

Emergência fixa no Rust: Ctrl+Shift+Q encerra; Ctrl+Shift+E recria o WebView
(decisão humana 2026-12-08) e reidrata pelo handshake (clientes sobrevivem);
Ctrl+Shift+U alterna a UI de emergência embutida. Ctrl+Alt+F1..F7 troca VT
somente no modo session; no nested não tem efeito (decisão humana 2026-12-08).

Uso: shellkitd [nested|session|trace] [--desktop <dist>]. O dist precisa conter
index.html; sem --desktop, somente o welcome embutido é servido. O modo session
usa libseat/libinput + DRM/KMS e compartilha o mesmo loop do nested.

Modos:
  nested (padrão)  — sessão aninhada; SHELLKIT_SECONDS=N encerra após N s
                     (prova scriptada); sem a variável, roda até fechar a janela.
  session          — TTY real com libseat/DRM; Ctrl+Shift+Q encerra.
  trace            — 10 s de apresentação para o gate no-readback runtime
                     (binário SEM dev-screenshot); NO_READBACK_SELFTEST=1 faz o
                     controle negativo (uma leitura 1x1 por loader gleam/glow).

Variáveis: SHELLKIT_SOCKET (default shellkit-0), SHELLKIT_SPAWN (comandos
separados por `;` para spawnar com WAYLAND_DISPLAY do socket — gancho de prova;
o launch de produto é apps.launch, passo 7 do P1).

Restrições: sem hole-punch; sem readback no caminho de apresentação (capturas
só sob dev-screenshot); sem novos patches no Servo (ADR-0013).
*/

mod apps;
mod capture;
mod cursor;
mod metrics;
mod session;
mod windows;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use apps::AppCatalog;
use dpi::PhysicalSize;
use euclid::Point2D;
use servo::protocol_handler::ProtocolRegistry;
use servo::{
    CSSPixel, Code, ConsoleLogLevel, Cursor, EmbedderExternalImageProvider, EventLoopWaker,
    InputEvent as ServoInputEvent, JSValue, Key, KeyState as ServoKeyState,
    KeyboardEvent as ServoKeyboardEvent, LoadStatus, Location, Modifiers, MouseButton,
    MouseButtonAction, MouseButtonEvent, MouseMoveEvent, NavigationRequest, RenderingContext,
    SerializableImageData, Servo, ServoBuilder, WebView, WebViewBuilder, WebViewDelegate,
    WebViewPoint,
};
use shellkit_compositor::{Compositor, Event as CompEvent};
use shellkit_protocol::RpcErr;
use shellkit_web::external_images::ExternalImageProvider;
use shellkit_web::input_router::{
    GlobalAction, InputRouter, KeyModifiers, KeyboardRoute, LogicalRect, OutputPoint, PointerRoute,
    SurfacePlacement,
};
use shellkit_web::render::{EglRenderingContext, WinitFrameClock};
use shellkit_web::shell_protocol::{escape_js_line_separators, ShellProtocolHandler, ShellState};
use smithay::backend::egl::EGLDevice;
use smithay::backend::input::{
    AbsolutePositionEvent, ButtonState, InputEvent, InputTime, KeyState, KeyboardKeyEvent, Keycode,
    PointerButtonEvent,
};
use smithay::backend::renderer::gles::{GlesRenderer, GlesTexture};
use smithay::backend::renderer::{Frame, ImportDma, Renderer};
use smithay::backend::winit::{self, WinitEvent};
use smithay::input::keyboard::FilterResult;
use smithay::input::pointer::{ButtonEvent, MotionEvent};
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::Resource;
use smithay::utils::{Physical, Rectangle, Serial, Size, Transform};
use smithay::wayland::dmabuf::{DmabufFeedback, DmabufFeedbackBuilder};
use windows::WindowModel;

#[macro_export]
macro_rules! log {
    ($($arg:tt)*) => {{
        println!($($arg)*);
        let _ = std::io::Write::flush(&mut std::io::stdout());
    }};
}

static START: OnceLock<Instant> = OnceLock::new();

// O FBO do Servo tem origem GL inferior-esquerda; a página e o input usam
// origem superior-esquerda. A correção pertence só à amostragem da textura.
const SERVO_TEXTURE_TRANSFORM: Transform = Transform::Flipped180;
// O target winit já apresenta a textura compartilhada na orientação upright;
// ao contrário do DRM, aplicar Flipped180 aqui inverte a janela uma segunda vez.
const NESTED_SERVO_TEXTURE_TRANSFORM: Transform = Transform::Normal;
// ID de ponteiro que o Servo atribui ao mouse (`PointerId::Mouse as i32 == 0`;
// `pointerevent.rs:35-38` — `NonPointerDevice = -1, Mouse`). Enviar outro ID no
// handoff faz `setPointerCapture` retornar Ok() sem capturar (`element.rs:4697`),
// e o arraste perde o ponteiro quando ele sai do frame.
const SERVO_MOUSE_POINTER_ID: i32 = 0;

fn ts() -> u128 {
    START.get().map(|t| t.elapsed().as_millis()).unwrap_or(0)
}

fn current_time_ns() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64
}

fn configure_stats_json(stats: shellkit_compositor::ConfigureStats) -> serde_json::Value {
    serde_json::json!({
        "sent": stats.sent, "acked": stats.acked, "coalesced": stats.coalesced,
        "timeouts": stats.timeouts, "maxInFlight": stats.max_in_flight,
        "inFlight": stats.in_flight,
    })
}

fn percentile(mut values: Vec<f64>, percentile: f64) -> f64 {
    if values.is_empty() {
        return f64::NAN;
    }
    values.sort_by(f64::total_cmp);
    let rank = ((values.len() as f64) * percentile).ceil() as usize;
    values[rank.saturating_sub(1).min(values.len() - 1)]
}

/// Feedback dmabuf padrão (zwp_linux_dmabuf v4): `main_device` = render node
/// onde os clientes devem alocar. Sem feedback (v3), o Mesa do cliente não tem
/// de onde tirar o device — "Without `wl_drm`, Mesa has no other source and
/// never allocates against a v3 global" (domicile main.rs:586-588) — e cai
/// para llvmpipe + SHM.
///
/// Device, em ordem: o render node do DRM da sessão (determinístico, derivado
/// do node card por sysfs; não depende de consulta EGL — a EGL da NVIDIA não
/// expõe `EGL_EXT_device_enumeration`, domicile dmabuf_import.rs:61-77) ou, no
/// nested, o device EGL do renderer (receita anvil winit.rs:148-158).
/// API-LEDGER "Smithay — dmabuf" (2026-12-11).
fn dmabuf_default_feedback(
    renderer: &GlesRenderer,
    drm_render_node: Option<&Path>,
) -> Option<DmabufFeedback> {
    let device = drm_render_node
        .and_then(drm_render_node_dev)
        .or_else(|| egl_render_device(renderer));
    let Some(device) = device else {
        log!(
            "[p1] dmabuf: nenhum device para o feedback — global v3; clientes Mesa renderizam por software"
        );
        return None;
    };
    match DmabufFeedbackBuilder::new(device, renderer.dmabuf_formats()).build() {
        Ok(feedback) => {
            log!(
                "[p1] dmabuf global v4 device={device} formats={}",
                renderer.dmabuf_formats().iter().count()
            );
            Some(feedback)
        }
        Err(err) => {
            log!("[p1] dmabuf feedback v4 indisponível: {err} (global em v3)");
            None
        }
    }
}

/// `dev_t` do render node do DRM da sessão (padrão `device_number` da
/// domicile, dmabuf_import.rs:217-225).
fn drm_render_node_dev(path: &Path) -> Option<u64> {
    match std::fs::metadata(path) {
        Ok(meta) => Some(meta.rdev()),
        Err(err) => {
            log!("[p1] sem stat do render node {path:?}: {err}");
            None
        }
    }
}

/// `dev_t` do render node do EGL do renderer (caminho winit/anvil).
fn egl_render_device(renderer: &GlesRenderer) -> Option<u64> {
    let Ok(device) = EGLDevice::device_for_display(renderer.egl_context().display()) else {
        log!("[p1] EGL não expõe device (NVIDIA: EGL_EXT_device_query ausente) — v3");
        return None;
    };
    match device.try_get_render_node() {
        Ok(Some(node)) => Some(node.dev_id()),
        Ok(None) => {
            log!("[p1] EGL não expõe render node (anvil: \"dmabuf will use v3\")");
            None
        }
        Err(err) => {
            log!("[p1] try_get_render_node falhou: {err}");
            None
        }
    }
}

// ---------------------------------------------------------------------------
// Comandos da web (fila thread-safe; aplicados na thread principal)
// ---------------------------------------------------------------------------

#[derive(Debug)]
enum WebCommand {
    Focus(Option<String>),
    Geometry(String, LogicalRect),
    TitlebarHeight(String, f64),
    Close(String),
    Raise(String),
    Minimize(String, bool),
    Maximize(String, bool),
    Placement(SurfacePlacement),
    Restart,
    RetainChild {
        app_id: String,
        child: Child,
    },
    /// M5 passo 7: a web copiou texto — o compositor vira fonte da seleção.
    ClipboardCopy {
        text: String,
    },
    /// M5 passo 7: a web pediu para limpar a seleção.
    ClipboardClear,
    /// ADR-0022: a web pediu um arraste do desktop para apps (só texto).
    ServerDrag {
        text: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InteractiveKind {
    Move,
    Resize,
}

#[derive(Debug)]
struct InteractiveGrab {
    id: String,
    kind: InteractiveKind,
    pointer_offset_x: f64,
    pointer_offset_y: f64,
}

// ---------------------------------------------------------------------------
// Delegate do WebView
// ---------------------------------------------------------------------------

struct ShellDelegate {
    load_status: Cell<Option<LoadStatus>>,
    installed_epoch: Cell<u32>,
    installed_epoch_count: Cell<u64>,
    cursor: Cell<Cursor>,
    crashed: Cell<bool>,
    navigation_denied: Cell<u64>,
}

impl WebViewDelegate for ShellDelegate {
    fn notify_display_list_installed(&self, _webview: WebView, epoch: u32) {
        self.installed_epoch.set(epoch);
        self.installed_epoch_count
            .set(self.installed_epoch_count.get() + 1);
    }

    fn notify_new_frame_ready(&self, webview: WebView) {
        webview.paint();
    }

    fn notify_load_status_changed(&self, _webview: WebView, status: LoadStatus) {
        log!("[p1] load_status@{} {status:?}", ts());
        self.load_status.set(Some(status));
    }

    fn notify_crashed(&self, _webview: WebView, reason: String, _backtrace: Option<String>) {
        log!("[p1] notify_crashed: {reason} — reinício do shell no próximo frame");
        self.crashed.set(true);
    }

    fn notify_cursor_changed(&self, _webview: WebView, cursor: Cursor) {
        self.cursor.set(cursor);
    }

    fn show_console_message(&self, _webview: WebView, level: ConsoleLogLevel, message: String) {
        log!("[p1 console {level:?}] {message}");
    }

    /// O WebView privilegiado nunca navega para fora do esquema shell://.
    fn request_navigation(&self, _webview: WebView, request: NavigationRequest) {
        if request.url.scheme() == "shell" {
            request.allow();
        } else {
            self.navigation_denied
                .set(self.navigation_denied.get().saturating_add(1));
            log!("[p1] navegação negada scheme={}://", request.url.scheme());
            request.deny();
        }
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
            log!("[p1] FALHA: calloop dispatch: {err}");
            std::process::exit(1);
        }
        servo.spin_event_loop();
    }
}

/// Mantém libseat/calloop vivos sem acordar o Servo em uma VT inativa.
fn pump_session_events(event_loop: &mut calloop::EventLoop<'_, ()>, timeout: Duration) {
    if let Err(err) = event_loop.dispatch(timeout, &mut ()) {
        log!("[p1] FALHA: calloop dispatch na sessão pausada: {err}");
        std::process::exit(1);
    }
}

// ---------------------------------------------------------------------------
// Entrada do host (portada do S6 run13/run14: keycode −8, press/release
// separados, click-to-focus, repetição por software na web)
// ---------------------------------------------------------------------------

#[derive(Debug)]
enum HostInput {
    Key { code: u32, state: KeyState },
    Motion { x: f64, y: f64 },
    Button { code: u32, state: ButtonState },
}

#[derive(Debug, Clone)]
enum PressedTarget {
    Client(String),
    WebView,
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
        return Key::Character(c.to_string());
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

// ---------------------------------------------------------------------------
// Shell
// ---------------------------------------------------------------------------

enum OutputBackend {
    Nested(winit::WinitGraphicsBackend<GlesRenderer>),
    Drm(session::DrmBackend),
}

impl OutputBackend {
    fn renderer(&mut self) -> &mut GlesRenderer {
        match self {
            Self::Nested(backend) => backend.renderer(),
            Self::Drm(backend) => backend.renderer(),
        }
    }

    fn window_size(&self) -> Size<i32, Physical> {
        match self {
            Self::Nested(backend) => backend.window_size(),
            Self::Drm(backend) => backend.size(),
        }
    }

    fn output_id_at(&self, x: f64, y: f64) -> u32 {
        match self {
            Self::Nested(_) => 0,
            Self::Drm(backend) => backend.output_id_at(x, y),
        }
    }

    /// Retângulos físicos das saídas ativas (extend horizontal na session;
    /// saída única no nested). Alimenta o maximize por monitor do modelo.
    fn output_rects(&self) -> Vec<(i32, i32, i32, i32)> {
        match self {
            Self::Nested(backend) => {
                let size = backend.window_size();
                vec![(0, 0, size.w, size.h)]
            }
            Self::Drm(backend) => backend.output_rects(),
        }
    }

    /// Caminho do render node DRM (session) para o anúncio dmabuf v4.
    fn drm_render_node(&self) -> Option<PathBuf> {
        match self {
            Self::Nested(_) => None,
            Self::Drm(backend) => Some(backend.render_node_path().to_path_buf()),
        }
    }

    fn change_vt(&mut self, vt: u8) {
        match self {
            Self::Drm(backend) => {
                if let Err(err) = backend.change_vt(vt) {
                    log!("[m4] troca de VT falhou: {err}");
                }
            }
            Self::Nested(_) => log!("[m4] VT {vt}: indisponível no nested"),
        }
    }
}

struct Shell {
    backend: OutputBackend,
    winit_evt: Option<winit::WinitEventLoop>,
    event_loop: calloop::EventLoop<'static, ()>,
    servo: Servo,
    webview: WebView,
    delegate: Rc<ShellDelegate>,
    provider: Rc<RefCell<ExternalImageProvider>>,
    frame_clock: Rc<WinitFrameClock>,
    ctx: Rc<EglRenderingContext>,
    compositor: Compositor,
    smithay_tex: Option<GlesTexture>,
    router: InputRouter,
    model: WindowModel,
    catalog: Arc<AppCatalog>,
    surface_to_id: HashMap<String, WlSurface>,
    commands: Arc<Mutex<Vec<WebCommand>>>,
    shell_state: Arc<ShellState>,
    url: url::Url,
    host_inputs: Vec<HostInput>,
    modifiers: KeyModifiers,
    pressed_keys: HashMap<u32, PressedTarget>,
    /// Botões físicos ainda pressionados (domicile `pointer.held_buttons`):
    /// o Smithay 0.7.0 só expõe `current_pressed` dentro do grab.
    pressed_buttons: BTreeSet<u32>,
    repeat_key: Option<(u32, KeyModifiers)>,
    repeat_next: Instant,
    last_pointer: Option<OutputPoint>,
    pending_pointer: Option<OutputPoint>,
    /// Último alvo do ponteiro: cliente (seta padrão) ou web (cursor da página).
    pointer_over_client: bool,
    interactive_grab: Option<InteractiveGrab>,
    // Somente a prova A/B liga o comportamento legado de configurar x/y.
    legacy_move_configure: bool,
    input_serial: u32,
    frames_presented: u64,
    last_submit: Option<Instant>,
    metrics: Arc<metrics::MetricsCollector>,
    last_input_ns: Option<u64>,
    last_commit_ns: Option<u64>,
    published_this_frame: Vec<(String, u64)>,
    /// Serviços de sistema lidos numa thread própria (M5 passo 3): o loop
    /// principal só drena o canal e publica quando o snapshot muda.
    services: shellkit_services::Snapshot,
    service_rx: Receiver<shellkit_services::ServiceUpdate>,
    /// T4: pedidos de captura do backend Screenshot (thread de serviços);
    /// cada um vira uma thread de captura própria (`capture::spawn_capture`).
    capture_rx: Receiver<shellkit_services::CaptureRequest>,
    /// M5 passo 7: clipboard do shell (conteúdo próprio + MIME types vistos).
    clipboard_content: Option<String>,
    clipboard_mimetypes: Vec<String>,
    pending_events: Vec<shellkit_protocol::ShellEvent>,
    state_dirty: bool,
    emergency_visible: bool,
    restart_count: u64,
    quit: bool,
    children: Vec<Child>,
}

impl Shell {
    /// Snapshot raiz na forma do contrato (`shellkit_protocol::domain`,
    /// SDK-DX v2 §3). Domínios sem backend no P1 ficam `None` ⇒ a web vê
    /// `status: 'unavailable'` / `supported: false` (SPEC 7.3).
    fn root_snapshot(&self) -> serde_json::Value {
        let mut snapshot = shellkit_protocol::domain::ShellSnapshot {
            windows: self.model.windows_map(),
            apps: self.catalog.snapshot(),
            session: shellkit_protocol::domain::SessionSnapshot {
                state: "active".to_string(),
                user: None,
            },
            workspaces: None,
            outputs: None,
            brightness: None,
            night_light: None,
            theme: None,
            wallpaper: None,
            connectivity: None,
            wifi: None,
            ethernet: None,
            bluetooth: None,
            audio: None,
            power: None,
            notifications: None,
            tray: None,
            clipboard: Some(shellkit_protocol::domain::ClipboardState {
                mimetypes: self.clipboard_mimetypes.clone(),
                content: self.clipboard_content.clone(),
            }),
            idle: None,
            input: None,
            shortcuts: None,
        };
        // M5 passo 3: domínios observados pelo S5 entram no contrato. O bridge
        // é puro (sem D-Bus/GPU) e só preenche o que foi lido de verdade.
        shellkit_state::bridge(&self.services, &mut snapshot);
        serde_json::to_value(snapshot).expect("snapshot serializável")
    }

    /// Drena leituras prontas da thread de serviços. Cada domínio é publicado
    /// por `state.set` no ato da chegada; nenhum `state.replace` é disparado
    /// aqui (ele continua sendo o caminho do boot).
    fn drain_services(&mut self) {
        while let Ok(update) = self.service_rx.try_recv() {
            publish_service_update(&self.shell_state, &mut self.services, update);
        }
    }

    fn mark_dirty(&mut self) {
        self.state_dirty = true;
    }

    /// Sincroniza o hit-test com o modelo (geometria lógica autoritativa).
    fn sync_router(&mut self) {
        self.router.set_windows(self.model.logical_windows());
    }

    fn client_surface(&self, id: &str) -> Option<WlSurface> {
        self.surface_to_id.get(id).cloned()
    }

    fn next_input_serial(&mut self) -> Serial {
        let serial = Serial::from(self.input_serial);
        self.input_serial = self.input_serial.wrapping_add(1);
        serial
    }

    /// Foco (política da web / click-to-focus): modelo + roteador + mecanismo.
    fn focus_target(&mut self, id: Option<&str>) {
        if let Some(id) = id {
            if self.client_surface(id).is_none() {
                log!("[p1] focus falhou: janela desconhecida {id}");
                return;
            }
            if let Err(err) = self.router.focus_client(id) {
                log!("[p1] focus falhou: {err}");
                return;
            }
        } else {
            self.router.focus_webview();
        }
        self.model.focus(id);
        let surface = id.and_then(|id| self.client_surface(id));
        self.webview.set_focused(surface.is_none());
        let serial = self.next_input_serial();
        self.compositor
            .keyboard
            .set_focus(&mut self.compositor.state, surface, serial);
        self.compositor.flush();
        self.mark_dirty();
    }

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
                    log!("[p1] windows.focus id={id:?}");
                    self.focus_target(id.as_deref());
                }
                WebCommand::Geometry(id, rect) => {
                    // O Rust já moveu a janela em cada motion do grab; aceitar
                    // um RPC atrasado da web regrediria a geometria.
                    if self
                        .interactive_grab
                        .as_ref()
                        .is_some_and(|grab| grab.id == id && grab.kind == InteractiveKind::Move)
                    {
                        continue;
                    }
                    let previous = self.model.get(&id).map(|w| (w.rect, w.maximized));
                    if self.model.set_geometry(&id, rect) {
                        let _ = self.router.set_geometry(&id, rect);
                        let size_changed = previous.is_some_and(|(old, _)| {
                            old.width != rect.width || old.height != rect.height
                        });
                        let left_maximized = previous.is_some_and(|(_, maximized)| maximized);
                        // Posição não faz parte do xdg_toplevel.configure. Só
                        // tamanho/estado atravessam o pacing de ack; move puro
                        // não perturba o cliente nem o seu ciclo de buffers.
                        // A exceção existe apenas para medir o controle A/B.
                        let should_configure =
                            size_changed || left_maximized || self.legacy_move_configure;
                        if should_configure {
                            if let Some(surface) = self.client_surface(&id) {
                                let w = self.model.get(&id).expect("janela existe");
                                self.compositor.configure_toplevel(
                                    &surface,
                                    Some((rect.width as i32, rect.height as i32)),
                                    w.focused,
                                    w.minimized,
                                    w.maximized,
                                );
                            }
                        }
                        self.sync_router();
                        self.mark_dirty();
                        log!(
                            "[p1] windows.setGeometry id={id} rect=({},{},{},{}) configure={}",
                            rect.x,
                            rect.y,
                            rect.width,
                            rect.height,
                            if should_configure {
                                "paced"
                            } else {
                                "move-only:none"
                            }
                        );
                    }
                }
                WebCommand::TitlebarHeight(id, height) => {
                    match self.router.set_titlebar_height(&id, height) {
                        Ok(()) => log!("[p1] windows.setTitlebarHeight id={id} height={height}"),
                        Err(err) => {
                            log!("[p1] windows.setTitlebarHeight-rejeitado id={id} err={err}")
                        }
                    }
                }
                WebCommand::Close(id) => {
                    if let Some(surface) = self.client_surface(&id) {
                        let sent = self.compositor.close_toplevel(&surface);
                        log!("[p1] windows.close id={id} send_close={sent}");
                    }
                }
                WebCommand::Raise(id) => {
                    if self.model.raise(&id) {
                        self.sync_router();
                        self.mark_dirty();
                        log!("[p1] windows.raise id={id}");
                    }
                }
                WebCommand::Minimize(id, value) => {
                    if self.model.set_minimized(&id, value) {
                        if let Some(surface) = self.client_surface(&id) {
                            let w = self.model.get(&id).expect("janela existe");
                            self.compositor.configure_toplevel(
                                &surface,
                                Some((w.rect.width as i32, w.rect.height as i32)),
                                w.focused,
                                value,
                                w.maximized,
                            );
                        }
                        if value && self.router.focused_client() == Some(id.as_str()) {
                            self.focus_target(None);
                        }
                        self.sync_router();
                        self.mark_dirty();
                        log!("[p1] windows.minimize id={id} value={value}");
                    }
                }
                WebCommand::Maximize(id, value) => {
                    if self.model.set_maximized(&id, value) {
                        if let Some(surface) = self.client_surface(&id) {
                            let w = self.model.get(&id).expect("janela existe");
                            self.compositor.configure_toplevel(
                                &surface,
                                Some((w.rect.width as i32, w.rect.height as i32)),
                                w.focused,
                                w.minimized,
                                value,
                            );
                        }
                        self.sync_router();
                        self.mark_dirty();
                        log!("[p1] windows.maximize id={id} value={value}");
                    }
                }
                WebCommand::Placement(placement) => {
                    let accepted = self.router.surface_placements(placement.clone());
                    log!(
                        "[p1] surface_placements id={} visualOnly={} frame={} accepted={accepted:?}",
                        placement.window_id,
                        placement.visual_only,
                        placement.frame_id
                    );
                }
                WebCommand::Restart => self.restart_shell(),
                WebCommand::RetainChild { app_id, child } => {
                    log!("[p1] apps.launch retido id={app_id} pid={}", child.id());
                    self.children.push(child);
                }
                WebCommand::ClipboardCopy { text } => {
                    log!(
                        "[m5] clipboard.copy aplicado bytes={} (conteúdo não logado)",
                        text.len()
                    );
                    self.compositor.set_clipboard(text.clone());
                    self.clipboard_content = Some(text);
                    self.mark_dirty();
                }
                WebCommand::ClipboardClear => {
                    self.compositor.clear_clipboard();
                    self.clipboard_content = None;
                    self.clipboard_mimetypes = Vec::new();
                    self.mark_dirty();
                }
                WebCommand::ServerDrag { text } => {
                    // Gatilho físico honesto (ADR-0022): o arraste só instala
                    // com o botão esquerdo fisicamente pressionado; o ponto de
                    // partida é a posição atual do ponteiro.
                    if !self.pressed_buttons.contains(&0x110) {
                        log!("[m5] dnd.startDrag rejeitado: botão esquerdo não pressionado");
                    } else {
                        match self.last_pointer {
                            Some(point) => {
                                let started = self.compositor.start_server_drag(
                                    text.clone(),
                                    smithay::utils::Point::new(point.x, point.y),
                                );
                                log!(
                                    "[m5] dnd.startDrag aplicado bytes={} started={}",
                                    text.len(),
                                    started
                                );
                            }
                            None => log!("[m5] dnd.startDrag rejeitado: sem ponteiro"),
                        }
                    }
                }
            }
        }
    }

    fn handle_host_input(&mut self, input: HostInput) {
        // Timestamp de entrada observada pelo loop; no DRM a amostra só é
        // fechada no page flip físico que carrega esse input.
        self.last_input_ns = Some(current_time_ns());
        match input {
            HostInput::Key { code, state } => {
                let press = state == KeyState::Pressed;
                match code {
                    29 | 97 => self.modifiers.ctrl = press,
                    56 | 100 => self.modifiers.alt = press,
                    42 | 54 => self.modifiers.shift = press,
                    125 | 126 => self.modifiers.logo = press,
                    _ => {}
                }
                if press {
                    self.host_key_press(code);
                } else {
                    self.host_key_release(code);
                }
            }
            HostInput::Motion { x, y } => {
                let output = OutputPoint::new(x, y);
                self.last_pointer = Some(output);
                // Mesma amostra de ponteiro que move a janela: publicada no
                // WebView antes do pump, para cursor e janela compartilharem
                // a apresentação.
                self.pending_pointer = Some(output);
                // Durante um move interativo o Rust é autoritativo (ADR-0016):
                // cada motion do host já move a geometria, sem esperar o RPC
                // `windows.setGeometry` da web (que chega ~12/s e deixa a
                // janela parada quando o ponteiro sai da titlebar).
                let move_grab = self
                    .interactive_grab
                    .as_ref()
                    .filter(|grab| grab.kind == InteractiveKind::Move)
                    .map(|grab| {
                        (
                            grab.id.clone(),
                            grab.pointer_offset_x,
                            grab.pointer_offset_y,
                        )
                    });
                if let Some((id, offset_x, offset_y)) = move_grab {
                    let next = self.model.get(&id).map(|window| {
                        LogicalRect::new(
                            output.x - offset_x,
                            output.y - offset_y,
                            window.rect.width,
                            window.rect.height,
                        )
                    });
                    if let Some(rect) = next {
                        if self
                            .model
                            .get(&id)
                            .is_some_and(|w| w.rect.x != rect.x || w.rect.y != rect.y)
                            && self.model.set_geometry(&id, rect)
                        {
                            let _ = self.router.set_geometry(&id, rect);
                            self.mark_dirty();
                        }
                    }
                }
                // Erro entre a posição esperada pelo anchor do grab e a
                // geometria autoritativa efetivamente aplicada pelo Rust.
                let drag_sample = self.interactive_grab.as_ref().and_then(|grab| {
                    if grab.kind != InteractiveKind::Move {
                        return None;
                    }
                    self.model.get(&grab.id).map(|window| {
                        let output_id = self.backend.output_id_at(output.x, output.y);
                        (
                            output_id,
                            metrics::DragOffsetSample {
                                expected_titlebar_x: output.x - grab.pointer_offset_x,
                                expected_titlebar_y: output.y - grab.pointer_offset_y,
                                actual_titlebar_x: window.rect.x,
                                actual_titlebar_y: window.rect.y,
                            },
                        )
                    })
                });
                if let Some((output_id, sample)) = drag_sample {
                    self.metrics.record_drag_offset(output_id, sample);
                }
                let route = if self.interactive_grab.is_some() {
                    PointerRoute::WebView { output }
                } else if self.compositor.pointer.is_grabbed() && self.compositor.state.dnd_active {
                    // Grab de DnD ativo: seguir o hit-test (o alvo pode ser
                    // outra janela); sem isto o router pinoca o press e o alvo
                    // nunca recebe `enter` (drag não funciona).
                    self.router.pointer_motion_hit(output)
                } else {
                    self.router.pointer_motion(output)
                };
                self.dispatch_pointer(route, output, None);
            }
            HostInput::Button { code, state } => {
                let pressed = state == ButtonState::Pressed;
                if pressed {
                    self.pressed_buttons.insert(code);
                } else {
                    self.pressed_buttons.remove(&code);
                }
                let point = self.last_pointer.unwrap_or_default();
                if self.interactive_grab.is_some() && code == 0x110 {
                    let route = self.router.pointer_button(point, code, pressed);
                    self.dispatch_pointer(
                        PointerRoute::WebView { output: point },
                        point,
                        Some(pressed),
                    );
                    // Atualiza o estado físico do Smithay com foco vazio: o
                    // release vai ao WebView acima, nunca de volta ao cliente.
                    let serial = self.next_input_serial();
                    self.compositor.pointer.button(
                        &mut self.compositor.state,
                        &ButtonEvent {
                            serial,
                            time: InputTime::now(),
                            button: code,
                            state,
                        },
                    );
                    self.compositor.pointer.frame(&mut self.compositor.state);
                    self.compositor.flush();
                    if !pressed {
                        let ended = self.interactive_grab.take();
                        log!("[p1] grab-interativo-release route={route:?}");
                        if let Some(grab) = ended {
                            // A web pode ter perdido o pointermove/capture:
                            // libera o drag dela mesmo assim (o Rust já
                            // aplicou a geometria final em cada motion).
                            let event = self.shell_state.push_event(
                                "windows.moveEnded",
                                serde_json::json!({"id": grab.id}),
                            );
                            self.pending_events.push(event);
                        }
                    }
                    return;
                }
                let mut route = self.router.pointer_button(point, code, pressed);
                if self.compositor.pointer.is_grabbed() && self.compositor.state.dnd_active {
                    // Durante um grab de DnD o alvo é o hit-test do release,
                    // não o pin do press (o router pinoca o press do botão
                    // "arrastar"): sem isto o release do arraste do desktop
                    // roteia para a web, emite leave e cancela o drop com
                    // alvo=None (evidência: dnd run 20261215, alvo=false com
                    // motion focado em w1 no motion anterior).
                    route = self.router.pointer_motion_hit(point);
                }
                self.dispatch_pointer(route, point, Some(pressed));
            }
        }
    }

    fn host_key_press(&mut self, code: u32) {
        match self.router.keyboard(code, self.modifiers) {
            KeyboardRoute::Global(action) => self.trigger_global_action(action),
            KeyboardRoute::Client(id) => {
                if self.client_surface(&id).is_some() {
                    let serial = self.next_input_serial();
                    self.compositor.keyboard.input::<(), _>(
                        &mut self.compositor.state,
                        Keycode::new(code + 8),
                        KeyState::Pressed,
                        serial,
                        InputTime::now(),
                        |_, _, _| FilterResult::Forward,
                    );
                    self.compositor.flush();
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

    fn host_key_release(&mut self, code: u32) {
        if let Some(target) = self.pressed_keys.remove(&code) {
            match target {
                PressedTarget::Client(id) => {
                    if self.client_surface(&id).is_some() {
                        let serial = self.next_input_serial();
                        self.compositor.keyboard.input::<(), _>(
                            &mut self.compositor.state,
                            Keycode::new(code + 8),
                            KeyState::Released,
                            serial,
                            InputTime::now(),
                            |_, _, _| FilterResult::Forward,
                        );
                        self.compositor.flush();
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

    /// Ação global da tabela no Rust — o Rust nunca espera o JS.
    fn trigger_global_action(&mut self, action: GlobalAction) {
        log!("[p1] atalho-global action={action:?} (sem JS)");
        match action {
            GlobalAction::QuitShell => {
                log!("[m4] encerramento solicitado por Ctrl+Shift+Q");
                self.quit = true;
            }
            GlobalAction::RestartShell => self.restart_shell(),
            GlobalAction::ShowEmergencyUi => {
                self.emergency_visible = !self.emergency_visible;
                let event = self.shell_state.push_event(
                    "emergency.visible",
                    serde_json::json!({ "visible": self.emergency_visible }),
                );
                self.pending_events.push(event);
                log!(
                    "[p1] EMERGÊNCIA: UI de emergência visible={}",
                    self.emergency_visible
                );
            }
            GlobalAction::Workspace(n) => log!("[p1] workspace {n} (P1: workspace único)"),
            GlobalAction::VTSwitch(vt) => {
                log!("[m4] VT switch solicitado para VT{vt}");
                self.backend.change_vt(vt);
            }
        }
    }

    /// Repetição por software da tecla web pressionada (o Smithay filtra os
    /// repeats do host e o Servo não auto-repete; o cliente repete nativamente).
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
        // O ícone do cursor segue o alvo: sobre o cliente, seta padrão (o
        // cliente ainda não publica cursor — M5); sobre a web, o da página.
        // Sem isso o último ícone da página (mãozinha do move handle) fica
        // preso sobre o cliente depois que o roteamento passa a ele.
        self.pointer_over_client = matches!(route, PointerRoute::Client { .. });
        match route {
            PointerRoute::Client {
                window_id,
                local,
                focus_offset,
            } => {
                let Some(surface) = self.client_surface(&window_id) else {
                    return;
                };
                // Click-to-focus (correção S6 run13).
                if button == Some(true) {
                    self.focus_target(Some(&window_id));
                }
                let serial = self.next_input_serial();
                self.compositor.pointer.motion(
                    &mut self.compositor.state,
                    Some((
                        surface,
                        smithay::utils::Point::new(focus_offset.x, focus_offset.y),
                    )),
                    &MotionEvent {
                        location: smithay::utils::Point::new(output.x, output.y),
                        serial,
                        time: InputTime::now(),
                    },
                );
                if let Some(pressed) = button {
                    let serial = self.next_input_serial();
                    self.compositor.pointer.button(
                        &mut self.compositor.state,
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
                self.compositor.pointer.frame(&mut self.compositor.state);
                self.compositor.flush();
                log!(
                    "[p1] ponteiro-cliente id={window_id} local=({:.2},{:.2}) botao={button:?}",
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
                if self.compositor.pointer.is_grabbed() && self.compositor.state.dnd_active {
                    // O DnD grab continua vivo sobre o WebView: informar o
                    // movimento ao Smithay (sem foco em cliente) mantém o
                    // rastro do arraste coerente até o ponteiro voltar.
                    let serial = self.next_input_serial();
                    self.compositor.pointer.motion(
                        &mut self.compositor.state,
                        None,
                        &MotionEvent {
                            location: smithay::utils::Point::new(output.x, output.y),
                            serial,
                            time: InputTime::now(),
                        },
                    );
                }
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
                    if self.compositor.pointer.is_grabbed() && self.compositor.state.dnd_active {
                        // O botão também precisa chegar ao Smithay durante um
                        // grab de DnD: sem isto o release sobre o desktop não
                        // encerra o grab (o arraste fica pendurado e o próximo
                        // drop aconteceria na posição errada). Drop sem alvo é
                        // cancelado honestamente (ADR-0022).
                        let serial = self.next_input_serial();
                        self.compositor.pointer.button(
                            &mut self.compositor.state,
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
                        self.compositor.pointer.frame(&mut self.compositor.state);
                        self.compositor.flush();
                    }
                }
            }
        }
    }

    fn sync_cursor(&self) {
        // Cursor em cena: no DRM não existe janela host para receber um cursor
        // nativo; a textura web é a única apresentação visível.
        let OutputBackend::Nested(backend) = &self.backend else {
            return;
        };
        backend.window().set_cursor_visible(false);
        let window = backend.window();
        let icon = if self.pointer_over_client {
            cursor_icon::CursorIcon::Default
        } else {
            let Some(icon) = cursor::icon_for_servo(self.delegate.cursor.get()) else {
                return;
            };
            icon
        };
        window.set_cursor_visible(true);
        window.set_cursor(icon.into());
    }

    /// Restart real do shell: recria o WebView e reidrata pelo handshake
    /// (padrão S1). Clientes Wayland e texturas sobrevivem; a página nova
    /// re-registra os canvases (provider usa a geração mais recente).
    fn restart_shell(&mut self) {
        log!("[p1] EMERGÊNCIA: reiniciando o shell (recriar WebView + reidratar)");
        self.delegate.load_status.set(None);
        self.delegate.crashed.set(false);
        let webview =
            WebViewBuilder::new(&self.servo, self.ctx.clone() as Rc<dyn RenderingContext>)
                .delegate(self.delegate.clone())
                .url(self.url.clone())
                .build();
        self.webview = webview;
        self.published_this_frame.clear();
        self.pending_events.clear();
        self.emergency_visible = false;
        self.restart_count += 1;
        let focused = self.model.focused().map(str::to_string);
        self.webview.set_focused(focused.is_none());
        log!(
            "[p1] shell-reiniciado n={} (clientes vivos)",
            self.restart_count
        );
    }

    fn begin_interactive_request(
        &mut self,
        surface: WlSurface,
        serial: Serial,
        kind: InteractiveKind,
        edges: Option<
            smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::ResizeEdge,
        >,
    ) {
        // Validação do domicile (xdg_shell.rs:482-508): o pedido precisa ser
        // do press ainda vivo, do mesmo cliente do surface. `last_pointer`
        // avança a cada motion e NÃO é a âncora do arraste — a âncora é
        // `GrabStartData::location`, a posição do click no espaço global.
        let start_data = self.compositor.pointer.grab_start_data();
        let id = self.id_of_surface(&surface);
        let pressed = !self.pressed_buttons.is_empty();
        let owned_by_client = start_data
            .as_ref()
            .and_then(|start| start.focus.as_ref())
            .is_some_and(|(focus, _)| focus.id().same_client_as(&surface.id()));
        let valid = id.is_some()
            && self.last_pointer.is_some()
            && start_data.is_some()
            && self.compositor.pointer.has_grab(serial)
            && pressed
            && owned_by_client
            && self.interactive_grab.is_none();
        if !valid {
            log!(
                "[p1] handoff-rejeitado kind={kind:?} id={id:?} serial={} has_grab={} pressed={} owned={} start={}",
                u32::from(serial),
                self.compositor.pointer.has_grab(serial),
                pressed,
                owned_by_client,
                start_data.is_some()
            );
            return;
        }
        let id = id.expect("validado");
        let start = start_data.expect("validado");
        let press_point = OutputPoint::new(start.location.x, start.location.y);
        // O leave enviado ao cliente usa a posição atual do ponteiro, como no
        // domicile (`pointer.current_location()`); o press sintetizado na web
        // e a âncora do grab usam a posição do click.
        let current = self.last_pointer.expect("validado");
        self.compositor
            .pointer
            .unset_grab(&mut self.compositor.state, serial, InputTime::now());
        let leave_serial = self.next_input_serial();
        self.compositor.pointer.motion(
            &mut self.compositor.state,
            None,
            &MotionEvent {
                location: smithay::utils::Point::new(current.x, current.y),
                serial: leave_serial,
                time: InputTime::now(),
            },
        );
        self.compositor.pointer.frame(&mut self.compositor.state);
        self.router.clear_pointer_grab();
        let window_rect = self.model.get(&id).expect("janela validada").rect;
        self.interactive_grab = Some(InteractiveGrab {
            id: id.clone(),
            kind,
            pointer_offset_x: press_point.x - window_rect.x,
            pointer_offset_y: press_point.y - window_rect.y,
        });
        // O press físico começou no cliente. Reproduzimos esse mesmo press no
        // WebView para que o Servo tenha um ponteiro ativo e pointer capture
        // funcione; não é um novo arraste nem um evento para o cliente.
        self.dispatch_pointer(
            PointerRoute::WebView {
                output: press_point,
            },
            press_point,
            Some(true),
        );
        let (domain, mut payload) = match kind {
            InteractiveKind::Move => (
                "windows.moveRequest",
                serde_json::json!({"id": id, "x": press_point.x, "y": press_point.y, "pointerId": SERVO_MOUSE_POINTER_ID}),
            ),
            InteractiveKind::Resize => (
                "windows.resizeRequest",
                serde_json::json!({"id": id, "x": press_point.x, "y": press_point.y, "pointerId": SERVO_MOUSE_POINTER_ID}),
            ),
        };
        if let Some(edges) = edges {
            payload["edges"] = serde_json::json!(format!("{edges:?}"));
        }
        let event = self.shell_state.push_event(domain, payload);
        self.pending_events.push(event);
        self.compositor.flush();
        log!(
            "[p1] handoff-aceito kind={kind:?} id={} serial={} press=({:.2},{:.2}) current=({:.2},{:.2}) pointerId={}",
            self.interactive_grab.as_ref().expect("grab").id,
            u32::from(serial),
            press_point.x,
            press_point.y,
            current.x,
            current.y,
            SERVO_MOUSE_POINTER_ID
        );
    }

    /// Eventos de superfície → modelo de janelas autoritativo.
    fn process_compositor_events(&mut self) {
        for event in self.compositor.take_events() {
            match event {
                CompEvent::ToplevelNew { surface } => {
                    let id = self.model.add();
                    self.surface_to_id.insert(id.clone(), surface.clone());
                    let (title, app_id) =
                        self.compositor.metadata(&surface).unwrap_or((None, None));
                    self.model.set_title(&id, title);
                    self.model.set_app_id(&id, app_id);
                    let w = self.model.get(&id).expect("janela recém-criada");
                    let rect = w.rect;
                    self.compositor.configure_toplevel(
                        &surface,
                        Some((rect.width as i32, rect.height as i32)),
                        false,
                        false,
                        false,
                    );
                    self.sync_router();
                    self.mark_dirty();
                    log!("[p1] janela-nova id={id} surface={:?}", surface.id());
                }
                CompEvent::ToplevelDestroyed { surface } => {
                    let id = self
                        .surface_to_id
                        .iter()
                        .find(|(_, s)| **s == surface)
                        .map(|(id, _)| id.clone());
                    if let Some(id) = id {
                        if self.interactive_grab.as_ref().is_some_and(|g| g.id == id) {
                            self.interactive_grab = None;
                        }
                        self.surface_to_id.remove(&id);
                        let was_focused = self.model.get(&id).is_some_and(|w| w.focused);
                        self.model.remove(&id);
                        self.provider.borrow_mut().clear_label(&id);
                        self.router.clear_titlebar_height(&id);
                        self.sync_router();
                        if was_focused {
                            self.focus_target(None);
                        }
                        self.mark_dirty();
                        log!("[p1] janela-removida id={id}");
                    }
                }
                CompEvent::TitleChanged { surface, title } => {
                    if let Some(id) = self.id_of_surface(&surface) {
                        self.model.set_title(&id, title.clone());
                        self.mark_dirty();
                        log!("[p1] título id={id} title={title:?}");
                    }
                }
                CompEvent::AppIdChanged { surface, app_id } => {
                    if let Some(id) = self.id_of_surface(&surface) {
                        self.model.set_app_id(&id, app_id.clone());
                        self.mark_dirty();
                        log!("[p1] appId id={id} app_id={app_id:?}");
                    }
                }
                CompEvent::MoveRequest { surface, serial } => {
                    self.begin_interactive_request(surface, serial, InteractiveKind::Move, None);
                }
                CompEvent::ResizeRequest {
                    surface,
                    serial,
                    edges,
                } => {
                    self.begin_interactive_request(
                        surface,
                        serial,
                        InteractiveKind::Resize,
                        Some(edges),
                    );
                }
                CompEvent::ClipboardChanged { mime_types } => {
                    // Um cliente externo (foot…) copiou ou limpou: publicamos
                    // os MIME types; conteúdo alheio não é lido sem opt-in.
                    self.clipboard_mimetypes = mime_types;
                    self.mark_dirty();
                }
                CompEvent::DndStarted => {
                    let event = self
                        .shell_state
                        .push_event("dnd.started", serde_json::json!({ "active": true }));
                    self.pending_events.push(event);
                    log!("[m5] dnd: started");
                }
                CompEvent::DndFinished {
                    validated,
                    had_target,
                } => {
                    let event = self.shell_state.push_event(
                        "dnd.finished",
                        serde_json::json!({ "validated": validated, "target": had_target }),
                    );
                    self.pending_events.push(event);
                    log!(
                        "[m5] dnd: finished validated={validated} target={had_target} (conteúdo não logado)"
                    );
                }
            }
        }
    }

    fn id_of_surface(&self, surface: &WlSurface) -> Option<String> {
        self.surface_to_id
            .iter()
            .find(|(_, s)| *s == surface)
            .map(|(id, _)| id.clone())
    }

    /// Publica os buffers importados como imagens externas do Servo.
    fn publish_frames(&mut self, frames: Vec<shellkit_compositor::ImportedFrame>) {
        for frame in frames {
            let Some(id) = self.id_of_surface(&frame.surface) else {
                continue;
            };
            let new_id = self.servo.next_embedder_external_image_id();
            let publish = self.provider.borrow_mut().publish(
                &id,
                frame.kind,
                frame.texture,
                Some(frame.buffer),
                frame.size,
                frame.seq,
                new_id,
                None,
            );
            if let Some((key, image_id, epoch, descriptor)) = publish {
                self.published_this_frame.push((id.clone(), frame.seq));
                // O tamanho do buffer importado define o espaço do hit-test do
                // cliente (buffer ≠ rect quando o cliente não redimensiona).
                if let Err(err) =
                    self.router
                        .set_surface_size(&id, frame.size.0 as f64, frame.size.1 as f64)
                {
                    log!("[p1] surface-size-rejeitado id={id} err={err}");
                }
                self.servo
                    .paint_proxy()
                    .cross_process_paint_api
                    .update_external_image(
                        self.webview.id(),
                        key,
                        descriptor,
                        SerializableImageData::External(webrender_api::ExternalImageData {
                            id: image_id,
                            channel_index: 0,
                            image_type: webrender_api::ExternalImageType::TextureHandle(
                                webrender_api::ImageBufferKind::Texture2D,
                            ),
                            normalized_uvs: false,
                        }),
                        epoch,
                    );
                log!(
                    "[p1] publish id={id} seq={} epoch={} kind={}",
                    frame.seq,
                    epoch.0,
                    frame.kind
                );
            }
        }
    }

    fn push_web_events(&mut self) {
        self.drain_services();
        if let Some(point) = self.pending_pointer.take() {
            let event = self.shell_state.push_event(
                "pointer.position",
                serde_json::json!({ "x": point.x, "y": point.y }),
            );
            self.pending_events.push(event);
        }
        if self.state_dirty {
            self.state_dirty = false;
            let snapshot = self.root_snapshot();
            log!(
                "[m5] state.replace service domains: {}",
                serde_json::json!({
                    "brightness": snapshot.get("brightness").is_some_and(|v| !v.is_null()),
                    "night_light": snapshot.get("night_light").is_some_and(|v| !v.is_null()),
                    "theme": snapshot.get("theme").is_some_and(|v| !v.is_null()),
                    "connectivity": snapshot.get("connectivity").is_some_and(|v| !v.is_null()),
                    "wifi": snapshot.get("wifi").is_some_and(|v| !v.is_null()),
                    "power": snapshot.get("power").is_some_and(|v| !v.is_null()),
                    "audio": snapshot.get("audio").is_some_and(|v| !v.is_null()),
                    "notifications": snapshot.get("notifications").is_some_and(|v| !v.is_null()),
                    "tray": snapshot.get("tray").is_some_and(|v| !v.is_null()),
                })
            );
            self.shell_state.set_snapshot(snapshot.clone());
            let event = self.shell_state.push_event(
                "state.replace",
                serde_json::json!({ "op": "replace", "value": snapshot }),
            );
            self.pending_events.push(event);
        }
        if !self.pending_events.is_empty()
            && matches!(self.delegate.load_status.get(), Some(LoadStatus::Complete))
        {
            let events: Vec<shellkit_protocol::ShellEvent> =
                std::mem::take(&mut self.pending_events);
            let json = serde_json::to_string(&events).expect("eventos serializáveis");
            let js = format!(
                "window.__shellkit && window.__shellkit.push({})",
                escape_js_line_separators(&json)
            );
            self.webview.evaluate_javascript(&js, |_| {});
        }
    }

    fn collect_winit_inputs(&mut self) {
        let Some(winit_evt) = &mut self.winit_evt else {
            return;
        };
        let host_inputs = &mut self.host_inputs;
        let window_size = self.backend.window_size();
        let mut resized = None;
        let mut close = false;
        let status = winit_evt.dispatch_new_events(|event| match event {
            WinitEvent::Input(event) => match event {
                InputEvent::Keyboard { event } => host_inputs.push(HostInput::Key {
                    code: u32::from(event.key_code()).saturating_sub(8),
                    state: event.state(),
                }),
                InputEvent::PointerMotionAbsolute { event } => {
                    let logical_size =
                        Size::<i32, smithay::utils::Logical>::from((window_size.w, window_size.h));
                    let point = event.position_transformed(logical_size);
                    host_inputs.push(HostInput::Motion {
                        x: point.x,
                        y: point.y,
                    });
                }
                InputEvent::PointerButton { event } => host_inputs.push(HostInput::Button {
                    code: event.button_code(),
                    state: event.state(),
                }),
                _ => {}
            },
            WinitEvent::Resized { size, .. } => resized = Some(size),
            WinitEvent::CloseRequested => close = true,
            _ => {}
        });
        if matches!(
            status,
            ::winit::event_loop::pump_events::PumpStatus::Exit(_)
        ) {
            self.quit = true;
        }
        if close {
            self.quit = true;
        }
        if let Some(size) = resized {
            if size.w > 0 && size.h > 0 {
                self.ctx.resize(PhysicalSize {
                    width: size.w as u32,
                    height: size.h as u32,
                });
                self.smithay_tex = None;
                log!("[p1] resized {}x{}", size.w, size.h);
            }
        }
    }

    fn debug_drm_frame(&self, stage: &str) {
        if std::env::var_os("SHELLKIT_DEBUG_DRM").is_some() && self.frames_presented < 2 {
            crate::log!(
                "[DEBUG-m4tty] frame={} stage={stage}",
                self.frames_presented + 1
            );
        }
    }

    fn frame_once(&mut self) {
        let session_active = match &self.backend {
            OutputBackend::Nested(_) => None,
            OutputBackend::Drm(backend) => Some(backend.is_active()),
        };
        if !session::should_produce_frames(session_active) {
            // Continua ouvindo libseat para detectar o retorno à VT, mas não
            // ticka animações, importa buffers nem deixa o WebRender disputar
            // a GPU com o compositor da sessão que está em foreground.
            pump_session_events(&mut self.event_loop, Duration::from_millis(50));
            return;
        }
        self.debug_drm_frame("frame:in");
        // (1) eventos do host → roteador S6 (keycode do host já é evdev+8;
        // subtrai 8 — correção S6 run13).
        match &mut self.backend {
            OutputBackend::Drm(backend) => self.host_inputs.extend(backend.take_inputs()),
            OutputBackend::Nested(_) => self.collect_winit_inputs(),
        }
        let inputs: Vec<HostInput> = std::mem::take(&mut self.host_inputs);
        for input in inputs {
            // Prova scriptada: eventos reais do host não podem competir com os
            // movimentos injetados; o operador pode usar o mouse livremente.
            if std::env::var_os("SHELLKIT_IGNORE_HOST_POINTER").is_some()
                && matches!(input, HostInput::Motion { .. } | HostInput::Button { .. })
            {
                continue;
            }
            self.handle_host_input(input);
        }
        self.debug_drm_frame("inputs:out");
        self.apply_web_commands();
        self.tick_webview_repeat();
        self.debug_drm_frame("web-commands:out");

        // (2) clientes Wayland: aceita, dispatch, eventos → modelo
        self.compositor.accept_clients();
        if let Err(err) = self.compositor.dispatch() {
            log!("[p1] FALHA: {err}");
            std::process::exit(1);
        }
        self.process_compositor_events();
        // T4: pedidos de captura viram threads próprias (o cliente Wayland
        // negocia com o compositor; o loop nunca bloqueia esperando).
        while let Ok(request) = self.capture_rx.try_recv() {
            capture::spawn_capture(self.compositor.socket_name().to_owned(), request.reply);
        }
        // T4: frames de captura pendentes — preencher com a cena (FBO do
        // Servo) sob dev-screenshot; sem a feature, falha honesta.
        for (_session, frame) in self.compositor.take_pending_captures() {
            fill_capture_frame(self, frame);
        }
        let drm_presents = match &self.backend {
            OutputBackend::Nested(_) => 0,
            OutputBackend::Drm(backend) => backend.take_presented_count(),
        };
        if drm_presents > 0 {
            // DRM: callback somente depois do flip físico, nunca ao enfileirar.
            self.compositor.send_frame_callbacks(ts() as u32);
            self.compositor.flush();
        }
        self.debug_drm_frame("compositor:out");

        // (3) importa buffers commitados e publica no Servo
        self.published_this_frame.clear();
        let frames = self.compositor.import_dirty(self.backend.renderer());
        if !frames.is_empty() {
            // Instante em que o commit sujo foi observado/importado pelo loop.
            self.last_commit_ns = Some(current_time_ns());
        }
        self.publish_frames(frames);
        self.debug_drm_frame("import:out");

        // (4) push ANTES do pump: o React aplica o snapshot e o handoff na
        // mesma iteração que produz a display list (não um frame depois).
        let pointer_dirty = self.pending_pointer.is_some();
        let epoch_before_pump = self.delegate.installed_epoch_count.get();
        self.frame_clock.tick();
        self.push_web_events();
        self.debug_drm_frame("pump:in");
        pump(&mut self.event_loop, &self.servo, Duration::from_millis(1));
        self.debug_drm_frame("pump:out");
        self.provider
            .borrow_mut()
            .note_installed_epoch(self.delegate.installed_epoch.get());

        // (5) espera o WebRender pintar as imagens recém-publicadas (unlock
        // dentro do paint) e a moldura que acompanha o ponteiro antes do
        // present. Sem a segunda condição, o cursor nativo pode usar o input
        // atual com a textura da janela do frame anterior. O tick dirige a
        // geração da display list DENTRO da espera, sem readback. O arraste
        // local por transform não cria InteractiveGrab no Rust: restringir a
        // espera a esse estado deixa esse caminho fora da correção.
        let shell_paint_pending =
            || pointer_dirty && self.delegate.installed_epoch_count.get() == epoch_before_pump;
        if shell_paint_pending() || !self.published_this_frame.is_empty() {
            let deadline = Instant::now() + Duration::from_millis(13);
            loop {
                let images_pending = self
                    .published_this_frame
                    .iter()
                    .any(|(label, seq)| !self.provider.borrow().was_unlocked(label, *seq));
                if (!images_pending && !shell_paint_pending()) || Instant::now() >= deadline {
                    break;
                }
                self.frame_clock.tick();
                pump(&mut self.event_loop, &self.servo, Duration::from_millis(1));
                self.provider
                    .borrow_mut()
                    .note_installed_epoch(self.delegate.installed_epoch.get());
            }
        }

        self.debug_drm_frame("paint-wait:out");

        // (6) apresentação: textura do Servo como quad na saída winit
        let tick_start = Instant::now();
        self.debug_drm_frame("present:in");
        if self.smithay_tex.is_none() {
            let tex = unsafe {
                GlesTexture::from_raw(
                    self.backend.renderer(),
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
        if let OutputBackend::Nested(backend) = &mut self.backend {
            let size = backend.window_size();
            let damage = [Rectangle::from_size(size)];
            let (renderer, mut fb) = backend.bind().expect("bind do backend");
            let mut frame = renderer
                .render(&mut fb, size, Transform::Normal)
                .expect("render do frame");
            frame
                .clear(
                    [0.05, 0.05, 0.07, 1.0].into(),
                    &[Rectangle::from_size(size)],
                )
                .expect("clear");
            let tex = self.smithay_tex.as_ref().expect("textura").clone();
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
                    NESTED_SERVO_TEXTURE_TRANSFORM,
                    1.0,
                    None,
                    &[],
                )
                .expect("render_texture_from_to");
            drop(frame);
            drop(fb);
        }
        match &mut self.backend {
            OutputBackend::Nested(backend) => {
                let damage_all = [Rectangle::from_size(backend.window_size())];
                backend.submit(Some(&damage_all)).expect("submit");
            }
            OutputBackend::Drm(backend) => {
                let texture = self.smithay_tex.as_ref().expect("textura do Servo");
                let input_ns = self.last_input_ns.take();
                let commit_ns = self.last_commit_ns.take();
                // Antes do primeiro movimento, coloca o cursor dentro da
                // primeira saída; o centro virtual cairia na borda entre as
                // duas e ficaria invisível.
                let pointer = self
                    .last_pointer
                    .map(|point| (point.x, point.y))
                    .or(Some((100.0, 100.0)))
                    .and_then(|position| {
                        let icon = if self.pointer_over_client {
                            cursor_icon::CursorIcon::Default
                        } else {
                            cursor::icon_for_servo(self.delegate.cursor.get())?
                        };
                        Some((position, icon))
                    });
                if let Err(err) =
                    backend.present(texture, self.ctx.size(), input_ns, commit_ns, pointer)
                {
                    log!("[m4] apresentação DRM falhou: {err}");
                    self.quit = true;
                }
            }
        }
        self.debug_drm_frame("present:out");
        self.last_submit = Some(Instant::now());
        self.frames_presented += 1;
        if matches!(self.backend, OutputBackend::Nested(_)) {
            // Nested não possui timestamp de vblank físico: conta submits,
            // mas não falsifica jitter/frames perdidos de DRM.
            self.metrics.record_submit(0);
        }
        self.sync_cursor();
        self.debug_drm_frame("cursor:out");
        self.router.begin_frame(self.frames_presented);

        // (7) Nested não tem evento de flip físico: mantém callbacks pós-submit.
        // DRM já os enviou acima, após `frame_submitted` no evento de vblank.
        if matches!(self.backend, OutputBackend::Nested(_)) {
            self.compositor.send_frame_callbacks(ts() as u32);
            self.compositor.flush();
        }
        self.debug_drm_frame("callbacks:out");

        // (8) crash do script → restart real (S1: recriar + reidratar)
        if self.delegate.crashed.get() {
            self.restart_shell();
        }

        // Nested mantém sleep de 60 Hz. DRM não espera o flip do frame atual:
        // renderiza N+1 com N pendente e bloqueia somente com a fila cheia.
        let elapsed = tick_start.elapsed();
        self.debug_drm_frame("sleep:in");
        match &mut self.backend {
            OutputBackend::Nested(_) => {
                let period = Duration::from_nanos(16_666_667);
                if elapsed < period {
                    std::thread::sleep(period - elapsed);
                }
            }
            OutputBackend::Drm(backend) => {
                let timeout = if backend.has_pipeline_capacity() {
                    Duration::ZERO
                } else {
                    Duration::from_nanos(backend.refresh_interval_ns())
                };
                if let Err(err) = self.event_loop.dispatch(timeout, &mut ()) {
                    log!("[m4] dispatch DRM falhou: {err}");
                    self.quit = true;
                }
            }
        }
        self.debug_drm_frame("frame:out");
    }

    fn run_for(&mut self, duration: Duration) {
        let start = Instant::now();
        while start.elapsed() < duration && !self.quit {
            self.frame_once();
        }
    }

    fn eval_js(&mut self, js: &str, timeout: Duration) -> Result<JSValue, String> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.webview.evaluate_javascript(js, move |result| {
            let _ = tx.send(result);
        });
        let deadline = Instant::now() + timeout;
        loop {
            pump(&mut self.event_loop, &self.servo, Duration::from_millis(20));
            match rx.try_recv() {
                Ok(Ok(value)) => return Ok(value),
                Ok(Err(err)) => return Err(format!("{err:?}")),
                Err(_) if Instant::now() > deadline => return Err("timeout".to_string()),
                Err(_) => std::thread::sleep(Duration::from_millis(1)),
            }
        }
    }

    fn eval_json(&mut self, expression: &str) -> Result<serde_json::Value, String> {
        match self.eval_js(expression, Duration::from_secs(5))? {
            JSValue::String(json) => serde_json::from_str(&json).map_err(|err| err.to_string()),
            other => Err(format!("esperava string JSON, recebeu {other:?}")),
        }
    }

    fn total_commits(&self) -> u64 {
        self.model
            .ids()
            .iter()
            .filter_map(|id| self.provider.borrow().stats(id))
            .map(|(commits, ..)| commits)
            .sum()
    }

    /// RPC dirigido pela página (o `evaluate_javascript` não aguarda Promise;
    /// o resultado fica em `window.__proof` e é lido em polling — lição S6).
    fn rpc_via_page(&mut self, method: &str, params_json: &str) -> String {
        let js = format!(
            "window.__proof=null; (async()=>{{try{{if(!window.__proofToken){{const h=await fetch('shell://rpc/shell.hello',{{method:'POST',headers:{{'Content-Type':'application/json'}},body:'{{}}'}}).then(r=>r.json());if(!h.ok)throw new Error('hello');window.__proofToken=h.result.token;}}const r=await fetch('shell://rpc/{method}',{{method:'POST',headers:{{'Content-Type':'application/json','x-shellkit-token':window.__proofToken}},body:JSON.stringify({params_json})}});window.__proof=JSON.stringify(await r.json());}}catch(e){{window.__proof=JSON.stringify({{ok:false,error:{{code:'proof_transport',message:String(e)}}}});}}}})(); 'enviado'"
        );
        let _ = self.eval_js(&js, Duration::from_secs(5));
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            self.frame_once();
            match self.eval_js("window.__proof", Duration::from_secs(5)) {
                Ok(JSValue::String(value)) => return value,
                Ok(JSValue::Null | JSValue::Undefined) => {}
                Ok(other) => return format!("PROVA: retorno RPC inesperado: {other:?}"),
                Err(err) => return format!("PROVA: falha ao ler RPC: {err}"),
            }
            if Instant::now() > deadline {
                return "TIMEOUT".to_string();
            }
        }
    }

    fn run_move_proof(&mut self) -> Result<(), String> {
        let mode = std::env::var("SHELLKIT_MOVE_MODE").unwrap_or_else(|_| "transform".into());
        if !matches!(
            mode.as_str(),
            "control" | "transform" | "handoff" | "resize" | "minimal"
        ) {
            return Err(format!("SHELLKIT_MOVE_MODE inválido: {mode}"));
        }
        let samples: usize = std::env::var("SHELLKIT_MOVE_SAMPLES")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(40);
        self.legacy_move_configure = mode == "control";
        self.run_for(Duration::from_secs(1));
        let deadline = Instant::now() + Duration::from_secs(20);
        while self.model.ids().is_empty() && Instant::now() < deadline {
            self.frame_once();
        }
        let Some(id) = self.model.ids().first().cloned() else {
            return Err("MOVE PROVA: cliente real não criou toplevel".into());
        };
        self.rpc_via_page(
            "windows.setGeometry",
            &format!("{{\"id\":\"{id}\",\"rect\":{{\"x\":100.0,\"y\":100.0,\"width\":400.0,\"height\":280.0}}}}"),
        );
        self.run_for(Duration::from_millis(500));
        let start = self.model.get(&id).expect("janela").rect;
        let surface = self.client_surface(&id).expect("surface");
        if mode == "minimal" {
            let configure_before = self.compositor.configure_stats(&surface).expect("stats");
            let grab = OutputPoint::new(start.x + 40.0, start.y + 10.0);
            self.handle_host_input(HostInput::Motion {
                x: grab.x,
                y: grab.y,
            });
            self.handle_host_input(HostInput::Button {
                code: 0x110,
                state: ButtonState::Pressed,
            });
            self.run_for(Duration::from_millis(150));
            if self.interactive_grab.is_some() {
                return Err("MOVE PROVA minimal: titlebar foi ao cliente Wayland".into());
            }
            let mut offsets = Vec::new();
            let mut final_point = grab;
            for index in 1..=12 {
                final_point =
                    OutputPoint::new(grab.x + index as f64 * 8.0, grab.y + index as f64 * 5.0);
                self.handle_host_input(HostInput::Motion {
                    x: final_point.x,
                    y: final_point.y,
                });
                self.frame_once();
                let rect = self.eval_json(&format!(
                    "JSON.stringify((()=>{{const e=document.querySelector('[data-window-frame=\"{id}\"],[data-move-frame=\"{id}\"]');if(!e)return null;const r=e.getBoundingClientRect();return {{x:r.x,y:r.y}}}})())"
                ))?;
                let offset = (final_point.x - 40.0 - rect["x"].as_f64().unwrap_or(f64::NAN))
                    .hypot(final_point.y - 10.0 - rect["y"].as_f64().unwrap_or(f64::NAN));
                if !offset.is_finite() || offset > 0.75 {
                    return Err(format!(
                        "MOVE PROVA minimal: amostra {index} offset={offset} rect={rect}"
                    ));
                }
                offsets.push(offset);
            }
            self.handle_host_input(HostInput::Motion {
                x: final_point.x,
                y: final_point.y,
            });
            self.handle_host_input(HostInput::Button {
                code: 0x110,
                state: ButtonState::Released,
            });
            self.run_for(Duration::from_millis(300));
            let expected =
                LogicalRect::new(start.x + 96.0, start.y + 60.0, start.width, start.height);
            let final_rect = self.model.get(&id).expect("janela").rect;
            let configure_after = self.compositor.configure_stats(&surface).expect("stats");
            if final_rect != expected || configure_after.sent != configure_before.sent {
                return Err(format!(
                    "MOVE PROVA minimal: rect={final_rect:?} esperado={expected:?} configure={configure_before:?}->{configure_after:?}"
                ));
            }
            let result = serde_json::json!({
                "mode": "minimal",
                "samples": offsets.len(),
                "offsetMaxPx": offsets.iter().copied().fold(0.0_f64, f64::max),
                "finalRect": [final_rect.x, final_rect.y, final_rect.width, final_rect.height],
                "configureBefore": configure_stats_json(configure_before),
                "configureAfter": configure_stats_json(configure_after),
            });
            std::fs::create_dir_all("docs/evidence/MOVE").map_err(|err| err.to_string())?;
            std::fs::write(
                "docs/evidence/MOVE/minimal.json",
                serde_json::to_vec_pretty(&result).unwrap(),
            )
            .map_err(|err| err.to_string())?;
            log!("[move-proof] {result}");
            log!("[move-proof] CONCLUÍDA mode=minimal drag no example compartilhado");
            return Ok(());
        }
        self.eval_js(
            &format!("window.__shellkitMoveControl={};window.__shellkitMoveStats={{seq:0,transformWrites:0,layoutWrites:0,rpcSent:0,handoffs:0,captureErrors:0,titlebarErrors:0,rpcErrors:0,resizeUnsupported:0,last:null}};'ready'",
                if mode == "control" { "true" } else { "false" }),
            Duration::from_secs(5),
        )?;
        let handoff = matches!(mode.as_str(), "handoff" | "resize");
        let pointer_start = if handoff {
            OutputPoint::new(start.x + 200.0, start.y + 160.0)
        } else {
            OutputPoint::new(start.x + 40.0, start.y + 12.0)
        };
        self.handle_host_input(HostInput::Motion {
            x: pointer_start.x,
            y: pointer_start.y,
        });
        self.handle_host_input(HostInput::Button {
            code: 0x110,
            state: ButtonState::Pressed,
        });
        self.run_for(Duration::from_millis(150));
        // O press pode mudar foco e emitir um configure legítimo. A baseline do
        // gate de move-only começa somente depois desse efeito já ter drenado.
        let configure_before = self.compositor.configure_stats(&surface).expect("stats");
        if !handoff && self.interactive_grab.is_some() {
            return Err("MOVE PROVA: titlebar foi roteada ao cliente Wayland".into());
        }
        if handoff {
            let expected = if mode == "resize" {
                InteractiveKind::Resize
            } else {
                InteractiveKind::Move
            };
            if self
                .interactive_grab
                .as_ref()
                .is_none_or(|grab| grab.kind != expected)
            {
                return Err(format!(
                    "MOVE PROVA: handoff real {expected:?} não foi aceito"
                ));
            }
        }
        if mode == "resize" {
            let stats = self.eval_json("JSON.stringify(window.__shellkitMoveStats)")?;
            // O cliente está com `SHELLKIT_HOLD_COMMIT=1`: acknowledgement sem
            // buffers novos. A caixa CSS muda e o último texture aparece
            // esticado nela antes de qualquer commit do cliente.
            let stretched =
                LogicalRect::new(start.x, start.y, start.width + 80.0, start.height + 60.0);
            let commits_before = self.total_commits();
            let configure_before_stretch =
                self.compositor.configure_stats(&surface).expect("stats");
            if std::env::var_os("SHELLKIT_MOVE_FRAMES").is_some() {
                std::fs::create_dir_all("docs/evidence/MOVE/frames")
                    .map_err(|err| err.to_string())?;
                screenshot(self, "docs/evidence/MOVE/frames/resize-before.png");
            }
            self.rpc_via_page(
                "windows.setGeometry",
                &format!(
                    "{{\"id\":\"{id}\",\"rect\":{{\"x\":{},\"y\":{},\"width\":{},\"height\":{}}}}}",
                    stretched.x, stretched.y, stretched.width, stretched.height
                ),
            );
            self.run_for(Duration::from_millis(300));
            let canvas = self.eval_json(&format!(
                "JSON.stringify((()=>{{const c=document.querySelector('canvas[data-shellkit-external-image=\"{id}\"]');const r=c.getBoundingClientRect();return {{attrW:c.width,attrH:c.height,cssW:r.width,cssH:r.height}}}})())"
            ))?;
            if std::env::var_os("SHELLKIT_MOVE_FRAMES").is_some() {
                screenshot(self, "docs/evidence/MOVE/frames/resize-stretched.png");
            }
            let commits_after = self.total_commits();
            let configure_after_stretch = self.compositor.configure_stats(&surface).expect("stats");
            self.handle_host_input(HostInput::Button {
                code: 0x110,
                state: ButtonState::Released,
            });
            self.run_for(Duration::from_millis(200));
            let rect = self.model.get(&id).expect("janela").rect;
            if stats["resizeUnsupported"].as_u64() != Some(1)
                || rect != stretched
                || self.interactive_grab.is_some()
                || commits_after != commits_before
                || configure_after_stretch.sent <= configure_before_stretch.sent
                || canvas["attrW"].as_u64() != Some(stretched.width as u64)
                || canvas["attrH"].as_u64() != Some(stretched.height as u64)
            {
                return Err(format!(
                    "MOVE PROVA stretch falhou: stats={stats} rect={rect:?} canvas={canvas} commits={commits_before}->{commits_after} configure={configure_before_stretch:?}->{configure_after_stretch:?}"
                ));
            }
            let result = serde_json::json!({
                "mode": mode,
                "handoff": "real-xdg-resize",
                "resizeUnsupported": 1,
                "stretchBeforeClientCommit": true,
                "rect": [rect.x, rect.y, rect.width, rect.height],
                "canvas": canvas,
                "commits": {"before": commits_before, "after": commits_after},
                "configureBefore": configure_stats_json(configure_before_stretch),
                "configureAfter": configure_stats_json(configure_after_stretch),
                "clientReleaseReturned": false,
            });
            std::fs::create_dir_all("docs/evidence/MOVE").map_err(|err| err.to_string())?;
            std::fs::write(
                "docs/evidence/MOVE/resize.json",
                serde_json::to_vec_pretty(&result).unwrap(),
            )
            .map_err(|err| err.to_string())?;
            log!("[move-proof] {result}");
            log!("[move-proof] CONCLUÍDA mode=resize stretch sem commit do cliente");
            return Ok(());
        }

        let epoch_before_drag = self.delegate.installed_epoch_count.get();
        let grab_offset = OutputPoint::new(pointer_start.x - start.x, pointer_start.y - start.y);
        let mut latencies = Vec::new();
        let mut offsets = Vec::new();
        let mut velocities = Vec::new();
        let mut prior_point = pointer_start;
        let mut prior_injected: Option<Instant> = None;
        let mut final_point = pointer_start;
        for index in 1..=samples {
            let fast_step = 20.0;
            let dx = index as f64 * fast_step;
            let dy = index as f64 * fast_step * 0.65;
            let point = OutputPoint::new(pointer_start.x + dx, pointer_start.y + dy);
            final_point = point;
            let injected = Instant::now();
            self.handle_host_input(HostInput::Motion {
                x: point.x,
                y: point.y,
            });
            let epoch_before_frame = self.delegate.installed_epoch_count.get();
            self.frame_once();
            let painted_before_submit =
                self.delegate.installed_epoch_count.get() > epoch_before_frame;
            let submitted = self.last_submit.expect("frame apresentado");
            let observed = self.eval_json(&format!(
                "JSON.stringify((()=>{{const e=document.querySelector('[data-shellkit-window={id}]');const r=e.getBoundingClientRect();return {{seq:window.__shellkitMoveStats.seq,x:r.x,y:r.y,width:r.width,height:r.height}}}})())"
            ))?;
            let offset_x = point.x - observed["x"].as_f64().unwrap_or(f64::NAN) - grab_offset.x;
            let offset_y = point.y - observed["y"].as_f64().unwrap_or(f64::NAN) - grab_offset.y;
            // A leitura do DOM acontece depois do submit e faz pump do Servo.
            // Sem exigir a época no seam anterior, esse pump pode pintar a
            // posição somente DEPOIS da apresentação e ainda assim aceitá-la.
            if !painted_before_submit {
                return Err(format!(
                    "MOVE PROVA: amostra {index} submetida sem nova display list pintada: {observed}"
                ));
            }
            if !observed["seq"]
                .as_u64()
                .is_some_and(|seq| seq >= index as u64)
                || offset_x.abs() > 0.75
                || offset_y.abs() > 0.75
            {
                return Err(format!(
                    "MOVE PROVA: amostra {index} não apareceu no primeiro frame apresentado: {observed}"
                ));
            }
            latencies.push(submitted.duration_since(injected).as_secs_f64() * 1000.0);
            offsets.push(offset_x.hypot(offset_y));
            let moved = (point.x - prior_point.x).hypot(point.y - prior_point.y);
            let elapsed = prior_injected
                .map(|prior| injected.duration_since(prior).as_secs_f64())
                .unwrap_or(0.0);
            let velocity = if elapsed > 0.0 {
                moved.abs() / elapsed
            } else {
                0.0
            };
            velocities.push(velocity);
            prior_point = point;
            prior_injected = Some(injected);
        }
        self.handle_host_input(HostInput::Motion {
            x: final_point.x,
            y: final_point.y,
        });
        self.handle_host_input(HostInput::Button {
            code: 0x110,
            state: ButtonState::Released,
        });
        self.run_for(Duration::from_millis(400));
        let configure_after = self.compositor.configure_stats(&surface).expect("stats");
        let epoch_after_drag = self.delegate.installed_epoch_count.get();
        let stats = self.eval_json("JSON.stringify(window.__shellkitMoveStats)")?;
        let final_rect = self.model.get(&id).expect("janela").rect;
        let expected = LogicalRect::new(
            start.x + samples as f64 * 20.0,
            start.y + samples as f64 * 20.0 * 0.65,
            start.width,
            start.height,
        );
        if final_rect != expected {
            return Err(format!(
                "MOVE PROVA: modelo final {final_rect:?} != {expected:?}"
            ));
        }
        if mode != "control" {
            if configure_after.sent != configure_before.sent {
                return Err(format!(
                    "MOVE PROVA: move puro enviou configure: {configure_before:?} -> {configure_after:?}"
                ));
            }
            if stats["layoutWrites"].as_u64() != Some(0)
                || stats["captureErrors"].as_u64() != Some(0)
                || stats["titlebarErrors"].as_u64() != Some(0)
                || stats["rpcErrors"].as_u64() != Some(0)
            {
                return Err(format!("MOVE PROVA: escritas/erros inesperados: {stats}"));
            }
        } else if configure_after.sent <= configure_before.sent
            || stats["layoutWrites"].as_u64().unwrap_or(0) < (samples * 2) as u64
        {
            return Err(format!(
                "MOVE PROVA: controle não exerceu caminho legado: {configure_before:?} -> {configure_after:?} stats={stats}"
            ));
        }
        if handoff
            && (stats["handoffs"].as_u64() != Some(1)
                || stats["last"]["mode"].as_str() != Some("handoff")
                || stats["transformWrites"].as_u64() != Some(0)
                || stats["rpcSent"].as_u64() != Some(0))
        {
            return Err(format!(
                "MOVE PROVA: handoff saiu do caminho snapshot-only (sem transform/RPC): {stats}"
            ));
        }
        let p95 = percentile(latencies.clone(), 0.95);
        let offset_p95 = percentile(offsets.clone(), 0.95);
        let offset_max = offsets.iter().copied().fold(0.0_f64, f64::max);
        let velocity_max = velocities.iter().copied().fold(0.0_f64, f64::max);
        let mut low: Vec<f64> = Vec::new();
        let mut medium: Vec<f64> = Vec::new();
        let mut high: Vec<f64> = Vec::new();
        for (velocity, offset) in velocities.iter().copied().zip(offsets.iter().copied()) {
            if velocity < 1000.0 {
                low.push(offset);
            } else if velocity < 5000.0 {
                medium.push(offset);
            } else {
                high.push(offset);
            }
        }
        let bin_p95 = |values: Vec<f64>| {
            if values.is_empty() {
                0.0
            } else {
                percentile(values, 0.95)
            }
        };
        let speed_bins = vec![
            serde_json::json!({"fromPxPerSec":0.0,"toPxPerSec":1000.0,"samples":low.len(),"offsetP95Px":bin_p95(low)}),
            serde_json::json!({"fromPxPerSec":1000.0,"toPxPerSec":5000.0,"samples":medium.len(),"offsetP95Px":bin_p95(medium)}),
            serde_json::json!({"fromPxPerSec":5000.0,"toPxPerSec":null,"samples":high.len(),"offsetP95Px":bin_p95(high)}),
        ];
        let result = serde_json::json!({
            "mode": mode, "samples": samples, "realWaylandClient": true,
            "latencyMs": latencies, "p50Ms": percentile(latencies.clone(), 0.50), "p95Ms": p95,
            "offsetPx": offsets, "offsetP95Px": offset_p95, "offsetMaxPx": offset_max,
            "velocityPxPerSec": velocities, "velocityMaxPxPerSec": velocity_max, "speedBins": speed_bins,
            "grabOffsetPx": [grab_offset.x, grab_offset.y], "finalRect": [final_rect.x, final_rect.y, final_rect.width, final_rect.height],
            "configureBefore": configure_stats_json(configure_before), "configureAfter": configure_stats_json(configure_after), "domStats": stats,
            "latencyEndpoint": "backend.submit", "rectRead": "after submit; not included in latency",
            "servoDisplayLists": {"before": epoch_before_drag, "after": epoch_after_drag, "delta": epoch_after_drag - epoch_before_drag},
            "gate": {"p95Ms": 16.67, "offsetP95Px": 0.75, "offsetMaxPx": 1.0}
        });
        std::fs::create_dir_all("docs/evidence/MOVE").map_err(|err| err.to_string())?;
        let path = format!("docs/evidence/MOVE/{mode}.json");
        std::fs::write(&path, serde_json::to_vec_pretty(&result).unwrap())
            .map_err(|err| err.to_string())?;
        log!("[move-proof] {result}");
        if let Ok(count) = std::env::var("SHELLKIT_MOVE_FRAMES") {
            let frames: usize = count
                .parse()
                .map_err(|err| format!("SHELLKIT_MOVE_FRAMES: {err}"))?;
            let frame_dir = "docs/evidence/MOVE/frames";
            std::fs::create_dir_all(frame_dir).map_err(|err| err.to_string())?;
            self.rpc_via_page(
                "windows.setGeometry",
                &format!(
                    "{{\"id\":\"{id}\",\"rect\":{{\"x\":{},\"y\":{},\"width\":{},\"height\":{}}}}}",
                    start.x, start.y, start.width, start.height
                ),
            );
            self.run_for(Duration::from_millis(200));
            self.handle_host_input(HostInput::Motion {
                x: pointer_start.x,
                y: pointer_start.y,
            });
            self.handle_host_input(HostInput::Button {
                code: 0x110,
                state: ButtonState::Pressed,
            });
            self.run_for(Duration::from_millis(100));
            for index in 1..=frames {
                self.handle_host_input(HostInput::Motion {
                    x: pointer_start.x + index as f64 * 12.0,
                    y: pointer_start.y + index as f64 * 8.0,
                });
                self.run_for(Duration::from_millis(40));
                let frame = format!("{frame_dir}/{mode}-{index:02}.png");
                screenshot(self, &frame);
            }
            self.handle_host_input(HostInput::Button {
                code: 0x110,
                state: ButtonState::Released,
            });
            self.run_for(Duration::from_millis(100));
            log!("[move-proof] frames={frames} dir={frame_dir}");
        }
        if mode != "control" && (p95 > 16.67 || offset_p95 > 0.75 || offset_max > 1.0) {
            return Err(format!(
                "MOVE PROVA REPROVADA: p95={p95:.3}ms offset_p95={offset_p95:.3}px max={offset_max:.3}px"
            ));
        }
        log!("[move-proof] CONCLUÍDA mode={mode} p95={p95:.3}ms offset_p95={offset_p95:.3}px");
        Ok(())
    }

    /// Espera bombeando frames: a atualização da central depende do próximo
    /// snapshot da thread de serviços (intervalo normal de 3 s).
    fn wait_notification_js(&mut self, expression: &str, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            if self
                .eval_js(expression, Duration::from_secs(5))
                .is_ok_and(|value| value == JSValue::Boolean(true))
            {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            self.frame_once();
        }
    }

    fn wait_notification_log(&mut self, path: &Path, expected: &str, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            if std::fs::read_to_string(path).is_ok_and(|log| log.contains(expected)) {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            self.frame_once();
        }
    }

    fn click_notification_ui(&mut self, selector: &str) -> Result<(), String> {
        let script = format!(
            "(()=>{{const button=document.querySelector({selector:?});if(!button)return false;button.click();return true;}})()"
        );
        match self.eval_js(&script, Duration::from_secs(5)) {
            Ok(JSValue::Boolean(true)) => Ok(()),
            other => Err(format!("clique na UI falhou para {selector}: {other:?}")),
        }
    }

    /// Prova física de connect/disconnect. SSID e senha vêm do ambiente e
    /// nunca entram em log: só os marcadores de aceite e confirmação são
    /// publicados. O estado final só é afirmado quando o snapshot muda.
    fn run_wifi_connect_proof(&mut self) -> Result<(), String> {
        let ssid = std::env::var("SHELLKIT_WIFI_SSID")
            .map_err(|_| "SHELLKIT_WIFI_SSID não definido".to_string())?;
        let password = std::env::var("SHELLKIT_WIFI_PASSWORD")
            .map_err(|_| "SHELLKIT_WIFI_PASSWORD não definido".to_string())?;
        let state = self.shell_state.clone();
        let connected = state
            .dispatch(
                "wifi.connect",
                serde_json::json!({"ssid": ssid, "password": password}),
            )
            .map_err(|error| format!("wifi.connect recusou: {}", error.error.code))?;
        if connected["accepted"] != true {
            return Err("wifi.connect não confirmou aceite".to_string());
        }
        log!("[wifi-proof] connect aceito pelo NetworkManager (credencial não logada)");

        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            if self.shell_state.snapshot()["wifi"]["active"] == serde_json::json!(ssid) {
                break;
            }
            if Instant::now() >= deadline {
                return Err("wifi.connect: snapshot não confirmou rede ativa".to_string());
            }
            self.frame_once();
        }
        log!("[wifi-proof] rede ativa confirmada no snapshot");

        let disconnected = state
            .dispatch("wifi.disconnect", serde_json::json!({}))
            .map_err(|error| format!("wifi.disconnect recusou: {}", error.error.code))?;
        if disconnected["accepted"] != true {
            return Err("wifi.disconnect não confirmou aceite".to_string());
        }
        log!("[wifi-proof] disconnect aceito pelo NetworkManager");
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            if self.shell_state.snapshot()["wifi"]["active"].is_null() {
                break;
            }
            if Instant::now() >= deadline {
                return Err("wifi.disconnect: snapshot não confirmou desconexão".to_string());
            }
            self.frame_once();
        }
        log!("[wifi-proof] CONCLUÍDA: connect→snapshot ativo→disconnect→snapshot nulo");
        Ok(())
    }

    /// Prova integrada do M5: um processo externo chama `Notify` no servidor
    /// cujo nome pertence ao shellkit; a UI React real recebe o snapshot e seus
    /// botões executam invoke/dismiss/clear/setDnd. Dois listeners externos
    /// comprovam `ActionInvoked` e `NotificationClosed` no mesmo bus isolado.
    fn run_notification_proof(&mut self) -> Result<(), String> {
        let client = PathBuf::from(
            std::env::var("SHELLKIT_NOTIFICATION_CLIENT")
                .map_err(|_| "SHELLKIT_NOTIFICATION_CLIENT não definido".to_string())?,
        );
        let evidence = PathBuf::from(
            std::env::var("SHELLKIT_NOTIFICATION_EVIDENCE")
                .unwrap_or_else(|_| "docs/evidence/M5".to_string()),
        );
        std::fs::create_dir_all(&evidence)
            .map_err(|error| format!("criar diretório de evidência: {error}"))?;

        let ready = self.wait_notification_js(
            "document.querySelector('[data-shellkit-notification-center]')?.getAttribute('data-shellkit-notification-status')==='ready'",
            Duration::from_secs(20),
        );
        if !ready {
            return Err(
                "NOTIFICATION PROVA FALHOU: domínio não ficou ready com o nome próprio".to_string(),
            );
        }

        // Sincroniza os dois listeners ANTES do primeiro Notify: nenhum sinal
        // pode escapar por inscrição tardia. São processos/conexões reais, não
        // chamadas diretas ao estado interno do servidor.
        let closed_log = evidence.join("notification-proof-closed.log");
        let action_log = evidence.join("notification-proof-action.log");
        let listeners = NotificationProofListeners {
            closed: spawn_notification_listener(&client, "closed", &closed_log)?,
            action: spawn_notification_listener(&client, "action", &action_log)?,
        };
        for (path, signal) in [
            (&closed_log, "READY signal=NotificationClosed"),
            (&action_log, "READY signal=ActionInvoked"),
        ] {
            if !self.wait_notification_log(path, signal, Duration::from_secs(10)) {
                return Err(format!(
                    "NOTIFICATION PROVA FALHOU: listener não inscreveu {signal}"
                ));
            }
        }

        let info = Command::new(&client)
            .arg("info")
            .output()
            .map_err(|error| format!("GetServerInformation da prova: {error}"))?;
        let info_text = String::from_utf8_lossy(&info.stdout).trim().to_string();
        if !info.status.success()
            || !info_text.contains("server=shellkit")
            || !info_text.contains("\"actions\"")
        {
            return Err(format!(
                "NOTIFICATION PROVA FALHOU: servidor/capacidades inesperados: {info_text} {}",
                String::from_utf8_lossy(&info.stderr)
            ));
        }
        log!("[notification-proof] {info_text}");

        // O helper só é usado no modo de prova. A chamada D-Bus bloqueia este
        // caminho de teste, nunca o loop normal do compositor.
        fn notify(client: &Path, title: &str, body: &str) -> Result<u32, String> {
            let output = Command::new(client)
                .args(["notify", title, body])
                .output()
                .map_err(|error| format!("Notify externo: {error}"))?;
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !output.status.success() {
                return Err(format!(
                    "Notify externo falhou: {stdout} {}",
                    String::from_utf8_lossy(&output.stderr)
                ));
            }
            stdout
                .strip_prefix("id=")
                .ok_or_else(|| format!("retorno Notify inesperado: {stdout}"))?
                .parse()
                .map_err(|error| format!("id Notify inválido: {error}"))
        }

        let first = notify(&client, "Prova integrada", "Corpo recebido pelo shell")?;
        let article = format!("[data-shellkit-notification-id=\"{first}\"]");
        if !self.wait_notification_js(
            &format!("!!document.querySelector('{article}')"),
            Duration::from_secs(15),
        ) {
            return Err(format!(
                "NOTIFICATION PROVA FALHOU: Notify id={first} não apareceu na central"
            ));
        }
        log!("[notification-proof] Notify externo id={first} apareceu na UI");
        let capture = evidence.join("notification-proof.png");
        screenshot(self, &capture.to_string_lossy());

        self.click_notification_ui("[data-shellkit-notification-dnd-toggle]")?;
        if !self.wait_notification_js(
            "document.querySelector('[data-shellkit-notification-center]')?.getAttribute('data-shellkit-notification-dnd')==='true'",
            Duration::from_secs(15),
        ) {
            return Err("NOTIFICATION PROVA FALHOU: setDnd(true) não chegou à UI".into());
        }
        log!("[notification-proof] setDnd(true) publicado na UI");

        self.click_notification_ui(&format!(
            "{article} [data-shellkit-notification-action=\"ok\"]"
        ))?;
        let expected_action = format!("ActionInvoked id={first} action=ok");
        if !self.wait_notification_log(&action_log, &expected_action, Duration::from_secs(10)) {
            return Err("NOTIFICATION PROVA FALHOU: ActionInvoked não observado".into());
        }
        self.run_for(Duration::from_secs(4));
        if !self
            .eval_js(
                &format!("!!document.querySelector('{article}')"),
                Duration::from_secs(5),
            )
            .is_ok_and(|value| value == JSValue::Boolean(true))
        {
            return Err("NOTIFICATION PROVA FALHOU: invoke removeu a notificação".into());
        }
        log!("[notification-proof] invoke emitiu sinal e preservou o item");

        self.click_notification_ui(&format!("{article} [data-shellkit-notification-dismiss]"))?;
        if !self.wait_notification_js(
            &format!("!document.querySelector('{article}')"),
            Duration::from_secs(15),
        ) {
            return Err("NOTIFICATION PROVA FALHOU: dismiss não removeu da UI".into());
        }
        let expected_closed = format!("NotificationClosed id={first} reason=2");
        if !self.wait_notification_log(&closed_log, &expected_closed, Duration::from_secs(10)) {
            return Err("NOTIFICATION PROVA FALHOU: closed(reason=2) não observado".into());
        }
        log!("[notification-proof] dismiss removeu da UI e emitiu reason=2");

        let second = notify(&client, "Prova de limpeza", "Este item será limpo")?;
        if !self.wait_notification_js(
            &format!("!!document.querySelector('[data-shellkit-notification-id=\"{second}\"]')"),
            Duration::from_secs(15),
        ) {
            return Err("NOTIFICATION PROVA FALHOU: segunda notificação ausente".into());
        }
        self.click_notification_ui("[data-shellkit-notification-clear]")?;
        if !self.wait_notification_js(
            "document.querySelectorAll('[data-shellkit-notification-id]').length===0",
            Duration::from_secs(15),
        ) {
            return Err("NOTIFICATION PROVA FALHOU: clear não esvaziou a UI".into());
        }
        let expected_clear = format!("NotificationClosed id={second} reason=2");
        if !self.wait_notification_log(&closed_log, &expected_clear, Duration::from_secs(10)) {
            return Err("NOTIFICATION PROVA FALHOU: clear não emitiu reason=2".into());
        }

        self.click_notification_ui("[data-shellkit-notification-dnd-toggle]")?;
        if !self.wait_notification_js(
            "document.querySelector('[data-shellkit-notification-center]')?.getAttribute('data-shellkit-notification-dnd')==='false'",
            Duration::from_secs(15),
        ) {
            return Err("NOTIFICATION PROVA FALHOU: setDnd(false) não chegou à UI".into());
        }
        drop(listeners);
        log!(
            "[notification-proof] CONCLUÍDA notify/dismiss/invoke/clear/setDnd; ids={first},{second}"
        );
        Ok(())
    }

    /// Prova scriptada do passo 4: janela real, RPC de política, entrada no
    /// cliente, restart com cliente vivo e captura real.
    fn run_proof(&mut self) -> Result<(), String> {
        let proof_name = std::env::var("SHELLKIT_PROOF_NAME")
            .unwrap_or_else(|_| "react".to_string())
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            .collect::<String>();
        let proof_name = if proof_name.is_empty() {
            "react".to_string()
        } else {
            proof_name
        };
        self.run_for(Duration::from_secs(1));
        let catalog_foot = self
            .catalog
            .snapshot()
            .all
            .into_iter()
            .filter(|app| app.id.contains("foot"))
            .map(|app| format!("{}={}", app.id, app.exec))
            .collect::<Vec<_>>();
        log!("[p1] prova {proof_name}: catalogo-foot={catalog_foot:?}");
        let _ = self.eval_js(
            "document.querySelector('[data-shellkit-open-apps]')?.click(); 'abrir-apps'",
            Duration::from_secs(5),
        );
        let deadline = Instant::now() + Duration::from_secs(15);
        let app_found = loop {
            let found = self
                .eval_js(
                    "!!document.querySelector('[data-shellkit-app-id=foot]')",
                    Duration::from_secs(5),
                )
                .is_ok_and(|value| value == JSValue::Boolean(true));
            if found {
                break true;
            }
            if Instant::now() > deadline {
                break false;
            }
            self.frame_once();
        };
        if !app_found {
            let dom = self
                .eval_js(
                    "JSON.stringify({ids:Array.from(document.querySelectorAll('[data-shellkit-app-id]')).map(e=>e.getAttribute('data-shellkit-app-id')),count:document.querySelector('[data-shellkit-react]')?.getAttribute('data-shellkit-apps-count'),status:document.querySelector('[data-shellkit-react]')?.getAttribute('data-shellkit-apps-status')})",
                    Duration::from_secs(5),
                )
                .unwrap_or(JSValue::Undefined);
            screenshot(self, "docs/evidence/P1/step6-apps-missing.png");
            return Err(format!(
                "PROVA FALHOU: entry foot real não apareceu via useApps no React; catalogo={catalog_foot:?}; dom={dom:?}"
            ));
        }
        log!("[p1] prova {proof_name}: useApps expôs foot no DOM");
        let clicked = self
            .eval_js(
                "(()=>{const b=document.querySelector('[data-shellkit-launcher] [data-shellkit-app-id=foot]')||document.querySelector('[data-shellkit-app-id=foot]');if(!b)return 'foot-ausente';b.click();return 'foot-clicado:'+(b.closest('[data-shellkit-launcher]')?'launcher':'lista');})()",
                Duration::from_secs(5),
            )
            .map(|value| format!("{value:?}"))
            .unwrap_or_else(|err| err);
        log!("[p1] prova launch-via-react={clicked}");
        let deadline = Instant::now() + Duration::from_secs(30);
        while self.model.ids().is_empty() && Instant::now() < deadline {
            self.frame_once();
        }
        let Some(id) = self.model.ids().first().cloned() else {
            return Err("PROVA FALHOU: apps.launch(foot) não criou janela".to_string());
        };
        let deadline = Instant::now() + Duration::from_secs(15);
        let canvas_found = loop {
            let found = self
                .eval_js(
                    "document.querySelectorAll('canvas[data-shellkit-external-image]').length",
                    Duration::from_secs(5),
                )
                .is_ok_and(|value| matches!(value, JSValue::Number(count) if count > 0.0));
            if found {
                break true;
            }
            if Instant::now() > deadline {
                break false;
            }
            self.frame_once();
        };
        if !canvas_found {
            return Err("PROVA FALHOU: React não criou canvas/WindowSurface".to_string());
        }
        log!("[p1] prova: janela={id} canvas-react=OK");
        log!(
            "[p1] prova apps.launchWith-unsupported={}",
            self.rpc_via_page("apps.launchWith", "{\"id\":\"foot\",\"files\":[]}")
        );
        let react_status = self
            .eval_js(
                "JSON.stringify({apps:document.querySelector('[data-shellkit-react]')?.getAttribute('data-shellkit-apps-count')??'dom-sem-contador',audio:document.querySelector('[data-shellkit-react]')?.getAttribute('data-shellkit-audio-status')??'dom-sem-audio',audioSupported:document.querySelector('[data-shellkit-react]')?.getAttribute('data-shellkit-audio-supported')??'dom-sem-audio'})",
                Duration::from_secs(5),
            )
            .map(|value| format!("{value:?}"))
            .unwrap_or_else(|err| err);
        log!("[p1] prova react-capacidades={react_status}");

        log!(
            "[p1] prova focus={}",
            self.rpc_via_page("windows.focus", &format!("{{\"id\":\"{id}\"}}"))
        );
        log!("[p1] prova modelo-focado={:?}", self.model.focused());

        let rect = "{\"x\":80.0,\"y\":60.0,\"width\":400.0,\"height\":280.0}";
        log!(
            "[p1] prova setGeometry={}",
            self.rpc_via_page(
                "windows.setGeometry",
                &format!("{{\"id\":\"{id}\",\"rect\":{rect}}}")
            )
        );
        log!(
            "[p1] prova geometria-modelo={:?}",
            self.model.get(&id).map(|w| w.rect)
        );

        // Digitação no cliente real (evdev US: l=38, s=31, Enter=28).
        let commits0 = self.total_commits();
        for evdev in [38_u32, 31, 28] {
            for state in [KeyState::Pressed, KeyState::Released] {
                let serial = self.next_input_serial();
                self.compositor.keyboard.input::<(), _>(
                    &mut self.compositor.state,
                    Keycode::new(evdev + 8),
                    state,
                    serial,
                    InputTime::now(),
                    |_, _, _| FilterResult::Forward,
                );
            }
            self.compositor.flush();
            self.frame_once();
        }
        self.run_for(Duration::from_millis(500));
        log!(
            "[p1] prova teclado-cliente commits={commits0}->{} (ls+Enter no foot)",
            self.total_commits()
        );

        log!(
            "[p1] prova maximize={}",
            self.rpc_via_page(
                "windows.maximize",
                &format!("{{\"id\":\"{id}\",\"value\":true}}")
            )
        );
        log!(
            "[p1] prova geometria-maximizada={:?}",
            self.model.get(&id).map(|w| w.rect)
        );
        log!(
            "[p1] prova unmaximize={}",
            self.rpc_via_page(
                "windows.maximize",
                &format!("{{\"id\":\"{id}\",\"value\":false}}")
            )
        );
        log!(
            "[p1] prova minimize={}",
            self.rpc_via_page(
                "windows.minimize",
                &format!("{{\"id\":\"{id}\",\"value\":true}}")
            )
        );
        log!(
            "[p1] prova logical-windows-minimizada={}",
            self.model.logical_windows().len()
        );
        log!(
            "[p1] prova unminimize={}",
            self.rpc_via_page(
                "windows.minimize",
                &format!("{{\"id\":\"{id}\",\"value\":false}}")
            )
        );
        log!(
            "[p1] prova raise={}",
            self.rpc_via_page("windows.raise", &format!("{{\"id\":\"{id}\"}}"))
        );
        log!(
            "[p1] prova fullscreen-unsupported={}",
            self.rpc_via_page("windows.fullscreen", &format!("{{\"id\":\"{id}\"}}"))
        );

        let foot_capture = format!("docs/evidence/P1/{proof_name}-foot.png");
        screenshot(self, &foot_capture);

        // A tecla global é entregue pelo caminho real do roteador Rust, sem JS.
        for (code, state) in [
            (29, KeyState::Pressed),
            (42, KeyState::Pressed),
            (22, KeyState::Pressed),
            (22, KeyState::Released),
            (42, KeyState::Released),
            (29, KeyState::Released),
        ] {
            self.handle_host_input(HostInput::Key { code, state });
            self.frame_once();
        }
        self.run_for(Duration::from_millis(500));
        let emergency_visible = self
            .eval_js(
                "!!document.querySelector('[data-shellkit-emergency=visible]')",
                Duration::from_secs(5),
            )
            .is_ok_and(|value| value == JSValue::Boolean(true));
        if !emergency_visible {
            return Err("PROVA FALHOU: Ctrl+Shift+U não abriu overlay React".to_string());
        }
        let emergency_capture = format!("docs/evidence/P1/{proof_name}-emergency.png");
        screenshot(self, &emergency_capture);

        // Restart real com cliente vivo: a janela e os commits sobrevivem.
        let commits_antes = self.total_commits();
        let restarts_antes = self.restart_count;
        let clicked = self
            .eval_js(
                "document.querySelector('[data-shellkit-restart]').click(); 'restart-clicado'",
                Duration::from_secs(5),
            )
            .map(|value| format!("{value:?}"))
            .unwrap_or_else(|err| err);
        log!("[p1] prova restart-via-react={clicked}");
        let deadline = Instant::now() + Duration::from_secs(10);
        while self.restart_count == restarts_antes && Instant::now() < deadline {
            self.frame_once();
        }
        if self.restart_count == restarts_antes {
            return Err("PROVA FALHOU: botão React não recriou o WebView".to_string());
        }
        let deadline = Instant::now() + Duration::from_secs(30);
        while !matches!(self.delegate.load_status.get(), Some(LoadStatus::Complete))
            && Instant::now() < deadline
        {
            self.frame_once();
        }
        if !matches!(self.delegate.load_status.get(), Some(LoadStatus::Complete)) {
            return Err("PROVA FALHOU: nova WebView não concluiu shell.hello/load".to_string());
        }
        self.run_for(Duration::from_secs(2));
        // Força um commit do cliente (Enter no foot) para provar que a textura
        // volta a ser publicada na página nova após o restart.
        if self.client_surface(&id).is_none() {
            return Err("PROVA FALHOU: cliente Wayland não sobreviveu ao restart".to_string());
        }
        self.focus_target(Some(&id));
        for state in [KeyState::Pressed, KeyState::Released] {
            let serial = self.next_input_serial();
            self.compositor.keyboard.input::<(), _>(
                &mut self.compositor.state,
                Keycode::new(28 + 8),
                state,
                serial,
                InputTime::now(),
                |_, _, _| FilterResult::Forward,
            );
        }
        self.compositor.flush();
        self.run_for(Duration::from_secs(1));
        let canvas_after_restart = self.eval_js(
            "document.querySelectorAll('canvas[data-shellkit-external-image]').length",
            Duration::from_secs(5),
        );
        if !matches!(&canvas_after_restart, Ok(JSValue::Number(count)) if *count > 0.0) {
            return Err(format!(
                "PROVA FALHOU: WindowSurface não reidratou após restart: {canvas_after_restart:?}"
            ));
        }
        log!(
            "[p1] prova pós-restart janelas={:?} commits={commits_antes}->{} restarts={} canvases={canvas_after_restart:?}",
            self.model.ids(),
            self.total_commits(),
            self.restart_count
        );
        let restart_capture = format!("docs/evidence/P1/{proof_name}-pos-restart.png");
        screenshot(self, &restart_capture);

        let denied_before = self.delegate.navigation_denied.get();
        let _ = self.eval_js(
            "window.location.href='https://example.com/'; 'navegacao-externa-solicitada'",
            Duration::from_secs(5),
        );
        self.run_for(Duration::from_millis(500));
        if self.delegate.navigation_denied.get() == denied_before {
            return Err("PROVA FALHOU: navegação externa não foi negada".to_string());
        }
        log!(
            "[p1] prova navegacao-externa-negada={}",
            self.delegate.navigation_denied.get()
        );

        log!(
            "[p1] prova close={}",
            self.rpc_via_page("windows.close", &format!("{{\"id\":\"{id}\"}}"))
        );
        let deadline = Instant::now() + Duration::from_secs(10);
        while !self.model.ids().is_empty() && Instant::now() < deadline {
            self.frame_once();
        }
        if !self.model.ids().is_empty() {
            return Err("PROVA FALHOU: windows.close não removeu o cliente".to_string());
        }
        for capture in [&foot_capture, &emergency_capture, &restart_capture] {
            if cfg!(feature = "dev-screenshot") && !std::path::Path::new(capture).is_file() {
                return Err(format!("PROVA FALHOU: captura ausente: {capture}"));
            }
        }
        log!("[p1] prova pós-close janelas={:?}", self.model.ids());
        log!("[p1] PROVA CONCLUÍDA");
        Ok(())
    }
}

#[cfg(feature = "dev-screenshot")]
fn screenshot(shell: &mut Shell, path: &str) {
    let _ = std::fs::remove_file(path);
    // `WebView::take_screenshot` espera não haver frames pendentes; com um
    // cliente Wayland ativo isso pode nunca acontecer (cursor do terminal,
    // commits contínuos). A captura de evidência lê o FBO já apresentado pelo
    // WebView, sob `dev-screenshot`, sem tocar no caminho de apresentação.
    // O cliente pode ter o foco de teclado; devolver o foco ao WebView força
    // um paint do estado atual da página antes de ler o FBO (evita captura
    // de um frame anterior ao fechar o launcher).
    shell.focus_target(None);
    shell.run_for(Duration::from_millis(300));
    shell.webview.paint();
    shell.run_for(Duration::from_millis(100));
    let size = shell.ctx.size();
    let rect: servo::DeviceIntRect =
        euclid::rect(0_i32, 0_i32, size.width as i32, size.height as i32).into();
    let Some(img) = shell.ctx.read_to_image(rect) else {
        log!("[p1] screenshot path={path} SEM IMAGEM");
        return;
    };
    let save = image::save_buffer(
        path,
        img.as_raw(),
        img.width() as u32,
        img.height() as u32,
        image::ColorType::Rgba8,
    )
    .is_ok();
    let nonblack = img
        .as_raw()
        .chunks(4)
        .filter(|px| px[0] as u64 + px[1] as u64 + px[2] as u64 > 6)
        .count();
    log!(
        "[p1] screenshot path={path} saved={save} nonblack={nonblack}/{}",
        img.as_raw().len() / 4
    );
}

#[cfg(not(feature = "dev-screenshot"))]
fn screenshot(_shell: &mut Shell, path: &str) {
    let _ = std::fs::remove_file(path);
    log!("[p1] screenshot NÃO EXECUTADO (build sem feature dev-screenshot)");
}

/// T4: preenche o buffer de captura com a cena atual — o FBO do Servo, que
/// na rota A contém shell + clientes. Readback APENAS sob `dev-screenshot`
/// (restrição 3); sem a feature o frame falha honesto e o cliente recebe
/// `failed`. O buffer é SHM Abgr8888 (bytes R,G,B,A = ordem do RgbaImage).
#[cfg(feature = "dev-screenshot")]
fn fill_capture_frame(shell: &mut Shell, frame: smithay::wayland::image_copy_capture::Frame) {
    use smithay::wayland::image_copy_capture::CaptureFailureReason;
    let size = shell.ctx.size();
    let rect: servo::DeviceIntRect =
        euclid::rect(0_i32, 0_i32, size.width as i32, size.height as i32).into();
    let Some(img) = shell.ctx.read_to_image(rect) else {
        log!("[m5] capture: FBO sem imagem — frame falho");
        frame.fail(CaptureFailureReason::Unknown);
        return;
    };
    let buffer = frame.buffer();
    let filled = smithay::wayland::shm::with_buffer_contents_mut(&buffer, |ptr, len, data| {
        let dst = unsafe { std::slice::from_raw_parts_mut(ptr, len) };
        let src = img.as_raw();
        let copy_w = (data.width as usize).min(size.width as usize);
        let copy_h = (data.height as usize).min(size.height as usize);
        for y in 0..copy_h {
            let dst_start = data.offset as usize + y * data.stride as usize;
            let src_start = y * size.width as usize * 4;
            dst[dst_start..dst_start + copy_w * 4]
                .copy_from_slice(&src[src_start..src_start + copy_w * 4]);
        }
    });
    match filled {
        Ok(()) => {
            let presented = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default();
            frame.success(Transform::Normal, None, presented);
            log!(
                "[m5] capture: frame preenchido ({}x{})",
                size.width,
                size.height
            );
        }
        Err(error) => {
            log!("[m5] capture: buffer inacessível ({error:?}) — frame falho");
            frame.fail(CaptureFailureReason::Unknown);
        }
    }
}

#[cfg(not(feature = "dev-screenshot"))]
fn fill_capture_frame(_shell: &mut Shell, frame: smithay::wayland::image_copy_capture::Frame) {
    frame.fail(smithay::wayland::image_copy_capture::CaptureFailureReason::Unknown);
    log!("[m5] capture: sem dev-screenshot — frame falho (honesto, restrição 3)");
}

// ---------------------------------------------------------------------------
// RPC: política da web → comandos tipados (mecanismo no Rust)
// ---------------------------------------------------------------------------

/// Chave do payload de `clipboard.copy` — espelho exato de `actions.ts`.
/// Isolada para teste de contrato entre JS e Rust (M5 passo 7).
fn clipboard_copy_text(params: &serde_json::Value) -> Option<String> {
    params
        .get("content")
        .and_then(|value| value.as_str())
        .map(str::to_string)
}

/// Chave do payload de `dnd.startDrag` — espelho exato de `actions.ts`
/// (ADR-0022). Isolada para teste de contrato entre JS e Rust.
fn dnd_start_text(params: &serde_json::Value) -> Option<String> {
    params
        .get("text")
        .and_then(|value| value.as_str())
        .map(str::to_string)
}

/// Códigos de pareamento pertencem somente à ponte viva para a UI, nunca ao log.
fn redact_pairing_secret(value: &mut serde_json::Value) {
    if let Some(passkey) = value
        .pointer_mut("/bluetooth/data/pairing/passkey")
        .filter(|value| !value.is_null())
    {
        *passkey = serde_json::json!("<redacted>");
    }
}

fn publish_wifi_enabled(state: &ShellState, enabled: bool) {
    let mut snapshot = state.snapshot();
    let Some(wifi) = snapshot
        .get_mut("wifi")
        .and_then(|value| value.as_object_mut())
    else {
        return; // sem domínio não criamos hardware nem estado otimista
    };
    wifi.insert("enabled".to_string(), serde_json::json!(enabled));
    state.set_snapshot(snapshot);
    state.push_event(
        "state.set",
        serde_json::json!({"op": "set", "path": ["wifi", "enabled"], "value": enabled}),
    );
}

fn publish_bluetooth_field(state: &ShellState, field: &str, value: bool) {
    let mut snapshot = state.snapshot();
    let Some(bluetooth) = snapshot
        .get_mut("bluetooth")
        .and_then(|value| value.as_object_mut())
    else {
        return;
    };
    bluetooth.insert(field.to_string(), serde_json::json!(value));
    state.set_snapshot(snapshot);
    state.push_event(
        "state.set",
        serde_json::json!({"op": "set", "path": ["bluetooth", field], "value": value}),
    );
}

fn publish_power_profile(state: &ShellState, profile: &str) {
    let mut snapshot = state.snapshot();
    let Some(power) = snapshot
        .get_mut("power")
        .and_then(|value| value.as_object_mut())
    else {
        return;
    };
    power.insert("profile".to_string(), serde_json::json!(profile));
    state.set_snapshot(snapshot);
    state.push_event(
        "state.set",
        serde_json::json!({"op": "set", "path": ["power", "profile"], "value": profile}),
    );
}

fn audio_action_rpc_error(error: shellkit_services::AudioActionError) -> RpcErr {
    use shellkit_services::AudioActionError;
    match error {
        AudioActionError::Invalid(message) => RpcErr::new("invalid_params", message),
        AudioActionError::NotFound(message) => RpcErr::new("not_found", message),
        AudioActionError::Unavailable(message) => RpcErr::new("unsupported", message),
        AudioActionError::Refused(message) => RpcErr::new("internal", message),
    }
}

/// Publica UMA leitura de serviço assim que ela chega (Fase 1d/M5). O estado
/// do Rust é atualizado primeiro; a web recebe `state.set` apenas pelo(s)
/// domínio(s) da ponte que a leitura alimenta. `state.replace` continua sendo
/// o caminho do boot — aqui não marcamos dirty.
fn publish_service_update(
    state: &ShellState,
    services: &mut shellkit_services::Snapshot,
    update: shellkit_services::ServiceUpdate,
) {
    let domains = update.domains();
    update.apply(services);
    if domains.is_empty() {
        return;
    }
    let mut protocol: shellkit_protocol::domain::ShellSnapshot =
        serde_json::from_value(state.snapshot()).expect("snapshot do contrato");
    shellkit_state::bridge(services, &mut protocol);
    let published = serde_json::to_value(protocol).expect("snapshot serializável");
    for domain in domains {
        let value = published.get(*domain).cloned().unwrap_or_default();
        let mut current = state.snapshot();
        if current.get(*domain) == Some(&value) {
            continue; // sem publicação nova: não imprimir "latência" da idade
        }
        // Latência do ato do `Notify` (epoch ms no registro) até a publicação
        // REAL na web — critério < 300 ms da Fase 1e. Fica depois do dedupe:
        // logs anteriores imprimiam a idade da notificação a cada 3 s.
        if *domain == "notifications" {
            if let Some(time) = value
                .get("list")
                .and_then(|list| list.as_array())
                .and_then(|list| list.last())
                .and_then(|record| record.get("time"))
                .and_then(|time| time.as_u64())
            {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as u64;
                log!("[m5] notifications latency ms={}", now.saturating_sub(time));
            }
        }
        current[*domain] = value.clone();
        state.set_snapshot(current);
        state.push_event(
            "state.set",
            serde_json::json!({ "op": "set", "path": [domain], "value": value.clone() }),
        );
        let mut log_value = value;
        redact_pairing_secret(&mut log_value);
        log!("[m5] service domain published: {domain} value={log_value}");
    }
}

/// Publica o domínio de áudio relido depois de uma escrita. A web nunca usa o
/// valor pedido como estado autoritativo; o servidor é relido pelo provider.
fn publish_audio_snapshot(
    state: &ShellState,
    service: &shellkit_services::Service<shellkit_services::AudioSnapshot>,
) {
    let mut snapshot = state.snapshot();
    let audio = shellkit_state::audio(service);
    snapshot["audio"] = serde_json::to_value(&audio).expect("audio serializável");
    state.set_snapshot(snapshot.clone());
    if let Some(audio) = audio {
        state.push_event(
            "state.set",
            serde_json::json!({ "op": "set", "path": ["audio"], "value": audio }),
        );
    }
}

fn network_action_rpc_error(error: shellkit_services::NetworkActionError) -> RpcErr {
    use shellkit_services::NetworkActionError;
    match error {
        NetworkActionError::Unavailable(message) => RpcErr::new("unsupported", message),
        NetworkActionError::NoWirelessDevice => {
            RpcErr::new("not_found", "nenhum dispositivo Wi-Fi encontrado")
        }
        NetworkActionError::NoBluetoothAdapter => {
            RpcErr::new("not_found", "nenhum adaptador Bluetooth encontrado")
        }
        NetworkActionError::NoBluetoothDevice(id) => RpcErr::new(
            "not_found",
            format!("dispositivo Bluetooth não encontrado: {id}"),
        ),
        NetworkActionError::NoPairingRequest(id) => RpcErr::new(
            "not_found",
            format!("nenhuma confirmação de pareamento pendente para: {id}"),
        ),
        NetworkActionError::NoActiveConnection => {
            RpcErr::new("not_found", "nenhuma conexão Wi-Fi ativa")
        }
        NetworkActionError::NoSavedProfile(ssid) => RpcErr::new(
            "not_found",
            format!("nenhum perfil salvo nem rede visível para {ssid}"),
        ),
        NetworkActionError::PasswordRequired(ssid) => {
            RpcErr::new("invalid_params", format!("a rede {ssid} exige senha"))
        }
        NetworkActionError::Rejected(message) => RpcErr::new("internal", message),
    }
}

/// Célula compartilhada com a thread de serviços: (handle do servidor de
/// notificações, se o nome da sessão é nosso).
type NotificationsCell = Arc<Mutex<Option<(shellkit_services::NotificationsServer, bool)>>>;

/// Clientes de escuta da prova integrada. O Drop impede processos residuais
/// inclusive quando uma assertiva encerra a prova mais cedo.
struct NotificationProofListeners {
    closed: Child,
    action: Child,
}

impl Drop for NotificationProofListeners {
    fn drop(&mut self) {
        for child in [&mut self.closed, &mut self.action] {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn spawn_notification_listener(client: &Path, kind: &str, log: &Path) -> Result<Child, String> {
    let stdout = std::fs::File::create(log)
        .map_err(|error| format!("criar log do listener {}: {error}", log.display()))?;
    let stderr = stdout
        .try_clone()
        .map_err(|error| format!("clonar log do listener: {error}"))?;
    Command::new(client)
        .args(["listen", kind])
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr))
        .spawn()
        .map_err(|error| format!("iniciar listener {kind}: {error}"))
}

fn register_rpc(
    shell_state: &Arc<ShellState>,
    commands: &Arc<Mutex<Vec<WebCommand>>>,
    catalog: &Arc<AppCatalog>,
    socket_name: &str,
    tray: Arc<Mutex<Option<Arc<shellkit_services::TrayService>>>>,
    notifications: NotificationsCell,
    portal: Arc<Mutex<Option<Arc<shellkit_services::PortalQueue>>>>,
) {
    fn queue(commands: &Arc<Mutex<Vec<WebCommand>>>, command: WebCommand) {
        commands.lock().expect("fila de comandos").push(command);
    }
    fn id_param(params: &serde_json::Value) -> String {
        params
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    }
    fn bool_param(params: &serde_json::Value, name: &str, default: bool) -> bool {
        params
            .get(name)
            .and_then(|v| v.as_bool())
            .unwrap_or(default)
    }

    {
        let commands = commands.clone();
        shell_state.register_method(
            "windows.focus",
            Arc::new(move |_state, params| {
                let id = params
                    .get("id")
                    .and_then(|v| v.as_str())
                    .map(str::to_string);
                queue(&commands, WebCommand::Focus(id));
                Ok(serde_json::json!({ "accepted": true }))
            }),
        );
    }
    {
        let commands = commands.clone();
        shell_state.register_method(
            "windows.setGeometry",
            Arc::new(move |_state, params| {
                let id = id_param(&params);
                let rect = params.get("rect").cloned().unwrap_or_default();
                let geometry = LogicalRect::new(
                    rect.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    rect.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    rect.get("width").and_then(|v| v.as_f64()).unwrap_or(1.0),
                    rect.get("height").and_then(|v| v.as_f64()).unwrap_or(1.0),
                );
                queue(&commands, WebCommand::Geometry(id, geometry));
                Ok(serde_json::json!({ "accepted": true }))
            }),
        );
    }
    {
        let commands = commands.clone();
        shell_state.register_method(
            "windows.setTitlebarHeight",
            Arc::new(move |_state, params| {
                let height = params
                    .get("height")
                    .and_then(|value| value.as_f64())
                    .ok_or_else(|| {
                        RpcErr::new("invalid_params", "windows.setTitlebarHeight exige height")
                    })?;
                queue(
                    &commands,
                    WebCommand::TitlebarHeight(id_param(&params), height),
                );
                Ok(serde_json::json!({ "accepted": true }))
            }),
        );
    }
    {
        let commands = commands.clone();
        shell_state.register_method(
            "windows.close",
            Arc::new(move |_state, params| {
                queue(&commands, WebCommand::Close(id_param(&params)));
                Ok(serde_json::json!({ "accepted": true }))
            }),
        );
    }
    {
        let commands = commands.clone();
        shell_state.register_method(
            "windows.raise",
            Arc::new(move |_state, params| {
                queue(&commands, WebCommand::Raise(id_param(&params)));
                Ok(serde_json::json!({ "accepted": true }))
            }),
        );
    }
    {
        let commands = commands.clone();
        shell_state.register_method(
            "windows.minimize",
            Arc::new(move |_state, params| {
                let value = bool_param(&params, "value", true);
                queue(&commands, WebCommand::Minimize(id_param(&params), value));
                Ok(serde_json::json!({ "accepted": true }))
            }),
        );
    }
    {
        let commands = commands.clone();
        shell_state.register_method(
            "windows.maximize",
            Arc::new(move |_state, params| {
                let value = bool_param(&params, "value", true);
                queue(&commands, WebCommand::Maximize(id_param(&params), value));
                Ok(serde_json::json!({ "accepted": true }))
            }),
        );
    }
    // Ações do catálogo fora do subconjunto do P1: erro tipado documentado
    // (decisão humana 2026-12-08); implementação real no M4/M7.
    for method in [
        "windows.fullscreen",
        "windows.moveToWorkspace",
        "windows.moveToOutput",
    ] {
        shell_state.register_method(
            method,
            Arc::new(move |_state, _params| {
                Err(RpcErr::new(
                    "unsupported",
                    "ação fora do subconjunto do P1 (M4/M7)",
                ))
            }),
        );
    }
    {
        let commands = commands.clone();
        let catalog = catalog.clone();
        let socket_name = socket_name.to_string();
        shell_state.register_method(
            "apps.launch",
            Arc::new(move |_state, params| {
                let id = params
                    .get("id")
                    .and_then(|value| value.as_str())
                    .filter(|id| !id.is_empty())
                    .ok_or_else(|| {
                        RpcErr::new("invalid_params", "apps.launch exige id não vazio")
                    })?;
                let spec = catalog.launch(id)?;
                let child = apps::spawn_app(&spec, &socket_name)?;
                let pid = child.id();
                queue(
                    &commands,
                    WebCommand::RetainChild {
                        app_id: spec.id,
                        child,
                    },
                );
                Ok(serde_json::json!({ "id": id, "pid": pid, "launched": true }))
            }),
        );
    }
    for method in ["apps.launchWith", "apps.pin", "apps.unpin"] {
        shell_state.register_method(
            method,
            Arc::new(move |_state, _params| {
                Err(RpcErr::new(
                    "unsupported",
                    "ação de apps fora do subconjunto do P1 (M5)",
                ))
            }),
        );
    }
    // M5 passo 4: leitura dos serviços já publicados e ações de escrita ainda
    // não implementadas. O snapshot vem da própria ponte (Rust é o dono);
    // cada escrita rejeita com `unsupported` até os passos seguintes.
    shell_state.register_method(
        "services.snapshot",
        Arc::new(move |state, _params| {
            let snapshot = state.snapshot();
            Ok(serde_json::json!({
                "brightness": snapshot.get("brightness"),
                "connectivity": snapshot.get("connectivity"),
                "wifi": snapshot.get("wifi"),
                "bluetooth": snapshot.get("bluetooth"),
                "audio": snapshot.get("audio"),
                "power": snapshot.get("power"),
                "notifications": snapshot.get("notifications"),
                "tray": snapshot.get("tray"),
            }))
        }),
    );
    shell_state.register_method(
        "audio.setVolume",
        Arc::new(move |state, params| {
            let node = params
                .get("node")
                .and_then(|value| value.as_str())
                .ok_or_else(|| RpcErr::new("invalid_params", "audio.setVolume exige node"))?;
            let volume = params
                .get("volume")
                .and_then(|value| value.as_f64())
                .ok_or_else(|| RpcErr::new("invalid_params", "audio.setVolume exige volume"))?;
            let applied = shellkit_services::set_audio_volume(node, volume)
                .map_err(audio_action_rpc_error)?;
            publish_audio_snapshot(state, &applied);
            log!("[m5] audio.setVolume aplicado e relido: node={node} volume={volume}");
            Ok(serde_json::json!({ "node": node, "volume": volume }))
        }),
    );
    shell_state.register_method(
        "audio.mute",
        Arc::new(move |state, params| {
            let node = params
                .get("node")
                .and_then(|value| value.as_str())
                .ok_or_else(|| RpcErr::new("invalid_params", "audio.mute exige node"))?;
            let muted = bool_param(&params, "muted", true);
            let applied =
                shellkit_services::set_audio_mute(node, muted).map_err(audio_action_rpc_error)?;
            publish_audio_snapshot(state, &applied);
            log!("[m5] audio.mute aplicado e relido: node={node} muted={muted}");
            Ok(serde_json::json!({ "node": node, "muted": muted }))
        }),
    );
    shell_state.register_method(
        "audio.setDefaultOutput",
        Arc::new(move |state, params| {
            let node = params
                .get("node")
                .and_then(|value| value.as_str())
                .ok_or_else(|| {
                    RpcErr::new("invalid_params", "audio.setDefaultOutput exige node")
                })?;
            let applied = shellkit_services::set_audio_default_output(node)
                .map_err(audio_action_rpc_error)?;
            publish_audio_snapshot(state, &applied);
            log!("[m5] audio.setDefaultOutput aplicado e relido: node={node}");
            Ok(serde_json::json!({ "node": node }))
        }),
    );
    shell_state.register_method(
        "audio.setDefaultInput",
        Arc::new(move |state, params| {
            let node = params
                .get("node")
                .and_then(|value| value.as_str())
                .ok_or_else(|| RpcErr::new("invalid_params", "audio.setDefaultInput exige node"))?;
            let applied =
                shellkit_services::set_audio_default_input(node).map_err(audio_action_rpc_error)?;
            publish_audio_snapshot(state, &applied);
            log!("[m5] audio.setDefaultInput aplicado e relido: node={node}");
            Ok(serde_json::json!({ "node": node }))
        }),
    );
    shell_state.register_method(
        "audio.moveStream",
        Arc::new(move |state, params| {
            let stream = params
                .get("stream")
                .and_then(|value| value.as_str())
                .ok_or_else(|| RpcErr::new("invalid_params", "audio.moveStream exige stream"))?;
            let node = params
                .get("node")
                .and_then(|value| value.as_str())
                .ok_or_else(|| RpcErr::new("invalid_params", "audio.moveStream exige node"))?;
            let applied = shellkit_services::move_audio_stream(stream, node)
                .map_err(audio_action_rpc_error)?;
            publish_audio_snapshot(state, &applied);
            log!("[m5] audio.moveStream aplicado e relido: stream={stream} node={node}");
            Ok(serde_json::json!({ "stream": stream, "node": node }))
        }),
    );
    shell_state.register_method(
        "audio.setStreamVolume",
        Arc::new(move |state, params| {
            let stream = params
                .get("stream")
                .and_then(|value| value.as_str())
                .ok_or_else(|| {
                    RpcErr::new("invalid_params", "audio.setStreamVolume exige stream")
                })?;
            let volume = params
                .get("volume")
                .and_then(|value| value.as_f64())
                .ok_or_else(|| {
                    RpcErr::new("invalid_params", "audio.setStreamVolume exige volume")
                })?;
            let applied = shellkit_services::set_audio_stream_volume(stream, volume)
                .map_err(audio_action_rpc_error)?;
            publish_audio_snapshot(state, &applied);
            log!("[m5] audio.setStreamVolume aplicado e relido: stream={stream} volume={volume}");
            Ok(serde_json::json!({ "stream": stream, "volume": volume }))
        }),
    );
    shell_state.register_method(
        "audio.setStreamMute",
        Arc::new(move |state, params| {
            let stream = params
                .get("stream")
                .and_then(|value| value.as_str())
                .ok_or_else(|| RpcErr::new("invalid_params", "audio.setStreamMute exige stream"))?;
            let muted = bool_param(&params, "muted", true);
            let applied = shellkit_services::set_audio_stream_mute(stream, muted)
                .map_err(audio_action_rpc_error)?;
            publish_audio_snapshot(state, &applied);
            log!("[m5] audio.setStreamMute aplicado e relido: stream={stream} muted={muted}");
            Ok(serde_json::json!({ "stream": stream, "muted": muted }))
        }),
    );
    for method in [
        "bluetooth.connect",
        "brightness.set",
        "nightLight.set",
        "theme.setScheme",
    ] {
        shell_state.register_method(
            method,
            Arc::new(move |_state, _params| {
                Err(RpcErr::new(
                    "unsupported",
                    "escrita de serviço não implementada no M5 passo 4",
                ))
            }),
        );
    }
    // Quick settings de rede: a propriedade global não exige placa; scan
    // exige um DeviceType=2 real. `requested` não afirma que LastScan mudou.
    shell_state.register_method(
        "wifi.setEnabled",
        Arc::new(move |state, params| {
            let Some(enabled) = params.get("enabled").and_then(|value| value.as_bool()) else {
                return Err(RpcErr::new(
                    "invalid_params",
                    "wifi.setEnabled exige enabled booleano",
                ));
            };
            let applied = shellkit_services::set_wifi_enabled_blocking(enabled)
                .map_err(network_action_rpc_error)?;
            log!("[m5] WirelessEnabled={applied} aplicado e relido");
            publish_wifi_enabled(state, applied);
            Ok(serde_json::json!({ "enabled": applied }))
        }),
    );
    shell_state.register_method(
        "wifi.scan",
        Arc::new(move |_state, _params| {
            shellkit_services::request_wifi_scan_blocking().map_err(network_action_rpc_error)?;
            log!("[m5] RequestScan aceito pelo NetworkManager");
            Ok(serde_json::json!({ "requested": true }))
        }),
    );
    shell_state.register_method(
        "wifi.disconnect",
        Arc::new(move |_state, _params| {
            shellkit_services::disconnect_wifi_blocking().map_err(network_action_rpc_error)?;
            log!("[m5] Wi-Fi desconectado pelo dispositivo real");
            Ok(serde_json::json!({ "accepted": true }))
        }),
    );
    shell_state.register_method(
        "wifi.connect",
        Arc::new(move |_state, params| {
            let Some(ssid) = params.get("ssid").and_then(|value| value.as_str()) else {
                return Err(RpcErr::new("invalid_params", "wifi.connect exige ssid"));
            };
            if ssid.trim().is_empty() {
                return Err(RpcErr::new("invalid_params", "ssid não pode ser vazio"));
            }
            // A senha segue apenas na chamada D-Bus: nunca é logada.
            let password = params
                .get("password")
                .and_then(|value| value.as_str())
                .filter(|password| !password.is_empty());
            let active = shellkit_services::connect_wifi_blocking(ssid, password)
                .map_err(network_action_rpc_error)?;
            log!("[m5] conexão Wi-Fi aceita pelo NetworkManager");
            Ok(serde_json::json!({
                "accepted": true,
                "active": active.as_str(),
            }))
        }),
    );
    shell_state.register_method(
        "wifi.forget",
        Arc::new(move |_state, params| {
            let Some(ssid) = params.get("ssid").and_then(|value| value.as_str()) else {
                return Err(RpcErr::new("invalid_params", "wifi.forget exige ssid"));
            };
            if ssid.trim().is_empty() {
                return Err(RpcErr::new("invalid_params", "ssid não pode ser vazio"));
            }
            shellkit_services::forget_wifi_blocking(ssid).map_err(network_action_rpc_error)?;
            log!("[m5] perfil Wi-Fi removido pelo NetworkManager");
            Ok(serde_json::json!({ "forgotten": ssid }))
        }),
    );
    shell_state.register_method(
        "bluetooth.setPowered",
        Arc::new(move |state, params| {
            let Some(powered) = params.get("powered").and_then(|value| value.as_bool()) else {
                return Err(RpcErr::new(
                    "invalid_params",
                    "bluetooth.setPowered exige powered booleano",
                ));
            };
            let applied = shellkit_services::set_bluetooth_powered_blocking(powered)
                .map_err(network_action_rpc_error)?;
            log!("[m5] Bluetooth Powered={applied} aplicado e relido");
            publish_bluetooth_field(state, "powered", applied);
            Ok(serde_json::json!({ "powered": applied }))
        }),
    );
    shell_state.register_method(
        "bluetooth.startDiscovery",
        Arc::new(move |state, _params| {
            let discovering = shellkit_services::start_bluetooth_discovery_blocking()
                .map_err(network_action_rpc_error)?;
            log!("[m5] BlueZ StartDiscovery aceito; Discovering={discovering}");
            publish_bluetooth_field(state, "discovering", discovering);
            Ok(serde_json::json!({ "requested": true, "discovering": discovering }))
        }),
    );
    shell_state.register_method(
        "bluetooth.stopDiscovery",
        Arc::new(move |state, _params| {
            let discovering = shellkit_services::stop_bluetooth_discovery_blocking()
                .map_err(network_action_rpc_error)?;
            log!("[m5] BlueZ StopDiscovery aceito; Discovering={discovering}");
            publish_bluetooth_field(state, "discovering", discovering);
            Ok(serde_json::json!({ "requested": true, "discovering": discovering }))
        }),
    );
    shell_state.register_method(
        "bluetooth.pair",
        Arc::new(move |_state, params| {
            let Some(id) = params.get("id").and_then(|value| value.as_str()) else {
                return Err(RpcErr::new("invalid_params", "bluetooth.pair exige id"));
            };
            if id.is_empty() {
                return Err(RpcErr::new(
                    "invalid_params",
                    "bluetooth.pair exige id não vazio",
                ));
            }
            let accepted = params.get("accepted").map(|value| {
                value.as_bool().ok_or_else(|| {
                    RpcErr::new(
                        "invalid_params",
                        "bluetooth.pair accepted deve ser booleano",
                    )
                })
            });
            if let Some(accepted) = accepted {
                let accepted = accepted?;
                shellkit_services::respond_bluetooth_pairing_blocking(id, accepted)
                    .map_err(network_action_rpc_error)?;
                log!("[m5] confirmação Bluetooth respondida; accepted={accepted}");
                return Ok(serde_json::json!({ "responded": true, "accepted": accepted }));
            }
            let paired = shellkit_services::pair_bluetooth_device_blocking(id)
                .map_err(network_action_rpc_error)?;
            log!("[m5] BlueZ Pair concluído; Paired={paired}");
            Ok(serde_json::json!({ "id": id, "paired": paired }))
        }),
    );
    shell_state.register_method(
        "bluetooth.forget",
        Arc::new(move |_state, params| {
            let Some(id) = params.get("id").and_then(|value| value.as_str()) else {
                return Err(RpcErr::new("invalid_params", "bluetooth.forget exige id"));
            };
            if id.is_empty() {
                return Err(RpcErr::new(
                    "invalid_params",
                    "bluetooth.forget exige id não vazio",
                ));
            }
            shellkit_services::forget_bluetooth_device_blocking(id)
                .map_err(network_action_rpc_error)?;
            log!("[m5] BlueZ RemoveDevice aceito");
            Ok(serde_json::json!({ "requested": true }))
        }),
    );
    // M5 passo 7 (ações de serviço): ações do servidor de notificações e
    // perfil de energia. Notificações só agem no servidor NOSSO (`owned`);
    // o servidor de outra sessão (ex. GNOME) devolve `unsupported` honesto.
    // A mudança de estado é síncrona; a emissão de `NotificationClosed`/
    // `ActionInvoked` roda em thread spawnada (nunca bloqueia o loop).
    // Estratégia do domicile: o shell aperta, o servidor avisa o app
    // (`ActionInvoked` não remove a notificação).
    {
        let notifications = notifications.clone();
        shell_state.register_method(
            "notifications.notify",
            Arc::new(move |_state, params| {
                let Some((server, owned)) = notifications
                    .lock()
                    .expect("célula de notificações")
                    .clone()
                else {
                    return Err(RpcErr::new(
                        "unsupported",
                        "sem servidor de notificações nesta sessão",
                    ));
                };
                if !owned {
                    return Err(RpcErr::new(
                        "unsupported",
                        "servidor de notificações de outra sessão",
                    ));
                }
                let title = params
                    .get("title")
                    .and_then(|value| value.as_str())
                    .unwrap_or_default()
                    .to_owned();
                let body = params
                    .get("body")
                    .and_then(|value| value.as_str())
                    .unwrap_or_default()
                    .to_owned();
                // O catálogo envia `{id, label}[]`; o servidor guarda pares
                // `[chave, rótulo]` (a ponte chunk(2) os reconverte).
                let actions = params
                    .get("actions")
                    .and_then(|value| value.as_array())
                    .map(|entries| {
                        let mut pairs = Vec::new();
                        for entry in entries {
                            if let Some(key) = entry.get("id").and_then(|value| value.as_str()) {
                                pairs.push(key.to_owned());
                                pairs.push(
                                    entry
                                        .get("label")
                                        .and_then(|value| value.as_str())
                                        .unwrap_or(key)
                                        .to_owned(),
                                );
                            }
                        }
                        pairs
                    })
                    .unwrap_or_default();
                let id = server.push("shellkit", &title, &body, actions);
                log!("[m5] notify aplicado id={id}");
                Ok(serde_json::json!({ "id": id }))
            }),
        );
    }
    {
        let notifications = notifications.clone();
        shell_state.register_method(
            "notifications.dismiss",
            Arc::new(move |_state, params| {
                let Some(id) = params.get("id").and_then(|value| value.as_u64()) else {
                    return Err(RpcErr::new("invalid_params", "id ausente"));
                };
                let Some((server, owned)) = notifications
                    .lock()
                    .expect("célula de notificações")
                    .clone()
                else {
                    return Err(RpcErr::new(
                        "unsupported",
                        "sem servidor de notificações nesta sessão",
                    ));
                };
                if !owned {
                    return Err(RpcErr::new(
                        "unsupported",
                        "servidor de notificações de outra sessão",
                    ));
                }
                let id = id as u32;
                server
                    .remove(id)
                    .map_err(|_| RpcErr::new("not_found", "notificação inexistente"))?;
                shellkit_services::spawn_emit_closed(server, id);
                Ok(serde_json::json!({ "accepted": true }))
            }),
        );
    }
    {
        let notifications = notifications.clone();
        shell_state.register_method(
            "notifications.invoke",
            Arc::new(move |_state, params| {
                let Some(id) = params.get("id").and_then(|value| value.as_u64()) else {
                    return Err(RpcErr::new("invalid_params", "id ausente"));
                };
                let Some(action) = params.get("action").and_then(|value| value.as_str()) else {
                    return Err(RpcErr::new("invalid_params", "action ausente"));
                };
                let Some((server, owned)) = notifications
                    .lock()
                    .expect("célula de notificações")
                    .clone()
                else {
                    return Err(RpcErr::new(
                        "unsupported",
                        "sem servidor de notificações nesta sessão",
                    ));
                };
                if !owned {
                    return Err(RpcErr::new(
                        "unsupported",
                        "servidor de notificações de outra sessão",
                    ));
                }
                let id = id as u32;
                if !server.has(id) {
                    return Err(RpcErr::new("not_found", "notificação inexistente"));
                }
                shellkit_services::spawn_emit_action(server, id, action.to_owned());
                Ok(serde_json::json!({ "accepted": true }))
            }),
        );
    }
    {
        let notifications = notifications.clone();
        shell_state.register_method(
            "notifications.clear",
            Arc::new(move |_state, _params| {
                let Some((server, owned)) = notifications
                    .lock()
                    .expect("célula de notificações")
                    .clone()
                else {
                    return Err(RpcErr::new(
                        "unsupported",
                        "sem servidor de notificações nesta sessão",
                    ));
                };
                if !owned {
                    return Err(RpcErr::new(
                        "unsupported",
                        "servidor de notificações de outra sessão",
                    ));
                }
                let ids = server.remove_all();
                let cleared = ids.len();
                for id in ids {
                    shellkit_services::spawn_emit_closed(server.clone(), id);
                }
                Ok(serde_json::json!({ "cleared": cleared }))
            }),
        );
    }
    {
        let notifications = notifications.clone();
        shell_state.register_method(
            "notifications.setDnd",
            Arc::new(move |_state, params| {
                let Some(dnd) = params.get("dnd").and_then(|value| value.as_bool()) else {
                    return Err(RpcErr::new("invalid_params", "dnd ausente"));
                };
                let Some((server, owned)) = notifications
                    .lock()
                    .expect("célula de notificações")
                    .clone()
                else {
                    return Err(RpcErr::new(
                        "unsupported",
                        "sem servidor de notificações nesta sessão",
                    ));
                };
                if !owned {
                    return Err(RpcErr::new(
                        "unsupported",
                        "servidor de notificações de outra sessão",
                    ));
                }
                // Estado do próprio servidor (não há método D-Bus para isso);
                // o snapshot o publica no próximo ciclo.
                server.set_dnd(dnd);
                log!("[m5] dnd={dnd} (servidor próprio)");
                Ok(serde_json::json!({ "dnd": dnd }))
            }),
        );
    }
    {
        // power-profiles-daemon: nesta máquina o UPower 1.90.9 NÃO tem
        // SetProfile/GetProfiles (introspecção 2026-12-15); o perfil vive em
        // `net.hadess.PowerProfiles.ActiveProfile` (writable), a mesma fonte
        // que a leitura do S5. O daemon é a fonte de verdade: perfil
        // desconhecido ele recusa. `block_on` numa ação de usuário (rara,
        // 1–2 idas e voltas) mantém o erro tipado honesto: `accepted` só
        // depois que o daemon aceita.
        shell_state.register_method(
            "power.setProfile",
            Arc::new(|state, params| {
                let Some(profile) = params.get("profile").and_then(|value| value.as_str()) else {
                    return Err(RpcErr::new("invalid_params", "profile ausente"));
                };
                match shellkit_services::set_power_profile_blocking(profile) {
                    Ok(applied) => {
                        log!("[m5] power.setProfile aplicado e relido profile={applied}");
                        publish_power_profile(state, &applied);
                        Ok(serde_json::json!({ "accepted": true, "profile": applied }))
                    }
                    Err(shellkit_services::PowerProfileError::Refused(message)) => {
                        Err(RpcErr::new(
                            "not_found",
                            format!("power-profiles-daemon recusou o perfil: {message}"),
                        ))
                    }
                    Err(shellkit_services::PowerProfileError::Unavailable(message)) => {
                        Err(RpcErr::new(
                            "unsupported",
                            format!("power-profiles-daemon indisponível: {message}"),
                        ))
                    }
                }
            }),
        );
    }
    // ADR-0023: resposta do diálogo web a uma requisição de FileChooser.
    // `{ id, paths: [absolutos] }` escolhe; `{ id, cancel: true }` cancela
    // (resposta 1); id inexistente ⇒ `not_found`; sem backend ⇒
    // `unsupported`. `paths` vazio sem cancel ⇒ `invalid_params` (o shell
    // deve cancelar em vez de escolher nada — honesto).
    {
        let portal = portal.clone();
        shell_state.register_method(
            "portal.answer",
            Arc::new(move |_state, params| {
                let Some(queue) = portal.lock().expect("célula de portal").clone() else {
                    return Err(RpcErr::new(
                        "unsupported",
                        "sem backend de portais nesta sessão",
                    ));
                };
                let Some(id) = params.get("id").and_then(|value| value.as_u64()) else {
                    return Err(RpcErr::new("invalid_params", "id ausente"));
                };
                let cancel = params
                    .get("cancel")
                    .and_then(|value| value.as_bool())
                    .unwrap_or(false);
                let id = id as u32;
                let answered = if cancel {
                    queue.answer(id, shellkit_services::FileAnswer::Canceled)
                } else {
                    let paths: Vec<String> = params
                        .get("paths")
                        .and_then(|value| value.as_array())
                        .map(|entries| {
                            entries
                                .iter()
                                .filter_map(|entry| entry.as_str().map(String::from))
                                .collect()
                        })
                        .unwrap_or_default();
                    if paths.is_empty() {
                        return Err(RpcErr::new(
                            "invalid_params",
                            "paths vazios sem cancel: o shell deve cancelar a requisição",
                        ));
                    }
                    // Filtro escolhido no diálogo (opcional): o mesmo objeto
                    // publicado em `portal.request.filters` volta ecoado;
                    // vira `current_filter` nos results do portal.
                    let filter = match params.get("filter") {
                        Some(value) if !value.is_null() => {
                            match serde_json::from_value::<shellkit_services::FileFilter>(
                                value.clone(),
                            ) {
                                Ok(filter) => Some(filter),
                                Err(_) => {
                                    return Err(RpcErr::new(
                                        "invalid_params",
                                        "filter malformado (esperado {name, patterns})",
                                    ));
                                }
                            }
                        }
                        _ => None,
                    };
                    queue.answer(id, shellkit_services::FileAnswer::Chosen(paths, filter))
                };
                if answered {
                    log!("[m5] portal.answer aplicado id={id} cancel={cancel}");
                    Ok(serde_json::json!({ "accepted": true }))
                } else {
                    Err(RpcErr::new(
                        "not_found",
                        "requisição de portal inexistente ou já respondida",
                    ))
                }
            }),
        );
    }
    // M5 passo 7: clipboard. `copy`/`clear` viram comandos aplicados no loop
    // (o compositor vira fonte da seleção Wayland); `paste` devolve o que o
    // snapshot publica — conteúdo próprio; seleção alheia é opt-in (passo
    // de portais), e clientes colam da nossa seleção nativamente.
    {
        let commands = commands.clone();
        shell_state.register_method(
            "clipboard.copy",
            Arc::new(move |_state, params| {
                // Contrato de packages/core/src/actions.ts:216 — o catalog
                // envia `{ content, mimetype }`; ler `text` copiava vazio.
                let text = clipboard_copy_text(&params).unwrap_or_default();
                queue(&commands, WebCommand::ClipboardCopy { text });
                Ok(serde_json::json!({ "accepted": true }))
            }),
        );
    }
    {
        let commands = commands.clone();
        shell_state.register_method(
            "clipboard.clear",
            Arc::new(move |_state, _params| {
                queue(&commands, WebCommand::ClipboardClear);
                Ok(serde_json::json!({ "accepted": true }))
            }),
        );
    }
    // ADR-0022: arraste do desktop para apps. Só texto; o loop valida o
    // botão físico pressionado antes de instalar o grab (nunca grab zumbi).
    {
        let commands = commands.clone();
        shell_state.register_method(
            "dnd.startDrag",
            Arc::new(move |_state, params| {
                let text = dnd_start_text(&params).unwrap_or_default();
                queue(&commands, WebCommand::ServerDrag { text });
                Ok(serde_json::json!({ "accepted": true }))
            }),
        );
    }
    shell_state.register_method(
        "clipboard.paste",
        Arc::new(move |state, _params| {
            let snapshot = state.snapshot();
            let content = snapshot
                .get("clipboard")
                .and_then(|clipboard| clipboard.get("content"))
                .cloned()
                .unwrap_or(serde_json::Value::Null);
            Ok(serde_json::json!({ "content": content }))
        }),
    );
    // M5 passo 6: clique no item de tray. `call_noreply` no item — um clique
    // nunca espera o aplicativo; sem token xdg-activation nesta fase.
    {
        let tray = tray.clone();
        shell_state.register_method(
            "tray.activate",
            Arc::new(move |_state, params| {
                let id = id_param(&params);
                let action = params
                    .get("action")
                    .and_then(|value| value.as_str())
                    .unwrap_or("primary")
                    .to_string();
                let guard = tray.lock().expect("célula do tray");
                let Some(service) = guard.as_ref() else {
                    return Err(RpcErr::new("unsupported", "sem host de tray nesta sessão"));
                };
                if !service.owned {
                    return Err(RpcErr::new(
                        "unsupported",
                        "watcher de tray de outra sessão",
                    ));
                }
                if service.activate(&id, &action).is_ok() {
                    Ok(serde_json::json!({ "accepted": true }))
                } else {
                    Err(RpcErr::new("not_found", "item de tray inexistente"))
                }
            }),
        );
    }
    {
        let commands = commands.clone();
        shell_state.register_method(
            "surface_placements",
            Arc::new(move |_state, params| {
                let matrix: Vec<f64> = params
                    .get("outputToLocal")
                    .and_then(|v| v.as_array())
                    .map(|values| values.iter().filter_map(|v| v.as_f64()).take(6).collect())
                    .unwrap_or_default();
                let array: [f64; 6] = matrix
                    .try_into()
                    .map_err(|_| RpcErr::new("bad_placement", "matriz inválida"))?;
                let placement = SurfacePlacement {
                    window_id: id_param(&params),
                    visual_only: bool_param(&params, "visualOnly", true),
                    frame_id: params.get("frame_id").and_then(|v| v.as_u64()).unwrap_or(0),
                    output_to_local: array,
                };
                queue(&commands, WebCommand::Placement(placement));
                Ok(serde_json::json!({ "queued": true }))
            }),
        );
    }
    {
        let commands = commands.clone();
        shell_state.register_method(
            "shell.restart",
            Arc::new(move |_state, _params| {
                queue(&commands, WebCommand::Restart);
                Ok(serde_json::json!({ "accepted": true }))
            }),
        );
    }
}

// ---------------------------------------------------------------------------
// main
// ---------------------------------------------------------------------------

fn spawn_children(socket_name: &str) -> Vec<Child> {
    let mut children = Vec::new();
    let Ok(spec) = std::env::var("SHELLKIT_SPAWN") else {
        return children;
    };
    for command in spec.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let mut parts = command.split_whitespace();
        let Some(bin) = parts.next() else {
            continue;
        };
        let args: Vec<&str> = parts.collect();
        let mut command = Command::new(bin);
        command
            .args(&args)
            .env("WAYLAND_DISPLAY", socket_name)
            .env("XDG_SESSION_TYPE", "wayland")
            .env_remove("WAYLAND_SOCKET")
            .env_remove("DISPLAY");
        if std::env::var_os("SHELLKIT_SPAWN_LOG").is_none() {
            command.stdout(Stdio::null()).stderr(Stdio::null());
        }
        match command.spawn() {
            Ok(child) => {
                log!("[p1] spawn bin={bin} args={args:?} wayland={socket_name}");
                children.push(child);
            }
            Err(err) => log!("[p1] spawn-failed bin={bin} err={err}"),
        }
    }
    children
}

#[derive(Debug, PartialEq, Eq)]
struct Cli {
    mode: String,
    desktop: Option<PathBuf>,
}

/// CLI comum aos backends. `session` compartilha a seleção de assets, embora
/// o backend de sessão real só chegue no M4; main recusa esse modo honestamente.
fn parse_args(args: &[String]) -> Result<Cli, String> {
    let mut mode: Option<String> = None;
    let mut desktop: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--desktop" => {
                if desktop.is_some() {
                    return Err("--desktop foi informado mais de uma vez".into());
                }
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| "--desktop exige um diretório dist".to_string())?;
                if value.starts_with('-') {
                    return Err("--desktop exige um diretório dist".into());
                }
                let root = PathBuf::from(value)
                    .canonicalize()
                    .map_err(|err| format!("--desktop {value}: {err}"))?;
                if !root.is_dir() {
                    return Err(format!("--desktop {} não é um diretório", root.display()));
                }
                if !root.join("index.html").is_file() {
                    return Err(format!(
                        "--desktop {} precisa conter index.html (execute o build de produção)",
                        root.display()
                    ));
                }
                desktop = Some(root);
            }
            option if option.starts_with('-') => {
                return Err(format!(
                    "opção desconhecida: {option} (uso: shellkitd [nested|session|trace] [--desktop <dist>])"
                ));
            }
            positional => {
                if mode.replace(positional.to_string()).is_some() {
                    return Err(format!("modo informado mais de uma vez: {positional}"));
                }
            }
        }
        index += 1;
    }
    let mode = mode.unwrap_or_else(|| "nested".to_string());
    if !matches!(mode.as_str(), "nested" | "session" | "trace") {
        return Err(format!(
            "modo desconhecido: {mode} (use nested, session ou trace)"
        ));
    }
    Ok(Cli { mode, desktop })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    START.set(Instant::now()).ok();
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("erro instalando provedor de criptografia");

    let args: Vec<String> = std::env::args().skip(1).collect();
    let cli = parse_args(&args)?;
    let mode = cli.mode.as_str();

    let socket_name = std::env::var("SHELLKIT_SOCKET").unwrap_or_else(|_| "shellkit-0".to_string());
    let assets = cli.desktop.clone().unwrap_or_default();
    let asset_description = cli
        .desktop
        .as_ref()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "welcome embutido".to_string());
    let url = url::Url::parse("shell://app/index.html")?;

    let commands: Arc<Mutex<Vec<WebCommand>>> = Arc::new(Mutex::new(Vec::new()));
    let catalog = Arc::new(AppCatalog::discover());
    // M5 passo 6: o RPC `tray.activate` usa o serviço que a thread de
    // serviços cria mais abaixo; a célula é preenchida pela thread.
    let tray_cell: Arc<Mutex<Option<Arc<shellkit_services::TrayService>>>> =
        Arc::new(Mutex::new(None));
    // M5 passo 7: as ações de notificação (RPCs abaixo) usam o servidor que a
    // thread de serviços cria mais abaixo; a célula é preenchida pela thread.
    let notifications_cell: NotificationsCell = Arc::new(Mutex::new(None));
    // ADR-0023: o RPC `portal.answer` usa a fila de portais criada na thread
    // de serviços; a célula é preenchida pela thread (fila, owned).
    let portal_cell: Arc<Mutex<Option<Arc<shellkit_services::PortalQueue>>>> =
        Arc::new(Mutex::new(None));
    log!("[p1] apps XDG descobertos={}", catalog.snapshot().all.len());
    // P1 não tem greeter/lock: a senha de session.authenticate é um placeholder
    // não usado (o segredo real chega no M6, com zeroize já implementado).
    let shell_state = if cli.desktop.is_some() {
        ShellState::new(assets, "p1-placeholder")
    } else {
        ShellState::new_embedded(include_str!("welcome.html"), "p1-placeholder")
    };
    register_rpc(
        &shell_state,
        &commands,
        &catalog,
        &socket_name,
        tray_cell.clone(),
        notifications_cell.clone(),
        portal_cell.clone(),
    );

    let event_loop: calloop::EventLoop<'static, ()> =
        calloop::EventLoop::try_new().expect("calloop");
    let metrics = Arc::new(metrics::MetricsCollector::new(16_666_667));
    let (mut backend, winit_evt) = if mode == "session" {
        let drm = session::DrmBackend::new(&event_loop.handle(), metrics.clone())?;
        (OutputBackend::Drm(drm), None)
    } else {
        let (backend, winit_evt) =
            winit::init::<GlesRenderer>().map_err(|err| format!("winit init: {err}"))?;
        backend.window().set_cursor_visible(false);
        (OutputBackend::Nested(backend), Some(winit_evt))
    };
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
    log!("[p1] EGL compartilhado OK; texture={}", ctx.texture_id());

    let provider = Rc::new(RefCell::new(ExternalImageProvider::new()));
    let provider_api: Rc<RefCell<dyn EmbedderExternalImageProvider>> = provider.clone();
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

    let drm_render_node = backend.drm_render_node();
    let (dmabuf_formats, default_feedback) = {
        let renderer: &GlesRenderer = backend.renderer();
        (
            renderer.dmabuf_formats().into_iter().collect::<Vec<_>>(),
            dmabuf_default_feedback(renderer, drm_render_node.as_deref()),
        )
    };
    let compositor = Compositor::new(
        &socket_name,
        "shellkit-seat",
        if mode == "session" {
            "shellkit-drm"
        } else {
            "shellkit-nested"
        },
        (window_size.w, window_size.h),
        dmabuf_formats,
        default_feedback,
        500,
        30,
    )?;
    log!("[p1] socket wayland={socket_name}");

    // Commits de cliente chegam ao calloop na hora: o fd do event loop
    // Wayland (`wl_event_loop_get_fd`, via `Display::as_fd`; padrão anvil
    // `Generic(display, READ)`) desperta o poll. Com a fila cheia, o loop DRM
    // dorme nesse poll; commit ou flip acorda a próxima composição sem espera
    // síncrona de vblank. O callback é no-op: drenar é do dono do compositor.
    let commit_fd = compositor.commit_poll_fd()?;
    event_loop
        .handle()
        .insert_source(
            calloop::generic::Generic::new(
                commit_fd,
                calloop::Interest::READ,
                calloop::Mode::Level,
            ),
            |_, _, _| Ok(calloop::PostAction::Continue),
        )
        .map_err(|err| format!("registrar fonte de commit wayland: {err}"))?;

    let delegate = Rc::new(ShellDelegate {
        load_status: Cell::new(None),
        installed_epoch: Cell::new(0),
        installed_epoch_count: Cell::new(0),
        cursor: Cell::new(Cursor::Default),
        crashed: Cell::new(false),
        navigation_denied: Cell::new(0),
    });
    let webview = WebViewBuilder::new(&servo, ctx.clone() as Rc<dyn RenderingContext>)
        .delegate(delegate.clone())
        .url(url.clone())
        .build();

    let output_size = (window_size.w as f64, window_size.h as f64);
    let mut model = WindowModel::new(output_size);
    model.set_outputs(
        backend
            .output_rects()
            .into_iter()
            .map(|(x, y, w, h)| {
                LogicalRect::new(f64::from(x), f64::from(y), f64::from(w), f64::from(h))
            })
            .collect(),
    );
    // M5 passo 3: snapshot inicial não bloqueante; a thread de serviços
    // faz a primeira leitura real e envia pelo canal. Isso evita travar
    // o boot em timeouts de ativação D-Bus (ex.: org.bluez 25 s).
    let initial_services = shellkit_services::Snapshot::loading();
    let (service_tx, service_rx) = mpsc::channel();
    let (capture_tx, capture_rx) = mpsc::channel::<shellkit_services::CaptureRequest>();
    let tray_for_thread = tray_cell.clone();
    let notifications_for_thread = notifications_cell.clone();
    let portal_for_thread = portal_cell.clone();
    let shell_state_for_portal = shell_state.clone();
    let (audio_refresh_tx, audio_refresh_rx) = mpsc::channel::<u64>();
    match shellkit_services::start_audio_watcher(audio_refresh_tx.clone()) {
        Ok(()) => log!("[m5] audio watcher: pactl subscribe ativo"),
        Err(error) => log!("[m5] audio watcher indisponível: {error}"),
    }
    std::thread::spawn(move || {
        // Servidor de notificações na sessão (M5 passo 6). Se o nome já tem
        // dono (GNOME em dev), `owned=false` e o domínio segue indisponível
        // para a web — nunca publicamos a lista de outra sessão.
        let notifications = match shellkit_services::start_notifications_service() {
            Ok(service) => {
                log!("[m5] notifications server: owned={}", service.owned);
                Some(service)
            }
            Err(error) => {
                log!("[m5] notifications server indisponível: {error}");
                None
            }
        };
        // As ações de notificação (RPCs) usam o MESMO estado por Arc; a
        // célula também diz se o nome é nosso (`owned`).
        *notifications_for_thread
            .lock()
            .expect("célula de notificações") = notifications
            .as_ref()
            .map(|service| (service.server.clone(), service.owned));
        // Fase 1e: `Notify`/`Close`/`clear`/DND publicam o domínio no ato,
        // pelo mesmo canal de atualizações — o loop principal aplica no
        // próximo frame, sem esperar o ciclo de 3 s do `collect()`.
        if let Some(service) = &notifications {
            if service.owned {
                let tx = service_tx.clone();
                let owner = service.owner.clone();
                let server = service.server.clone();
                service.server.set_change_listener(Some(Arc::new(move || {
                    let _ = tx.send(shellkit_services::ServiceUpdate::notifications(
                        owner.clone(),
                        server.active(),
                        server.dnd(),
                    ));
                })));
            } else {
                log!("[m5] notifications listener desligado: nome não é nosso");
            }
        }
        let tray = match shellkit_services::start_tray_service() {
            Ok(service) => {
                log!("[m5] tray watcher: owned={}", service.owned);
                Some(Arc::new(service))
            }
            Err(error) => {
                log!("[m5] tray watcher indisponível: {error}");
                None
            }
        };
        *tray_for_thread.lock().expect("célula do tray") = tray.clone();
        // ADR-0023: backend de portais na sessão. Só publica requisições
        // (evento `portal.request` para a web) quando o nome do backend é
        // nosso; sem ele, nenhum diálogo chega (no-op honesto). O canal de
        // captura (T4) liga o backend Screenshot ao loop principal.
        let portal = match shellkit_services::start_portal_service_with_capture(Some(capture_tx)) {
            Ok(service) if service.owned => {
                service.queue.set_listening(true);
                let shell_state_for_withdraw = shell_state_for_portal.clone();
                service
                    .queue
                    .set_withdraw_listener(Some(Box::new(move |id| {
                        shell_state_for_withdraw
                            .push_event("portal.withdraw", serde_json::json!({ "id": id }));
                    })));
                service.queue.set_listener(Some(Box::new(move |request| {
                    shell_state_for_portal.push_event(
                        "portal.request",
                        serde_json::json!({
                            "id": request.id,
                            "appId": request.app_id,
                            "mode": request.mode,
                            "title": request.title,
                            "filters": request.filters,
                            "currentFilter": request.current_filter,
                        }),
                    );
                })));
                Some(service)
            }
            Ok(_) => {
                log!("[m5] portal backend sem o nome (outro dono)");
                None
            }
            Err(error) => {
                log!("[m5] portal backend indisponível: {error}");
                None
            }
        };
        // A conexão do serviço precisa ficar VIVA na thread (como
        // notifications/tray): guardar só a fila derrubaria o D-Bus e
        // liberaria o nome do backend.
        *portal_for_thread.lock().expect("célula de portal") =
            portal.as_ref().map(|service| service.queue.clone());
        // Fase 1f: o portal Settings responde desde o boot. `gsettings` é
        // síncrono e barato; ler o tema ANTES do primeiro `collect()` evita
        // que o frontend caia em backends GNOME/GTK ausentes e espere por eles
        // enquanto os domínios D-Bus carregam.
        let mut last_scheme = shellkit_services::read_theme()
            .data
            .map(|data| data.scheme.clone());
        if let Some(service) = &portal {
            match shellkit_services::update_settings(&service.settings, last_scheme.clone()) {
                Ok(()) => log!("[m5] settings portal boot: scheme={last_scheme:?}"),
                Err(error) => log!("[m5] settings portal boot: {error}"),
            }
        }
        loop {
            // Fase 1d: cada domínio viaja sozinho e é publicado pelo loop
            // principal no ato da chegada, sem esperar o ciclo inteiro.
            let mut scheme_from_collect: Option<String> = None;
            for mut update in shellkit_services::collect_updates() {
                match &mut update {
                    shellkit_services::ServiceUpdate::Notifications(service) => {
                        if let (Some(data), Some(server)) = (service.data.as_mut(), &notifications)
                        {
                            data.owned_by_shellkit = server.owned;
                            data.list = server.server.active();
                            data.dnd = server.server.dnd();
                        }
                    }
                    shellkit_services::ServiceUpdate::Tray(service) => {
                        if let Some(data) = service.data.as_mut() {
                            if let Some(watcher) = &tray {
                                data.owned_by_shellkit = watcher.owned;
                                data.items = watcher.read_items();
                            }
                        } else {
                            log!(
                                "[m5] tray merge: serviço sem leitura (status={:?})",
                                service.status
                            );
                        }
                    }
                    shellkit_services::ServiceUpdate::Theme(service) => {
                        scheme_from_collect = service.data.as_ref().map(|data| data.scheme.clone());
                    }
                    _ => {}
                }
                if service_tx.send(update).is_err() {
                    return; // canal fechado: o processo está saindo
                }
            }
            // T2: o portal Settings reflete o tema realmente lido; mudança
            // emite SettingChanged só das chaves que se moveram. Tema
            // indisponível ⇒ esquema None (nenhuma chave servida).
            if let Some(service) = &portal {
                let scheme = scheme_from_collect;
                if scheme != last_scheme {
                    match shellkit_services::update_settings(&service.settings, scheme.clone()) {
                        Ok(()) => log!("[m5] settings portal: scheme={scheme:?}"),
                        Err(error) => log!("[m5] settings portal: {error}"),
                    }
                    last_scheme = scheme;
                }
            }
            // O watcher de áudio acelera a próxima leitura após mudanças reais;
            // o timeout de 3 s continua como ressincronização se `subscribe` cair.
            if audio_refresh_rx.try_iter().next().is_some() {
                continue;
            }
            std::thread::sleep(Duration::from_secs(3));
        }
    });
    let mut shell = Shell {
        backend,
        winit_evt,
        event_loop,
        servo,
        webview,
        delegate,
        provider,
        frame_clock,
        ctx,
        compositor,
        smithay_tex: None,
        router: InputRouter::default(),
        model,
        catalog,
        surface_to_id: HashMap::new(),
        commands,
        shell_state: shell_state.clone(),
        url,
        host_inputs: Vec::new(),
        modifiers: KeyModifiers::default(),
        pressed_keys: HashMap::new(),
        pressed_buttons: BTreeSet::new(),
        repeat_key: None,
        repeat_next: Instant::now(),
        last_pointer: None,
        pending_pointer: None,
        pointer_over_client: false,
        interactive_grab: None,
        legacy_move_configure: false,
        input_serial: 1,
        frames_presented: 0,
        last_submit: None,
        published_this_frame: Vec::new(),
        services: initial_services,
        service_rx,
        capture_rx,
        clipboard_content: None,
        clipboard_mimetypes: Vec::new(),
        pending_events: Vec::new(),
        state_dirty: true,
        emergency_visible: false,
        restart_count: 0,
        quit: false,
        children: Vec::new(),
        metrics,
        last_input_ns: None,
        last_commit_ns: None,
    };
    let initial_snapshot = shell.root_snapshot();
    log!(
        "[m5] initial service snapshot: {}",
        serde_json::json!({
            "brightness": initial_snapshot.get("brightness"),
            "connectivity": initial_snapshot.get("connectivity"),
            "audio": initial_snapshot.get("audio"),
            "power": initial_snapshot.get("power"),
            "wifi": initial_snapshot.get("wifi"),
        })
    );
    shell.shell_state.set_snapshot(initial_snapshot);

    // Espera o load da página (pump contínuo — lição S2: nunca dormir sem pump).
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        if let Err(err) = shell
            .event_loop
            .dispatch(Duration::from_millis(10), &mut ())
        {
            return Err(format!("dispatch: {err}").into());
        }
        shell.servo.spin_event_loop();
        shell.compositor.flush();
        if matches!(shell.delegate.load_status.get(), Some(LoadStatus::Complete)) {
            break;
        }
        if Instant::now() > deadline {
            return Err("timeout no load de shell://app/index.html".into());
        }
    }
    log!("[p1] load Complete assets={asset_description}");

    shell.children = spawn_children(&socket_name);

    if let Ok(capture) = std::env::var("SHELLKIT_CAPTURE") {
        shell.run_for(Duration::from_secs(1));
        if cli.desktop.is_none() {
            let welcome_probe = shell.eval_js(
                "document.body.textContent.includes('nenhum desktop carregado')&&document.body.textContent.includes('examples/minimal/dist')&&document.body.textContent.includes('examples/from-scratch/dist')",
                Duration::from_secs(5),
            );
            log!("[p1] welcome-conteudo={welcome_probe:?}");
            let welcome_ok = welcome_probe.is_ok_and(|value| value == JSValue::Boolean(true));
            if !welcome_ok {
                screenshot(&mut shell, &capture);
                return Err("welcome embutido não explica o estado e os dois comandos".into());
            }
            let _ = shell.eval_js(
                "window.location.href='https://example.com/'; 'navegacao-externa-solicitada'",
                Duration::from_secs(5),
            );
            shell.run_for(Duration::from_millis(300));
            if shell.delegate.navigation_denied.get() == 0 {
                return Err("welcome permitiu navegação externa".into());
            }
            log!("[p1] welcome sem desktop + navegação externa negada: OK");
        }
        screenshot(&mut shell, &capture);
        if cfg!(feature = "dev-screenshot") && !std::path::Path::new(&capture).is_file() {
            return Err(format!("captura não foi criada: {capture}").into());
        }
        return Ok(());
    }

    if mode == "trace" {
        log!("[p1] ===== no-readback-runtime (10s) =====");
        if std::env::var_os("NO_READBACK_SELFTEST").is_some() {
            let _ = shell.ctx.make_current();
            let _ = shell.ctx.gleam_gl_api().read_pixels(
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
                    shell.ctx.glow_gl_api().as_ref(),
                    0,
                    0,
                    1,
                    1,
                    gleam::gl::RGBA,
                    gleam::gl::UNSIGNED_BYTE,
                    glow::PixelPackData::Slice(Some(&mut pixel)),
                );
            }
            log!("[p1] controle-negativo leituras 1x1 gleam+glow executadas");
        }
        shell.run_for(Duration::from_secs(10));
        log!(
            "[p1] no-readback-runtime-FIM submits={} commits={}",
            shell.frames_presented,
            shell.total_commits()
        );
        return Ok(());
    }

    if std::env::var("SHELLKIT_PROOF").is_ok_and(|name| name == "move") {
        shell.run_move_proof()?;
        return Ok(());
    }
    if std::env::var("SHELLKIT_PROOF").is_ok_and(|name| name == "notifications") {
        shell.run_notification_proof()?;
        return Ok(());
    }
    if std::env::var("SHELLKIT_PROOF").is_ok_and(|name| name == "wifi-connect") {
        shell.run_wifi_connect_proof()?;
        return Ok(());
    }
    if std::env::var_os("SHELLKIT_PROOF").is_some() {
        shell.run_proof()?;
        log!(
            "[p1] fim prova frames={} janelas={} restarts={}",
            shell.frames_presented,
            shell.model.ids().len(),
            shell.restart_count
        );
        return Ok(());
    }

    shell.metrics.begin_measurement();
    match std::env::var("SHELLKIT_SECONDS") {
        Ok(secs) => {
            let secs: u64 = secs.parse().map_err(|_| "SHELLKIT_SECONDS inválido")?;
            shell.run_for(Duration::from_secs(secs));
            log!(
                "[p1] fim scriptado frames={} janelas={} restarts={}",
                shell.frames_presented,
                shell.model.ids().len(),
                shell.restart_count
            );
        }
        Err(_) => {
            log!(
                "[p1] modo interativo: Ctrl+Shift+Q encerra (nested também aceita fechar a janela)"
            );
            while !shell.quit {
                shell.frame_once();
            }
        }
    }
    shell.metrics.log_summary();
    log!("[p1] metrics_json={}", shell.metrics.to_json());
    log!("[p1] encerrado frames={}", shell.frames_presented);
    Ok(())
}

#[cfg(test)]
mod presentation_tests {
    use super::{NESTED_SERVO_TEXTURE_TRANSFORM, SERVO_TEXTURE_TRANSFORM};
    use smithay::utils::{Physical, Point, Size, Transform};

    #[test]
    fn textura_servo_inverte_somente_y_na_amostragem() {
        assert_eq!(SERVO_TEXTURE_TRANSFORM, Transform::Flipped180);
        let output = Size::<i32, Physical>::from((1920, 1080));
        assert_eq!(
            SERVO_TEXTURE_TRANSFORM
                .transform_point_in(Point::<i32, Physical>::from((40, 20)), &output),
            Point::from((40, 1060))
        );
        assert_eq!(
            SERVO_TEXTURE_TRANSFORM
                .transform_point_in(Point::<i32, Physical>::from((1800, 1040)), &output),
            Point::from((1800, 40))
        );
    }

    #[test]
    fn textura_servo_nested_nao_herda_inversao_do_drm() {
        assert_eq!(NESTED_SERVO_TEXTURE_TRANSFORM, Transform::Normal);
        assert_eq!(SERVO_TEXTURE_TRANSFORM, Transform::Flipped180);
    }
}

#[cfg(test)]
mod cli_tests {
    use super::{drm_render_node_dev, parse_args, Cli};
    use std::path::Path;
    use std::path::PathBuf;

    #[test]
    fn stat_de_caminho_ausente_nao_da_device_de_feedback() {
        assert!(drm_render_node_dev(Path::new("/proc/self/inexistente-xyz")).is_none());
    }

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_string()).collect()
    }

    fn valid_dist() -> String {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("test-page")
            .display()
            .to_string()
    }

    #[test]
    fn sem_argumentos_seleciona_welcome_em_nested() {
        assert_eq!(
            parse_args(&[]).unwrap(),
            Cli {
                mode: "nested".into(),
                desktop: None,
            }
        );
    }

    #[test]
    fn desktop_compilado_vale_para_nested_e_session_em_qualquer_ordem() {
        let dist = valid_dist();
        for parsed in [
            parse_args(&args(&["nested", "--desktop", &dist])).unwrap(),
            parse_args(&args(&["--desktop", &dist, "session"])).unwrap(),
        ] {
            assert!(parsed.desktop.unwrap().join("index.html").is_file());
        }
    }

    #[test]
    fn recusa_opcao_incompleta_modo_invalido_e_dist_sem_index() {
        assert!(parse_args(&args(&["--desktop"])).is_err());
        assert!(parse_args(&args(&["unknown"])).is_err());
        assert!(parse_args(&args(&["--desktop", env!("CARGO_MANIFEST_DIR")])).is_err());
    }
}

#[cfg(test)]
mod rpc_service_tests {
    use super::{publish_service_update, register_rpc, AppCatalog, NotificationsCell, WebCommand};
    use shellkit_web::shell_protocol::ShellState;
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    fn state_with_commands() -> (Arc<ShellState>, Arc<Mutex<Vec<WebCommand>>>) {
        let state = ShellState::new("/tmp", "x");
        let commands: Arc<Mutex<Vec<WebCommand>>> = Arc::new(Mutex::new(Vec::new()));
        let catalog = Arc::new(AppCatalog::discover());
        let tray: Arc<Mutex<Option<Arc<shellkit_services::TrayService>>>> =
            Arc::new(Mutex::new(None));
        let notifications: NotificationsCell = Arc::new(Mutex::new(None));
        let portal: Arc<Mutex<Option<Arc<shellkit_services::PortalQueue>>>> =
            Arc::new(Mutex::new(None));
        register_rpc(
            &state,
            &commands,
            &catalog,
            "shellkit-test",
            tray,
            notifications,
            portal,
        );
        state.set_snapshot(serde_json::json!({
            "audio": { "present": true, "nodes": [], "streams": [] },
            "brightness": null,
        }));
        (state, commands)
    }

    fn state_with_services() -> Arc<ShellState> {
        state_with_commands().0
    }

    /// Estado com a célula de notificações exposta para o teste injetar um
    /// servidor próprio (sem bus: as emissões viram no-op).
    fn state_with_notifications() -> (Arc<ShellState>, NotificationsCell) {
        let state = ShellState::new("/tmp", "x");
        let commands: Arc<Mutex<Vec<WebCommand>>> = Arc::new(Mutex::new(Vec::new()));
        let catalog = Arc::new(AppCatalog::discover());
        let tray: Arc<Mutex<Option<Arc<shellkit_services::TrayService>>>> =
            Arc::new(Mutex::new(None));
        let notifications: NotificationsCell = Arc::new(Mutex::new(None));
        let portal: Arc<Mutex<Option<Arc<shellkit_services::PortalQueue>>>> =
            Arc::new(Mutex::new(None));
        register_rpc(
            &state,
            &commands,
            &catalog,
            "shellkit-test",
            tray,
            notifications.clone(),
            portal,
        );
        (state, notifications)
    }

    /// Estado com fila de portais injetada (escuta ativa, sem bus).
    fn state_with_portal() -> (Arc<ShellState>, Arc<shellkit_services::PortalQueue>) {
        let state = ShellState::new("/tmp", "x");
        let commands: Arc<Mutex<Vec<WebCommand>>> = Arc::new(Mutex::new(Vec::new()));
        let catalog = Arc::new(AppCatalog::discover());
        let tray: Arc<Mutex<Option<Arc<shellkit_services::TrayService>>>> =
            Arc::new(Mutex::new(None));
        let notifications: NotificationsCell = Arc::new(Mutex::new(None));
        let portal: Arc<Mutex<Option<Arc<shellkit_services::PortalQueue>>>> =
            Arc::new(Mutex::new(None));
        register_rpc(
            &state,
            &commands,
            &catalog,
            "shellkit-test",
            tray,
            notifications,
            portal.clone(),
        );
        let queue = Arc::new(shellkit_services::PortalQueue::default());
        queue.set_listening(true);
        *portal.lock().expect("célula de portal") = Some(queue.clone());
        (state, queue)
    }

    #[test]
    fn clipboard_copy_usa_a_chave_de_payload_do_catalogo() {
        // O JS envia `{ content, mimetype }` (actions.ts:216); ler `text`
        // copiava string vazia e nada colava em nenhum app.
        let (state, commands) = state_with_commands();
        let result = state
            .dispatch(
                "clipboard.copy",
                serde_json::json!({ "content": "shellkit clipboard OK", "mimetype": "text/plain" }),
            )
            .expect("rpc ok");
        assert_eq!(result["accepted"], true);
        let fila = commands.lock().expect("fila");
        assert_eq!(fila.len(), 1);
        match &fila[0] {
            WebCommand::ClipboardCopy { text } => assert_eq!(text, "shellkit clipboard OK"),
            outro => panic!("comando inesperado: {outro:?}"),
        }
    }

    #[test]
    fn dnd_start_drag_usa_a_chave_de_payload_do_catalogo() {
        // ADR-0022: o JS envia `{ text }` (actions.ts); chave divergente
        // arrastaria texto vazio para os apps.
        let (state, commands) = state_with_commands();
        let result = state
            .dispatch(
                "dnd.startDrag",
                serde_json::json!({ "text": "shellkit drag OK" }),
            )
            .expect("rpc ok");
        assert_eq!(result["accepted"], true);
        let fila = commands.lock().expect("fila");
        assert_eq!(fila.len(), 1);
        match &fila[0] {
            WebCommand::ServerDrag { text } => assert_eq!(text, "shellkit drag OK"),
            outro => panic!("comando inesperado: {outro:?}"),
        }
    }

    #[test]
    fn services_snapshot_devolve_os_dominios_publicados() {
        let state = state_with_services();
        let result = state
            .dispatch("services.snapshot", serde_json::json!({}))
            .expect("rpc ok");
        assert_eq!(
            result["audio"],
            serde_json::json!({ "present": true, "nodes": [], "streams": [] })
        );
        assert_eq!(result["brightness"], serde_json::json!(null));
        assert_eq!(result["power"], serde_json::json!(null));
    }

    #[test]
    fn acoes_de_escrita_rejeitam_com_unsupported() {
        let state = state_with_services();
        // Áudio saiu desta lista: OQ-10 escolheu `pactl` e os sete métodos
        // têm handler próprio abaixo.
        for method in ["brightness.set"] {
            let error = state
                .dispatch(method, serde_json::json!({}))
                .expect_err("ação de escrita deve recusar");
            assert_eq!(error.error.code, "unsupported");
        }
    }

    /// Reaplica exatamente o estado atual de dispositivos e streams e exige a
    /// releitura em cada RPC. Sem servidor, registra SKIP honesto e não inicia
    /// nenhum serviço nem muda áudio.
    #[test]
    fn audio_acoes_reaplicam_estado_atual_e_relê() {
        let Some(audio) = shellkit_services::read_audio().data else {
            println!("SKIP audio: servidor PulseAudio/PipeWire indisponível");
            return;
        };
        let Some(output) = audio
            .nodes
            .iter()
            .find(|node| node.kind == "output" && node.default)
        else {
            println!("SKIP audio: nenhuma saída no snapshot");
            return;
        };
        let state = state_with_services();
        state
            .dispatch(
                "audio.setVolume",
                serde_json::json!({ "node": output.id, "volume": output.volume }),
            )
            .expect("volume atual reaplicado");
        state
            .dispatch(
                "audio.mute",
                serde_json::json!({ "node": output.id, "muted": output.muted }),
            )
            .expect("mudo atual reaplicado");
        state
            .dispatch(
                "audio.setDefaultOutput",
                serde_json::json!({ "node": output.id }),
            )
            .expect("saída atual redefinida");
        if let Some(profile) = audio
            .nodes
            .iter()
            .find(|node| node.kind == "profile" && node.default)
        {
            state
                .dispatch(
                    "audio.setDefaultOutput",
                    serde_json::json!({ "node": profile.id }),
                )
                .expect("perfil ativo da placa reaplicado");
        }
        if let Some(input) = audio
            .nodes
            .iter()
            .find(|node| node.kind == "input" && node.default)
        {
            state
                .dispatch(
                    "audio.setDefaultInput",
                    serde_json::json!({ "node": input.id }),
                )
                .expect("entrada atual redefinida");
        }
        if let Some(stream) = audio
            .streams
            .iter()
            .find(|stream| !stream.node_id.is_empty())
        {
            state
                .dispatch(
                    "audio.setStreamVolume",
                    serde_json::json!({ "stream": stream.id, "volume": stream.volume }),
                )
                .expect("volume do stream reaplicado");
            state
                .dispatch(
                    "audio.setStreamMute",
                    serde_json::json!({ "stream": stream.id, "muted": stream.muted }),
                )
                .expect("mudo do stream reaplicado");
            state
                .dispatch(
                    "audio.moveStream",
                    serde_json::json!({ "stream": stream.id, "node": stream.node_id }),
                )
                .expect("rota atual do stream reaplicada");
        }
    }

    /// Sem servidor na célula (nested de dev: GNOME é o dono do nome), as
    /// cinco ações de notificação recusam com `unsupported` honesto.
    #[test]
    fn acoes_de_notificacao_sem_servidor_rejeitam_unsupported() {
        let (state, _cell) = state_with_notifications();
        for method in [
            "notifications.notify",
            "notifications.dismiss",
            "notifications.invoke",
            "notifications.clear",
            "notifications.setDnd",
        ] {
            let error = state
                .dispatch(
                    method,
                    serde_json::json!({"id": 1, "action": "x", "dnd": true, "title": "t"}),
                )
                .expect_err("sem servidor deve recusar");
            assert_eq!(error.error.code, "unsupported", "{method}");
        }
    }

    /// Com servidor próprio injetado (mesmo estado que o bus usa): notify
    /// cria, invoke exige id vivo, dismiss/clear removem e setDnd grava o
    /// flag. Emissões são no-op sem conexão (cobertas no teste de sessão real
    /// do crate de serviços).
    #[test]
    fn acoes_de_notificacao_no_servidor_proprio() {
        let (state, cell) = state_with_notifications();
        let server = shellkit_services::NotificationsServer::default();
        *cell.lock().expect("célula de notificações") = Some((server.clone(), true));

        let result = state
            .dispatch(
                "notifications.notify",
                serde_json::json!({"title": "T", "body": "B", "actions": [{"id": "ok", "label": "OK"}]}),
            )
            .expect("notify");
        let id = result["id"].as_u64().expect("id criado");
        assert_eq!(server.active()[0].actions, vec!["ok", "OK"]);

        let result = state
            .dispatch(
                "notifications.invoke",
                serde_json::json!({"id": id, "action": "ok"}),
            )
            .expect("invoke");
        assert_eq!(result["accepted"], true);
        let error = state
            .dispatch(
                "notifications.invoke",
                serde_json::json!({"id": 99, "action": "ok"}),
            )
            .expect_err("id inexistente");
        assert_eq!(error.error.code, "not_found");

        let result = state
            .dispatch("notifications.setDnd", serde_json::json!({"dnd": true}))
            .expect("setDnd");
        assert_eq!(result["dnd"], true);
        assert!(server.dnd());

        let result = state
            .dispatch("notifications.clear", serde_json::json!({}))
            .expect("clear");
        assert_eq!(result["cleared"], 1);
        assert!(server.active().is_empty());
        let error = state
            .dispatch("notifications.dismiss", serde_json::json!({"id": id}))
            .expect_err("clear removeu o id");
        assert_eq!(error.error.code, "not_found");
    }

    /// Ações Wi-Fi contra o NetworkManager REAL do sistema. A escrita usa o
    /// valor já ativo (idempotente); scan só é aceito quando o daemon o
    /// recebe, e a ausência de dispositivo deve ser `not_found`, nunca sucesso.
    #[test]
    fn network_wifi_acoes_no_networkmanager_real() {
        let Some(network) = shellkit_services::collect().network.data else {
            eprintln!("SKIP: NetworkManager indisponível no barramento do sistema");
            return;
        };
        let state = state_with_services();
        let error = state
            .dispatch("wifi.setEnabled", serde_json::json!({}))
            .expect_err("enabled ausente");
        assert_eq!(error.error.code, "invalid_params");

        let enabled = network.wireless_enabled;
        state.set_snapshot(serde_json::json!({
            "wifi": {
                "present": true,
                "enabled": !enabled,
                "networks": [],
                "active": null,
                "saved": [],
            }
        }));
        let result = state
            .dispatch("wifi.setEnabled", serde_json::json!({"enabled": enabled}))
            .expect("set idempotente de WirelessEnabled");
        assert_eq!(result["enabled"], enabled);
        assert_eq!(state.snapshot()["wifi"]["enabled"], enabled);
        assert!(
            state.events_since(0).iter().any(|event| {
                event.kind == "state.set"
                    && event.payload["op"] == "set"
                    && event.payload["path"] == serde_json::json!(["wifi", "enabled"])
                    && event.payload["value"] == serde_json::json!(enabled)
            }),
            "a UI deve receber state.set imediato com o valor relido"
        );
        let after = shellkit_services::collect()
            .network
            .data
            .expect("rede continua legível");
        assert_eq!(after.wireless_enabled, enabled);
        eprintln!("WirelessEnabled idempotente confirmado: {enabled}");
        if !enabled {
            eprintln!(
                "SKIP RequestScan: rádio desligado; parâmetros e toggle idempotente já verificados"
            );
            return;
        }

        let no_device = network
            .wifi
            .as_ref()
            .map(|wifi| !wifi.present)
            .unwrap_or(true);
        match state.dispatch("wifi.scan", serde_json::json!({})) {
            Ok(result) => {
                assert_eq!(result["requested"], true);
                eprintln!("RequestScan aceito pelo NetworkManager");
            }
            Err(error) if no_device && error.error.code == "not_found" => {
                eprintln!("RequestScan sem dispositivo: not_found honesto");
            }
            Err(error) => panic!("wifi.scan falhou: {error:?}"),
        }
    }

    /// Contrato de connect/disconnect sem mudar o estado da rede: parâmetros
    /// inválidos, SSID inexistente mesmo com senha (sem criar perfil) e
    /// desconexão sem rede ativa devem ser erros tipados, não sucesso falso.
    #[test]
    fn wifi_connect_disconnect_contrato_sem_mudar_rede() {
        let state = state_with_services();
        let error = state
            .dispatch("wifi.forget", serde_json::json!({}))
            .expect_err("ssid ausente em forget");
        assert_eq!(error.error.code, "invalid_params");
        let error = state
            .dispatch(
                "wifi.forget",
                serde_json::json!({"ssid": "__shellkit_rede_inexistente__"}),
            )
            .expect_err("perfil inexistente não deve ser apagado");
        assert_eq!(error.error.code, "not_found");

        let error = state
            .dispatch("wifi.connect", serde_json::json!({}))
            .expect_err("ssid ausente");
        assert_eq!(error.error.code, "invalid_params");

        let error = state
            .dispatch(
                "wifi.connect",
                serde_json::json!({
                    "ssid": "__shellkit_rede_inexistente__",
                    "password": "segredo-de-prova"
                }),
            )
            .expect_err("rede inexistente não deve ser criada");
        assert_eq!(error.error.code, "not_found");

        let error = state
            .dispatch(
                "wifi.connect",
                serde_json::json!({"ssid": "__shellkit_rede_inexistente__"}),
            )
            .expect_err("perfil salvo inexistente");
        assert_eq!(error.error.code, "not_found");

        let wifi = shellkit_services::collect()
            .network
            .data
            .and_then(|network| network.wifi);
        if wifi.is_some_and(|wifi| wifi.active.is_some()) {
            eprintln!("SKIP: há rede ativa; não desconectar sem aprovação");
        } else {
            let error = state
                .dispatch("wifi.disconnect", serde_json::json!({}))
                .expect_err("sem conexão ativa");
            assert_eq!(error.error.code, "not_found");
            eprintln!("Disconnect sem rede ativa: not_found honesto");
        }
    }

    /// Bluetooth: nomes e parâmetros do SDK, sem ligar rádio ou descoberta.
    #[test]
    fn bluetooth_acoes_exigem_parametros_sem_mudar_estado() {
        let state = state_with_services();
        let error = state
            .dispatch("bluetooth.setPowered", serde_json::json!({}))
            .expect_err("powered ausente");
        assert_eq!(error.error.code, "invalid_params");

        let error = state
            .dispatch("bluetooth.pair", serde_json::json!({}))
            .expect_err("id de pareamento ausente");
        assert_eq!(error.error.code, "invalid_params");
        let error = state
            .dispatch(
                "bluetooth.pair",
                serde_json::json!({"id": "dev1", "accepted": "sim"}),
            )
            .expect_err("resposta de pareamento não booleana");
        assert_eq!(error.error.code, "invalid_params");
        let error = state
            .dispatch("bluetooth.forget", serde_json::json!({}))
            .expect_err("id de despareamento ausente");
        assert_eq!(error.error.code, "invalid_params");

        state.set_snapshot(serde_json::json!({
            "bluetooth": {
                "present": true,
                "powered": false,
                "discovering": false,
                "devices": [],
            }
        }));
        super::publish_bluetooth_field(&state, "discovering", true);
        assert_eq!(state.snapshot()["bluetooth"]["discovering"], true);
        assert!(
            state.events_since(0).iter().any(|event| {
                event.kind == "state.set"
                    && event.payload["op"] == "set"
                    && event.payload["path"] == serde_json::json!(["bluetooth", "discovering"])
                    && event.payload["value"] == true
            }),
            "descoberta deve publicar state.set imediato"
        );

        let mut logged = serde_json::json!({
            "bluetooth": {"data": {"pairing": {"passkey": "123456", "response_required": true}}},
            "network": {"status": "ready"},
        });
        super::redact_pairing_secret(&mut logged);
        assert_eq!(
            logged.pointer("/bluetooth/data/pairing/passkey"),
            Some(&serde_json::json!("<redacted>"))
        );
        assert!(!logged.to_string().contains("123456"));
        assert_eq!(logged["network"]["status"], "ready");
    }

    /// `power.setProfile` contra o power-profiles-daemon REAL desta sessão:
    /// seta o perfil já ativo (idempotente — não altera o sistema) e exige
    /// erro tipado para perfil inexistente. Sem daemon na sessão, o teste
    /// declara SKIP (log) e não reivindica prova.
    #[test]
    fn power_set_profile_aplica_no_daemon_quando_presente() {
        let current = match shellkit_services::active_power_profile_blocking() {
            Ok(Some(profile)) => profile,
            Ok(None) => {
                eprintln!("SKIP: net.hadess.PowerProfiles ausente na sessão");
                return;
            }
            Err(error) => {
                eprintln!("SKIP: power-profiles-daemon indisponível: {error:?}");
                return;
            }
        };
        let state = state_with_services();
        let result = state
            .dispatch(
                "power.setProfile",
                serde_json::json!({"profile": current.clone()}),
            )
            .expect("set idempotente do perfil ativo");
        assert_eq!(result["accepted"], true);
        assert_eq!(result["profile"], current);
        state.set_snapshot(serde_json::json!({
            "power": {"profile": "placeholder", "profiles": []}
        }));
        super::publish_power_profile(&state, &current);
        assert_eq!(state.snapshot()["power"]["profile"], current);
        assert!(state.events_since(0).iter().any(|event| {
            event.kind == "state.set"
                && event.payload["path"] == serde_json::json!(["power", "profile"])
                && event.payload["value"] == current
        }));
        let error = state
            .dispatch(
                "power.setProfile",
                serde_json::json!({"profile": "perfil-que-nao-existe"}),
            )
            .expect_err("perfil inexistente deve recusar");
        assert!(
            error.error.code == "not_found" || error.error.code == "unsupported",
            "código inesperado: {}",
            error.error.code
        );
    }

    /// `portal.answer` sem backend ⇒ `unsupported`; com fila injetada:
    /// escolha entrega os caminhos, cancel entrega `Canceled`, id inexistente
    /// ⇒ `not_found`, `paths` vazio ⇒ `invalid_params`.
    #[test]
    fn portal_answer_rota_respostas_e_erros() {
        let state = state_with_services();
        let error = state
            .dispatch(
                "portal.answer",
                serde_json::json!({"id": 1, "paths": ["/tmp/a"]}),
            )
            .expect_err("sem backend");
        assert_eq!(error.error.code, "unsupported");

        let (state, queue) = state_with_portal();
        let (id, mut answered) = queue
            .submit(
                "app",
                shellkit_services::FileChooserMode::Open,
                "Abrir",
                Vec::new(),
                None,
            )
            .expect("escuta");
        let result = state
            .dispatch(
                "portal.answer",
                serde_json::json!({"id": id, "paths": ["/tmp/a.txt"]}),
            )
            .expect("responder escolha");
        assert_eq!(result["accepted"], true);
        match answered
            .try_recv()
            .expect("sem cancelamento")
            .expect("resposta já enviada")
        {
            shellkit_services::FileAnswer::Chosen(paths, filter) => {
                assert_eq!(paths, vec!["/tmp/a.txt"]);
                assert!(filter.is_none());
            }
            outro => panic!("resposta inesperada: {outro:?}"),
        }

        // Filtro ecoado pelo diálogo volta como `current_filter` da escolha.
        let (id_f, mut answered_f) = queue
            .submit(
                "app",
                shellkit_services::FileChooserMode::Open,
                "Abrir",
                Vec::new(),
                None,
            )
            .expect("escuta");
        state
            .dispatch(
                "portal.answer",
                serde_json::json!({
                    "id": id_f,
                    "paths": ["/tmp/a.png"],
                    "filter": {"name": "Imagens", "patterns": [[0, "*.png"]]},
                }),
            )
            .expect("responder com filtro");
        match answered_f
            .try_recv()
            .expect("sem cancelamento")
            .expect("resposta já enviada")
        {
            shellkit_services::FileAnswer::Chosen(paths, Some(filter)) => {
                assert_eq!(paths, vec!["/tmp/a.png"]);
                assert_eq!(filter.name, "Imagens");
                assert_eq!(filter.patterns, vec![(0, "*.png".to_owned())]);
            }
            outro => panic!("resposta inesperada: {outro:?}"),
        }

        // Filtro malformado ⇒ invalid_params (nada inventado).
        let (id_m, _answered_m) = queue
            .submit(
                "app",
                shellkit_services::FileChooserMode::Open,
                "Abrir",
                Vec::new(),
                None,
            )
            .expect("escuta");
        let error = state
            .dispatch(
                "portal.answer",
                serde_json::json!({"id": id_m, "paths": ["/tmp/a"], "filter": {"name": 42}}),
            )
            .expect_err("filter malformado");
        assert_eq!(error.error.code, "invalid_params");
        queue.withdraw(id_m);

        let (id2, mut answered2) = queue
            .submit(
                "app",
                shellkit_services::FileChooserMode::Open,
                "Abrir",
                Vec::new(),
                None,
            )
            .expect("escuta");
        state
            .dispatch(
                "portal.answer",
                serde_json::json!({"id": id2, "cancel": true}),
            )
            .expect("cancelar");
        assert!(matches!(
            answered2
                .try_recv()
                .expect("sem cancelamento")
                .expect("resposta já enviada"),
            shellkit_services::FileAnswer::Canceled
        ));

        let error = state
            .dispatch(
                "portal.answer",
                serde_json::json!({"id": 999, "paths": ["/tmp/a"]}),
            )
            .expect_err("id inexistente");
        assert_eq!(error.error.code, "not_found");

        let error = state
            .dispatch("portal.answer", serde_json::json!({"id": id2, "paths": []}))
            .expect_err("paths vazio");
        assert_eq!(error.error.code, "invalid_params");
    }

    /// Fase 1e: o aviso do servidor chega ao canal no mesmo ato do `Notify`,
    /// muito antes do ciclo de 3 s do `collect()`.
    #[test]
    fn notificacao_em_tempo_real_gera_service_update() {
        let (tx, rx) = mpsc::channel();
        let server = shellkit_services::NotificationsServer::default();
        let listener_server = server.clone();
        server.set_change_listener(Some(Arc::new(move || {
            let _ = tx.send(shellkit_services::ServiceUpdate::notifications(
                ":1.0".to_string(),
                listener_server.active(),
                listener_server.dnd(),
            ));
        })));
        let started = Instant::now();
        server.push("app", "oi", "corpo", vec![]);
        let update = rx
            .recv_timeout(Duration::from_millis(300))
            .expect("atualização imediata");
        assert!(started.elapsed() < Duration::from_millis(300));
        match update {
            shellkit_services::ServiceUpdate::Notifications(service) => {
                assert_eq!(service.data.expect("dados reais").list.len(), 1);
            }
            other => panic!("domínio errado: {other:?}"),
        }
    }

    /// Fase 1d: uma leitura publica `state.set` só no domínio da ponte que
    /// alimenta, sem `state.replace` e sem mexer em domínios do compositor.
    #[test]
    fn service_update_publica_state_set_por_dominio() {
        let state = state_with_services();
        let empty = shellkit_state::empty_snapshot();
        state.set_snapshot(serde_json::to_value(empty).expect("snapshot vazio"));
        let mut services = shellkit_services::Snapshot::loading();
        let theme = shellkit_services::Service {
            status: shellkit_services::ServiceStatus::Ready,
            supported: true,
            data: Some(shellkit_services::ThemeSnapshot {
                scheme: "dark".into(),
                follow_system: false,
                accent: None,
            }),
            reason: None,
        };
        publish_service_update(
            &state,
            &mut services,
            shellkit_services::ServiceUpdate::Theme(theme.clone()),
        );
        assert_eq!(state.snapshot()["theme"]["scheme"], "dark");
        assert!(state.snapshot()["windows"].is_object());
        // Repetir a mesma leitura não publica de novo (nem reimprime latência).
        publish_service_update(
            &state,
            &mut services,
            shellkit_services::ServiceUpdate::Theme(theme),
        );
        let events = state.events_since(0);
        let patch = events
            .iter()
            .find(|event| event.kind == "state.set")
            .expect("state.set");
        assert_eq!(patch.payload["op"], "set");
        assert_eq!(patch.payload["path"], serde_json::json!(["theme"]));
        assert_eq!(patch.payload["value"]["scheme"], "dark");
        assert_eq!(
            events
                .iter()
                .filter(|event| event.kind == "state.set")
                .count(),
            1
        );
        assert!(!events.iter().any(|event| event.kind == "state.replace"));
    }
}
