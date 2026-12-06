//! Harness do spike **S4b parte (c)**: prova o gancho `canvas-reuse` sem
//! cliente Wayland e sem elemento dedicado. Uma página real cria um
//! `<canvas data-shellkit-external-image="client-1">`, chama `getContext("2d")`
//! e o provider do embedder observa `registered`/`unregistered` com o mesmo
//! `ImageKey` que o display list usa.
//!
//! Não é a demo G3: não mede os invariantes 5.3 nem compõe um cliente real.
//! É a verificação de que a ponte script → embedder → provider fecha.
//!
//! Uso:
//! ```sh
//! cargo run -p shellkit-web --example s4b-harness -- \
//!   file:///home/daniel/shellkit/spikes/s4b-web/index.html
//! ```

use std::cell::{Cell, RefCell};
use std::io::Write;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use dpi::PhysicalSize;
use euclid::default::Size2D as UntypedSize2D;
use servo::{
    ConsoleLogLevel, EmbedderExternalImageProvider, EventLoopWaker, ExternalImageId, ImageKey,
    LoadStatus, RenderingContext, Servo, ServoBuilder, SoftwareRenderingContext, WebView,
    WebViewBuilder, WebViewDelegate,
};
use url::Url;

macro_rules! say {
    ($($arg:tt)*) => {{
        println!($($arg)*);
        let _ = std::io::stdout().flush();
    }};
}

/// Waker sem calloop: o harness faz spin do `Servo` em loop próprio; o wake
/// apenas sinaliza que há trabalho pendente (lido pelo mesmo loop).
#[derive(Clone)]
struct SpinWaker;

impl EventLoopWaker for SpinWaker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(SpinWaker)
    }

    fn wake(&self) {}
}

/// Provider de teste: registra os eventos do gancho. `lock` devolve `None`
/// porque este harness não apresenta textura (restrição 3: sem readback).
struct RecordingProvider {
    events: RefCell<Vec<String>>,
}

impl EmbedderExternalImageProvider for RecordingProvider {
    fn lock(&mut self, _id: u64) -> Option<(u32, UntypedSize2D<i32>)> {
        None
    }

    fn unlock(&mut self, _id: u64) {}

    fn registered(
        &mut self,
        id: ExternalImageId,
        key: ImageKey,
        size: servo::DeviceIntSize,
        label: &str,
    ) {
        self.events.borrow_mut().push(format!(
            "registered|{id:?}|{key:?}|{}x{}|{label}",
            size.width, size.height
        ));
    }

    fn unregistered(&mut self, id: ExternalImageId, key: ImageKey) {
        self.events
            .borrow_mut()
            .push(format!("unregistered|{id:?}|{key:?}"));
    }
}

struct HarnessDelegate {
    load_status: Cell<Option<LoadStatus>>,
    frames: Cell<u64>,
}

impl WebViewDelegate for HarnessDelegate {
    fn notify_new_frame_ready(&self, webview: WebView) {
        self.frames.set(self.frames.get() + 1);
        webview.paint();
    }

    fn notify_load_status_changed(&self, _webview: WebView, status: LoadStatus) {
        say!("[s4b] load_status: {status:?}");
        self.load_status.set(Some(status));
    }

    fn show_console_message(&self, _webview: WebView, level: ConsoleLogLevel, message: String) {
        say!("[s4b console {level:?}] {message}");
    }
}

fn spin(servo: &Servo, timeout: Duration) {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        servo.spin_event_loop();
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn wait_for_events(
    servo: &Servo,
    provider: &Rc<RefCell<RecordingProvider>>,
    needle: &str,
    since: usize,
    timeout: Duration,
) -> (usize, String) {
    let deadline = Instant::now() + timeout;
    loop {
        servo.spin_event_loop();
        let events = provider.borrow().events.borrow().clone();
        for (index, event) in events.iter().enumerate().skip(since) {
            if event.contains(needle) {
                return (index + 1, event.clone());
            }
        }
        if Instant::now() > deadline {
            eprintln!(
                "[s4b] FALHA: timeout esperando {needle:?} depois de {since}; eventos={events:?}"
            );
            std::process::exit(1);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn eval_js(webview: &WebView, servo: &Servo, js: &str) -> String {
    let (tx, rx) = mpsc::channel();
    webview.evaluate_javascript(js, move |result| {
        let _ = tx.send(format!("{result:?}"));
    });
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        servo.spin_event_loop();
        if let Ok(value) = rx.try_recv() {
            return value;
        }
        if Instant::now() > deadline {
            eprintln!("[s4b] FALHA: timeout em evaluate_javascript");
            std::process::exit(1);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn main() {
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("erro instalando provedor de criptografia");

    let args: Vec<String> = std::env::args().skip(1).collect();
    let page_url = args
        .first()
        .cloned()
        .unwrap_or_else(|| "file:///home/daniel/shellkit/spikes/s4b-web/index.html".to_string());

    let provider = Rc::new(RefCell::new(RecordingProvider {
        events: RefCell::new(Vec::new()),
    }));
    let provider_api: Rc<RefCell<dyn EmbedderExternalImageProvider>> = provider.clone();

    let rendering_context = Rc::new(
        SoftwareRenderingContext::new(PhysicalSize {
            width: 800,
            height: 600,
        })
        .expect("SoftwareRenderingContext::new falhou"),
    );
    rendering_context
        .make_current()
        .expect("make_current falhou");

    let servo = ServoBuilder::default()
        .event_loop_waker(Box::new(SpinWaker))
        .embedder_external_image_provider(provider_api)
        .build();
    servo.setup_logging();

    let delegate = Rc::new(HarnessDelegate {
        load_status: Cell::new(None),
        frames: Cell::new(0),
    });
    let webview = WebViewBuilder::new(&servo, rendering_context)
        .delegate(delegate.clone())
        .url(Url::parse(&page_url).expect("URL inválida"))
        .build();

    // Load completo + pelo menos um frame, para o script criar o contexto.
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        servo.spin_event_loop();
        if matches!(delegate.load_status.get(), Some(LoadStatus::Complete))
            && delegate.frames.get() > 0
        {
            break;
        }
        if Instant::now() > deadline {
            eprintln!("[s4b] FALHA: timeout no load");
            std::process::exit(1);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    say!("[s4b] load Complete, frames={}", delegate.frames.get());

    // (1) gancho no contexto recém-criado: 320x200, label "client-1".
    let (seen, first) =
        wait_for_events(&servo, &provider, "registered|", 0, Duration::from_secs(30));
    say!("[s4b] OK registered: {first}");
    assert!(first.contains("320x200|client-1"), "evento: {first}");

    // (2) resize do canvas deve reassertir o MESMO id com o novo tamanho.
    say!("[s4b] resize 320x200 -> 400x200");
    eval_js(
        &webview,
        &servo,
        "document.getElementById('client').width = 400; 'ok'",
    );
    let (seen, resized) = wait_for_events(
        &servo,
        &provider,
        "400x200|client-1",
        seen,
        Duration::from_secs(30),
    );
    say!("[s4b] OK resize: {resized}");

    // (3) remover o atributo encerra o registro externo.
    say!("[s4b] removendo data-shellkit-external-image");
    eval_js(
        &webview,
        &servo,
        "document.getElementById('client').removeAttribute('data-shellkit-external-image'); 'ok'",
    );
    let (seen, unregistered) = wait_for_events(
        &servo,
        &provider,
        "unregistered|",
        seen,
        Duration::from_secs(30),
    );
    say!("[s4b] OK unregistered: {unregistered}");

    // (4) readicionar o atributo deve registrar de novo (novo id, sem reutilizar
    // a mesma ImageKey que o canvas thread já possui).
    say!("[s4b] readicionando o atributo");
    eval_js(
        &webview,
        &servo,
        "var c = document.getElementById('client'); c.setAttribute('data-shellkit-external-image', 'client-2'); 'ok'",
    );
    let (_seen, again) = wait_for_events(
        &servo,
        &provider,
        "400x200|client-2",
        seen,
        Duration::from_secs(30),
    );
    say!("[s4b] OK re-register: {again}");

    spin(&servo, Duration::from_millis(200));
    say!("[s4b] SUCESSO: gancho canvas-reuse verificado (sem cliente real)");
}
