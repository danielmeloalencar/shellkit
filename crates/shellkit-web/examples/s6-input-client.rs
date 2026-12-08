/*!
Cliente Wayland sintético do G3 para input e ciclo de vida de buffers (SPEC 5.3).

Modo padrão: superfície SHM sólida e eventos `ENTER`/`MOTION` em stdout para o
teste de coordenadas. Modo `--stress N`: três buffers SHM reciclados somente
após `wl_buffer.release`, um commit por `wl_callback.done`, checksum antes da
reescrita e padrão visual por sequência. É um instrumento de medição, não um
substituto da demonstração com o foot real.
*/

use std::io::Write;
use std::os::fd::AsFd;
use std::os::unix::fs::FileExt;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_compositor, wl_keyboard, wl_pointer, wl_registry, wl_seat, wl_shm,
    wl_shm_pool, wl_surface,
};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

const WIDTH: u32 = 480;
const HEIGHT: u32 = 320;
const STRIDE: u32 = WIDTH * 4;
const BUFFER_SIZE: usize = (STRIDE * HEIGHT) as usize;

macro_rules! say {
    ($($arg:tt)*) => {{
        println!($($arg)*);
        let _ = std::io::stdout().flush();
    }};
}

struct BufferSlot {
    proxy: wl_buffer::WlBuffer,
    file: std::fs::File,
    available: bool,
    seq: u64,
    checksum: u64,
}

#[derive(Default)]
struct State {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    seat: Option<wl_seat::WlSeat>,
    xdg_wm_base: Option<xdg_wm_base::XdgWmBase>,
    pointer: Option<wl_pointer::WlPointer>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    surface: Option<wl_surface::WlSurface>,
    xdg_surface: Option<xdg_surface::XdgSurface>,
    toplevel: Option<xdg_toplevel::XdgToplevel>,
    buffers: Vec<BufferSlot>,
    configured: bool,
    stress_target: u64,
    commits: u64,
    callbacks: u64,
    releases: u64,
    pending_callbacks: u64,
    max_pending_callbacks: u64,
    corruptions: u64,
    started: Option<Instant>,
    fds_initial: usize,
    drain_reported: bool,
    latency: bool,
    input_seq: u64,
    last_input_seq: u64,
    pending_latency_commit: bool,
    coalesced: u64,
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
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_compositor" => {
                    state.compositor = Some(registry.bind::<wl_compositor::WlCompositor, _, _>(
                        name,
                        version,
                        qh,
                        (),
                    ));
                }
                "wl_shm" => {
                    state.shm = Some(registry.bind::<wl_shm::WlShm, _, _>(name, version, qh, ()));
                }
                "wl_seat" => {
                    state.seat =
                        Some(registry.bind::<wl_seat::WlSeat, _, _>(name, version.min(7), qh, ()));
                }
                "xdg_wm_base" => {
                    state.xdg_wm_base =
                        Some(registry.bind::<xdg_wm_base::XdgWmBase, _, _>(name, version, qh, ()));
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<wl_compositor::WlCompositor, ()> for State {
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

impl Dispatch<wl_shm::WlShm, ()> for State {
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

impl Dispatch<wl_shm_pool::WlShmPool, ()> for State {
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

impl Dispatch<wl_buffer::WlBuffer, usize> for State {
    fn event(
        state: &mut Self,
        _: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        index: &usize,
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_buffer::Event::Release = event {
            let slot = &mut state.buffers[*index];
            let released_seq = slot.seq;
            slot.available = true;
            state.releases += 1;
            say!(
                "RELEASE buffer={} seq={} n={}",
                index,
                released_seq,
                state.releases
            );
            if state.latency && state.pending_latency_commit {
                latency_commit(state, qh);
            }
            maybe_print_drained(state);
        }
    }
}

impl Dispatch<wl_callback::WlCallback, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_callback::WlCallback,
        event: wl_callback::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_callback::Event::Done { .. } = event {
            state.pending_callbacks = state.pending_callbacks.saturating_sub(1);
            state.callbacks += 1;
            if state.stress_target != 0 && state.commits < state.stress_target {
                stress_commit(state, qh);
            }
            maybe_print_drained(state);
        }
    }
}

impl Dispatch<wl_surface::WlSurface, ()> for State {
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
        qh: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            surface.ack_configure(serial);
            if !state.configured {
                state.configured = true;
                if state.stress_target != 0 {
                    stress_commit(state, qh);
                } else {
                    if state.latency {
                        state.pending_latency_commit = true;
                        latency_commit(state, qh);
                    } else {
                        let slot = &mut state.buffers[0];
                        slot.available = false;
                        state
                            .surface
                            .as_ref()
                            .expect("surface")
                            .attach(Some(&slot.proxy), 0, 0);
                        state.surface.as_ref().expect("surface").commit();
                    }
                }
            }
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
        if let wl_seat::Event::Capabilities { capabilities } = event {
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
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for State {
    fn event(
        state_ref: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        qh_ref: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Keymap { .. } => say!("KEYMAP"),
            wl_keyboard::Event::Enter { .. } => say!("KEY-ENTER"),
            wl_keyboard::Event::Key { key, state, .. } => {
                say!("KEY code={} state={:?}", key, state);
                if state == WEnum::Value(wl_keyboard::KeyState::Pressed) && state_ref.latency {
                    state_ref.pending_latency_commit = true;
                    latency_commit(state_ref, qh_ref);
                }
            }
            wl_keyboard::Event::Leave { .. } => say!("KEY-LEAVE"),
            _ => {}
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
        qh: &QueueHandle<Self>,
    ) {
        let (kind, x, y) = match event {
            wl_pointer::Event::Enter {
                surface_x,
                surface_y,
                ..
            } => ("ENTER", surface_x, surface_y),
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => ("MOTION", surface_x, surface_y),
            wl_pointer::Event::Button {
                serial,
                state: button_state,
                ..
            } => {
                say!("BUTTON serial={serial} state={button_state:?}");
                return;
            }
            _ => return,
        };
        state.input_seq += 1;
        state.last_input_seq = state.input_seq;
        say!(
            "POINT seq={} kind={} x={:.3} y={:.3}",
            state.input_seq,
            kind,
            x,
            y
        );
        if state.latency {
            if state.pending_latency_commit {
                state.coalesced += 1;
                say!("COALESCED input={} n={}", state.input_seq, state.coalesced);
            }
            state.pending_latency_commit = true;
            latency_commit(state, qh);
        }
    }
}

fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    })
}

fn center_rgb(seq: u64) -> [u8; 3] {
    [
        (seq.wrapping_mul(37)) as u8,
        (seq.wrapping_mul(67)) as u8,
        (seq.wrapping_mul(97)) as u8,
    ]
}

fn stress_bytes(seq: u64) -> Vec<u8> {
    let center = center_rgb(seq);
    let mut bytes = Vec::with_capacity(BUFFER_SIZE);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let rgb = if (224..256).contains(&x) && (144..176).contains(&y) {
                center
            } else {
                [
                    (x as u8).wrapping_add(seq as u8),
                    (y as u8).wrapping_add((seq * 3) as u8),
                    (x as u8).wrapping_add(y as u8).wrapping_add(seq as u8),
                ]
            };
            // ARGB8888 em little-endian: B, G, R, A na memória.
            bytes.extend_from_slice(&[rgb[2], rgb[1], rgb[0], 0xff]);
        }
    }
    bytes
}

fn make_shm_buffer(
    shm: &wl_shm::WlShm,
    qh: &QueueHandle<State>,
    index: usize,
    stress: bool,
) -> BufferSlot {
    let path = format!(
        "/tmp/opencode/g3-input-client-shm-{}-{index}",
        std::process::id()
    );
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)
        .expect("cria arquivo shm");
    file.set_len(BUFFER_SIZE as u64).expect("ftruncate");
    let initial = if stress {
        stress_bytes(0)
    } else {
        // #886444 (areia), deliberadamente distinto do fundo do harness.
        let mut bytes = Vec::with_capacity(BUFFER_SIZE);
        for _ in 0..WIDTH * HEIGHT {
            bytes.extend_from_slice(&[0x44, 0x64, 0x88, 0xff]);
        }
        bytes
    };
    let written = file.write_at(&initial, 0).expect("escreve shm inicial");
    assert_eq!(written, initial.len(), "escrita inicial parcial");
    let pool = shm.create_pool(file.as_fd(), BUFFER_SIZE as i32, qh, ());
    let proxy = pool.create_buffer(
        0,
        WIDTH as i32,
        HEIGHT as i32,
        STRIDE as i32,
        wl_shm::Format::Argb8888,
        qh,
        index,
    );
    let _ = std::fs::remove_file(&path);
    BufferSlot {
        proxy,
        file,
        available: true,
        seq: 0,
        checksum: checksum(&initial),
    }
}

fn now_micros() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("relógio de wall clock")
        .as_micros()
}

/// Um commit por ponto recebido sempre que há buffer livre. Se os três
/// buffers estiverem retidos, só o ponto mais recente é publicado no release;
/// os pontos substituídos são contados explicitamente como coalescidos.
fn latency_commit(state: &mut State, qh: &QueueHandle<State>) {
    if !state.pending_latency_commit {
        return;
    }
    let Some(index) = state.buffers.iter().position(|slot| slot.available) else {
        return;
    };
    let seq = state.commits + 1;
    let bytes = stress_bytes(seq);
    let slot = &mut state.buffers[index];
    let written = slot
        .file
        .write_at(&bytes, 0)
        .expect("escreve frame de input");
    assert_eq!(written, bytes.len(), "escrita parcial do frame de input");
    slot.available = false;
    slot.seq = seq;
    slot.checksum = checksum(&bytes);
    let surface = state.surface.as_ref().expect("surface").clone();
    surface.damage_buffer(0, 0, WIDTH as i32, HEIGHT as i32);
    surface.frame(qh, ());
    state.pending_callbacks += 1;
    surface.attach(Some(&slot.proxy), 0, 0);
    let commit_us = now_micros();
    surface.commit();
    state.commits = seq;
    state.pending_latency_commit = false;
    say!(
        "COMMIT seq={} input={} commit_us={} buffer={}",
        seq,
        state.last_input_seq,
        commit_us,
        index
    );
}

fn stress_commit(state: &mut State, qh: &QueueHandle<State>) {
    let Some(index) = state.buffers.iter().position(|slot| slot.available) else {
        say!(
            "STALL sem buffer released commits={} callbacks={} releases={}",
            state.commits,
            state.callbacks,
            state.releases
        );
        return;
    };
    let seq = state.commits + 1;
    let mut corrupt = false;
    let slot = &mut state.buffers[index];
    if slot.seq != 0 {
        let mut previous = vec![0u8; BUFFER_SIZE];
        let read = slot.file.read_at(&mut previous, 0).unwrap_or(0);
        corrupt = read != previous.len() || checksum(&previous) != slot.checksum;
    }
    if corrupt {
        state.corruptions += 1;
        say!(
            "CORRUPTION buffer={} seq_anterior={} seq_nova={}",
            index,
            slot.seq,
            seq
        );
    }
    let bytes = stress_bytes(seq);
    let written = slot.file.write_at(&bytes, 0).expect("escreve frame");
    assert_eq!(written, bytes.len(), "escrita parcial do frame");
    slot.available = false;
    slot.seq = seq;
    slot.checksum = checksum(&bytes);

    let surface = state.surface.as_ref().expect("surface").clone();
    surface.damage_buffer(0, 0, WIDTH as i32, HEIGHT as i32);
    surface.frame(qh, ());
    state.pending_callbacks += 1;
    state.max_pending_callbacks = state.max_pending_callbacks.max(state.pending_callbacks);
    surface.attach(Some(&slot.proxy), 0, 0);
    surface.commit();
    state.commits = seq;

    if seq % 100 == 0 {
        say!(
            "COMMIT seq={} buffer={} callbacks={} releases={}",
            seq,
            index,
            state.callbacks,
            state.releases
        );
    }
    if seq == state.stress_target {
        let rgb = center_rgb(seq);
        say!(
            "FINAL seq={} center_rgb={},{},{}",
            seq,
            rgb[0],
            rgb[1],
            rgb[2]
        );
        say!(
            "DONE commits={} callbacks={} releases={} corruption={} fds={}->{} max_pending={} elapsed_ms={}",
            state.commits,
            state.callbacks,
            state.releases,
            state.corruptions,
            state.fds_initial,
            fd_count(),
            state.max_pending_callbacks,
            state.started.map(|t| t.elapsed().as_millis()).unwrap_or(0)
        );
    }
}

fn maybe_print_drained(state: &mut State) {
    if state.drain_reported
        || state.stress_target == 0
        || state.commits != state.stress_target
        || state.pending_callbacks != 0
    {
        return;
    }
    state.drain_reported = true;
    say!(
        "DRAINED commits={} callbacks={} releases={} corruption={} fds={}->{} max_pending={} elapsed_ms={}",
        state.commits,
        state.callbacks,
        state.releases,
        state.corruptions,
        state.fds_initial,
        fd_count(),
        state.max_pending_callbacks,
        state.started.map(|t| t.elapsed().as_millis()).unwrap_or(0)
    );
}

fn fd_count() -> usize {
    std::fs::read_dir("/proc/self/fd")
        .map(|entries| entries.count())
        .unwrap_or(0)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let latency = args.first().map(String::as_str) == Some("--latency");
    let stress_target = if args.first().map(String::as_str) == Some("--stress") {
        args.get(1)
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|target| *target >= 1_000)
            .expect("--stress exige N >= 1000")
    } else {
        0
    };

    let connection = Connection::connect_to_env().expect("conecta WAYLAND_DISPLAY");
    let display = connection.display();
    let mut queue = connection.new_event_queue::<State>();
    let qh = queue.handle();
    let _registry = display.get_registry(&qh, ());
    let mut state = State {
        stress_target,
        latency,
        started: Some(Instant::now()),
        ..State::default()
    };

    queue.roundtrip(&mut state).expect("roundtrip 1");
    let compositor = state.compositor.clone().expect("wl_compositor");
    let shm = state.shm.clone().expect("wl_shm");
    let xdg_wm_base = state.xdg_wm_base.clone().expect("xdg_wm_base");

    let surface = compositor.create_surface(&qh, ());
    let xdg_surface = xdg_wm_base.get_xdg_surface(&surface, &qh, ());
    let toplevel = xdg_surface.get_toplevel(&qh, ());
    toplevel.set_title("shellkit-s6-input".to_string());
    surface.commit();

    state.surface = Some(surface);
    state.xdg_surface = Some(xdg_surface);
    state.toplevel = Some(toplevel);
    let buffer_count = if stress_target == 0 && !latency { 1 } else { 3 };
    state.buffers = (0..buffer_count)
        .map(|index| make_shm_buffer(&shm, &qh, index, stress_target != 0))
        .collect();
    state.fds_initial = fd_count();

    queue.roundtrip(&mut state).expect("roundtrip 2");
    say!(
        "READY {}x{} mode={} buffers={}",
        WIDTH,
        HEIGHT,
        if latency {
            "latency"
        } else if stress_target == 0 {
            "input"
        } else {
            "stress"
        },
        buffer_count
    );

    loop {
        queue.blocking_dispatch(&mut state).expect("dispatch");
    }
}
