//! Loop de feedback do bug M5 passo 7 relatado pelo dono: "não cola nada em
//! nenhum app". Um cliente Wayland REAL conecta ao socket do compositor, cria
//! superfície e data device, e o teste afirma que a oferta `wl_data_device
//! .selection` chega e o conteúdo é escrito no fd pedido via `receive`.
//!
//! Por que este é o sintoma certo: no Smithay, `SeatData::send_selection` só
//! entrega a seleção a clientes com *clipboard focus* (`set_clipboard_focus`)
//! — dispositivos `wl_data_device` sem foco são filtrados
//! (third_party/smithay/src/wayland/selection/seat_data.rs:142-171). Sem isso,
//! o colar não faz nada em nenhum app, exatamente o que foi relatado.
//!
//! Nota: clientes de data-control (wl-copy/wl-paste) NÃO são filtrados por
//! foco e mascarariam este bug; o teste usa o caminho de app (foot, GTK…).

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::os::fd::AsFd;
use std::time::{Duration, Instant};

use smithay::utils::Serial;
use wayland_client as wlc;
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};
use wlc::protocol::{
    wl_compositor, wl_data_device, wl_data_device_manager, wl_data_offer, wl_registry, wl_seat,
    wl_surface,
};
use wlc::Proxy;
use wlc::{Connection, Dispatch, EventQueue, QueueHandle};

use shellkit_compositor::{Compositor, CLIPBOARD_MIME_TYPES};

const TEXTO: &str = "shellkit-clip-prova";

#[derive(Default)]
struct ClientState {
    seat: Option<wl_seat::WlSeat>,
    manager: Option<wl_data_device_manager::WlDataDeviceManager>,
    compositor: Option<wl_compositor::WlCompositor>,
    wm_base: Option<xdg_wm_base::XdgWmBase>,
    data_device: Option<wl_data_device::WlDataDevice>,
    /// MIME types anunciados por oferta, por ObjectId.
    offer_mimes: HashMap<wlc::backend::ObjectId, Vec<String>>,
    /// Última oferta marcada como seleção pelo data device.
    selection_offer: Option<wl_data_offer::WlDataOffer>,
    selection_mimes: Vec<String>,
    selection_count: u32,
}

impl ClientState {
    fn pronto(&self) -> bool {
        self.selection_offer.is_some()
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for ClientState {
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
            "wl_seat" => {
                state.seat = Some(registry.bind(name, version.min(9), qh, ()));
            }
            "wl_data_device_manager" => {
                state.manager = Some(registry.bind(name, version.min(3), qh, ()));
            }
            "wl_compositor" => {
                state.compositor = Some(registry.bind(name, version.min(6), qh, ()));
            }
            "xdg_wm_base" => {
                state.wm_base = Some(registry.bind(name, version.min(6), qh, ()));
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for ClientState {
    fn event(
        _: &mut Self,
        _: &wl_seat::WlSeat,
        _: wl_seat::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_data_device_manager::WlDataDeviceManager, ()> for ClientState {
    fn event(
        _: &mut Self,
        _: &wl_data_device_manager::WlDataDeviceManager,
        _: wl_data_device_manager::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_compositor::WlCompositor, ()> for ClientState {
    fn event(
        _: &mut Self,
        _: &wl_compositor::WlCompositor,
        _: wl_compositor::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_surface::WlSurface, ()> for ClientState {
    fn event(
        _: &mut Self,
        _: &wl_surface::WlSurface,
        _: wl_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for ClientState {
    fn event(
        _: &mut Self,
        _: &xdg_wm_base::XdgWmBase,
        _: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<xdg_surface::XdgSurface, ()> for ClientState {
    fn event(
        _: &mut Self,
        _: &xdg_surface::XdgSurface,
        _: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<xdg_toplevel::XdgToplevel, ()> for ClientState {
    fn event(
        _: &mut Self,
        _: &xdg_toplevel::XdgToplevel,
        _: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_data_device::WlDataDevice, ()> for ClientState {
    wlc::event_created_child!(ClientState, wl_data_device::WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (wl_data_offer::WlDataOffer, ()),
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
            wl_data_device::Event::Selection { id: Some(offer) } => {
                let empty = Vec::new();
                state.selection_mimes =
                    state.offer_mimes.get(&offer.id()).unwrap_or(&empty).clone();
                state.selection_offer = Some(offer);
                state.selection_count += 1;
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_data_offer::WlDataOffer, ()> for ClientState {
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

/// Bomba os dois lados sem nunca bloquear: cliente `dispatch_pending` +
/// `flush`; servidor `accept_clients` + `dispatch` (que também faz flush).
fn pump(
    comp: &mut Compositor,
    conn: &Connection,
    queue: &mut EventQueue<ClientState>,
    state: &mut ClientState,
    pronto: impl Fn(&ClientState) -> bool,
    timeout: Duration,
) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        let _ = conn.flush();
        comp.accept_clients();
        comp.dispatch().expect("dispatch servidor");
        // `dispatch_pending` NÃO lê do socket: `prepare_read` traz os bytes.
        if let Some(guard) = conn.prepare_read() {
            let _ = guard.read();
        }
        let _ = queue.dispatch_pending(state);
        if pronto(state) {
            return true;
        }
        if Instant::now() >= deadline {
            return pronto(state);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn clipboard_oferta_chega_ao_cliente_com_foco() {
    let mut comp = Compositor::new(
        &format!("shellkit-clip-test-{}", std::process::id()),
        "seat-test",
        "out-test",
        (800, 600),
        vec![],
        None,
        500,
        30,
    )
    .expect("compositor headless");

    let old_display = std::env::var("WAYLAND_DISPLAY").ok();
    std::env::set_var("WAYLAND_DISPLAY", comp.socket_name());
    let conn = Connection::connect_to_env().expect("cliente conecta ao socket do compositor");

    let mut queue = conn.new_event_queue();
    let qh = queue.handle();
    let mut state = ClientState::default();

    // Cliente: registry → seat/manager/compositor/wm_base.
    conn.display().get_registry(&qh, ());
    assert!(
        pump(
            &mut comp,
            &conn,
            &mut queue,
            &mut state,
            |s| s.seat.is_some()
                && s.manager.is_some()
                && s.compositor.is_some()
                && s.wm_base.is_some(),
            Duration::from_secs(5),
        ),
        "cliente não recebeu globals (seat/manager/compositor/wm_base)"
    );

    // Cliente: data device + toplevel xdg (a superfície que o foco atingirá).
    let seat = state.seat.clone().expect("seat");
    let manager = state.manager.clone().expect("manager");
    let compositor = state.compositor.clone().expect("compositor");
    let wm_base = state.wm_base.clone().expect("wm_base");
    state.data_device = Some(manager.get_data_device(&seat, &qh, ()));
    let surface = compositor.create_surface(&qh, ());
    let xdg = wm_base.get_xdg_surface(&surface, &qh, ());
    let _toplevel = xdg.get_toplevel(&qh, ());
    surface.commit();

    // Servidor: processa as requisições do cliente e captura o toplevel pelo
    // mesmo evento que o shellkitd consome.
    for _ in 0..5 {
        let _ = conn.flush();
        comp.accept_clients();
        comp.dispatch().expect("dispatch do toplevel");
        if let Some(guard) = conn.prepare_read() {
            let _ = guard.read();
        }
        let _ = queue.dispatch_pending(&mut state);
    }
    let server_surface = comp
        .take_events()
        .into_iter()
        .find_map(|event| match event {
            shellkit_compositor::Event::ToplevelNew { surface } => Some(surface),
            _ => None,
        })
        .expect("servidor não viu o toplevel do cliente");

    // ---- Ordem 1 (cenário do dono): copiar ANTES de focar o app ----
    comp.set_clipboard(format!("{TEXTO}-1"));

    comp.keyboard.set_focus(
        &mut comp.state,
        Some(server_surface.clone()),
        Serial::from(1),
    );
    comp.flush();

    let chega = pump(
        &mut comp,
        &conn,
        &mut queue,
        &mut state,
        ClientState::pronto,
        Duration::from_secs(5),
    );
    assert!(
        chega,
        "BUG DO DONO: o app focado não recebeu nenhuma oferta de seleção \
         (colar não faz nada em nenhum app)"
    );
    for mime in CLIPBOARD_MIME_TYPES {
        assert!(
            state.selection_mimes.iter().any(|m| m == mime),
            "oferta recebida sem o MIME {mime}: {:?}",
            state.selection_mimes
        );
    }

    // ---- Conteúdo: cliente pede `receive`, compositor escreve no fd ----
    let path = std::env::temp_dir().join(format!("shellkit-clip-test-{}.txt", std::process::id()));
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)
        .expect("arquivo temporário");
    let offer = state.selection_offer.clone().expect("oferta");
    offer.receive(CLIPBOARD_MIME_TYPES[0].to_string(), file.as_fd());
    pump(
        &mut comp,
        &conn,
        &mut queue,
        &mut state,
        ClientState::pronto,
        Duration::from_secs(5),
    );
    file.seek(SeekFrom::Start(0)).expect("seek");
    let mut conteudo = String::new();
    file.read_to_string(&mut conteudo).expect("ler conteúdo");
    assert_eq!(
        conteudo,
        format!("{TEXTO}-1"),
        "conteúdo colado difere do copiado"
    );

    // ---- Ordem 2: copiar DEPOIS de focar (app já aberto e focado) ----
    comp.set_clipboard(format!("{TEXTO}-2"));
    let antes = state.selection_count;
    let segunda = pump(
        &mut comp,
        &conn,
        &mut queue,
        &mut state,
        |s| s.selection_count > antes,
        Duration::from_secs(5),
    );
    assert!(
        segunda,
        "segunda cópia (app já focado) não entregou nova oferta"
    );
    let path2 =
        std::env::temp_dir().join(format!("shellkit-clip-test2-{}.txt", std::process::id()));
    let mut file2 = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path2)
        .expect("arquivo temporário 2");
    let offer2 = state.selection_offer.clone().expect("oferta 2");
    offer2.receive(CLIPBOARD_MIME_TYPES[0].to_string(), file2.as_fd());
    pump(
        &mut comp,
        &conn,
        &mut queue,
        &mut state,
        |s| s.selection_count > antes,
        Duration::from_secs(5),
    );
    file2.seek(SeekFrom::Start(0)).expect("seek 2");
    let mut conteudo2 = String::new();
    file2
        .read_to_string(&mut conteudo2)
        .expect("ler conteúdo 2");
    assert_eq!(
        conteudo2,
        format!("{TEXTO}-2"),
        "conteúdo da segunda cópia difere"
    );

    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&path2);
    match old_display {
        Some(value) => std::env::set_var("WAYLAND_DISPLAY", value),
        None => std::env::remove_var("WAYLAND_DISPLAY"),
    }
}
