/*! Cliente Wayland real para a prova de handoff SSD do shellkitd.

Uso: `move-client move` ou `move-client resize`. No primeiro BTN_LEFT press ele
usa o serial entregue pelo compositor em `xdg_toplevel.move/resize`. O buffer é
SHM real e os configures/releases são impressos para as asserções da prova.
Não substitui o foot nem finge apresentação: é apenas o instrumento de input.
*/

use std::io::Write;
use std::os::fd::AsFd;
use std::os::unix::fs::FileExt;

use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_keyboard, wl_pointer, wl_registry, wl_seat, wl_shm, wl_shm_pool,
    wl_surface,
};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

const WIDTH: i32 = 400;
const HEIGHT: i32 = 240;
const BUFFER_SIZE: usize = (WIDTH * HEIGHT * 4) as usize;

macro_rules! say {
    ($($arg:tt)*) => {{ println!($($arg)*); let _ = std::io::stdout().flush(); }};
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum RequestKind {
    Move,
    Resize,
}

struct State {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    seat: Option<wl_seat::WlSeat>,
    wm_base: Option<xdg_wm_base::XdgWmBase>,
    pointer: Option<wl_pointer::WlPointer>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    surface: Option<wl_surface::WlSurface>,
    xdg_surface: Option<xdg_surface::XdgSurface>,
    toplevel: Option<xdg_toplevel::XdgToplevel>,
    buffer: Option<wl_buffer::WlBuffer>,
    _file: Option<std::fs::File>,
    configured: bool,
    requested: bool,
    hold_commit: bool,
    held: u64,
    kind: RequestKind,
    configures: u64,
    releases: u64,
}

impl State {
    fn new(kind: RequestKind) -> Self {
        Self {
            compositor: None,
            shm: None,
            seat: None,
            wm_base: None,
            pointer: None,
            keyboard: None,
            surface: None,
            xdg_surface: None,
            toplevel: None,
            buffer: None,
            _file: None,
            configured: false,
            requested: false,
            hold_commit: std::env::var_os("SHELLKIT_HOLD_COMMIT").is_some(),
            held: 0,
            kind,
            configures: 0,
            releases: 0,
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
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
            "wl_compositor" => state.compositor = Some(registry.bind(name, version, qh, ())),
            "wl_shm" => state.shm = Some(registry.bind(name, version, qh, ())),
            "wl_seat" => state.seat = Some(registry.bind(name, version.min(7), qh, ())),
            "xdg_wm_base" => state.wm_base = Some(registry.bind(name, version, qh, ())),
            _ => {}
        }
    }
}

macro_rules! empty_dispatch {
    ($interface:ty) => {
        impl Dispatch<$interface, ()> for State {
            fn event(
                _: &mut Self,
                _: &$interface,
                _: <$interface as wayland_client::Proxy>::Event,
                _: &(),
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
            }
        }
    };
}
empty_dispatch!(wl_compositor::WlCompositor);
empty_dispatch!(wl_shm::WlShm);
empty_dispatch!(wl_shm_pool::WlShmPool);
empty_dispatch!(wl_surface::WlSurface);
empty_dispatch!(wl_keyboard::WlKeyboard);

impl Dispatch<wl_buffer::WlBuffer, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_buffer::Event::Release = event {
            state.releases += 1;
            say!("RELEASE n={}", state.releases);
        }
    }
}

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for State {
    fn event(
        _: &mut Self,
        base: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            base.pong(serial);
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, ()> for State {
    fn event(
        state: &mut Self,
        surface: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let xdg_surface::Event::Configure { serial } = event else {
            return;
        };
        surface.ack_configure(serial);
        state.configures += 1;
        say!("CONFIGURE serial={serial} n={}", state.configures);
        if !state.configured {
            state.configured = true;
            let wl = state.surface.as_ref().expect("surface");
            wl.attach(state.buffer.as_ref(), 0, 0);
            wl.commit();
            say!("COMMIT initial");
        } else if state.hold_commit {
            state.held += 1;
            say!(
                "HOLD_COMMIT serial={serial} n={} — buffer do cliente não é atualizado",
                state.held
            );
        } else {
            let wl = state.surface.as_ref().expect("surface");
            wl.attach(state.buffer.as_ref(), 0, 0);
            wl.commit();
            say!("COMMIT ack serial={serial}");
        }
    }
}

impl Dispatch<xdg_toplevel::XdgToplevel, ()> for State {
    fn event(
        _: &mut Self,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_toplevel::Event::Close = event {
            std::process::exit(0);
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(
        state: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        let wl_seat::Event::Capabilities { capabilities } = event else {
            return;
        };
        if let WEnum::Value(caps) = capabilities {
            if caps.contains(wl_seat::Capability::Pointer) {
                state.pointer = Some(seat.get_pointer(qh, ()));
            }
            if caps.contains(wl_seat::Capability::Keyboard) {
                state.keyboard = Some(seat.get_keyboard(qh, ()));
            }
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter {
                surface_x,
                surface_y,
                ..
            } => {
                say!("ENTER x={surface_x:.2} y={surface_y:.2}");
            }
            wl_pointer::Event::Leave { .. } => say!("LEAVE"),
            wl_pointer::Event::Button {
                serial,
                button,
                state: button_state,
                ..
            } => {
                say!("BUTTON serial={serial} button={button} state={button_state:?}");
                if state.requested || button_state != WEnum::Value(wl_pointer::ButtonState::Pressed)
                {
                    return;
                }
                state.requested = true;
                let seat = state.seat.as_ref().expect("seat");
                let toplevel = state.toplevel.as_ref().expect("toplevel");
                match state.kind {
                    RequestKind::Move => {
                        toplevel._move(seat, serial);
                        say!("MOVE_REQUEST serial={serial}");
                    }
                    RequestKind::Resize => {
                        toplevel.resize(seat, serial, xdg_toplevel::ResizeEdge::BottomRight);
                        say!("RESIZE_REQUEST serial={serial}");
                    }
                }
            }
            _ => {}
        }
    }
}

fn main() {
    let kind = match std::env::args().nth(1).as_deref() {
        Some("move") => RequestKind::Move,
        Some("resize") => RequestKind::Resize,
        _ => panic!("uso: move-client move|resize"),
    };
    let connection = Connection::connect_to_env().expect("WAYLAND_DISPLAY do shellkitd");
    let display = connection.display();
    let mut queue = connection.new_event_queue();
    let qh = queue.handle();
    let _registry = display.get_registry(&qh, ());
    let mut state = State::new(kind);
    queue.roundtrip(&mut state).expect("registry roundtrip");

    let surface = state
        .compositor
        .as_ref()
        .expect("compositor")
        .create_surface(&qh, ());
    let xdg_surface = state
        .wm_base
        .as_ref()
        .expect("xdg_wm_base")
        .get_xdg_surface(&surface, &qh, ());
    let toplevel = xdg_surface.get_toplevel(&qh, ());
    toplevel.set_title("shellkit-move-client".into());
    toplevel.set_app_id("shellkit-move-client".into());
    surface.commit();

    let path = std::env::temp_dir().join(format!("shellkit-move-client-{}", std::process::id()));
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)
        .expect("arquivo SHM");
    file.set_len(BUFFER_SIZE as u64).expect("ftruncate");
    let mut bytes = Vec::with_capacity(BUFFER_SIZE);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let mark = x > 170 && x < 230 && y > 90 && y < 150;
            let rgb = if mark {
                [0xf0, 0xc0, 0x40]
            } else {
                [0x30, 0x70, 0xa0]
            };
            bytes.extend_from_slice(&[rgb[2], rgb[1], rgb[0], 0xff]);
        }
    }
    assert_eq!(file.write_at(&bytes, 0).expect("write SHM"), bytes.len());
    let pool =
        state
            .shm
            .as_ref()
            .expect("shm")
            .create_pool(file.as_fd(), BUFFER_SIZE as i32, &qh, ());
    let buffer = pool.create_buffer(
        0,
        WIDTH,
        HEIGHT,
        WIDTH * 4,
        wl_shm::Format::Argb8888,
        &qh,
        (),
    );
    let _ = std::fs::remove_file(path);
    state.surface = Some(surface);
    state.xdg_surface = Some(xdg_surface);
    state.toplevel = Some(toplevel);
    state.buffer = Some(buffer);
    state._file = Some(file);

    say!("READY kind={kind:?}");
    while queue.blocking_dispatch(&mut state).is_ok() {}
}
