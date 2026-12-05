//! Harness do spike **S1**: bundle único (Vite/React) renderizando num
//! `WebView` com `SoftwareRenderingContext`, sem janela (headless de
//! propósito: S1 mede render/JS/loop; a janela e o GL compartilhado vêm no
//! S3/M2).
//!
//! Uso:
//! ```sh
//! cargo run -p shellkit-web --example s1-harness -- \
//!   [file:///.../index.html] [screenshot.png]
//! ```
//!
//! Verificação de desenvolvimento: `take_screenshot` é usado AQUI apenas
//! como prova de render (restrição 3 da SPEC: fora do caminho de
//! apresentação; este binário é spike, não é `shellkitd`).
//!
//! APIs usadas — todas no ledger (`docs/API-LEDGER.md`, seção
//! "Reconferência pré-código do S1"): ServoBuilder/event_loop_waker/build,
//! setup_logging, spin_event_loop, WebViewBuilder/new/delegate/url/build,
//! WebViewDelegate (notify_new_frame_ready, notify_load_status_changed,
//! notify_crashed, show_console_message), WebView/paint/load/load_status/
//! evaluate_javascript/take_screenshot, SoftwareRenderingContext/new,
//! RenderingContext/make_current, EventLoopWaker/wake, LoadStatus.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use dpi::PhysicalSize;
use servo::{
    ConsoleLogLevel, EventLoopWaker, LoadStatus, RenderingContext, Servo, ServoBuilder,
    SoftwareRenderingContext, WebView, WebViewBuilder, WebViewDelegate,
};
use url::Url;

/// Waker com flag atômica. No S1 o loop de spin consulta a flag de vez em
/// quando; no M2/S3 o `wake` passa a acordar o calloop (ledger: calloop
/// `make_ping` / `LoopSignal::wakeup`, calloop@0.14.5).
#[derive(Clone)]
struct FlagWaker(Arc<AtomicBool>);

impl EventLoopWaker for FlagWaker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(FlagWaker(self.0.clone()))
    }
    fn wake(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

struct HarnessDelegate {
    load_status: Cell<Option<LoadStatus>>,
    crashed: Cell<bool>,
    frames: Cell<u64>,
}

impl WebViewDelegate for HarnessDelegate {
    fn notify_new_frame_ready(&self, webview: WebView) {
        self.frames.set(self.frames.get() + 1);
        // Padrão servoshell: frame pronto ⇒ embedder pinta.
        webview.paint();
    }

    fn notify_load_status_changed(&self, _webview: WebView, status: LoadStatus) {
        println!("[s1] load_status: {status:?}");
        self.load_status.set(Some(status));
    }

    fn notify_crashed(&self, _webview: WebView, reason: String, backtrace: Option<String>) {
        // (c) do S1: reinício com estado reidratado vem na etapa 4; por
        // ora, registrar e falhar alto (nunca fingir teste — R2/R3).
        eprintln!(
            "[s1] notify_crashed: {reason} (backtrace: {} chars)",
            backtrace.map(|b| b.len()).unwrap_or(0)
        );
        self.crashed.set(true);
    }

    fn show_console_message(&self, _webview: WebView, level: ConsoleLogLevel, message: String) {
        println!("[s1 console {level:?}] {message}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let page_url = args.first().cloned().unwrap_or_else(|| {
        "file:///home/daniel/shellkit/spikes/s1-web/dist/index.html".to_string()
    });
    let screenshot_path = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| "docs/evidence/S1/s1-harness-render.png".to_string());

    // Contexto de render software (S1); no S3 vira textura EGL compartilhada.
    let rendering_context = Rc::new(
        SoftwareRenderingContext::new(PhysicalSize {
            width: 1024,
            height: 768,
        })
        .expect("SoftwareRenderingContext::new falhou"),
    );
    rendering_context
        .make_current()
        .expect("make_current falhou");

    let servo = ServoBuilder::default()
        .event_loop_waker(Box::new(FlagWaker(Arc::new(AtomicBool::new(false)))))
        .build();
    servo.setup_logging();

    let delegate = Rc::new(HarnessDelegate {
        load_status: Cell::new(None),
        crashed: Cell::new(false),
        frames: Cell::new(0),
    });

    let webview = WebViewBuilder::new(&servo, rendering_context.clone())
        .delegate(delegate.clone())
        .url(Url::parse(&page_url).expect("URL do bundle inválida"))
        .build();

    // --- Fase 1: esperar o load completar (timeout 60 s).
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        servo.spin_event_loop();
        if matches!(delegate.load_status.get(), Some(LoadStatus::Complete)) {
            break;
        }
        if delegate.crashed.get() {
            eprintln!("[s1] FALHA: crash durante o load");
            std::process::exit(1);
        }
        if Instant::now() > deadline {
            eprintln!("[s1] FALHA: timeout esperando load (status {:?})", delegate.load_status.get());
            std::process::exit(1);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    println!("[s1] load Complete");

    // --- Fase 2: dar alguns frames para o React renderizar e pintar.
    let frames_before = delegate.frames.get();
    let settle_deadline = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < settle_deadline {
        servo.spin_event_loop();
        if delegate.frames.get() > frames_before + 2 {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    println!("[s1] frames pintados: {}", delegate.frames.get());

    // --- Fase 3: sonda via evaluate_javascript (Rust → JS → Rust).
    let probe_js = "JSON.stringify({\
        readyState: document.readyState,\
        title: document.title,\
        hasRoot: !!document.getElementById('root'),\
        heading: (document.querySelector('h1') || {}).textContent || null,\
        probe: (document.getElementById('probe') || {}).textContent || null\
    })";
    let (tx, rx) = std::sync::mpsc::channel();
    webview.evaluate_javascript(probe_js, move |result| {
        let _ = tx.send(result);
    });
    let js_value = {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            servo.spin_event_loop();
            match rx.try_recv() {
                Ok(Ok(value)) => break value,
                Ok(Err(err)) => {
                    eprintln!("[s1] FALHA: evaluate_javascript: {err:?}");
                    std::process::exit(1);
                }
                Err(_) if Instant::now() > deadline => {
                    eprintln!("[s1] FALHA: timeout no evaluate_javascript");
                    std::process::exit(1);
                }
                Err(_) => std::thread::sleep(Duration::from_millis(1)),
            }
        }
    };
    println!("[s1] sonda JS: {js_value:?}");

    // --- Fase 4: screenshot de desenvolvimento (restrição 3: só aqui).
    if let Some(parent) = std::path::Path::new(&screenshot_path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let (tx, rx) = std::sync::mpsc::channel();
    webview.take_screenshot(None, move |result| {
        let _ = tx.send(result);
    });
    match rx.recv_timeout(Duration::from_secs(20)) {
        Ok(Ok(img)) => match img.save(&screenshot_path) {
            Ok(()) => println!(
                "[s1] OK: screenshot em {screenshot_path} ({}x{})",
                img.width(),
                img.height()
            ),
            Err(err) => {
                eprintln!("[s1] FALHA: salvar screenshot: {err}");
                std::process::exit(1);
            }
        },
        Ok(Err(err)) => {
            eprintln!("[s1] FALHA: take_screenshot: {err:?}");
            std::process::exit(1);
        }
        Err(_) => {
            eprintln!("[s1] FALHA: timeout no take_screenshot");
            std::process::exit(1);
        }
    }

    if delegate.crashed.get() {
        eprintln!("[s1] AVISO: crash registrado durante a execução");
        std::process::exit(1);
    }
    println!("[s1] SUCESSO");
}