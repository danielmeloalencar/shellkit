//! Gate próprio do drag-and-drop (M5 passo 7 + ADR-0022): clientes Wayland
//! REAIS conectados ao compositor.
//!
//! 1. Cliente A cria um `wl_data_source`, inicia o arraste com o serial de um
//!    botão pressionado; o compositor instala o `DnDGrab`; o ponteiro se move
//!    para a superfície do cliente B, que deve receber `wl_data_device.enter`
//!    com a oferta; no drop, o conteúdo deve chegar ao fd pedido pelo alvo.
//! 2. Cancelamento: `unset_grab` sem release encerra o grab, reseta
//!    `dnd_active` e entrega `wl_data_source.cancelled` à origem.
//! 3. Arraste sintetizado do desktop (ADR-0022): `start_server_drag` com
//!    fonte própria do compositor — o alvo recebe `enter`/oferta reais e lê o
//!    texto no fd no drop; o release encerra o grab.
//!
//! Sem o `dnd_requested` implementado, o Smithay cancela a fonte e nenhum
//! `enter` chega — exatamente o sintoma "arrastar não faz nada".

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::fd::AsFd;
use std::sync::Mutex;
use std::time::Duration;

use smithay::backend::input::{ButtonState, InputTime};
use smithay::input::pointer::{ButtonEvent, MotionEvent};
use smithay::utils::{Point, Serial};
use wayland_client as wlc;
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};
use wlc::protocol::{
    wl_compositor, wl_data_device, wl_data_device_manager, wl_data_offer, wl_data_source,
    wl_registry, wl_seat, wl_surface,
};
use wlc::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};

use shellkit_compositor::{Compositor, Event};

const MIME: &str = "text/plain;charset=utf-8";
const PAYLOAD: &str = "shellkit-dnd-payload";

#[derive(Default)]
struct DndState {
    seat: Option<wl_seat::WlSeat>,
    manager: Option<wl_data_device_manager::WlDataDeviceManager>,
    compositor: Option<wl_compositor::WlCompositor>,
    wm_base: Option<xdg_wm_base::XdgWmBase>,
    data_device: Option<wl_data_device::WlDataDevice>,
    surface: Option<wl_surface::WlSurface>,
    source: Option<wl_data_source::WlDataSource>,
    /// MIME types por oferta (ObjectId).
    offer_mimes: HashMap<wlc::backend::ObjectId, Vec<String>>,
    /// Alvo: `enter` recebido e oferta marcada.
    entered: bool,
    enter_mimes: Vec<String>,
    enter_offer: Option<wl_data_offer::WlDataOffer>,
    /// Origem: MIME pedido no `send` e conteúdo escrito no fd.
    send_requested: Option<String>,
    /// Origem: `wl_data_source.cancelled` recebido (caminho de cancelamento).
    source_cancelled: bool,
}

impl Dispatch<wl_registry::WlRegistry, ()> for DndState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        else {
            return;
        };
        match interface.as_str() {
            "wl_seat" => state.seat = Some(registry.bind(name, version.min(9), qh, ())),
            "wl_data_device_manager" => {
                state.manager = Some(registry.bind(name, version.min(3), qh, ()))
            }
            "wl_compositor" => state.compositor = Some(registry.bind(name, version.min(6), qh, ())),
            "xdg_wm_base" => state.wm_base = Some(registry.bind(name, version.min(6), qh, ())),
            _ => {}
        }
    }
}

macro_rules! noop_dispatch {
    ($proxy:ty) => {
        impl Dispatch<$proxy, ()> for DndState {
            fn event(
                _: &mut Self,
                _: &$proxy,
                _: <$proxy as wlc::Proxy>::Event,
                _: &(),
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
            }
        }
    };
}

noop_dispatch!(wl_seat::WlSeat);
noop_dispatch!(wl_compositor::WlCompositor);
noop_dispatch!(wl_data_device_manager::WlDataDeviceManager);
noop_dispatch!(wl_surface::WlSurface);
noop_dispatch!(xdg_wm_base::XdgWmBase);
noop_dispatch!(xdg_surface::XdgSurface);
noop_dispatch!(xdg_toplevel::XdgToplevel);

impl Dispatch<wl_data_device::WlDataDevice, ()> for DndState {
    wlc::event_created_child!(DndState, wl_data_device::WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (wl_data_offer::WlDataOffer, ()),
        wl_data_device::EVT_ENTER_OPCODE => (wl_data_offer::WlDataOffer, ()),
        wl_data_device::EVT_SELECTION_OPCODE => (wl_data_offer::WlDataOffer, ()),
    ]);

    fn event(
        state: &mut Self,
        _: &wl_data_device::WlDataDevice,
        event: wl_data_device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_device::Event::DataOffer { id } => {
                state.offer_mimes.insert(id.id(), Vec::new());
            }
            wl_data_device::Event::Enter {
                id: Some(offer), ..
            } => {
                let empty = Vec::new();
                state.enter_mimes = state.offer_mimes.get(&offer.id()).unwrap_or(&empty).clone();
                state.enter_offer = Some(offer);
                state.entered = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_data_offer::WlDataOffer, ()> for DndState {
    fn event(
        state: &mut Self,
        offer: &wl_data_offer::WlDataOffer,
        event: wl_data_offer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_data_offer::Event::Offer { mime_type } = event {
            state
                .offer_mimes
                .entry(offer.id())
                .or_default()
                .push(mime_type);
        }
    }
}

impl Dispatch<wl_data_source::WlDataSource, ()> for DndState {
    fn event(
        state: &mut Self,
        _: &wl_data_source::WlDataSource,
        event: wl_data_source::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_source::Event::Send { mime_type, fd } => {
                state.send_requested = Some(mime_type);
                // App real: escreve o conteúdo arrastado no fd do alvo.
                // `OwnedFd` entregue pelo protocolo: o conteúdo é escrito direto.
                if let Err(error) = std::fs::File::from(fd).write_all(PAYLOAD.as_bytes()) {
                    eprintln!("[dnd-test] falha ao escrever conteúdo: {error}");
                }
            }
            wl_data_source::Event::Cancelled => state.source_cancelled = true,
            _ => {}
        }
    }
}

struct Client {
    _conn: Connection,
    queue: EventQueue<DndState>,
    state: DndState,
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
        let mut state = DndState::default();
        conn.display().get_registry(&queue.handle(), ());
        // Todos os globals são anunciados num único lote; um read+dispatch basta.
        for _ in 0..20 {
            // O servidor precisa aceitar esta conexão para responder ao registry.
            comp.accept_clients();
            comp.dispatch().expect("dispatch do registry");
            let _ = conn.flush();
            if let Some(guard) = conn.prepare_read() {
                let _ = guard.read();
            }
            let _ = queue.dispatch_pending(&mut state);
            if state.seat.is_some()
                && state.manager.is_some()
                && state.compositor.is_some()
                && state.wm_base.is_some()
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(
            state.seat.is_some() && state.manager.is_some() && state.wm_base.is_some(),
            "globals não recebidos"
        );

        let seat = state.seat.clone().expect("seat");
        let manager = state.manager.clone().expect("manager");
        let compositor = state.compositor.clone().expect("compositor");
        let wm_base = state.wm_base.clone().expect("wm_base");
        let qh = queue.handle();
        state.data_device = Some(manager.get_data_device(&seat, &qh, ()));
        let surface = compositor.create_surface(&qh, ());
        let xdg = wm_base.get_xdg_surface(&surface, &qh, ());
        let _toplevel = xdg.get_toplevel(&qh, ());
        surface.commit();
        state.surface = Some(surface);
        Self {
            _conn: conn,
            queue,
            state,
        }
    }

    fn read(&mut self) {
        if let Some(guard) = self._conn.prepare_read() {
            let _ = guard.read();
        }
        let _ = self.queue.dispatch_pending(&mut self.state);
    }
}

/// Um passo dos dois lados: flush dos clientes, aceitação/dispatch do servidor
/// e leitura dos eventos nos clientes.
fn step(comp: &mut Compositor, clients: &mut [&mut Client]) {
    for client in clients.iter_mut() {
        let _ = client._conn.flush();
    }
    for _ in 0..4 {
        comp.accept_clients();
    }
    comp.dispatch().expect("dispatch servidor");
    for client in clients.iter_mut() {
        client.read();
    }
}

fn until(
    comp: &mut Compositor,
    a: &mut Client,
    b: &mut Client,
    done: impl Fn(&DndState) -> bool,
) -> bool {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        step(comp, &mut [a, b]);
        if done(&a.state) || done(&b.state) {
            return true;
        }
        if std::time::Instant::now() >= deadline {
            return done(&a.state) || done(&b.state);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn arrastar_de_um_cliente_para_outro_entrega_o_conteudo_no_drop() {
    let _serial = serial_guard();
    let mut comp = headless("cliente");
    let socket = comp.socket_name().to_owned();

    // Dois clientes, cada um com seu toplevel e data device.
    let mut origem = Client::connect(&socket, &mut comp);
    step(&mut comp, &mut [&mut origem]);
    let mut alvo = Client::connect(&socket, &mut comp);
    step(&mut comp, &mut [&mut origem, &mut alvo]);

    // O servidor recebe os dois toplevels pelo evento que o shellkitd consome.
    let surfaces: Vec<_> = comp
        .take_events()
        .into_iter()
        .filter_map(|event| match event {
            Event::ToplevelNew { surface } => Some(surface),
            _ => None,
        })
        .collect();
    assert_eq!(surfaces.len(), 2, "servidor não viu os dois toplevels");
    let (surface_a, surface_b) = (surfaces[0].clone(), surfaces[1].clone());

    // Impressiona o botão na origem com um serial que o cliente usará no
    // `start_drag` (o Smithay valida `pointer.has_grab(serial)`).
    comp.pointer.motion(
        &mut comp.state,
        Some((surface_a.clone(), Point::new(10.0, 10.0))),
        &MotionEvent {
            location: Point::new(10.0, 10.0),
            serial: Serial::from(10),
            time: InputTime::now(),
        },
    );
    comp.pointer.button(
        &mut comp.state,
        &ButtonEvent {
            serial: Serial::from(11),
            time: InputTime::now(),
            button: 0x110,
            state: ButtonState::Pressed,
        },
    );
    comp.flush();

    // Origem oferece o MIME e inicia o arraste com o serial do botão.
    let qh = origem.queue.handle();
    let source = origem
        .state
        .manager
        .clone()
        .expect("manager")
        .create_data_source(&qh, ());
    source.offer(MIME.to_owned());
    origem.state.source = Some(source.clone());
    let dd = origem.state.data_device.clone().expect("data device");
    let origin_surface = origem.state.surface.clone().expect("surface");
    dd.start_drag(Some(&source), &origin_surface, None, 11);

    // O compositor instala o grab; mover para o alvo dispara `enter` nele.
    step(&mut comp, &mut [&mut origem, &mut alvo]);
    comp.pointer.motion(
        &mut comp.state,
        Some((surface_b.clone(), Point::new(10.0, 10.0))),
        &MotionEvent {
            location: Point::new(10.0, 10.0),
            serial: Serial::from(12),
            time: InputTime::now(),
        },
    );
    assert!(
        until(&mut comp, &mut origem, &mut alvo, |s| s.entered),
        "BUG: o alvo não recebeu nenhum wl_data_device.enter (grab de DnD ausente)"
    );
    assert!(
        alvo.state.enter_mimes.iter().any(|mime| mime == MIME),
        "oferta de DnD sem o MIME esperado: {:?}",
        alvo.state.enter_mimes
    );

    // Alvo pede o conteúdo; o drop no botão solto faz a origem escrever no fd.
    let path = std::env::temp_dir().join(format!("shellkit-dnd-test-{}.txt", std::process::id()));
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)
        .expect("arquivo temporário");
    let offer = alvo.state.enter_offer.clone().expect("oferta recebida");
    offer.receive(MIME.to_owned(), file.as_fd());
    let _ = alvo._conn.flush();
    // O servidor precisa processar o `receive` antes de concretizar o drop.
    step(&mut comp, &mut [&mut origem, &mut alvo]);

    comp.pointer.button(
        &mut comp.state,
        &ButtonEvent {
            serial: Serial::from(13),
            time: InputTime::now(),
            button: 0x110,
            state: ButtonState::Released,
        },
    );
    assert!(
        until(&mut comp, &mut origem, &mut alvo, |s| s
            .send_requested
            .is_some()),
        "drop não pediu o conteúdo da origem"
    );
    assert_eq!(origem.state.send_requested.as_deref(), Some(MIME));

    // A escrita da origem pode acontecer no mesmo despacho do drop.
    step(&mut comp, &mut [&mut origem, &mut alvo]);
    file.seek(SeekFrom::Start(0)).expect("seek");
    let mut conteudo = String::new();
    file.read_to_string(&mut conteudo).expect("ler conteúdo");
    assert_eq!(
        conteudo, PAYLOAD,
        "conteúdo entregue no drop difere do arrastado"
    );

    let _ = std::fs::remove_file(&path);
    // Restaura o WAYLAND_DISPLAY do processo, como no teste de clipboard.
    std::env::remove_var("WAYLAND_DISPLAY");
}

/// Um cliente só: espera `done` com o mesmo passo dos dois lados.
fn until_one(comp: &mut Compositor, client: &mut Client, done: impl Fn(&DndState) -> bool) -> bool {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        step(comp, &mut [client]);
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
        &format!("shellkit-dnd-{name}-{}", std::process::id()),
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

/// `WAYLAND_DISPLAY` é global do processo: os testes deste arquivo rodam em
/// série para não disputar a variável entre conexões.
static DND_SERIAL: Mutex<()> = Mutex::new(());

fn serial_guard() -> std::sync::MutexGuard<'static, ()> {
    DND_SERIAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn toplevel_surfaces(
    comp: &mut Compositor,
) -> Vec<smithay::reexports::wayland_server::protocol::wl_surface::WlSurface> {
    comp.take_events()
        .into_iter()
        .filter_map(|event| match event {
            Event::ToplevelNew { surface } => Some(surface),
            _ => None,
        })
        .collect()
}

#[test]
fn cancelar_arraste_encerra_o_grab_e_cancela_a_fonte() {
    let _serial = serial_guard();
    let mut comp = headless("cancela");
    let socket = comp.socket_name().to_owned();
    let mut origem = Client::connect(&socket, &mut comp);
    step(&mut comp, &mut [&mut origem]);
    let surfaces = toplevel_surfaces(&mut comp);
    assert_eq!(surfaces.len(), 1, "servidor não viu o toplevel");
    let surface_a = surfaces[0].clone();

    // Pressa na origem e inicia o arraste com o serial do botão.
    comp.pointer.motion(
        &mut comp.state,
        Some((surface_a.clone(), Point::new(10.0, 10.0))),
        &MotionEvent {
            location: Point::new(10.0, 10.0),
            serial: Serial::from(10),
            time: InputTime::now(),
        },
    );
    comp.pointer.button(
        &mut comp.state,
        &ButtonEvent {
            serial: Serial::from(11),
            time: InputTime::now(),
            button: 0x110,
            state: ButtonState::Pressed,
        },
    );
    comp.flush();
    let qh = origem.queue.handle();
    let source = origem
        .state
        .manager
        .clone()
        .expect("manager")
        .create_data_source(&qh, ());
    source.offer(MIME.to_owned());
    origem.state.source = Some(source.clone());
    let dd = origem.state.data_device.clone().expect("data device");
    let origin_surface = origem.state.surface.clone().expect("surface");
    dd.start_drag(Some(&source), &origin_surface, None, 11);
    step(&mut comp, &mut [&mut origem]);
    assert!(
        comp.state.dnd_active,
        "BUG: arraste não instalou o grab (gate dnd_requested)"
    );

    // Cancelamento sem release: o grab encerra, `dnd_active` reseta e a
    // origem recebe `wl_data_source.cancelled`.
    comp.pointer
        .unset_grab(&mut comp.state, Serial::from(12), InputTime::now());
    assert!(
        !comp.state.dnd_active,
        "BUG: arraste cancelado deixou dnd_active preso"
    );
    assert!(
        until_one(&mut comp, &mut origem, |s| s.source_cancelled),
        "cancelamento não entregou wl_data_source.cancelled à origem"
    );
    std::env::remove_var("WAYLAND_DISPLAY");
}

#[test]
fn arraste_sintetizado_do_desktop_entrega_texto_no_drop() {
    let _serial = serial_guard();
    let mut comp = headless("desktop");
    let socket = comp.socket_name().to_owned();
    let mut alvo = Client::connect(&socket, &mut comp);
    step(&mut comp, &mut [&mut alvo]);
    let surfaces = toplevel_surfaces(&mut comp);
    assert_eq!(surfaces.len(), 1, "servidor não viu o toplevel");
    let surface = surfaces[0].clone();

    // O desktop (web) pediu o arraste (ADR-0022): o compositor instala o
    // grab com fonte própria — nenhum cliente de origem existe.
    assert!(
        comp.start_server_drag(PAYLOAD.to_owned(), Point::new(10.0, 10.0)),
        "arraste do desktop não instalou o grab"
    );
    assert!(
        comp.state.dnd_active,
        "arraste do desktop não marcou dnd_active"
    );

    // O ponteiro entra na superfície do cliente: `enter` com a oferta chega.
    comp.pointer.motion(
        &mut comp.state,
        Some((surface.clone(), Point::new(10.0, 10.0))),
        &MotionEvent {
            location: Point::new(10.0, 10.0),
            serial: Serial::from(12),
            time: InputTime::now(),
        },
    );
    assert!(
        until_one(&mut comp, &mut alvo, |s| s.entered),
        "BUG: arraste do desktop não entregou enter ao alvo"
    );
    assert!(
        alvo.state.enter_mimes.iter().any(|mime| mime == MIME),
        "oferta do desktop sem o MIME esperado: {:?}",
        alvo.state.enter_mimes
    );

    // O alvo pede o conteúdo: a fonte do compositor escreve o texto no fd.
    let path = std::env::temp_dir().join(format!("shellkit-dnd-server-{}.txt", std::process::id()));
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)
        .expect("arquivo temporário");
    let offer = alvo.state.enter_offer.clone().expect("oferta recebida");
    offer.receive(MIME.to_owned(), file.as_fd());
    step(&mut comp, &mut [&mut alvo]);
    file.seek(SeekFrom::Start(0)).expect("seek");
    let mut conteudo = String::new();
    file.read_to_string(&mut conteudo).expect("ler conteúdo");
    assert_eq!(
        conteudo, PAYLOAD,
        "conteúdo entregue no drop difere do arrastado pelo desktop"
    );

    // O release encerra o grab (sem botão pressionado no Smithay: o próprio
    // release já esvazia o conjunto e dispara o drop).
    comp.pointer.button(
        &mut comp.state,
        &ButtonEvent {
            serial: Serial::from(13),
            time: InputTime::now(),
            button: 0x110,
            state: ButtonState::Released,
        },
    );
    assert!(
        !comp.state.dnd_active,
        "release não encerrou o arraste do desktop"
    );

    let _ = std::fs::remove_file(&path);
    std::env::remove_var("WAYLAND_DISPLAY");
}
