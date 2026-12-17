//! Gate do T4 (captura, SPEC 8): `ext-image-copy-capture-v1` com cliente
//! Wayland REAL conectado ao compositor.
//!
//! 1. O cliente cria uma fonte da saída, abre a sessão, recebe as
//!    constraints (tamanho do mode + formatos SHM), aloca o buffer, pede o
//!    frame; o compositor enfileira, o teste preenche com vermelho sólido
//!    e completa com `success`; o cliente recebe `ready` e lê os pixels.
//! 2. Caminho de falha: `frame.fail` chega ao cliente como `failed`
//!    (o shellkitd sem `dev-screenshot` usa exatamente este caminho).
//!
//! `WAYLAND_DISPLAY` é global do processo: testes serializados (padrão
//! `dnd_grab.rs`).

use std::os::fd::AsFd;
use std::sync::Mutex;
use std::time::Duration;

use smithay::utils::Transform;
use smithay::wayland::image_copy_capture::CaptureFailureReason;
use smithay::wayland::shm::with_buffer_contents_mut;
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

use shellkit_compositor::Compositor;

#[derive(Default)]
struct CaptureState {
    shm: Option<wl_shm::WlShm>,
    output: Option<wl_output::WlOutput>,
    source_manager:
        Option<ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1>,
    capture_manager: Option<ext_image_copy_capture_manager_v1::ExtImageCopyCaptureManagerV1>,
    buffer_size: Option<(u32, u32)>,
    shm_formats: Vec<u32>,
    constraints_done: bool,
    ready: bool,
    failed: Option<wlc::WEnum<ext_image_copy_capture_frame_v1::FailureReason>>,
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
                    state.output =
                        Some(registry.bind::<wl_output::WlOutput, _, _>(name, version, qh, ()));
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
                let raw = match format {
                    wlc::WEnum::Value(value) => value as u32,
                    wlc::WEnum::Unknown(value) => value,
                };
                state.shm_formats.push(raw);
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
            Event::Failed { reason } => state.failed = Some(reason),
            _ => {}
        }
    }
}

struct Client {
    conn: Connection,
    queue: EventQueue<CaptureState>,
    state: CaptureState,
}

impl Client {
    fn connect(socket_name: &str, comp: &mut Compositor) -> Self {
        let old = std::env::var("WAYLAND_DISPLAY").ok();
        std::env::set_var("WAYLAND_DISPLAY", socket_name);
        let conn = Connection::connect_to_env().expect("cliente conecta ao compositor");
        match old {
            Some(value) => std::env::set_var("WAYLAND_DISPLAY", value),
            None => std::env::remove_var("WAYLAND_DISPLAY"),
        }
        let mut queue = conn.new_event_queue();
        let mut state = CaptureState::default();
        conn.display().get_registry(&queue.handle(), ());
        for _ in 0..20 {
            comp.accept_clients();
            comp.dispatch().expect("dispatch do registry");
            let _ = conn.flush();
            if let Some(guard) = conn.prepare_read() {
                let _ = guard.read();
            }
            let _ = queue.dispatch_pending(&mut state);
            if state.shm.is_some()
                && state.output.is_some()
                && state.source_manager.is_some()
                && state.capture_manager.is_some()
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(
            state.shm.is_some()
                && state.output.is_some()
                && state.source_manager.is_some()
                && state.capture_manager.is_some(),
            "globals de captura não recebidos"
        );
        Self { conn, queue, state }
    }

    fn read(&mut self) {
        if let Some(guard) = self.conn.prepare_read() {
            let _ = guard.read();
        }
        let _ = self.queue.dispatch_pending(&mut self.state);
    }

    /// Fonte da saída → sessão → constraints → buffer SHM → frame.copy.
    /// Devolve o arquivo do pool e o tamanho pedido.
    fn start_capture(&mut self, comp: &mut Compositor) -> (std::fs::File, (u32, u32)) {
        let qh = self.queue.handle();
        let output = self.state.output.clone().expect("output");
        let source_manager = self.state.source_manager.clone().expect("source manager");
        let capture_manager = self.state.capture_manager.clone().expect("capture manager");
        let source = source_manager.create_source(&output, &qh, ());
        let session = capture_manager.create_session(
            &source,
            ext_image_copy_capture_manager_v1::Options::empty(),
            &qh,
            (),
        );
        assert!(
            until(comp, self, |s| s.constraints_done),
            "constraints não chegaram"
        );
        let size = self.state.buffer_size.expect("buffer_size");
        assert_eq!(size, (800, 600), "tamanho = mode da saída");
        assert!(
            self.state
                .shm_formats
                .contains(&(wl_shm::Format::Abgr8888 as u32)),
            "formato Abgr8888 não anunciado: {:?}",
            self.state.shm_formats
        );
        let (w, h) = (size.0 as i32, size.1 as i32);
        let stride = w * 4;
        let path = std::env::temp_dir().join(format!(
            "shellkit-capture-{}-{}.shm",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("epoch")
                .as_nanos()
        ));
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
            .expect("arquivo do pool");
        file.set_len((stride * h) as u64).expect("tamanho do pool");
        let shm = self.state.shm.clone().expect("shm");
        let pool = shm.create_pool(file.as_fd(), stride * h, &qh, ());
        let buffer = pool.create_buffer(0, w, h, stride, wl_shm::Format::Abgr8888, &qh, ());
        let frame = session.create_frame(&qh, ());
        frame.attach_buffer(&buffer);
        frame.damage_buffer(0, 0, w, h);
        frame.capture();
        let _ = self.conn.flush();
        (file, size)
    }
}

fn step(comp: &mut Compositor, client: &mut Client) {
    let _ = client.conn.flush();
    for _ in 0..4 {
        comp.accept_clients();
    }
    comp.dispatch().expect("dispatch servidor");
    client.read();
}

fn until(comp: &mut Compositor, client: &mut Client, done: impl Fn(&CaptureState) -> bool) -> bool {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        step(comp, client);
        if done(&client.state) {
            return true;
        }
        if std::time::Instant::now() >= deadline {
            return done(&client.state);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn headless(name: &str) -> Compositor {
    Compositor::new(
        &format!("shellkit-capture-{name}-{}", std::process::id()),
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

static CAPTURE_SERIAL: Mutex<()> = Mutex::new(());

fn serial_guard() -> std::sync::MutexGuard<'static, ()> {
    CAPTURE_SERIAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Preenche o buffer do frame com vermelho sólido e completa com success —
/// o papel do shellkitd com dev-screenshot. Abgr8888 em memória little-endian
/// = bytes R,G,B,A (a ordem do RgbaImage do Servo).
fn fill_red_and_success(frame: smithay::wayland::image_copy_capture::Frame) {
    with_buffer_contents_mut(&frame.buffer(), |ptr, len, data| {
        let slice = unsafe { std::slice::from_raw_parts_mut(ptr, len) };
        for y in 0..data.height {
            let start = (data.offset + y * data.stride) as usize;
            let row = &mut slice[start..start + (data.width * 4) as usize];
            for pixel in row.as_chunks_mut::<4>().0 {
                pixel[0] = 255;
                pixel[1] = 0;
                pixel[2] = 0;
                pixel[3] = 255;
            }
        }
    })
    .expect("buffer SHM acessível");
    frame.success(Transform::Normal, None, Duration::ZERO);
}

#[test]
fn captura_da_saida_entrega_pixels_no_buffer_do_cliente() {
    let _serial = serial_guard();
    let mut comp = headless("ok");
    let socket = comp.socket_name().to_owned();
    let mut client = Client::connect(&socket, &mut comp);
    let (mut file, size) = client.start_capture(&mut comp);

    // O frame chega pendente; o "shellkitd" do teste preenche e completa.
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let mut filled = false;
    while !filled && std::time::Instant::now() < deadline {
        step(&mut comp, &mut client);
        for (_session, frame) in comp.take_pending_captures() {
            fill_red_and_success(frame);
            filled = true;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(filled, "frame de captura não chegou ao compositor");

    assert!(
        until(&mut comp, &mut client, |s| s.ready || s.failed.is_some()),
        "ready/failed não chegou"
    );
    assert!(
        client.state.ready,
        "captura falhou: {:?}",
        client.state.failed
    );

    // Os pixels escritos pelo compositor estão no buffer do cliente.
    use std::io::{Read, Seek, SeekFrom};
    file.seek(SeekFrom::Start(0)).expect("seek");
    let mut pixel = [0u8; 4];
    file.read_exact(&mut pixel).expect("ler pixel");
    assert_eq!(
        pixel,
        [255, 0, 0, 255],
        "vermelho sólido em Abgr8888 (R,G,B,A)"
    );
    let _ = size;
    std::env::remove_var("WAYLAND_DISPLAY");
}

#[test]
fn falha_do_compositor_chega_como_failed_no_cliente() {
    let _serial = serial_guard();
    let mut comp = headless("fail");
    let socket = comp.socket_name().to_owned();
    let mut client = Client::connect(&socket, &mut comp);
    let (_file, _size) = client.start_capture(&mut comp);

    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let mut answered = false;
    while !answered && std::time::Instant::now() < deadline {
        step(&mut comp, &mut client);
        for (_session, frame) in comp.take_pending_captures() {
            // Caminho do shellkitd SEM dev-screenshot: falha honesta.
            frame.fail(CaptureFailureReason::Unknown);
            answered = true;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(answered, "frame de captura não chegou ao compositor");
    assert!(
        until(&mut comp, &mut client, |s| s.ready || s.failed.is_some()),
        "resposta não chegou"
    );
    assert_eq!(
        client.state.failed,
        Some(wlc::WEnum::Value(
            ext_image_copy_capture_frame_v1::FailureReason::Unknown
        ))
    );
    assert!(!client.state.ready);
    std::env::remove_var("WAYLAND_DISPLAY");
}
