//! Backend de sessão real (TTY/DRM) para o M4.
//!
//! Baseado nas assinaturas verificadas em `referecias/smithay/anvil/src/udev.rs`
//! e `referecias/smithay/smithay-drm-extras/examples/simple.rs`. Uma GPU,
//! vários conectores em extend horizontal; hotplug/mirror ficam para depois do
//! teste manual. Não há readback nem hole-punch: cada saída recorta a textura
//! do mesmo WebView e apresenta por GBM/KMS.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dpi::PhysicalSize;
use smithay::backend::allocator::gbm::{GbmAllocator, GbmBufferFlags, GbmDevice};
use smithay::backend::allocator::Fourcc;
use smithay::backend::drm::{
    DrmDevice, DrmDeviceFd, DrmEvent, DrmEventMetadata, DrmEventTime, DrmNode, GbmBufferedSurface,
};
use smithay::backend::egl::{EGLContext, EGLDisplay};
use smithay::backend::input::{AbsolutePositionEvent, InputEvent, PointerMotionEvent};
use smithay::backend::libinput::{LibinputInputBackend, LibinputSessionInterface};
use smithay::backend::renderer::gles::{GlesRenderer, GlesTexture};
use smithay::backend::renderer::{Bind, Frame, Renderer};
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

use crate::metrics::MetricsCollector;
use crate::HostInput;

type Surface = GbmBufferedSurface<GbmAllocator<DrmDeviceFd>, PendingPresent>;

#[derive(Debug, Clone, Copy)]
struct PendingPresent {
    submitted_ns: u64,
    input_ns: Option<u64>,
    commit_ns: Option<u64>,
}

struct DrmOutput {
    name: String,
    crtc: crtc::Handle,
    x: i32,
    size: Size<i32, Physical>,
    refresh_interval_ns: u64,
    surface: Rc<RefCell<Surface>>,
}

pub struct DrmBackend {
    session: LibSeatSession,
    renderer: GlesRenderer,
    metrics: Arc<MetricsCollector>,
    outputs: Vec<DrmOutput>,
    active: Rc<RefCell<bool>>,
    size: Size<i32, Physical>,
    inputs: Rc<RefCell<Vec<HostInput>>>,
    present_attempts: u64,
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

/// Transformação da saída física. O padrão cobre o monitor usado no teste M4,
/// que precisa da rotação oposta a `_90` para deixar o painel no topo.
/// `SHELLKIT_DRM_TRANSFORM` permite corrigir outra orientação sem recompilar.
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
        _ => Transform::_270,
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
    crate::log!(
        "[m4] page-flip output={output_name} seq={} clock={clock} commit_to_flip_ms={:.3}",
        metadata.sequence,
        actual_vblank_ns.saturating_sub(present.submitted_ns) as f64 / 1_000_000.0
    );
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
        let (mut session, session_notifier) =
            LibSeatSession::new().map_err(|err| format!("libseat: {err}"))?;
        let seat_name = session.seat();
        crate::log!(
            "[m4] libseat seat={seat_name} active={}",
            session.is_active()
        );

        let gpu_path = primary_gpu(&seat_name)
            .map_err(|err| format!("primary_gpu: {err}"))?
            .or_else(|| {
                all_gpus(&seat_name)
                    .ok()
                    .and_then(|mut gpus| gpus.drain(..).next())
            })
            .ok_or_else(|| "nenhuma GPU DRM encontrada no seat".to_string())?;
        let node = DrmNode::from_path(&gpu_path)
            .map_err(|err| format!("DrmNode {}: {err}", gpu_path.display()))?;
        crate::log!("[m4] DRM primário node={node} path={}", gpu_path.display());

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
        let drm_session = Rc::new(RefCell::new(drm));
        sources.push(
            event_loop
                .insert_source(session_notifier, move |event, _, _| match event {
                    SessionEvent::PauseSession => {
                        libinput.suspend();
                        drm_session.borrow_mut().pause();
                        *active_session.borrow_mut() = false;
                        crate::log!("[m4] sessão pausada; DRM master liberado");
                    }
                    SessionEvent::ActivateSession => {
                        if libinput.resume().is_err() {
                            crate::log!("[m4] libinput resume falhou");
                        }
                        match drm_session.borrow_mut().activate(false) {
                            Ok(()) => {
                                *active_session.borrow_mut() = true;
                                crate::log!("[m4] sessão reativada; DRM master readquirido");
                            }
                            Err(err) => crate::log!("[m4] DRM activate falhou: {err}"),
                        }
                    }
                })
                .map_err(|err| format!("registrar libseat notifier: {err}"))?,
        );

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
        let vblank_outputs = outputs
            .iter()
            .map(|output| {
                (
                    output.crtc,
                    (
                        output_by_crtc[&output.crtc] as u32,
                        output.name.clone(),
                        output.surface.clone(),
                    ),
                )
            })
            .collect::<HashMap<_, _>>();
        sources.push(
            event_loop
                .insert_source(drm_notifier, move |event, metadata, _| match event {
                    DrmEvent::VBlank(crtc) => {
                        let Some((output_id, output_name, surface)) = vblank_outputs.get(&crtc)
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
                        record_vblank(&vblank_metrics, *output_id, output_name, metadata, present);
                    }
                    DrmEvent::Error(err) => crate::log!("[m4] DRM erro: {err}"),
                })
                .map_err(|err| format!("registrar DRM notifier: {err}"))?,
        );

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
            renderer,
            metrics,
            outputs,
            active,
            size,
            inputs,
            present_attempts: 0,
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
        pointer: Option<(f64, f64)>,
    ) -> Result<(), String> {
        self.present_attempts = self.present_attempts.saturating_add(1);
        let attempt = self.present_attempts;
        let debug = std::env::var_os("SHELLKIT_DEBUG_DRM").is_some();
        if debug && (attempt <= 4 || attempt % 60 == 0) {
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
            let transform = configured_transform();
            let target_size = transform.transform_size(output.size);
            let damage = [Rectangle::from_size(target_size)];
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
                        // A rotação já está na projeção criada por
                        // `render()`. Passá-la também aqui giraria duas vezes.
                        Transform::Normal,
                        1.0,
                        None,
                        &[],
                    )
                    .map_err(|err| format!("render_texture_from_to {}: {err}", output.name))?;
                // No DRM não há janela host nem cursor de hardware nesta
                // entrega. Desenha o cursor na própria cena, depois da
                // transformação da saída, para ele acompanhar a rotação.
                if let Some((x, y)) = pointer {
                    let local_x = x - f64::from(output.x);
                    let local_y = y;
                    if (0.0..f64::from(output.size.w)).contains(&local_x)
                        && (0.0..f64::from(output.size.h)).contains(&local_y)
                    {
                        let point = transform.transform_point_in(
                            Point::<i32, Physical>::from((
                                local_x.round() as i32,
                                local_y.round() as i32,
                            )),
                            &output.size,
                        );
                        // Seta aproximada por retângulos: o GlesFrame só
                        // desenha retângulos, então a ponta é escalonada.
                        let shape = [
                            (0_i32, 0_i32, 4_i32, 4_i32),
                            (2, 4, 8, 4),
                            (4, 8, 12, 4),
                            (6, 12, 16, 4),
                            (8, 16, 4, 10),
                        ];
                        let rects = shape
                            .into_iter()
                            .map(|(dx, dy, w, h)| {
                                Rectangle::new(
                                    Point::<i32, Physical>::from((point.x + dx, point.y + dy)),
                                    Size::from((w, h)),
                                )
                            })
                            .filter(|rect| {
                                rect.loc.x >= 0
                                    && rect.loc.y >= 0
                                    && rect.loc.x + rect.size.w <= target_size.w
                                    && rect.loc.y + rect.size.h <= target_size.h
                            })
                            .collect::<Vec<_>>();
                        frame
                            .clear([1.0, 1.0, 1.0, 1.0].into(), &rects)
                            .map_err(|err| format!("cursor clear {}: {err}", output.name))?;
                    }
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
                submitted_ns: crate::current_time_ns(),
                input_ns,
                commit_ns,
            };
            surface
                .queue_buffer(None, Some(damage.to_vec()), present)
                .map_err(|err| format!("queue_buffer {}: {err}", output.name))?;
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

#[cfg(test)]
mod tests {
    use super::refresh_interval_ns;

    #[test]
    fn refresh_hz_para_intervalo_ns() {
        assert_eq!(refresh_interval_ns(60), 16_666_666);
        assert_eq!(refresh_interval_ns(120), 8_333_333);
        assert_eq!(refresh_interval_ns(0), 16_666_667);
    }
}
