//! T4b — cliente de captura do shellkit (SPEC 8: `ext-image-copy-capture-v1`).
//!
//! O backend Screenshot (thread de serviços) envia um `CaptureRequest` ao
//! loop principal; o loop spawna ESTA thread, que conecta ao próprio socket
//! do compositor como cliente Wayland real (`Connection::from_socket` —
//! sem tocar o env global do processo), negocia a sessão, aloca o buffer
//! SHM e espera o frame. O preenchimento do buffer é do loop principal
//! (`fill_capture_frame`, sob `dev-screenshot` — restrição 3); aqui só se
//! lê o resultado e grava o PNG.
//!
//! APIs verificadas no ledger: wayland-client 0.31.15
//! (`from_socket`:94, `EventQueue::roundtrip`:420), protocolos staging do
//! wayland-protocols 0.32.13 (nomes gerados `attach_buffer`/`damage_buffer`/
//! `capture`, `Options::empty()`, eventos enum como `WEnum`).

use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use wayland_client as wlc;
use wayland_protocols::ext::image_capture_source::v1::client::{
    ext_image_capture_source_v1, ext_output_image_capture_source_manager_v1,
};
use wayland_protocols::ext::image_copy_capture::v1::client::{
    ext_image_copy_capture_frame_v1, ext_image_copy_capture_manager_v1,
    ext_image_copy_capture_session_v1,
};
use wlc::protocol::{wl_buffer, wl_output, wl_registry, wl_shm, wl_shm_pool};
use wlc::{Connection, Dispatch, EventQueue, QueueHandle};

/// Spawna a thread de captura; a resposta (PNG ou erro) volta pelo oneshot.
/// Se a thread não nascer, o sender cai e o backend responde 2 (honesto).
pub fn spawn_capture(
    socket_name: String,
    reply: futures_channel::oneshot::Sender<Result<PathBuf, String>>,
) {
    let spawned = std::thread::Builder::new()
        .name("shellkit-capture".into())
        .spawn(move || {
            let result = capture_to_png(&socket_name);
            if let Err(error) = &result {
                crate::log!("[m5] capture: {error}");
            }
            let _ = reply.send(result);
        });
    if spawned.is_err() {
        crate::log!("[m5] capture: não foi possível criar a thread");
    }
}

#[derive(Default)]
struct CaptureState {
    shm: Option<wl_shm::WlShm>,
    output: Option<wl_output::WlOutput>,
    source_manager:
        Option<ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1>,
    capture_manager: Option<ext_image_copy_capture_manager_v1::ExtImageCopyCaptureManagerV1>,
    buffer_size: Option<(u32, u32)>,
    has_abgr8888: bool,
    constraints_done: bool,
    ready: bool,
    failed: bool,
}

impl CaptureState {
    fn globals_ready(&self) -> bool {
        self.shm.is_some()
            && self.output.is_some()
            && self.source_manager.is_some()
            && self.capture_manager.is_some()
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for CaptureState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_shm" => {
                    state.shm = Some(registry.bind::<wl_shm::WlShm, _, _>(name, 1, qh, ()));
                }
                "wl_output" => {
                    if state.output.is_none() {
                        state.output =
                            Some(registry.bind::<wl_output::WlOutput, _, _>(name, version, qh, ()));
                    }
                }
                "ext_output_image_capture_source_manager_v1" => {
                    state.source_manager = Some(registry.bind::<
                        ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1,
                        _,
                        _,
                    >(name, 1, qh, ()));
                }
                "ext_image_copy_capture_manager_v1" => {
                    state.capture_manager = Some(registry.bind::<
                        ext_image_copy_capture_manager_v1::ExtImageCopyCaptureManagerV1,
                        _,
                        _,
                    >(name, 1, qh, ()));
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<wl_shm::WlShm, ()> for CaptureState {
    fn event(
        _: &mut Self,
        _: &wl_shm::WlShm,
        _: wl_shm::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<wl_shm_pool::WlShmPool, ()> for CaptureState {
    fn event(
        _: &mut Self,
        _: &wl_shm_pool::WlShmPool,
        _: wl_shm_pool::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<wl_buffer::WlBuffer, ()> for CaptureState {
    fn event(
        _: &mut Self,
        _: &wl_buffer::WlBuffer,
        _: wl_buffer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<wl_output::WlOutput, ()> for CaptureState {
    fn event(
        _: &mut Self,
        _: &wl_output::WlOutput,
        _: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1, ()>
    for CaptureState
{
    fn event(
        _: &mut Self,
        _: &ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1,
        _: ext_output_image_capture_source_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<ext_image_capture_source_v1::ExtImageCaptureSourceV1, ()> for CaptureState {
    fn event(
        _: &mut Self,
        _: &ext_image_capture_source_v1::ExtImageCaptureSourceV1,
        _: ext_image_capture_source_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<ext_image_copy_capture_manager_v1::ExtImageCopyCaptureManagerV1, ()>
    for CaptureState
{
    fn event(
        _: &mut Self,
        _: &ext_image_copy_capture_manager_v1::ExtImageCopyCaptureManagerV1,
        _: ext_image_copy_capture_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ext_image_copy_capture_session_v1::ExtImageCopyCaptureSessionV1, ()>
    for CaptureState
{
    fn event(
        state: &mut Self,
        _: &ext_image_copy_capture_session_v1::ExtImageCopyCaptureSessionV1,
        event: ext_image_copy_capture_session_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use ext_image_copy_capture_session_v1::Event;
        match event {
            Event::BufferSize { width, height } => state.buffer_size = Some((width, height)),
            Event::ShmFormat { format } => {
                if matches!(format, wlc::WEnum::Value(wl_shm::Format::Abgr8888)) {
                    state.has_abgr8888 = true;
                }
            }
            Event::Done => state.constraints_done = true,
            _ => {}
        }
    }
}

impl Dispatch<ext_image_copy_capture_frame_v1::ExtImageCopyCaptureFrameV1, ()> for CaptureState {
    fn event(
        state: &mut Self,
        _: &ext_image_copy_capture_frame_v1::ExtImageCopyCaptureFrameV1,
        event: ext_image_copy_capture_frame_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use ext_image_copy_capture_frame_v1::Event;
        match event {
            Event::Ready => state.ready = true,
            Event::Failed { .. } => state.failed = true,
            _ => {}
        }
    }
}

/// Roundtrips até `done` ou o prazo estourar (o compositor despacha no
/// próprio loop; cada roundtrip completa em ~um frame).
fn wait_for(
    conn: &Connection,
    queue: &mut EventQueue<CaptureState>,
    state: &mut CaptureState,
    done: impl Fn(&CaptureState) -> bool,
    timeout: Duration,
) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        if done(state) {
            return true;
        }
        if Instant::now() >= deadline {
            return done(state);
        }
        if conn.flush().is_err() {
            return false;
        }
        if queue.roundtrip(state).is_err() {
            return false;
        }
    }
}

/// Negocia a captura da primeira saída e grava o PNG. Bloqueia ESTA thread
/// (nunca o loop principal). Sem `dev-screenshot` o compositor falha o
/// frame e o erro volta honesto.
fn capture_to_png(socket_name: &str) -> Result<PathBuf, String> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR ausente")?;
    let path = PathBuf::from(runtime).join(socket_name);
    let stream = UnixStream::connect(&path).map_err(|e| format!("conectar {path:?}: {e}"))?;
    let conn = Connection::from_socket(stream).map_err(|e| format!("from_socket: {e}"))?;
    let mut queue = conn.new_event_queue();
    let mut state = CaptureState::default();
    conn.display().get_registry(&queue.handle(), ());
    if !wait_for(
        &conn,
        &mut queue,
        &mut state,
        |s| s.globals_ready(),
        Duration::from_secs(3),
    ) {
        return Err("globals de captura não anunciados".into());
    }
    let qh = queue.handle();
    let output = state.output.clone().ok_or("sem output")?;
    let source_manager = state.source_manager.clone().ok_or("sem source manager")?;
    let capture_manager = state.capture_manager.clone().ok_or("sem capture manager")?;
    let source = source_manager.create_source(&output, &qh, ());
    let session = capture_manager.create_session(
        &source,
        ext_image_copy_capture_manager_v1::Options::empty(),
        &qh,
        (),
    );
    if !wait_for(
        &conn,
        &mut queue,
        &mut state,
        |s| s.constraints_done,
        Duration::from_secs(3),
    ) {
        return Err("constraints da sessão não chegaram".into());
    }
    let (w, h) = state.buffer_size.ok_or("sem buffer_size")?;
    if !state.has_abgr8888 {
        return Err("compositor não anunciou Abgr8888".into());
    }
    let (w, h) = (w as i32, h as i32);
    let stride = w * 4;
    let shm_path =
        std::env::temp_dir().join(format!("shellkit-capture-{}.shm", std::process::id()));
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&shm_path)
        .map_err(|e| format!("pool temp: {e}"))?;
    file.set_len((stride * h) as u64)
        .map_err(|e| format!("tamanho do pool: {e}"))?;
    let shm = state.shm.clone().ok_or("sem shm")?;
    let pool = shm.create_pool(file.as_fd(), stride * h, &qh, ());
    let buffer = pool.create_buffer(0, w, h, stride, wl_shm::Format::Abgr8888, &qh, ());
    let frame = session.create_frame(&qh, ());
    frame.attach_buffer(&buffer);
    frame.damage_buffer(0, 0, w, h);
    frame.capture();
    if !wait_for(
        &conn,
        &mut queue,
        &mut state,
        |s| s.ready || s.failed,
        Duration::from_secs(5),
    ) {
        let _ = std::fs::remove_file(&shm_path);
        return Err("frame não completou em 5 s".into());
    }
    if !state.ready {
        let _ = std::fs::remove_file(&shm_path);
        // Sem dev-screenshot o compositor falha o frame (restrição 3).
        return Err("captura recusada pelo compositor (sem dev-screenshot?)".into());
    }
    let pixels = std::fs::read(&shm_path).map_err(|e| format!("ler pool: {e}"))?;
    let _ = std::fs::remove_file(&shm_path);
    let image = image::RgbaImage::from_raw(w as u32, h as u32, pixels)
        .ok_or("pixels não casam com o tamanho do buffer")?;
    let png_path = std::env::temp_dir().join(format!(
        "shellkit-screenshot-{}.png",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| format!("relógio: {e}"))?
            .as_nanos()
    ));
    image
        .save(&png_path)
        .map_err(|e| format!("salvar PNG: {e}"))?;
    crate::log!("[m5] capture: PNG {}x{} em {:?}", w, h, png_path);
    Ok(png_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    /// O cliente negocia de ponta a ponta com um compositor REAL (headless):
    /// globals → fonte da saída → sessão → constraints → buffer → frame.
    /// O loop de teste falha o frame (papel do shellkitd sem dev-screenshot);
    /// o cliente deve receber `failed` e devolver erro honesto — nunca PNG.
    /// O preenchimento com a cena do Servo é provado fisicamente no T5.
    #[test]
    fn cliente_negocia_com_compositor_real_e_trata_falha() {
        let mut comp = shellkit_compositor::Compositor::new(
            &format!("shellkit-capture-test-{}", std::process::id()),
            "seat-test",
            "out-test",
            (800, 600),
            vec![],
            None,
            500,
            30,
        )
        .expect("compositor headless");
        let socket = comp.socket_name().to_owned();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = stop.clone();
        let dispatcher = std::thread::spawn(move || {
            while !stop_thread.load(Ordering::Relaxed) {
                comp.accept_clients();
                comp.dispatch().expect("dispatch");
                for (_session, frame) in comp.take_pending_captures() {
                    frame.fail(smithay::wayland::image_copy_capture::CaptureFailureReason::Unknown);
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        });
        let (tx, mut rx) = futures_channel::oneshot::channel();
        spawn_capture(socket, tx);
        let deadline = Instant::now() + Duration::from_secs(15);
        let result = loop {
            match rx.try_recv() {
                Ok(Some(value)) => break value,
                Ok(None) => {
                    assert!(Instant::now() < deadline, "captura não respondeu em 15 s");
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(_) => panic!("resposta da captura cancelada"),
            }
        };
        stop.store(true, Ordering::Relaxed);
        let _ = dispatcher.join();
        let error = result.expect_err("sem preenchimento real, não pode haver PNG");
        assert!(
            error.contains("recusada"),
            "erro inesperado (negociação falhou antes do frame?): {error}"
        );
    }
}
