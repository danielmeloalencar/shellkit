//! Backend de sessão real (TTY/DRM) para o M4.
//!
//! Baseado nas assinaturas verificadas em `referecias/smithay/anvil/src/udev.rs`
//! e `referecias/smithay/smithay-drm-extras/examples/simple.rs`. Uma GPU,
//! vários conectores em extend horizontal; hotplug/mirror ficam para depois do
//! teste manual. Não há readback nem hole-punch: cada saída recorta a textura
//! do mesmo WebView e apresenta por GBM/KMS.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use cursor_icon::CursorIcon;
use dpi::PhysicalSize;
use smithay::backend::allocator::gbm::{GbmAllocator, GbmBufferFlags, GbmDevice};
use smithay::backend::allocator::Fourcc;
use smithay::backend::drm::{
    DrmDevice, DrmDeviceFd, DrmEvent, DrmEventMetadata, DrmEventTime, DrmNode, GbmBufferedSurface,
    NodeType,
};
use smithay::backend::egl::{EGLContext, EGLDisplay};
use smithay::backend::input::{AbsolutePositionEvent, InputEvent, PointerMotionEvent};
use smithay::backend::libinput::{LibinputInputBackend, LibinputSessionInterface};
use smithay::backend::renderer::gles::{GlesRenderer, GlesTexture};
use smithay::backend::renderer::{Bind, Frame, ImportMem, Renderer};
use smithay::backend::session::libseat::LibSeatSession;
use smithay::backend::session::{Event as SessionEvent, Session};
use smithay::backend::udev::{all_gpus, primary_gpu, UdevBackend, UdevEvent};
use smithay::reexports::calloop::{LoopHandle, RegistrationToken};
use smithay::reexports::drm::control::crtc;
use smithay::reexports::drm::control::ModeTypeFlags;
use smithay::reexports::input::Libinput;
use smithay::reexports::rustix::fs::OFlags;
use smithay::utils::{
    Buffer, Clock, DeviceFd, Monotonic, Physical, Point, Rectangle, Size, Transform,
};
use smithay_drm_extras::drm_scanner::{DrmScanEvent, DrmScanner, SimpleCrtcMapper};

use crate::cursor::{CursorCacheKey, XCursor};
use crate::metrics::MetricsCollector;
use crate::HostInput;

type Surface = GbmBufferedSurface<GbmAllocator<DrmDeviceFd>, PendingPresent>;

#[derive(Debug, Clone, Copy)]
struct PendingPresent {
    /// Instante em que o frame entrou na fila GBM. Se já havia flip pendente,
    /// a submissão KMS ocorre mais tarde, no `frame_submitted` desse flip.
    queued_ns: u64,
    input_ns: Option<u64>,
    commit_ns: Option<u64>,
}

fn pipeline_has_capacity(depth: &AtomicU8) -> bool {
    depth.load(Ordering::Relaxed) < 2
}

fn reserve_present(depth: &AtomicU8) {
    let previous = depth.fetch_add(1, Ordering::Relaxed);
    debug_assert!(previous < 2, "pipeline DRM excedeu pendente + enfileirado");
}

fn complete_present(depth: &AtomicU8) {
    let previous = depth.fetch_sub(1, Ordering::Relaxed);
    debug_assert!(previous > 0, "flip sem profundidade de pipeline");
}

struct DrmOutput {
    name: String,
    crtc: crtc::Handle,
    x: i32,
    size: Size<i32, Physical>,
    refresh_interval_ns: u64,
    surface: Rc<RefCell<Surface>>,
    /// 0 = livre; 1 = flip pendente; 2 = pendente + próximo já enfileirado.
    pipeline_depth: Arc<AtomicU8>,
    /// Métricas preservadas enquanto a fila desta saída está cheia.
    pending_input_ns: Option<u64>,
    pending_commit_ns: Option<u64>,
}

pub struct DrmBackend {
    session: LibSeatSession,
    event_loop: LoopHandle<'static, ()>,
    session_source: RegistrationToken,
    drm_source: RegistrationToken,
    drm: Option<Rc<RefCell<DrmDevice>>>,
    libinput: Libinput,
    renderer: GlesRenderer,
    cursor: XCursor,
    cursor_textures: HashMap<(CursorCacheKey, Transform), GlesTexture>,
    metrics: Arc<MetricsCollector>,
    outputs: Vec<DrmOutput>,
    active: Rc<RefCell<bool>>,
    size: Size<i32, Physical>,
    inputs: Rc<RefCell<Vec<HostInput>>>,
    present_attempts: u64,
    render_node_path: PathBuf,
    /// VT para onde a libseat retorna depois de liberarmos master no exit.
    return_vt: Option<i32>,
    /// Flips físicos ainda não consumidos pelo loop para frame callbacks.
    presented_count: Arc<AtomicU64>,
    _sources: Vec<RegistrationToken>,
}

/// `drm::control::Mode::vrefresh()` está em Hz; o sleep e as métricas precisam
/// de nanossegundos por frame. O `smithay::output::Mode::refresh` é que está
/// em mHz — não confundir com o getter do drm-rs.
fn refresh_interval_ns(vrefresh_hz: u32) -> u64 {
    if vrefresh_hz == 0 {
        16_666_667
    } else {
        1_000_000_000_u64 / u64::from(vrefresh_hz)
    }
}

fn render_node_for_gpu(gpu_path: &Path) -> Option<PathBuf> {
    DrmNode::from_path(gpu_path)
        .ok()?
        .dev_path_with_type(NodeType::Render)
}

fn choose_gpu_path(
    primary: Option<PathBuf>,
    all: Vec<PathBuf>,
    has_render_node: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    primary
        .filter(|path| has_render_node(path))
        .or_else(|| all.into_iter().find(|path| has_render_node(path)))
}

fn requested_return_vt() -> Result<Option<i32>, String> {
    let Some(value) = std::env::var_os("SHELLKIT_RETURN_VT") else {
        return Ok(None);
    };
    let value = value
        .into_string()
        .map_err(|_| "SHELLKIT_RETURN_VT não é UTF-8".to_string())?;
    let vt = value
        .parse::<i32>()
        .map_err(|err| format!("SHELLKIT_RETURN_VT={value:?} inválida: {err}"))?;
    if vt <= 0 {
        return Err(format!(
            "SHELLKIT_RETURN_VT deve ser positiva, recebeu {vt}"
        ));
    }
    Ok(Some(vt))
}

/// Transformação da saída física. Monitores comuns não recebem nenhuma
/// rotação implícita. `SHELLKIT_DRM_TRANSFORM` configura painéis fisicamente
/// girados sem recompilar.
fn configured_transform() -> Transform {
    match std::env::var("SHELLKIT_DRM_TRANSFORM")
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "0" | "normal" => Transform::Normal,
        "90" | "_90" => Transform::_90,
        "180" | "_180" => Transform::_180,
        "270" | "_270" => Transform::_270,
        "flipped" => Transform::Flipped,
        _ => Transform::Normal,
    }
}

/// Caminho do binário `setfacl` (acl 2.3.2; API-LEDGER 2026-12-11).
const SETFACL: &str = "/usr/bin/setfacl";

/// O uid que recebe/tem revogado o ACL do render node: o usuário dos clientes
/// (`SUDO_UID`, o mesmo de `apps::client_identity`). Ausente, inválido ou `0`
/// (root não precisa de concessão) devolve `None`.
fn acl_client_uid(sudo_uid: Option<&std::ffi::OsStr>) -> Option<u32> {
    let uid = sudo_uid?.to_str()?.parse::<u32>().ok()?;
    (uid != 0).then_some(uid)
}

/// Argumentos para conceder o ACL: `-m u:<uid>:rw- <node>`.
fn setfacl_grant_args(render_node: &Path, uid: u32) -> Vec<String> {
    vec![
        "-m".to_string(),
        format!("u:{uid}:rw-"),
        render_node.display().to_string(),
    ]
}

/// Argumentos para revogar o ACL: `-x u:<uid> <node>`.
fn setfacl_revoke_args(render_node: &Path, uid: u32) -> Vec<String> {
    vec![
        "-x".to_string(),
        format!("u:{uid}"),
        render_node.display().to_string(),
    ]
}

fn run_setfacl(args: &[String]) -> Result<(), String> {
    let output = std::process::Command::new(SETFACL)
        .args(args)
        .output()
        .map_err(|err| format!("executar {SETFACL}: {err}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "exit {:?}: {}",
            output.status.code(),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// Concede ao usuário dos clientes acesso de leitura/escrita ao render node.
///
/// Somente quando há `SUDO_UID` (sessão elevada por sudo, caminho antigo do
/// M4). No modelo ADR-0026 o `shellkitd` já roda como o usuário logado no
/// getty, então o logind entrega o ACL dos devices a ele próprio e esta
/// concessão é um no-op (`SUDO_UID` ausente ⇒ `None`). Mantida para o caminho
/// elevado legado: os clientes rodam sem privilégio (`setpriv` com `SUDO_UID`,
/// `apps.rs`) e sem o acesso o Mesa deles cai para llvmpipe —
/// `libEGL warning: failed to open /dev/dri/renderD128: Permissão negada`
/// (run `tty-20261211-173009`). É revogada no encerramento.
fn grant_render_node_access(render_node: &Path) {
    let Some(uid) = acl_client_uid(std::env::var_os("SUDO_UID").as_deref()) else {
        crate::log!(
            "[m4] render node ACL: sem uid de cliente (SUDO_UID ausente/inválido); \
             clientes já têm acesso pela sessão do usuário"
        );
        return;
    };
    match run_setfacl(&setfacl_grant_args(render_node, uid)) {
        Ok(()) => crate::log!(
            "[m4] render node ACL concedido: u:{uid}:rw- em {} — clientes sem \
             privilégio usam a GPU",
            render_node.display()
        ),
        Err(err) => crate::log!(
            "[m4] AVISO: falhou ao conceder ACL no render node {} para uid {uid}: \
             {err} — clientes renderizam por software (llvmpipe)",
            render_node.display()
        ),
    }
}

/// Revogação best-effort no encerramento; erros não impedem o desligamento
/// (o logind reescreve os ACLs de uaccess na troca de sessão).
fn revoke_render_node_access(render_node: &Path) {
    let Some(uid) = acl_client_uid(std::env::var_os("SUDO_UID").as_deref()) else {
        return;
    };
    if let Err(err) = run_setfacl(&setfacl_revoke_args(render_node, uid)) {
        crate::log!("[m4] revogação do ACL do render node falhou (seguindo): {err}");
    }
}

/// `None` representa o backend nested, que não tem uma sessão DRM pausável.
/// Com a VT inativa, até o frame clock e o WebRender precisam ficar parados;
/// suprimir apenas o page flip ainda disputaria a GPU com o compositor da VT
/// ativa.
pub fn should_produce_frames(session_active: Option<bool>) -> bool {
    session_active.unwrap_or(true)
}

/// Sequência de ciclo de vida isolada do KMS para testar pausa, retomada e
/// encerramento sem abrir dispositivos reais.
trait SessionDevices {
    fn suspend_input(&mut self);
    fn resume_input(&mut self) -> Result<(), String>;
    fn pause_drm(&mut self);
    fn activate_drm(&mut self, reset: bool) -> Result<(), String>;
}

struct DrmSessionDevices<'a> {
    libinput: &'a mut Libinput,
    drm: &'a mut DrmDevice,
}

impl SessionDevices for DrmSessionDevices<'_> {
    fn suspend_input(&mut self) {
        self.libinput.suspend();
    }

    fn resume_input(&mut self) -> Result<(), String> {
        self.libinput
            .resume()
            .map_err(|_| "o backend não fornece detalhe do erro".to_string())
    }

    fn pause_drm(&mut self) {
        self.drm.pause();
    }

    fn activate_drm(&mut self, reset: bool) -> Result<(), String> {
        self.drm.activate(reset).map_err(|err| err.to_string())
    }
}

fn pause_session(devices: &mut impl SessionDevices, active: &RefCell<bool>) {
    devices.suspend_input();
    devices.pause_drm();
    *active.borrow_mut() = false;
}

/// O input para antes do master. O passo KMS seguinte é explícito no teardown:
/// nunca restauramos FB/estado de outro processo durante o exit.
fn shutdown_session(devices: &mut impl SessionDevices, active: &RefCell<bool>) {
    devices.suspend_input();
    *active.borrow_mut() = false;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TeardownStep {
    RemoveDrmSource,
    PauseDrmDevice,
    ClearOutputs,
    DropDrmDevice,
    ReturnVt,
    RemoveSessionSource,
}

/// Liberamos master enquanto ainda somos master e antes de qualquer troca de
/// VT. O display manager da VT de destino faz o modeset. O notifier da libseat
/// permanece forte até depois do retorno solicitado por libseat/logind.
fn ordered_teardown(mut apply: impl FnMut(TeardownStep)) {
    apply(TeardownStep::RemoveDrmSource);
    apply(TeardownStep::PauseDrmDevice);
    apply(TeardownStep::ClearOutputs);
    apply(TeardownStep::DropDrmDevice);
    apply(TeardownStep::ReturnVt);
    apply(TeardownStep::RemoveSessionSource);
}

fn activate_session(devices: &mut impl SessionDevices, active: &RefCell<bool>) {
    *active.borrow_mut() = false;
    if let Err(err) = devices.resume_input() {
        crate::log!("[m4] libinput resume falhou: {err}");
    }
    // Recuperar master não restaura o modeset deixado pela outra VT. O reset
    // faz o próximo queue_buffer religar as saídas, como o Relight do Domicile.
    match devices.activate_drm(true) {
        Ok(()) => {
            *active.borrow_mut() = true;
            crate::log!("[m4] sessão reativada; DRM master readquirido e modeset rearmado");
        }
        Err(err) => crate::log!("[m4] DRM activate falhou: {err}"),
    }
}

fn record_vblank(
    metrics: &MetricsCollector,
    output_id: u32,
    output_name: &str,
    metadata: &mut Option<DrmEventMetadata>,
    present: PendingPresent,
) {
    let Some(metadata) = metadata.as_ref() else {
        crate::log!("[m4] page flip sem metadata output={output_name}; jitter não registrado");
        return;
    };
    let (actual_vblank_ns, clock) = match metadata.time {
        DrmEventTime::Realtime(time) => (
            time.duration_since(UNIX_EPOCH)
                .unwrap_or(Duration::ZERO)
                .as_nanos() as u64,
            "realtime",
        ),
        DrmEventTime::Monotonic(flip_time) => {
            // DrmEventTime::Monotonic é CLOCK_MONOTONIC desde o boot, não a
            // duração submit→flip. Converte para o relógio UNIX das demais
            // métricas usando uma leitura pareada dos dois relógios.
            let monotonic_now: Duration = Clock::<Monotonic>::new().now().into();
            let since_flip = monotonic_now.saturating_sub(flip_time);
            let actual_ns = SystemTime::now()
                .checked_sub(since_flip)
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .unwrap_or(Duration::ZERO)
                .as_nanos() as u64;
            (actual_ns, "monotonic")
        }
    };
    let queue_to_flip_ms = actual_vblank_ns.saturating_sub(present.queued_ns) as f64 / 1_000_000.0;
    crate::log!(
        "[m4] page-flip output={output_name} seq={} clock={clock} queue_to_flip_ms={queue_to_flip_ms:.3}",
        metadata.sequence,
    );
    if let Some(commit_ns) = present.commit_ns {
        let commit_to_queue_ms = present.queued_ns.saturating_sub(commit_ns) as f64 / 1_000_000.0;
        let commit_to_present_ms = actual_vblank_ns.saturating_sub(commit_ns) as f64 / 1_000_000.0;
        crate::log!(
            "[m4] commit-present output={output_name} commit_to_queue_ms={commit_to_queue_ms:.3} queue_to_flip_ms={queue_to_flip_ms:.3} commit_to_present_ms={commit_to_present_ms:.3}"
        );
    }
    metrics.record_drm_present(output_id, actual_vblank_ns, metadata.sequence);
    if let Some(input_ns) = present.input_ns {
        metrics.record_input_latency(output_id, input_ns, actual_vblank_ns);
    }
    if let Some(commit_ns) = present.commit_ns {
        metrics.record_commit_latency(output_id, commit_ns, actual_vblank_ns);
    }
}

impl DrmBackend {
    pub fn new(
        event_loop: &LoopHandle<'static, ()>,
        metrics: Arc<MetricsCollector>,
    ) -> Result<Self, String> {
        let return_vt = requested_return_vt()?;
        let (mut session, session_notifier) =
            LibSeatSession::new().map_err(|err| format!("libseat: {err}"))?;
        let seat_name = session.seat();
        crate::log!(
            "[m4] libseat seat={seat_name} active={}",
            session.is_active()
        );

        let primary = primary_gpu(&seat_name).map_err(|err| format!("primary_gpu: {err}"))?;
        let all = all_gpus(&seat_name).unwrap_or_default();
        let gpu_path = choose_gpu_path(primary, all, |path| render_node_for_gpu(path).is_some())
            .ok_or_else(|| "nenhuma GPU DRM com render node encontrada no seat".to_string())?;
        let node = DrmNode::from_path(&gpu_path)
            .map_err(|err| format!("DrmNode {}: {err}", gpu_path.display()))?;
        crate::log!("[m4] DRM primário node={node} path={}", gpu_path.display());
        let render_node_path = render_node_for_gpu(&gpu_path)
            .ok_or_else(|| format!("sem render node para {}", gpu_path.display()))?;
        crate::log!("[m4] render node path={}", render_node_path.display());
        grant_render_node_access(&render_node_path);

        let fd = session
            .open(
                &gpu_path,
                OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NONBLOCK,
            )
            .map_err(|err| format!("abrir DRM {}: {err}", gpu_path.display()))?;
        let fd = DrmDeviceFd::new(DeviceFd::from(fd));
        let (mut drm, drm_notifier) =
            DrmDevice::new(fd.clone(), false).map_err(|err| format!("DrmDevice: {err}"))?;
        let gbm = GbmDevice::new(fd.clone()).map_err(|err| format!("GbmDevice: {err}"))?;

        let display =
            unsafe { EGLDisplay::new(gbm.clone()) }.map_err(|err| format!("EGLDisplay: {err}"))?;
        let egl_context = EGLContext::new(&display).map_err(|err| format!("EGLContext: {err}"))?;
        let renderer = unsafe { GlesRenderer::new(egl_context) }
            .map_err(|err| format!("GlesRenderer: {err}"))?;

        let mut scanner: DrmScanner<SimpleCrtcMapper> = DrmScanner::new();
        let scan = scanner
            .scan_connectors(&drm)
            .map_err(|err| format!("scan_connectors: {err}"))?;
        let mut connected = scan
            .into_iter()
            .filter_map(|event| match event {
                DrmScanEvent::Connected {
                    connector,
                    crtc: Some(crtc),
                } => Some((connector, crtc)),
                _ => None,
            })
            .collect::<Vec<_>>();
        connected.sort_by_key(|(connector, _)| {
            (
                connector.interface().as_str().to_string(),
                connector.interface_id(),
            )
        });
        if connected.is_empty() {
            return Err("nenhum conector DRM conectado com CRTC disponível".to_string());
        }

        let allocator = GbmAllocator::new(
            gbm.clone(),
            GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT,
        );
        let render_formats = renderer
            .egl_context()
            .dmabuf_render_formats()
            .iter()
            .copied()
            .collect::<Vec<_>>();
        let mut outputs = Vec::new();
        let mut output_by_crtc = HashMap::new();
        let mut next_x = 0;
        for (connector, crtc) in connected {
            let output_name = format!(
                "{}-{}",
                connector.interface().as_str(),
                connector.interface_id()
            );
            let mode = connector
                .modes()
                .iter()
                .find(|mode| mode.mode_type().contains(ModeTypeFlags::PREFERRED))
                .or_else(|| connector.modes().first())
                .copied()
                .ok_or_else(|| format!("conector {output_name} sem modos"))?;
            let (width, height) = mode.size();
            let size = Size::<i32, Physical>::from((width as i32, height as i32));
            let refresh_interval_ns = refresh_interval_ns(mode.vrefresh());
            crate::log!(
                "[m4] saída {} id={} pos=({},0) modo={}x{}@{}Hz interval={}ns",
                output_name,
                outputs.len(),
                next_x,
                width,
                height,
                mode.vrefresh(),
                refresh_interval_ns
            );
            let drm_surface = drm
                .create_surface(crtc, mode, &[connector.handle()])
                .map_err(|err| format!("create_surface {output_name}: {err}"))?;
            let surface = GbmBufferedSurface::new(
                drm_surface,
                allocator.clone(),
                &[Fourcc::Argb8888, Fourcc::Abgr8888],
                render_formats.clone(),
            )
            .map_err(|err| format!("GbmBufferedSurface {output_name}: {err}"))?;
            output_by_crtc.insert(crtc, outputs.len());
            metrics.set_output_interval(outputs.len() as u32, refresh_interval_ns);
            outputs.push(DrmOutput {
                name: output_name,
                crtc,
                x: next_x,
                size,
                refresh_interval_ns,
                surface: Rc::new(RefCell::new(surface)),
                pipeline_depth: Arc::new(AtomicU8::new(0)),
                pending_input_ns: None,
                pending_commit_ns: None,
            });
            next_x = next_x.saturating_add(size.w);
        }
        let size = Size::from((
            next_x,
            outputs
                .iter()
                .map(|output| output.size.h)
                .max()
                .unwrap_or(1),
        ));

        let inputs = Rc::new(RefCell::new(Vec::new()));
        let pointer = Rc::new(RefCell::new((size.w as f64 / 2.0, size.h as f64 / 2.0)));
        let active = Rc::new(RefCell::new(true));
        let mut libinput = Libinput::new_with_udev::<LibinputSessionInterface<LibSeatSession>>(
            session.clone().into(),
        );
        libinput
            .udev_assign_seat(&seat_name)
            .map_err(|_| format!("libinput udev_assign_seat {seat_name} falhou"))?;
        let libinput_backend = LibinputInputBackend::new(libinput.clone());
        let mut sources = Vec::new();

        let active_session = active.clone();
        let drm = Rc::new(RefCell::new(drm));
        // O callback não pode possuir o último Rc: no encerramento, o backend
        // precisa destruir o DrmDevice antes de remover o notifier da libseat.
        let drm_session = Rc::downgrade(&drm);
        let mut session_libinput = libinput.clone();
        let session_source = event_loop
            .insert_source(session_notifier, move |event, _, _| {
                let Some(drm_session) = drm_session.upgrade() else {
                    return;
                };
                let mut drm = drm_session.borrow_mut();
                let mut devices = DrmSessionDevices {
                    libinput: &mut session_libinput,
                    drm: &mut drm,
                };
                match event {
                    SessionEvent::PauseSession => {
                        pause_session(&mut devices, &active_session);
                        crate::log!("[m4] sessão pausada; DRM master liberado");
                    }
                    SessionEvent::ActivateSession => {
                        activate_session(&mut devices, &active_session);
                    }
                }
            })
            .map_err(|err| format!("registrar libseat notifier: {err}"))?;

        let input_queue = inputs.clone();
        let logical_size = Size::<i32, smithay::utils::Logical>::from((size.w, size.h));
        sources.push(
            event_loop
                .insert_source(libinput_backend, move |event, _, _| {
                    let mut queue = input_queue.borrow_mut();
                    match event {
                        InputEvent::Keyboard { event } => {
                            use smithay::backend::input::KeyboardKeyEvent;
                            queue.push(HostInput::Key {
                                code: u32::from(event.key_code()).saturating_sub(8),
                                state: event.state(),
                            });
                        }
                        InputEvent::PointerMotion { event } => {
                            let delta = event.delta();
                            let mut position = pointer.borrow_mut();
                            position.0 = (position.0 + delta.x).clamp(0.0, logical_size.w as f64);
                            position.1 = (position.1 + delta.y).clamp(0.0, logical_size.h as f64);
                            queue.push(HostInput::Motion {
                                x: position.0,
                                y: position.1,
                            });
                        }
                        InputEvent::PointerMotionAbsolute { event } => {
                            let point = event.position_transformed(logical_size);
                            *pointer.borrow_mut() = (point.x, point.y);
                            queue.push(HostInput::Motion {
                                x: point.x,
                                y: point.y,
                            });
                        }
                        InputEvent::PointerButton { event } => {
                            use smithay::backend::input::PointerButtonEvent;
                            queue.push(HostInput::Button {
                                code: event.button_code(),
                                state: event.state(),
                            });
                        }
                        _ => {}
                    }
                })
                .map_err(|err| format!("registrar libinput: {err}"))?,
        );

        let vblank_metrics = metrics.clone();
        let presented_count = Arc::new(AtomicU64::new(0));
        let vblank_presented = presented_count.clone();
        let vblank_outputs = outputs
            .iter()
            .map(|output| {
                (
                    output.crtc,
                    (
                        output_by_crtc[&output.crtc] as u32,
                        output.name.clone(),
                        output.surface.clone(),
                        output.pipeline_depth.clone(),
                    ),
                )
            })
            .collect::<HashMap<_, _>>();
        let drm_source = event_loop
            .insert_source(drm_notifier, move |event, metadata, _| match event {
                DrmEvent::VBlank(crtc) => {
                    let Some((output_id, output_name, surface, pipeline_depth)) =
                        vblank_outputs.get(&crtc)
                    else {
                        return;
                    };
                    if std::env::var_os("SHELLKIT_DEBUG_DRM").is_some() {
                        crate::log!("[DEBUG-m4tty] DRM VBlank recebido output={output_name}");
                    }
                    // O Anvil chama frame_submitted somente ao receber o
                    // evento DRM. É aqui que o buffer pendente vira atual e
                    // o user_data do page flip é devolvido; antecipar isso
                    // no loop de render libera buffers cedo demais.
                    let present = match surface.borrow_mut().frame_submitted() {
                        Ok(Some(present)) => present,
                        Ok(None) => {
                            crate::log!(
                                "[m4] vblank sem apresentação pendente output={output_name}"
                            );
                            return;
                        }
                        Err(err) => {
                            crate::log!("[m4] frame_submitted {output_name} falhou: {err}");
                            return;
                        }
                    };
                    // `frame_submitted` acabou de submeter o próximo frame que
                    // já estava enfileirado, se houver. Liberamos uma posição.
                    complete_present(pipeline_depth);
                    vblank_presented.fetch_add(1, Ordering::Relaxed);
                    record_vblank(&vblank_metrics, *output_id, output_name, metadata, present);
                }
                DrmEvent::Error(err) => crate::log!("[m4] DRM erro: {err}"),
            })
            .map_err(|err| format!("registrar DRM notifier: {err}"))?;

        let udev = UdevBackend::new(&seat_name).map_err(|err| format!("UdevBackend: {err}"))?;
        sources.push(
            event_loop
                .insert_source(udev, move |event, _, _| match event {
                    UdevEvent::Added { device_id, path } => {
                        crate::log!("[m4] udev added id={device_id} path={}", path.display());
                    }
                    UdevEvent::Changed { device_id } => {
                        crate::log!("[m4] udev changed id={device_id} (hotplug pendente)");
                    }
                    UdevEvent::Removed { device_id } => {
                        crate::log!("[m4] udev removed id={device_id} (hotplug pendente)");
                    }
                })
                .map_err(|err| format!("registrar udev: {err}"))?,
        );

        Ok(Self {
            session,
            event_loop: event_loop.clone(),
            session_source,
            drm_source,
            drm: Some(drm),
            cursor: XCursor::load(),
            cursor_textures: HashMap::new(),
            libinput,
            renderer,
            metrics,
            outputs,
            active,
            size,
            inputs,
            present_attempts: 0,
            render_node_path,
            return_vt,
            presented_count,
            _sources: sources,
        })
    }

    pub fn size(&self) -> Size<i32, Physical> {
        self.size
    }

    pub fn refresh_interval_ns(&self) -> u64 {
        self.outputs
            .iter()
            .map(|output| output.refresh_interval_ns)
            .min()
            .unwrap_or(16_666_667)
    }

    pub fn output_id_at(&self, x: f64, y: f64) -> u32 {
        self.outputs
            .iter()
            .position(|output| {
                x >= f64::from(output.x)
                    && x < f64::from(output.x + output.size.w)
                    && y >= 0.0
                    && y < f64::from(output.size.h)
            })
            .unwrap_or(0) as u32
    }

    /// Retângulos físicos das saídas em extend horizontal (`y=0`).
    pub fn output_rects(&self) -> Vec<(i32, i32, i32, i32)> {
        self.outputs
            .iter()
            .map(|output| (output.x, 0, output.size.w, output.size.h))
            .collect()
    }

    /// Caminho do render node do DRM desta sessão — o device que o feedback
    /// dmabuf v4 anuncia aos clientes.
    pub fn render_node_path(&self) -> &Path {
        &self.render_node_path
    }

    /// Existe ao menos uma saída capaz de aceitar render/queue sem exceder
    /// pendente + um frame à frente.
    pub fn has_pipeline_capacity(&self) -> bool {
        self.outputs
            .iter()
            .any(|output| pipeline_has_capacity(&output.pipeline_depth))
    }

    /// Flips físicos que ainda não geraram frame callbacks no loop principal.
    pub fn take_presented_count(&self) -> u64 {
        self.presented_count.swap(0, Ordering::Relaxed)
    }

    pub fn is_active(&self) -> bool {
        *self.active.borrow()
    }

    pub fn renderer(&mut self) -> &mut GlesRenderer {
        &mut self.renderer
    }

    pub fn take_inputs(&self) -> Vec<HostInput> {
        std::mem::take(&mut *self.inputs.borrow_mut())
    }

    pub fn change_vt(&mut self, vt: u8) -> Result<(), String> {
        self.session
            .change_vt(vt as i32)
            .map_err(|err| format!("change_vt({vt}): {err}"))
    }

    pub fn present(
        &mut self,
        texture: &GlesTexture,
        texture_size: PhysicalSize<u32>,
        input_ns: Option<u64>,
        commit_ns: Option<u64>,
        pointer: Option<((f64, f64), CursorIcon)>,
    ) -> Result<(), String> {
        self.present_attempts = self.present_attempts.saturating_add(1);
        let attempt = self.present_attempts;
        let debug = std::env::var_os("SHELLKIT_DEBUG_DRM").is_some();
        if debug && (attempt <= 4 || attempt.is_multiple_of(60)) {
            crate::log!(
                "[DEBUG-m4tty] present attempt={attempt} active={} outputs={}",
                *self.active.borrow(),
                self.outputs.len()
            );
        }
        if !*self.active.borrow() {
            return Ok(());
        }
        for (output_id, output) in self.outputs.iter_mut().enumerate() {
            if input_ns.is_some() {
                output.pending_input_ns = input_ns;
            }
            if commit_ns.is_some() {
                output.pending_commit_ns = commit_ns;
            }
            if !pipeline_has_capacity(&output.pipeline_depth) {
                // Já existe flip pendente e um próximo frame enfileirado. Não
                // sobrescrever `queued_fb`; preservar as métricas para a vaga.
                if debug && (attempt <= 4 || commit_ns.is_some()) {
                    let commit_age_ms = output.pending_commit_ns.map(|commit_ns| {
                        crate::current_time_ns().saturating_sub(commit_ns) as f64 / 1_000_000.0
                    });
                    crate::log!(
                        "[DEBUG-m4tty] attempt={attempt} output={} pipeline cheio: present pulado commit_age_ms={commit_age_ms:?}",
                        output.name
                    );
                }
                continue;
            }
            if debug && attempt <= 4 {
                crate::log!(
                    "[DEBUG-m4tty] attempt={attempt} output={} next_buffer:in",
                    output.name
                );
            }
            if output.x < 0
                || output.x.saturating_add(output.size.w) > texture_size.width as i32
                || output.size.h > texture_size.height as i32
            {
                return Err(format!(
                    "recorte {} excede textura {}x{}",
                    output.name, texture_size.width, texture_size.height
                ));
            }
            let mut surface = output.surface.borrow_mut();
            let (mut dmabuf, _age) = surface
                .next_buffer()
                .map_err(|err| format!("next_buffer {}: {err}", output.name))?;
            if debug && attempt <= 4 {
                crate::log!(
                    "[DEBUG-m4tty] attempt={attempt} output={} next_buffer:out bind:in",
                    output.name
                );
            }
            let transform = configured_transform();
            let target_size = transform.transform_size(output.size);
            let damage = [Rectangle::from_size(target_size)];
            // Prepara e cacheia a textura antes de abrir o frame, que mantém
            // um empréstimo mutável do renderer até o fim do desenho.
            let cursor_draw = if let Some(((x, y), icon)) = pointer {
                let local_x = x - f64::from(output.x);
                let local_y = y;
                if (0.0..f64::from(output.size.w)).contains(&local_x)
                    && (0.0..f64::from(output.size.h)).contains(&local_y)
                {
                    let cursor = self.cursor.get_image(icon, 1);
                    let inverse = transform.invert();
                    let geometry = cursor.geometry(inverse);
                    let cache_key = (cursor.cache_key, inverse);
                    if geometry.bitmap_size.w > 0 && geometry.bitmap_size.h > 0 {
                        if !self.cursor_textures.contains_key(&cache_key) {
                            let pixels = cursor.turned_pixels(inverse);
                            let texture = self
                                .renderer
                                .import_memory(
                                    &pixels,
                                    Fourcc::Argb8888,
                                    geometry.bitmap_size,
                                    false,
                                )
                                .map_err(|err| {
                                    format!("cursor import_memory {}: {err}", output.name)
                                })?;
                            self.cursor_textures.insert(cache_key, texture);
                        }
                        let pointer = Point::<i32, Physical>::from((
                            local_x.round() as i32,
                            local_y.round() as i32,
                        ));
                        let position =
                            transform.transform_point_in(pointer, &output.size) - geometry.hotspot;
                        let dest = Rectangle::new(position, geometry.rendered_size);
                        let src = Rectangle::<f64, Buffer>::from_size(Size::from((
                            f64::from(geometry.bitmap_size.w),
                            f64::from(geometry.bitmap_size.h),
                        )));
                        let cursor_damage = [Rectangle::from_size(geometry.rendered_size)];
                        self.cursor_textures
                            .get(&cache_key)
                            .cloned()
                            .map(|texture| (texture, src, dest, cursor_damage))
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            };
            let mut framebuffer = self
                .renderer
                .bind(&mut dmabuf)
                .map_err(|err| format!("bind dmabuf {}: {err}", output.name))?;
            if debug && attempt <= 4 {
                crate::log!(
                    "[DEBUG-m4tty] attempt={attempt} output={} bind:out render:in",
                    output.name
                );
            }
            {
                let mut frame = self
                    .renderer
                    .render(&mut framebuffer, output.size, transform)
                    .map_err(|err| format!("render {}: {err}", output.name))?;
                frame
                    .clear([0.05, 0.05, 0.07, 1.0].into(), &damage)
                    .map_err(|err| format!("clear {}: {err}", output.name))?;
                let src = Rectangle::<f64, Buffer>::new(
                    (f64::from(output.x), 0.0).into(),
                    Size::from((f64::from(output.size.w), f64::from(output.size.h))),
                );
                let dst = Rectangle::<i32, Physical>::from_size(target_size);
                frame
                    .render_texture_from_to(
                        texture,
                        src,
                        dst,
                        &damage,
                        &[],
                        // A rotação da saída já está na projeção criada por
                        // `render()`. Aqui só se corrige a origem do FBO Servo.
                        crate::SERVO_TEXTURE_TRANSFORM,
                        1.0,
                        None,
                        &[],
                    )
                    .map_err(|err| format!("render_texture_from_to {}: {err}", output.name))?;
                // O cursor é uma textura XCursor real. Assim como no Domicile,
                // ele fica upright no espaço físico final, mesmo com painel
                // girado; o hotspot acompanha a escala do bitmap escolhido.
                if let Some((texture, src, dest, cursor_damage)) = cursor_draw {
                    frame
                        .render_texture_from_to(
                            &texture,
                            src,
                            dest,
                            &cursor_damage,
                            &[],
                            Transform::Normal,
                            1.0,
                            None,
                            &[],
                        )
                        .map_err(|err| format!("cursor render {}: {err}", output.name))?;
                }
            }
            if debug && attempt <= 4 {
                crate::log!(
                    "[DEBUG-m4tty] attempt={attempt} output={} render:out queue_buffer:in",
                    output.name
                );
            }
            drop(framebuffer);
            let present = PendingPresent {
                queued_ns: crate::current_time_ns(),
                input_ns: output.pending_input_ns.take(),
                commit_ns: output.pending_commit_ns.take(),
            };
            surface
                .queue_buffer(None, Some(damage.to_vec()), present)
                .map_err(|err| format!("queue_buffer {}: {err}", output.name))?;
            // Com um flip pendente, `queue_buffer` apenas guarda `queued_fb`;
            // `frame_submitted` fará a submissão KMS no evento desse flip.
            reserve_present(&output.pipeline_depth);
            if debug && attempt <= 4 {
                crate::log!(
                    "[DEBUG-m4tty] attempt={attempt} output={} queue_buffer:out",
                    output.name
                );
            }
            self.metrics.record_submit(output_id as u32);
        }
        Ok(())
    }
}

impl Drop for DrmBackend {
    fn drop(&mut self) {
        revoke_render_node_access(&self.render_node_path);
        if let Some(drm) = self.drm.as_ref() {
            let mut drm = drm.borrow_mut();
            let mut devices = DrmSessionDevices {
                libinput: &mut self.libinput,
                drm: &mut drm,
            };
            shutdown_session(&mut devices, &self.active);
        }
        ordered_teardown(|step| {
            match step {
                TeardownStep::RemoveDrmSource => self.event_loop.remove(self.drm_source),
                TeardownStep::PauseDrmDevice => {
                    if let Some(drm) = self.drm.as_ref() {
                        drm.borrow_mut().pause();
                    }
                    crate::log!(
                        "[m4] master liberado antes da VT; restore de FB alheio desativado"
                    );
                }
                TeardownStep::ClearOutputs => self.outputs.clear(),
                TeardownStep::DropDrmDevice => {
                    drop(self.drm.take());
                    crate::log!("[m4] DRM destruído com notifier da libseat presente");
                }
                TeardownStep::ReturnVt => {
                    if let Some(vt) = self.return_vt {
                        match self.session.change_vt(vt) {
                            Ok(()) => {
                                crate::log!("[m4] retorno para VT{vt} solicitado via libseat")
                            }
                            Err(err) => {
                                crate::log!("[m4] retorno libseat para VT{vt} falhou: {err}")
                            }
                        }
                    }
                }
                TeardownStep::RemoveSessionSource => self.event_loop.remove(self.session_source),
            }
            crate::log!("[m4] teardown concluído step={step:?}");
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{
        acl_client_uid, activate_session, choose_gpu_path, complete_present, configured_transform,
        ordered_teardown, pause_session, pipeline_has_capacity, refresh_interval_ns,
        reserve_present, setfacl_grant_args, setfacl_revoke_args, should_produce_frames,
        shutdown_session, SessionDevices, TeardownStep,
    };
    use smithay::utils::Transform;
    use std::cell::RefCell;
    use std::ffi::OsStr;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU8, Ordering};

    #[derive(Default)]
    struct FakeDevices {
        calls: Vec<String>,
        fail_activate: bool,
    }

    impl SessionDevices for FakeDevices {
        fn suspend_input(&mut self) {
            self.calls.push("input:suspend".into());
        }

        fn resume_input(&mut self) -> Result<(), String> {
            self.calls.push("input:resume".into());
            Ok(())
        }

        fn pause_drm(&mut self) {
            self.calls.push("drm:pause".into());
        }

        fn activate_drm(&mut self, reset: bool) -> Result<(), String> {
            self.calls.push(format!("drm:activate(reset={reset})"));
            if self.fail_activate {
                Err("falha proposital".into())
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn gpu_sem_render_node_e_ignorada_na_selecao() {
        let primary = Some(PathBuf::from("/dev/dri/card1"));
        let all = vec![
            PathBuf::from("/dev/dri/card1"),
            PathBuf::from("/dev/dri/card0"),
        ];
        let selected = choose_gpu_path(primary, all, |path| path == Path::new("/dev/dri/card0"));
        assert_eq!(selected, Some(PathBuf::from("/dev/dri/card0")));
    }

    #[test]
    fn pipeline_permite_um_frame_a_frente_e_libera_no_flip() {
        let depth = AtomicU8::new(0);
        assert!(pipeline_has_capacity(&depth));
        reserve_present(&depth);
        assert_eq!(depth.load(Ordering::Relaxed), 1);
        assert!(pipeline_has_capacity(&depth));
        reserve_present(&depth);
        assert_eq!(depth.load(Ordering::Relaxed), 2);
        assert!(!pipeline_has_capacity(&depth));

        complete_present(&depth);
        assert_eq!(depth.load(Ordering::Relaxed), 1);
        assert!(pipeline_has_capacity(&depth));
        complete_present(&depth);
        assert_eq!(depth.load(Ordering::Relaxed), 0);
        assert!(pipeline_has_capacity(&depth));
    }

    #[test]
    fn refresh_hz_para_intervalo_ns() {
        assert_eq!(refresh_interval_ns(60), 16_666_666);
        assert_eq!(refresh_interval_ns(120), 8_333_333);
        assert_eq!(refresh_interval_ns(0), 16_666_667);
    }

    #[test]
    fn transform_padrao_preserva_texto_e_canto_superior_esquerdo() {
        let anterior = std::env::var_os("SHELLKIT_DRM_TRANSFORM");
        unsafe { std::env::remove_var("SHELLKIT_DRM_TRANSFORM") };
        assert_eq!(configured_transform(), Transform::Normal);
        if let Some(valor) = anterior {
            unsafe { std::env::set_var("SHELLKIT_DRM_TRANSFORM", valor) };
        }
    }

    #[test]
    fn sessao_drm_inativa_nao_produz_frames() {
        assert!(!should_produce_frames(Some(false)));
        assert!(should_produce_frames(Some(true)));
        assert!(should_produce_frames(None));
    }

    #[test]
    fn pausa_e_encerramento_liberam_input_antes_do_drm() {
        let active = RefCell::new(true);
        let mut devices = FakeDevices::default();
        pause_session(&mut devices, &active);
        assert_eq!(devices.calls, ["input:suspend", "drm:pause"]);
        assert!(!*active.borrow());
    }

    #[test]
    fn encerramento_suspende_input_antes_de_liberar_master() {
        for initially_active in [true, false] {
            let active = RefCell::new(initially_active);
            let mut devices = FakeDevices::default();
            shutdown_session(&mut devices, &active);
            assert_eq!(devices.calls, ["input:suspend"]);
            assert!(!*active.borrow());
        }
    }

    #[test]
    fn teardown_libera_master_e_retorna_vt_antes_de_liberar_a_sessao() {
        let mut steps = Vec::new();
        ordered_teardown(|step| steps.push(step));
        assert_eq!(
            steps,
            [
                TeardownStep::RemoveDrmSource,
                TeardownStep::PauseDrmDevice,
                TeardownStep::ClearOutputs,
                TeardownStep::DropDrmDevice,
                TeardownStep::ReturnVt,
                TeardownStep::RemoveSessionSource,
            ]
        );
    }

    #[test]
    fn retomada_rearma_modeset_antes_de_liberar_frames() {
        let active = RefCell::new(false);
        let mut devices = FakeDevices::default();
        activate_session(&mut devices, &active);
        assert_eq!(devices.calls, ["input:resume", "drm:activate(reset=true)"]);
        assert!(*active.borrow());
    }

    #[test]
    fn falha_na_retomada_mantem_frames_bloqueados() {
        let active = RefCell::new(true);
        let mut devices = FakeDevices {
            fail_activate: true,
            ..FakeDevices::default()
        };
        activate_session(&mut devices, &active);
        assert!(!*active.borrow());
        assert!(!should_produce_frames(Some(*active.borrow())));
    }

    #[test]
    fn acl_do_render_node_usa_o_uid_dos_clientes() {
        assert_eq!(acl_client_uid(Some(OsStr::new("1000"))), Some(1000));
        assert_eq!(acl_client_uid(Some(OsStr::new("0"))), None);
        assert_eq!(acl_client_uid(Some(OsStr::new("x"))), None);
        assert_eq!(acl_client_uid(Some(OsStr::new(""))), None);
        assert_eq!(acl_client_uid(None), None);
    }

    #[test]
    fn setfacl_concede_e_revoga_somente_o_uid_do_cliente() {
        let node = Path::new("/dev/dri/renderD128");
        assert_eq!(
            setfacl_grant_args(node, 1000),
            ["-m", "u:1000:rw-", "/dev/dri/renderD128"]
        );
        assert_eq!(
            setfacl_revoke_args(node, 1000),
            ["-x", "u:1000", "/dev/dri/renderD128"]
        );
    }
}
