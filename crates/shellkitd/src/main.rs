/*!
shellkitd — binário do shellkit (SPEC 4.2). P1: modo `nested` (winit).

Esqueleto andante: um WebView único (T2, ADR-0003) cobre a saída aninhada;
clientes Wayland reais entram como texturas na cena web (rota A, ADR-0001) via
`shellkit-compositor` + `ExternalImageProvider`. O hit-test é a geometria
lógica autoritativa do Rust (`input_router` do S6, reusado intacto); a política
(foco, geometria, stacking) chega da web por RPC tipado.

Emergência fixa no Rust (decisão humana 2026-12-08): Ctrl+Shift+E recria o
WebView e reidrata pelo handshake (clientes sobrevivem); Ctrl+Shift+U alterna
a UI de emergência embutida. Ctrl+Alt+F* é proibido (conflito de VT GNOME).

Uso: shellkitd [nested|trace] [--desktop <dist>]. O dist precisa conter
index.html; sem --desktop, somente o welcome embutido é servido. O modo session
já compartilha o parser, mas é recusado até o backend real do M4 existir.

Modos:
  nested (padrão)  — sessão aninhada; SHELLKIT_SECONDS=N encerra após N s
                     (prova scriptada); sem a variável, roda até fechar a janela.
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
mod windows;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use apps::AppCatalog;
use cursor_icon::CursorIcon;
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
use windows::WindowModel;

macro_rules! log {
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
// Comandos da web (fila thread-safe; aplicados na thread principal)
// ---------------------------------------------------------------------------

#[derive(Debug)]
enum WebCommand {
    Focus(Option<String>),
    Geometry(String, LogicalRect),
    Close(String),
    Raise(String),
    Minimize(String, bool),
    Maximize(String, bool),
    Placement(SurfacePlacement),
    Restart,
    RetainChild { app_id: String, child: Child },
}

// ---------------------------------------------------------------------------
// Delegate do WebView
// ---------------------------------------------------------------------------

struct ShellDelegate {
    load_status: Cell<Option<LoadStatus>>,
    installed_epoch: Cell<u32>,
    cursor: Cell<Cursor>,
    crashed: Cell<bool>,
    navigation_denied: Cell<u64>,
}

impl WebViewDelegate for ShellDelegate {
    fn notify_display_list_installed(&self, _webview: WebView, epoch: u32) {
        self.installed_epoch.set(epoch);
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

struct Shell {
    backend: winit::WinitGraphicsBackend<GlesRenderer>,
    winit_evt: winit::WinitEventLoop,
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
    repeat_key: Option<(u32, KeyModifiers)>,
    repeat_next: Instant,
    last_pointer: Option<OutputPoint>,
    input_serial: u32,
    frames_presented: u64,
    published_this_frame: Vec<(String, u64)>,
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
        let snapshot = shellkit_protocol::domain::ShellSnapshot {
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
            clipboard: None,
            idle: None,
            input: None,
            shortcuts: None,
        };
        serde_json::to_value(snapshot).expect("snapshot serializável")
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
                    if self.model.set_geometry(&id, rect) {
                        let _ = self.router.set_geometry(&id, rect);
                        if let Some(surface) = self.client_surface(&id) {
                            let focused = self.model.get(&id).is_some_and(|w| w.focused);
                            self.compositor.configure_toplevel(
                                &surface,
                                Some((rect.width as i32, rect.height as i32)),
                                focused,
                                false,
                                false,
                            );
                        }
                        self.sync_router();
                        self.mark_dirty();
                        log!(
                            "[p1] windows.setGeometry id={id} rect=({},{},{},{})",
                            rect.x,
                            rect.y,
                            rect.width,
                            rect.height
                        );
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
            }
        }
    }

    fn handle_host_input(&mut self, input: HostInput) {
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
                let route = self.router.pointer_motion(output);
                self.dispatch_pointer(route, output, None);
            }
            HostInput::Button { code, state } => {
                let pressed = state == ButtonState::Pressed;
                let point = self.last_pointer.unwrap_or_default();
                let route = self.router.pointer_button(point, code, pressed);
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
                        self.surface_to_id.remove(&id);
                        let was_focused = self.model.get(&id).is_some_and(|w| w.focused);
                        self.model.remove(&id);
                        self.provider.borrow_mut().clear_label(&id);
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

    fn frame_once(&mut self) {
        // (1) eventos do winit → roteador S6 (keycode do host já é evdev+8;
        // subtrai 8 — correção S6 run13).
        {
            let host_inputs = &mut self.host_inputs;
            let window_size = self.backend.window_size();
            let mut resized = None;
            let mut close = false;
            let status = self.winit_evt.dispatch_new_events(|event| match event {
                WinitEvent::Input(event) => match event {
                    InputEvent::Keyboard { event } => host_inputs.push(HostInput::Key {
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
        let inputs: Vec<HostInput> = std::mem::take(&mut self.host_inputs);
        for input in inputs {
            self.handle_host_input(input);
        }
        self.apply_web_commands();
        self.tick_webview_repeat();

        // (2) clientes Wayland: aceita, dispatch, eventos → modelo
        self.compositor.accept_clients();
        if let Err(err) = self.compositor.dispatch() {
            log!("[p1] FALHA: {err}");
            std::process::exit(1);
        }
        self.process_compositor_events();

        // (3) importa buffers commitados e publica no Servo
        self.published_this_frame.clear();
        let frames = self.compositor.import_dirty(self.backend.renderer());
        self.publish_frames(frames);

        // (4) pump do Servo (lição S1/S2: a cada dispatch, sem sleep)
        pump(&mut self.event_loop, &self.servo, Duration::from_millis(1));
        self.provider
            .borrow_mut()
            .note_installed_epoch(self.delegate.installed_epoch.get());

        // (5) espera o WebRender pintar as imagens recém-publicadas (unlock
        // dentro do paint) antes do present — lição S6: commit→present ≤ 1
        // frame. O tick dirige a geração do display list DENTRO da espera.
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
                self.frame_clock.tick();
                pump(&mut self.event_loop, &self.servo, Duration::from_millis(1));
                self.provider
                    .borrow_mut()
                    .note_installed_epoch(self.delegate.installed_epoch.get());
            }
        }

        // (6) apresentação: textura do Servo como quad na saída winit
        let tick_start = Instant::now();
        {
            let size = self.backend.window_size();
            let damage = [Rectangle::from_size(size)];
            let (renderer, mut fb) = self.backend.bind().expect("bind do backend");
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
                    Transform::Normal,
                    1.0,
                    None,
                    &[],
                )
                .expect("render_texture_from_to");
            drop(frame);
            drop(fb);
        }
        let damage_all = [Rectangle::from_size(self.backend.window_size())];
        self.backend.submit(Some(&damage_all)).expect("submit");
        self.frames_presented += 1;
        self.sync_cursor();
        self.router.begin_frame(self.frames_presented);

        // (7) frame callbacks DEPOIS do present (invariante 5.3)
        self.compositor.send_frame_callbacks(ts() as u32);
        self.compositor.flush();

        // (8) frame clock do Servo + estado para a web (coalescido por frame)
        self.frame_clock.tick();
        if self.state_dirty {
            self.state_dirty = false;
            let snapshot = self.root_snapshot();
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

        // (9) crash do script → restart real (S1: recriar + reidratar)
        if self.delegate.crashed.get() {
            self.restart_shell();
        }

        // pacing ~60 Hz
        const PERIOD: Duration = Duration::from_nanos(16_666_667);
        let elapsed = tick_start.elapsed();
        if elapsed < PERIOD {
            std::thread::sleep(PERIOD - elapsed);
        }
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

// ---------------------------------------------------------------------------
// RPC: política da web → comandos tipados (mecanismo no Rust)
// ---------------------------------------------------------------------------

fn register_rpc(
    shell_state: &Arc<ShellState>,
    commands: &Arc<Mutex<Vec<WebCommand>>>,
    catalog: &Arc<AppCatalog>,
    socket_name: &str,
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
                let program = spec.argv.first().ok_or_else(|| {
                    RpcErr::new("invalid_exec", format!("app {id}: executável vazio"))
                })?;
                let mut command = Command::new(program);
                command
                    .args(spec.argv.iter().skip(1))
                    .env("WAYLAND_DISPLAY", &socket_name)
                    // Um WAYLAND_SOCKET herdado apontaria para um fd do host,
                    // não para o compositor nested que acabamos de criar.
                    .env_remove("WAYLAND_SOCKET")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                if let Some(cwd) = spec.cwd {
                    command.current_dir(cwd);
                }
                let child = command.spawn().map_err(|err| {
                    RpcErr::new("launch_failed", format!("app {id}: spawn: {err}"))
                })?;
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
        match Command::new(bin)
            .args(&args)
            .env("WAYLAND_DISPLAY", socket_name)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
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
    if cli.mode == "session" {
        return Err(
            "modo session ainda não implementado (backend real previsto para M4); use nested"
                .into(),
        );
    }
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
    log!("[p1] apps XDG descobertos={}", catalog.snapshot().all.len());
    // P1 não tem greeter/lock: a senha de session.authenticate é um placeholder
    // não usado (o segredo real chega no M6, com zeroize já implementado).
    let shell_state = if cli.desktop.is_some() {
        ShellState::new(assets, "p1-placeholder")
    } else {
        ShellState::new_embedded(include_str!("welcome.html"), "p1-placeholder")
    };
    register_rpc(&shell_state, &commands, &catalog, &socket_name);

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
    log!("[p1] EGL compartilhado OK; texture={}", ctx.texture_id());

    let provider = Rc::new(RefCell::new(ExternalImageProvider::new()));
    let provider_api: Rc<RefCell<dyn EmbedderExternalImageProvider>> = provider.clone();
    let event_loop: calloop::EventLoop<'static, ()> =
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

    let compositor = Compositor::new(
        &socket_name,
        "shellkit-seat",
        "shellkit-nested",
        (window_size.w, window_size.h),
        backend.renderer().dmabuf_formats().into_iter().collect(),
        500,
        30,
    )?;
    log!("[p1] socket wayland={socket_name}");

    let delegate = Rc::new(ShellDelegate {
        load_status: Cell::new(None),
        installed_epoch: Cell::new(0),
        cursor: Cell::new(Cursor::Default),
        crashed: Cell::new(false),
        navigation_denied: Cell::new(0),
    });
    let webview = WebViewBuilder::new(&servo, ctx.clone() as Rc<dyn RenderingContext>)
        .delegate(delegate.clone())
        .url(url.clone())
        .build();

    let output_size = (window_size.w as f64, window_size.h as f64);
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
        model: WindowModel::new(output_size),
        catalog,
        surface_to_id: HashMap::new(),
        commands,
        shell_state: shell_state.clone(),
        url,
        host_inputs: Vec::new(),
        modifiers: KeyModifiers::default(),
        pressed_keys: HashMap::new(),
        repeat_key: None,
        repeat_next: Instant::now(),
        last_pointer: None,
        input_serial: 1,
        frames_presented: 0,
        published_this_frame: Vec::new(),
        pending_events: Vec::new(),
        state_dirty: true,
        emergency_visible: false,
        restart_count: 0,
        quit: false,
        children: Vec::new(),
    };
    shell.shell_state.set_snapshot(shell.root_snapshot());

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
            log!("[p1] modo interativo: feche a janela para encerrar");
            while !shell.quit {
                shell.frame_once();
            }
            log!("[p1] encerrado frames={}", shell.frames_presented);
        }
    }
    Ok(())
}

#[cfg(test)]
mod cli_tests {
    use super::{parse_args, Cli};
    use std::path::PathBuf;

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
