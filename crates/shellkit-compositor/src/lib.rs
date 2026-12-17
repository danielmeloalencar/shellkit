//! `shellkit-compositor` — estado Wayland do shellkit sobre Smithay (SPEC 4.2).
//!
//! Nasce no P1 a partir do compositor aninhado dos harnesses G3/S6 (congelados).
//! Responsabilidades:
//! - `Display` + socket próprio para clientes reais (xdg-shell, SHM, dmabuf);
//! - ciclo de vida de toplevels e metadados (título/app_id) como **eventos**
//!   para o modelo de janelas autoritativo do `shellkitd`;
//! - import de buffers commitados em texturas GL ([`Compositor::import_dirty`]);
//! - entrega de frame callbacks **após o present** (invariante 5.3);
//! - seat/teclado/ponteiro para o mecanismo de entrada do `shellkitd`.
//!
//! O que este crate NÃO faz (política/produto, SPEC 4.3/5.2): decidir geometria,
//! foco ou stacking; publicar texturas no Servo; falar com a web. O `shellkitd`
//! consome os eventos e comanda configure/close/foco.
//!
//! APIs verificadas na fonte pinada (`docs/API-LEDGER.md`, seções S3/S6/G3 e P1).

use std::io::Write;
use std::os::fd::{AsFd, OwnedFd};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use smithay::backend::allocator::dmabuf::Dmabuf;
use smithay::backend::allocator::Format;
use smithay::backend::renderer::gles::{GlesRenderer, GlesTexture};
use smithay::backend::renderer::utils::{
    on_commit_buffer_handler, with_renderer_surface_state, Buffer as SurfaceBuffer,
};
use smithay::backend::renderer::{buffer_type, BufferType, ImportAll};
use smithay::input::dnd::{DnDGrab, DndAction, DndGrabHandler, GrabType, Source, SourceMetadata};
use smithay::input::keyboard::KeyboardHandle;
use smithay::input::pointer::{Focus, GrabStartData, PointerHandle};
use smithay::input::{Seat, SeatHandler, SeatState};
use smithay::output::{Mode, Output, PhysicalProperties, Subpixel};
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel;
use smithay::reexports::wayland_server::backend::{ClientData, ClientId, DisconnectReason};
use smithay::reexports::wayland_server::protocol::{
    wl_buffer, wl_seat, wl_shm, wl_surface::WlSurface,
};
use smithay::reexports::wayland_server::{
    Client, Display, DisplayHandle, ListeningSocket, Resource,
};
use smithay::utils::{IsAlive, Logical, Physical, Point, Rectangle, Serial, Size, SERIAL_COUNTER};
use smithay::wayland::buffer::BufferHandler;
use smithay::wayland::compositor::{
    with_states, with_surface_tree_downward, CompositorClientState, CompositorHandler,
    CompositorState, SurfaceAttributes, TraversalAction,
};
use smithay::wayland::dmabuf::{
    DmabufFeedback, DmabufGlobal, DmabufHandler, DmabufState, ImportNotifier,
};
use smithay::wayland::image_capture_source::{
    ImageCaptureSource, ImageCaptureSourceHandler, OutputCaptureSourceHandler,
    OutputCaptureSourceState,
};
use smithay::wayland::image_copy_capture::{
    BufferConstraints, Frame, FrameRef, ImageCopyCaptureHandler, ImageCopyCaptureState, Session,
    SessionRef,
};
use smithay::wayland::output::{OutputHandler, OutputManagerState};
use smithay::wayland::pointer_constraints::PointerConstraintsHandler;
use smithay::wayland::selection::data_device::{
    clear_data_device_selection, set_data_device_focus, set_data_device_selection,
    DataDeviceHandler, DataDeviceState, WaylandDndGrabHandler,
};
use smithay::wayland::selection::SelectionHandler;
use smithay::wayland::selection::SelectionTarget;
use smithay::wayland::shell::xdg::{
    Configure, PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState,
    XdgToplevelSurfaceData,
};
use smithay::wayland::shm::{ShmHandler, ShmState};

macro_rules! log {
    ($($arg:tt)*) => {{
        println!($($arg)*);
        let _ = std::io::stdout().flush();
    }};
}

/// Evento de ciclo de vida/_metadados para o modelo de janelas do shellkitd.
#[derive(Debug, Clone)]
pub enum Event {
    ToplevelNew {
        surface: WlSurface,
    },
    ToplevelDestroyed {
        surface: WlSurface,
    },
    TitleChanged {
        surface: WlSurface,
        title: Option<String>,
    },
    AppIdChanged {
        surface: WlSurface,
        app_id: Option<String>,
    },
    MoveRequest {
        surface: WlSurface,
        serial: Serial,
    },
    ResizeRequest {
        surface: WlSurface,
        serial: Serial,
        edges: xdg_toplevel::ResizeEdge,
    },
    /// M5 passo 7: a seleção de clipboard mudou (cliente externo copiou ou
    /// limpou). Sem conteúdo — a leitura de seleção alheia é opt-in.
    ClipboardChanged {
        mime_types: Vec<String>,
    },
    /// M5 passo 7 / ADR-0022: um arraste (de cliente Wayland ou do desktop)
    /// está ativo — a web mostra feedback (selo) enquanto dura.
    DndStarted,
    /// O arraste terminou: `validated` = oferta aceita pelo alvo;
    /// `had_target` = havia superfície sob o ponteiro (sem alvo, o drop é
    /// cancelado honestamente — OQ-11).
    DndFinished {
        validated: bool,
        had_target: bool,
    },
}

const MAX_CONFIGURES_IN_FLIGHT: usize = 3;
const CONFIGURE_ACK_TIMEOUT: Duration = Duration::from_millis(500);

/// Telemetria do pacing de configure; não inclui commits nem apresentação.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ConfigureStats {
    pub sent: u64,
    pub acked: u64,
    pub coalesced: u64,
    pub timeouts: u64,
    pub max_in_flight: usize,
    pub in_flight: usize,
}

/// Buffer importado de um commit, pronto para publicar como imagem externa.
pub struct ImportedFrame {
    pub surface: WlSurface,
    /// Sequência de commits desta superfície (correlação commit→present).
    pub seq: u64,
    pub texture: GlesTexture,
    /// Retido pelo provider até o unlock do WebRender (invariante 5.3).
    pub buffer: SurfaceBuffer,
    pub size: (i32, i32),
    pub kind: &'static str,
}

struct ToplevelRec {
    surface: WlSurface,
    toplevel: ToplevelSurface,
    commit_count: u64,
    configures_in_flight: Vec<Serial>,
    oldest_configure_at: Option<Instant>,
    configure_stats: ConfigureStats,
}

impl ToplevelRec {
    fn track_configure(&mut self, serial: Serial) {
        if self.configures_in_flight.is_empty() {
            self.oldest_configure_at = Some(Instant::now());
        }
        self.configures_in_flight.push(serial);
        self.configure_stats.sent += 1;
        self.configure_stats.in_flight = self.configures_in_flight.len();
        self.configure_stats.max_in_flight = self
            .configure_stats
            .max_in_flight
            .max(self.configures_in_flight.len());
    }

    fn send_pending_configure(&mut self) -> Option<Serial> {
        let serial = self.toplevel.send_pending_configure()?;
        self.track_configure(serial);
        Some(serial)
    }
}

#[derive(Default)]
struct ClientState {
    compositor_state: CompositorClientState,
}

impl ClientData for ClientState {
    fn initialized(&self, _client_id: ClientId) {}
    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}

/// Título/app_id vivem nos atributos do role (`XdgToplevelSurfaceData`), não
/// no estado de configure (`ToplevelState` só tem geometria/estados).
fn toplevel_attrs(surface: &WlSurface) -> (Option<String>, Option<String>) {
    with_states(surface, |states| {
        states
            .data_map
            .get::<XdgToplevelSurfaceData>()
            .map(|attrs| {
                let attrs = attrs.lock().unwrap();
                (attrs.title.clone(), attrs.app_id.clone())
            })
            .unwrap_or((None, None))
    })
}

/// Estado Smithay (delegate de todos os handlers).
pub struct State {
    compositor_state: CompositorState,
    xdg_shell_state: XdgShellState,
    shm_state: ShmState,
    seat_state: SeatState<Self>,
    data_device_state: DataDeviceState,
    dmabuf_state: DmabufState,
    _dmabuf_global: DmabufGlobal,
    _output_manager_state: OutputManagerState,
    pub output: Output,
    /// Handle do display: necessário para mapear a superfície focada ao
    /// `Client` no `focus_changed` (seleção do Wayland).
    display_handle: DisplayHandle,
    seat: Seat<Self>,

    toplevels: Vec<ToplevelRec>,
    dirty: Vec<(WlSurface, u64)>,
    events: Vec<Event>,
    /// Texto copiado pela web (fonte da seleção do compositor).
    pub clipboard: ClipboardData,
    /// Um `DnDGrab` está ativo: o roteamento do ponteiro deve seguir o
    /// hit-test (o alvo do DnD pode ser outra janela), não o pin do press.
    pub dnd_active: bool,
    commit_seq: u64,
    /// Despertador do shellkitd para composição reativa a commit (SPEC 6.3):
    /// um commit de janela no meio do intervalo é composto na hora, não no
    /// próximo frame alinhado.
    commit_wake: Option<Arc<AtomicU64>>,
    /// Captura de tela (T4, SPEC 8: `ext-image-copy-capture-v1`): fontes,
    /// sessões e frames pendentes. O preenchimento do buffer é do
    /// shellkitd (a cena vive no FBO do Servo); o compositor só negocia e
    /// enfileira — `Compositor::take_pending_captures`.
    output_capture_source: OutputCaptureSourceState,
    image_copy_capture: ImageCopyCaptureState,
    /// Sessões vivas: o `Session` owned DEVE ser guardado — o Drop dele
    /// encerra a sessão (stopped + constraints limpas; fonte pinada
    /// `image_copy_capture/mod.rs`, `impl Drop for Session`).
    capture_sessions: Vec<Session>,
    pending_captures: Vec<(SessionRef, Frame)>,
}

impl BufferHandler for State {
    fn buffer_destroyed(&mut self, _buffer: &wl_buffer::WlBuffer) {}
}

impl ImageCaptureSourceHandler for State {}

impl OutputCaptureSourceHandler for State {
    fn output_capture_source_state(&mut self) -> &mut OutputCaptureSourceState {
        &mut self.output_capture_source
    }

    fn output_source_created(&mut self, source: ImageCaptureSource, output: &Output) {
        source.user_data().insert_if_missing(|| output.downgrade());
    }
}

impl ImageCopyCaptureHandler for State {
    fn image_copy_capture_state(&mut self) -> &mut ImageCopyCaptureState {
        &mut self.image_copy_capture
    }

    /// Só SHM nesta fase (sem `dma`: o nested não tem render node DRM
    /// próprio; a captura de sessão TTY fica para bloco futuro). Tamanho =
    /// mode corrente da saída; formatos que o preenchimento converte.
    fn capture_constraints(&mut self, source: &ImageCaptureSource) -> Option<BufferConstraints> {
        let output = source
            .user_data()
            .get::<smithay::output::WeakOutput>()?
            .upgrade()?;
        let mode = output.current_mode()?;
        // Escala 1, sem transform: o mode físico já é o tamanho do buffer.
        let size = Size::<i32, smithay::utils::Buffer>::from((mode.size.w, mode.size.h));
        Some(BufferConstraints {
            size,
            shm: vec![wl_shm::Format::Abgr8888, wl_shm::Format::Xrgb8888],
            #[cfg(feature = "backend_drm")]
            dma: None,
        })
    }

    /// O manager já enviou as constraints antes de chamar aqui; guardar o
    /// owned `Session` mantém a sessão viva (Drop = stopped).
    fn new_session(&mut self, session: Session) {
        self.capture_sessions.push(session);
    }

    /// O frame fica pendente; o shellkitd drena e preenche com a cena
    /// (FBO do Servo) no próprio loop — sem readback fora de
    /// `dev-screenshot` (restrição 3).
    fn frame(&mut self, session: &SessionRef, frame: Frame) {
        self.pending_captures.push((session.clone(), frame));
        if let Some(wake) = &self.commit_wake {
            wake.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn frame_aborted(&mut self, frame: FrameRef) {
        self.pending_captures
            .retain(|(_, pending)| *pending != frame);
    }

    fn session_destroyed(&mut self, session: SessionRef) {
        self.pending_captures
            .retain(|(pending, _)| *pending != session);
        self.capture_sessions.retain(|owned| *owned != session);
    }
}

impl XdgShellHandler for State {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        let wl = surface.wl_surface().clone();
        log!("[comp] toplevel-new surface={:?}", wl.id());
        self.toplevels.push(ToplevelRec {
            surface: wl.clone(),
            toplevel: surface,
            commit_count: 0,
            configures_in_flight: Vec::new(),
            oldest_configure_at: None,
            configure_stats: ConfigureStats::default(),
        });
        self.events.push(Event::ToplevelNew { surface: wl });
        // O configure inicial (geometria autoritativa) é decisão do shellkitd,
        // aplicado no mesmo frame via `Compositor::configure_toplevel`.
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        let wl = surface.wl_surface().clone();
        self.toplevels.retain(|rec| rec.surface != wl);
        self.dirty.retain(|(s, _)| *s != wl);
        log!("[comp] toplevel-destroyed surface={:?}", wl.id());
        self.events.push(Event::ToplevelDestroyed { surface: wl });
    }

    fn title_changed(&mut self, surface: ToplevelSurface) {
        let wl = surface.wl_surface().clone();
        let (title, _) = toplevel_attrs(&wl);
        self.events.push(Event::TitleChanged { surface: wl, title });
    }

    fn app_id_changed(&mut self, surface: ToplevelSurface) {
        let wl = surface.wl_surface().clone();
        let (_, app_id) = toplevel_attrs(&wl);
        self.events.push(Event::AppIdChanged {
            surface: wl,
            app_id,
        });
    }

    fn move_request(&mut self, surface: ToplevelSurface, _seat: wl_seat::WlSeat, serial: Serial) {
        self.events.push(Event::MoveRequest {
            surface: surface.wl_surface().clone(),
            serial,
        });
    }

    fn resize_request(
        &mut self,
        surface: ToplevelSurface,
        _seat: wl_seat::WlSeat,
        serial: Serial,
        edges: xdg_toplevel::ResizeEdge,
    ) {
        self.events.push(Event::ResizeRequest {
            surface: surface.wl_surface().clone(),
            serial,
            edges,
        });
    }

    fn ack_configure(&mut self, surface: WlSurface, configure: Configure) {
        let Configure::Toplevel(configure) = configure else {
            return;
        };
        let Some(rec) = self.toplevels.iter_mut().find(|rec| rec.surface == surface) else {
            return;
        };
        rec.configures_in_flight
            .retain(|serial| *serial > configure.serial);
        rec.configure_stats.acked += 1;
        rec.configure_stats.in_flight = rec.configures_in_flight.len();
        if rec.configures_in_flight.is_empty() {
            rec.oldest_configure_at = None;
        }
        if rec.configures_in_flight.len() < MAX_CONFIGURES_IN_FLIGHT {
            rec.send_pending_configure();
        }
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

/// O texto copiado pela web, compartilhado entre `State` e o shellkitd
/// (RPC `clipboard.paste` lê sem passar pelo protocolo Wayland).
pub type ClipboardData = Arc<Mutex<Option<String>>>;

/// MIME types que o shell publica na seleção.
pub const CLIPBOARD_MIME_TYPES: [&str; 2] = ["text/plain;charset=utf-8", "text/plain"];

/// Fonte de arraste sintetizada pelo próprio compositor (ADR-0022): o
/// desktop (web) pediu `startDrag(text)` e o Rust instala um `DnDGrab` com
/// esta fonte. Só texto (`text/plain`), ação `Copy`; o alvo lê o conteúdo no
/// fd que pede no `receive` (mesmo caminho de leitura do clipboard, sem
/// readback de pixels).
pub struct DesktopTextSource {
    text: String,
}

impl IsAlive for DesktopTextSource {
    fn alive(&self) -> bool {
        true
    }
}

impl Source for DesktopTextSource {
    fn metadata(&self) -> Option<SourceMetadata> {
        Some(SourceMetadata {
            mime_types: CLIPBOARD_MIME_TYPES
                .iter()
                .map(|mime| mime.to_string())
                .collect(),
            dnd_actions: smallvec::smallvec![DndAction::Copy],
        })
    }
    fn choose_action(&self, _action: DndAction) {}
    fn send(&self, mime_type: &str, fd: OwnedFd) {
        if !mime_type.starts_with("text/plain") {
            return; // o desktop só arrasta texto (ADR-0022)
        }
        let mut file = std::fs::File::from(fd);
        match file.write_all(self.text.as_bytes()) {
            Ok(()) => log!(
                "[comp] dnd: desktop→app entregue mime={mime_type} bytes={}",
                self.text.len()
            ),
            Err(error) => log!("[comp] dnd: falha ao escrever arraste: {error}"),
        }
    }
    fn drop_performed(&self) {}
    fn cancel(&self) {
        log!("[comp] dnd: fonte do desktop cancelada");
    }
    fn finished(&self) {}
}

impl SelectionHandler for State {
    type SelectionUserData = ClipboardData;

    fn new_selection(
        &mut self,
        ty: SelectionTarget,
        source: Option<smithay::wayland::selection::SelectionSource>,
        _seat: Seat<Self>,
    ) {
        if ty == SelectionTarget::Clipboard {
            let mime_types = source.map(|source| source.mime_types()).unwrap_or_default();
            self.events.push(Event::ClipboardChanged { mime_types });
        }
    }

    /// Um cliente Wayland pediu a nossa seleção: escrevemos o texto copiado
    /// pela web no fd dele (caminho contrário ao readback; nada de pixels).
    fn send_selection(
        &mut self,
        _ty: SelectionTarget,
        mime_type: String,
        fd: OwnedFd,
        _seat: Seat<Self>,
        user_data: &Self::SelectionUserData,
    ) {
        if !mime_type.starts_with("text/plain") {
            return; // o shell só publica texto
        }
        let guard = user_data.lock().expect("clipboard");
        let Some(text) = guard.as_ref() else {
            return;
        };
        let mut file = std::fs::File::from(fd);
        match file.write_all(text.as_bytes()) {
            Ok(()) => log!(
                "[comp] clipboard: seleção entregue mime={mime_type} bytes={}",
                text.len()
            ),
            Err(error) => log!("[comp] clipboard: falha ao escrever seleção: {error}"),
        }
    }
}

impl DataDeviceHandler for State {
    fn data_device_state(&mut self) -> &mut DataDeviceState {
        &mut self.data_device_state
    }
}

// O drop não mantém estado próprio: o ícone é uma superfície do cliente e
// qualquer limpeza de cursor é política do shellkitd (SPEC: Rust não decide
// aparência; ADR-0022: DnD do desktop mínimo — só texto, sem ícone).
impl DndGrabHandler for State {
    fn dropped(
        &mut self,
        target: Option<smithay::input::dnd::DndTarget<'_, Self>>,
        validated: bool,
        _seat: Seat<Self>,
        _location: smithay::utils::Point<f64, smithay::utils::Logical>,
    ) {
        log!(
            "[comp] dnd: drop validated={validated} alvo={}",
            target.is_some()
        );
        self.events.push(Event::DndFinished {
            validated,
            had_target: target.is_some(),
        });
        self.dnd_active = false;
    }

    /// Grab removido sem release (cancelamento). Sem este reset `dnd_active`
    /// fica preso e o roteamento continua seguindo o hit-test de DnD para
    /// sempre (`referecias/smithay/src/input/dnd/grab.rs:214`).
    fn cancelled(
        &mut self,
        _seat: Seat<Self>,
        _location: smithay::utils::Point<f64, smithay::utils::Logical>,
    ) {
        log!("[comp] dnd: cancelado");
        self.events.push(Event::DndFinished {
            validated: false,
            had_target: false,
        });
        self.dnd_active = false;
    }
}

impl WaylandDndGrabHandler for State {
    fn dnd_requested<S: Source>(
        &mut self,
        source: S,
        _icon: Option<WlSurface>,
        seat: Seat<Self>,
        serial: Serial,
        type_: GrabType,
    ) {
        // O Smithay validou `pointer.has_grab(serial)` antes de chamar aqui:
        // instalamos o grab de DnD para que enter/motion/drop sejam entregues
        // ao cliente sob o ponteiro. Sem grab, `source.cancel()` é honesto —
        // e `dnd_active` só fica true quando o grab existe de fato.
        let dh = self.display_handle.clone();
        match type_ {
            GrabType::Pointer => {
                if let Some(pointer) = seat.get_pointer() {
                    if let Some(start_data) = pointer.grab_start_data() {
                        pointer.set_grab(
                            self,
                            DnDGrab::new_pointer(&dh, start_data, source, seat),
                            serial,
                            Focus::Keep,
                        );
                        self.dnd_active = true;
                        self.events.push(Event::DndStarted);
                        log!("[comp] dnd: grab de cliente instalado serial={serial:?}");
                        return;
                    }
                }
            }
            GrabType::Touch => {
                if let Some(touch) = seat.get_touch() {
                    if let Some(start_data) = touch.grab_start_data() {
                        touch.set_grab(
                            self,
                            DnDGrab::new_touch(&dh, start_data, source, seat),
                            serial,
                        );
                        self.dnd_active = true;
                        self.events.push(Event::DndStarted);
                        log!("[comp] dnd: grab de toque instalado serial={serial:?}");
                        return;
                    }
                }
            }
        }
        source.cancel();
    }
}

impl CompositorHandler for State {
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
        if let Some(rec) = self
            .toplevels
            .iter_mut()
            .find(|rec| &rec.surface == surface)
        {
            rec.commit_count += 1;
            if !self.dirty.iter().any(|(s, _)| s == surface) {
                self.dirty.push((surface.clone(), seq));
                if let Some(wake) = &self.commit_wake {
                    wake.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
    }
}

impl ShmHandler for State {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

impl SeatHandler for State {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seat_state
    }

    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&WlSurface>) {
        // O Smithay só entrega a seleção ao cliente que tem clipboard focus
        // (`SeatData::send_selection` filtra os demais data devices —
        // referecias/smithay/src/wayland/selection/seat_data.rs:142-171).
        // Sem isto o app focado nunca recebe a oferta: "colar não faz nada".
        // Mesmo padrão do anvil (anvil/src/state.rs:312-320).
        let dh = &self.display_handle;
        let client = focused.and_then(|surface| dh.get_client(surface.id()).ok());
        set_data_device_focus::<Self>(dh, seat, client);
    }

    fn cursor_image(
        &mut self,
        _seat: &Seat<Self>,
        _image: smithay::input::pointer::CursorImageStatus,
    ) {
    }
}

impl DmabufHandler for State {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.dmabuf_state
    }

    /// Aceita o dmabuf (padrão mínimo); a validação real acontece no import
    /// via `ImportAll::import_buffer` — falha lá é logada, não silenciosa.
    fn dmabuf_imported(
        &mut self,
        _global: &DmabufGlobal,
        _dmabuf: Dmabuf,
        notifier: ImportNotifier,
    ) {
        let _ = notifier.successful::<State>();
    }
}

impl PointerConstraintsHandler for State {}

impl OutputHandler for State {}

smithay::delegate_dispatch2!(State);

/// Compositor aninhado: display Wayland + socket + estado + entrada.
pub struct Compositor {
    pub display: Display<State>,
    pub state: State,
    pub keyboard: KeyboardHandle<State>,
    pub pointer: PointerHandle<State>,
    listener: ListeningSocket,
    socket_name: String,
    commit_count: Arc<AtomicU64>,
}

impl Compositor {
    /// Cria o display, globais (xdg/shm/dmabuf/seat/output) e o socket.
    /// `dmabuf_formats` vem do renderer (`GlesRenderer::dmabuf_formats`).
    /// `default_feedback` (`Some`) cria o global dmabuf v4 com `main_device`
    /// (render node) — sem ele clientes Mesa caem para software; `None` cria
    /// o global v3 (sem device), usado em testes.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        socket_name: &str,
        seat_name: &str,
        output_name: &str,
        output_size: (i32, i32),
        dmabuf_formats: Vec<Format>,
        default_feedback: Option<DmabufFeedback>,
        repeat_delay_ms: i32,
        repeat_rate: i32,
    ) -> Result<Self, String> {
        let display: Display<State> =
            Display::new().map_err(|err| format!("Display::new: {err}"))?;
        let dh = display.handle();
        let compositor_state = CompositorState::new::<State>(&dh);
        // Abgr8888 além dos obrigatórios (Argb8888/Xrgb8888): a captura
        // (T4) anuncia este formato — bytes R,G,B,A na memória, a mesma
        // ordem do RgbaImage do Servo (preenchimento sem swizzle).
        let shm_state = ShmState::new::<State>(&dh, vec![wl_shm::Format::Abgr8888]);
        let mut seat_state = SeatState::new();
        let seat = seat_state.new_wl_seat(&dh, seat_name);
        let mut dmabuf_state = DmabufState::new();
        let dmabuf_global = match &default_feedback {
            Some(feedback) => {
                dmabuf_state.create_global_with_default_feedback::<State>(&dh, feedback)
            }
            None => dmabuf_state.create_global::<State>(&dh, dmabuf_formats),
        };
        let data_device_state = DataDeviceState::new::<State>(&dh);
        let xdg_shell_state = XdgShellState::new::<State>(&dh);
        let output_manager_state = OutputManagerState::new();
        let output_capture_source = OutputCaptureSourceState::new::<State>(&dh);
        let image_copy_capture = ImageCopyCaptureState::new::<State>(&dh);
        let mode = Mode {
            size: Size::<i32, Physical>::from(output_size),
            refresh: 60_000,
        };
        let output = Output::new(
            output_name.to_string(),
            PhysicalProperties {
                size: (0, 0).into(),
                subpixel: Subpixel::Unknown,
                make: "shellkit".into(),
                model: "nested".into(),
                serial_number: "0".into(),
            },
        );
        let _output_global = output.create_global::<State>(&dh);
        output.change_current_state(Some(mode), None, None, Some((0, 0).into()));
        output.set_preferred(mode);
        let listener = ListeningSocket::bind(socket_name)
            .map_err(|err| format!("bind {socket_name}: {err}"))?;

        let commit_count = Arc::new(AtomicU64::new(0));
        let mut state = State {
            compositor_state,
            xdg_shell_state,
            shm_state,
            seat_state,
            data_device_state,
            dmabuf_state,
            _dmabuf_global: dmabuf_global,
            _output_manager_state: output_manager_state,
            output,
            display_handle: dh.clone(),
            seat,
            toplevels: Vec::new(),
            dirty: Vec::new(),
            events: Vec::new(),
            clipboard: Arc::new(Mutex::new(None)),
            dnd_active: false,
            commit_seq: 0,
            commit_wake: Some(commit_count.clone()),
            output_capture_source,
            image_copy_capture,
            capture_sessions: Vec::new(),
            pending_captures: Vec::new(),
        };
        // Repetição nativa do cliente enquanto a tecla está pressionada
        // (modelo Wayland; valores usuais 500 ms / 30 cps — correção S6 run13).
        let keyboard = state
            .seat
            .add_keyboard(Default::default(), repeat_delay_ms, repeat_rate)
            .map_err(|err| format!("add_keyboard: {err}"))?;
        let pointer = state.seat.add_pointer();

        Ok(Self {
            display,
            state,
            keyboard,
            pointer,
            listener,
            socket_name: socket_name.to_string(),
            commit_count,
        })
    }

    /// Commits de janela desde o início — o despertar da composição reativa.
    pub fn commit_count(&self) -> u64 {
        self.commit_count.load(Ordering::Relaxed)
    }

    /// T4: frames de captura pendentes (o shellkitd preenche e completa
    /// com `success`/`fail`). Limpa sessões mortas do protocolo.
    pub fn take_pending_captures(&mut self) -> Vec<(SessionRef, Frame)> {
        self.state.image_copy_capture.cleanup();
        std::mem::take(&mut self.state.pending_captures)
    }

    /// M5 passo 7: a web copiou `text` — o compositor vira fonte da seleção
    /// do Wayland (`set_data_device_selection`), e clientes reais (foot…)
    /// podem colar. O texto fica no `ClipboardData` compartilhado.
    pub fn set_clipboard(&self, text: String) {
        let dh = self.display.handle();
        let data = self.state.clipboard.clone();
        *data.lock().expect("clipboard") = Some(text);
        set_data_device_selection::<State>(
            &dh,
            &self.state.seat,
            CLIPBOARD_MIME_TYPES
                .iter()
                .map(|mime| mime.to_string())
                .collect(),
            data,
        );
    }

    /// M5 passo 7: limpar a seleção (a web pediu `clipboard.clear`).
    pub fn clear_clipboard(&self) {
        let dh = self.display.handle();
        *self.state.clipboard.lock().expect("clipboard") = None;
        clear_data_device_selection::<State>(&dh, &self.state.seat);
    }

    /// ADR-0022: arraste sintetizado do desktop (web) para apps. Instala um
    /// `DnDGrab` com fonte própria ([`DesktopTextSource`]) e um
    /// `GrabStartData` sintetizado (focus `None`, posição atual do
    /// ponteiro); o alvo Wayland recebe `enter`/oferta reais e lê o texto no
    /// fd no drop. Devolve `false` se já há um grab de DnD ativo ou se não
    /// há ponteiro — nunca um grab zumbi. O cheque físico do botão
    /// pressionado é do shellkitd (política de entrada).
    pub fn start_server_drag(&mut self, text: String, location: Point<f64, Logical>) -> bool {
        if self.state.dnd_active {
            log!("[comp] dnd: recusa — já há um arraste ativo");
            return false;
        }
        let Some(pointer) = self.state.seat.get_pointer() else {
            log!("[comp] dnd: recusa — sem ponteiro no seat");
            return false;
        };
        let start_data = GrabStartData {
            focus: None,
            button: 0x110, // BTN_LEFT: o arraste nasce do botão esquerdo
            location,
        };
        let source = DesktopTextSource { text: text.clone() };
        let serial = SERIAL_COUNTER.next_serial();
        let dh = self.state.display_handle.clone();
        let seat = self.state.seat.clone();
        pointer.set_grab(
            &mut self.state,
            DnDGrab::new_pointer(&dh, start_data, source, seat),
            serial,
            Focus::Keep,
        );
        self.state.dnd_active = true;
        self.state.events.push(Event::DndStarted);
        log!("[comp] dnd: desktop→app iniciado bytes={}", text.len());
        true
    }

    /// Texto atual copiado pela web (para o RPC `clipboard.paste`).
    pub fn clipboard_text(&self) -> Option<String> {
        self.state.clipboard.lock().expect("clipboard").clone()
    }

    /// Handle compartilhável do clipboard (para RPCs sem `&mut Shell`).
    pub fn clipboard_data(&self) -> ClipboardData {
        self.state.clipboard.clone()
    }

    /// fd do event loop Wayland (`wl_event_loop_get_fd`, via
    /// `Display::as_fd`/`Backend::poll_fd`), legível quando há tráfego de
    /// clientes. O shellkitd o registra como fonte calloop para reagir a
    /// commits no meio do intervalo (padrão anvil `Generic(display, READ)`).
    pub fn commit_poll_fd(&self) -> Result<OwnedFd, String> {
        self.display
            .as_fd()
            .try_clone_to_owned()
            .map_err(|err| format!("dup do fd wayland: {err}"))
    }

    pub fn socket_name(&self) -> &str {
        &self.socket_name
    }

    /// Aceita conexões novas no socket (chamar a cada frame).
    pub fn accept_clients(&mut self) {
        if let Ok(Some(stream)) = self.listener.accept() {
            log!("[comp] client-connected");
            let _ = self
                .display
                .handle()
                .insert_client(stream, Arc::new(ClientState::default()));
        }
    }

    /// Dispatch dos clientes (commits/metadados chegam aqui) + flush.
    pub fn dispatch(&mut self) -> Result<(), String> {
        self.display
            .dispatch_clients(&mut self.state)
            .map_err(|err| format!("dispatch_clients: {err}"))?;
        self.drain_configure_timeouts();
        let _ = self.display.flush_clients();
        Ok(())
    }

    fn drain_configure_timeouts(&mut self) {
        for rec in &mut self.state.toplevels {
            let expired = rec.configures_in_flight.len() >= MAX_CONFIGURES_IN_FLIGHT
                && rec
                    .oldest_configure_at
                    .is_some_and(|sent| sent.elapsed() >= CONFIGURE_ACK_TIMEOUT);
            if !expired {
                continue;
            }
            rec.configures_in_flight.clear();
            rec.oldest_configure_at = None;
            rec.configure_stats.in_flight = 0;
            rec.configure_stats.timeouts += 1;
            rec.send_pending_configure();
            log!(
                "[comp] configure-timeout surface={:?} timeouts={}",
                rec.surface.id(),
                rec.configure_stats.timeouts
            );
        }
    }

    pub fn flush(&mut self) {
        let _ = self.display.flush_clients();
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.state.events)
    }

    /// Metadados do toplevel (título, app_id), se existir.
    pub fn metadata(&self, surface: &WlSurface) -> Option<(Option<String>, Option<String>)> {
        self.state
            .toplevels
            .iter()
            .any(|rec| &rec.surface == surface)
            .then(|| toplevel_attrs(surface))
    }

    /// Configure autoritativo: geometria lógica + estados que o cliente recebe.
    /// A política (qual geometria/estado) é do shellkitd; aqui só o mecanismo.
    ///
    /// Nota: o xdg_toplevel NÃO tem estado "minimized" no protocolo; minimizar
    /// é esconder a superfície na cena (modelo/UI do shellkitd). O estado
    /// `Suspended` informa ao cliente que ele não está visível (pode parar de
    /// renderizar); versões antigas do protocolo filtram o estado no envio.
    pub fn configure_toplevel(
        &mut self,
        surface: &WlSurface,
        size: Option<(i32, i32)>,
        activated: bool,
        suspended: bool,
        maximized: bool,
    ) -> bool {
        let Some(rec) = self
            .state
            .toplevels
            .iter_mut()
            .find(|rec| &rec.surface == surface)
        else {
            return false;
        };
        rec.toplevel.with_pending_state(|state| {
            state.size = size.map(Size::<i32, Logical>::from);
            if activated {
                state.states.set(xdg_toplevel::State::Activated);
            } else {
                state.states.unset(xdg_toplevel::State::Activated);
            }
            if suspended {
                state.states.set(xdg_toplevel::State::Suspended);
            } else {
                state.states.unset(xdg_toplevel::State::Suspended);
            }
            if maximized {
                state.states.set(xdg_toplevel::State::Maximized);
            } else {
                state.states.unset(xdg_toplevel::State::Maximized);
            }
        });
        if rec.configures_in_flight.len() < MAX_CONFIGURES_IN_FLIGHT {
            let serial = rec.toplevel.send_configure();
            rec.track_configure(serial);
        } else {
            // `server_pending` do Smithay é único: cada chamada substitui o
            // estado ainda não enviado, portanto o mais novo vence sem fila
            // crescente. O dreno acontece em ack_configure ou no timeout.
            rec.configure_stats.coalesced += 1;
        }
        true
    }

    pub fn configure_stats(&self, surface: &WlSurface) -> Option<ConfigureStats> {
        self.state
            .toplevels
            .iter()
            .find(|rec| &rec.surface == surface)
            .map(|rec| rec.configure_stats)
    }

    /// Pede o fechamento ao cliente (xdg_toplevel.close); ele decide sair.
    pub fn close_toplevel(&mut self, surface: &WlSurface) -> bool {
        let Some(rec) = self
            .state
            .toplevels
            .iter()
            .find(|rec| &rec.surface == surface)
        else {
            return false;
        };
        rec.toplevel.send_close();
        true
    }

    /// Drena os commits e importa os buffers em texturas GL. A publicação no
    /// Servo (imagem externa) é do shellkitd — este crate não conhece o Servo.
    pub fn import_dirty(&mut self, renderer: &mut GlesRenderer) -> Vec<ImportedFrame> {
        let dirty: Vec<(WlSurface, u64)> = std::mem::take(&mut self.state.dirty);
        let mut frames = Vec::new();
        for (surface, _seq) in dirty {
            let Some(commit_count) = self
                .state
                .toplevels
                .iter()
                .find(|rec| rec.surface == surface)
                .map(|rec| rec.commit_count)
            else {
                continue;
            };
            let Some((buffer, buf_size)) = with_renderer_surface_state(&surface, |state| {
                (state.buffer().cloned(), state.buffer_size())
            }) else {
                continue;
            };
            let (Some(buffer), Some(size)) = (buffer, buf_size) else {
                continue;
            };
            let kind = match buffer_type(&buffer) {
                Some(BufferType::Dma) => "dmabuf",
                Some(BufferType::Shm) => "shm",
                _ => "other",
            };
            let damage = [Rectangle::<i32, smithay::utils::Buffer>::from_size(
                Size::from((size.w, size.h)),
            )];
            let imported = with_states(&surface, |states| {
                renderer.import_buffer(&buffer, Some(states), &damage)
            });
            match imported {
                Some(Ok(texture)) => {
                    log!(
                        "[comp] {kind}-imported surface={:?} seq={commit_count} tex={} size={}x{}",
                        surface.id(),
                        texture.tex_id(),
                        size.w,
                        size.h
                    );
                    frames.push(ImportedFrame {
                        surface,
                        seq: commit_count,
                        texture,
                        buffer,
                        size: (size.w, size.h),
                        kind,
                    });
                }
                Some(Err(err)) => {
                    log!(
                        "[comp] import-failed surface={:?} kind={kind} err={err}",
                        surface.id()
                    );
                }
                None => {
                    log!(
                        "[comp] import-unclassified surface={:?} kind={kind}",
                        surface.id()
                    );
                }
            }
        }
        frames
    }

    /// Frame callbacks DEPOIS do present (invariante 5.3: nunca no commit).
    pub fn send_frame_callbacks(&mut self, time_ms: u32) {
        for rec in &self.state.toplevels {
            with_surface_tree_downward(
                &rec.surface,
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
                        callback.done(time_ms);
                    }
                },
                |_, _, &()| true,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compositor(name: &str) -> Compositor {
        Compositor::new(
            name,
            "seat-test",
            "out-test",
            (800, 600),
            vec![],
            None,
            500,
            30,
        )
        .expect("compositor headless")
    }

    #[test]
    fn socket_e_estado_inicial() {
        let mut comp = compositor("shellkit-p1-test-0");
        assert_eq!(comp.socket_name(), "shellkit-p1-test-0");
        assert!(comp.take_events().is_empty());
    }

    #[test]
    fn configure_close_e_metadata_de_superficie_nao_toplevel() {
        // Recurso nulo é um WlSurface válido (wayland-server aceita null id),
        // mas não é um toplevel registrado: o mecanismo devolve false/None em
        // vez de panificar. A prova com toplevel real (foot) é o run scriptado
        // do shellkitd (docs/evidence/P1/).
        let mut comp = compositor("shellkit-p1-test-1");
        let null_id = smithay::reexports::wayland_server::backend::ObjectId::null();
        let surface = WlSurface::from_id(&comp.display.handle(), null_id).expect("null resource");
        assert!(!comp.configure_toplevel(&surface, Some((100, 100)), true, false, false));
        assert!(!comp.close_toplevel(&surface));
        assert!(comp.metadata(&surface).is_none());
    }
}
