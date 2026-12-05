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
//! Estrutura do loop (passo 4 do plano): **calloop é o mestre**. O
//! `EventLoopWaker` do Servo é um `LoopSignal` (calloop 0.14.5,
//! `EventLoop::get_signal`, loop_logic.rs:641; padrão do próprio calloop,
//! loop_logic.rs:692); cada `pump()` roda `EventLoop::run` com timeout e o
//! callback do `run` chama `spin_event_loop`. Um wake de outra thread
//! (`LoopSignal::wakeup`) interrompe o poll; o `Ping` source registra o
//! caminho de acordar por fonte de eventos.
//!
//! Passos 5 e 6: IME via `notify_input_event(InputEvent::Ime(...))`
//! (input_events.rs:57/431-440) e reinício com reidratação de estado. O
//! gatilho real de `notify_crashed` (`ConstellationToEmbedderMsg::Panic`,
//! servo.rs:939-945) não tem rota pública limpa em processo único — o
//! critério (c) sai PARCIAL com essa justificativa (risco conhecido do
//! plano), mas o caminho recriar-WebView+reidratar é demonstrado.
//!
//! APIs usadas — todas no ledger (`docs/API-LEDGER.md`, seções "Reconferência
//! pré-código do S1" e "S1 passos 4–6"): ServoBuilder/event_loop_waker/build,
//! setup_logging, spin_event_loop, WebViewBuilder/new/delegate/url/build,
//! WebViewDelegate (notify_new_frame_ready, notify_load_status_changed,
//! notify_crashed, show_console_message), WebView/paint/load/load_status/
//! evaluate_javascript/take_screenshot/notify_input_event/set_focused,
//! SoftwareRenderingContext/new, RenderingContext/make_current,
//! EventLoopWaker/wake, LoadStatus, InputEvent/ImeEvent; calloop
//! EventLoop/try_new/get_signal/handle/insert_source/run, make_ping,
//! LoopSignal/wakeup.

use std::cell::Cell;
use std::io::Write;
use std::rc::Rc;
use std::time::{Duration, Instant};

use calloop::ping;
use calloop::EventLoop as CalloopEventLoop;
use dpi::PhysicalSize;
use servo::{
    ConsoleLogLevel, EventLoopWaker, ImeEvent, InputEvent, JSValue, LoadStatus, RenderingContext,
    Servo, ServoBuilder, SoftwareRenderingContext, WebView, WebViewBuilder, WebViewDelegate,
};
use url::Url;

/// Log com flush imediato: sob redirect para arquivo o stdout é
/// block-buffered e evidência se perde se o processo for morto (aprendido
/// na primeira execução do S1).
macro_rules! say {
    ($($arg:tt)*) => {{
        println!($($arg)*);
        let _ = std::io::stdout().flush();
    }};
}

/// Waker do Servo que acorda o calloop mestre. `LoopSignal` é `Send`
/// (Arc<Signals>); `wakeup()` interrompe o poll do calloop (passo 4).
#[derive(Clone)]
struct CalloopWaker(calloop::LoopSignal);

impl EventLoopWaker for CalloopWaker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(CalloopWaker(self.0.clone()))
    }
    fn wake(&self) {
        self.0.wakeup();
    }
}

/// Um `pump` faz drain do Servo (`spin_event_loop`, servo.rs:1176) com o
/// calloop como fonte de eventos, por um tempo TOTAL limitado. Nota
/// importante (aprendida aqui): o `timeout` de `EventLoop::run`/`dispatch`
/// é POR dispatch ("waiting at most timeout every time", loop_logic.rs:648-
/// 650), não um orçamento; com threads do Servo acordando o loop, `run` não
/// retorna. Por isso o pump chama `dispatch` (loop_logic.rs:627) num ciclo
/// com deadline próprio. O `Data` do loop é `()`; o `Servo` entra por borrow
/// (sem bound `'static` em `dispatch`), porque o loop precisa existir ANTES
/// do Servo (o waker do Servo é o `LoopSignal` do loop).
fn pump(event_loop: &mut CalloopEventLoop<'_, ()>, servo: &Servo, timeout: Duration) {
    let deadline = Instant::now() + timeout;
    loop {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        if let Err(err) = event_loop.dispatch(deadline - now, &mut ()) {
            eprintln!("[s1] FALHA: calloop dispatch: {err}");
            std::process::exit(1);
        }
        servo.spin_event_loop();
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
        say!("[s1] load_status: {status:?}");
        self.load_status.set(Some(status));
    }

    fn notify_crashed(&self, _webview: WebView, reason: String, backtrace: Option<String>) {
        eprintln!(
            "[s1] notify_crashed: {reason} (backtrace: {} chars)",
            backtrace.map(|b| b.len()).unwrap_or(0)
        );
        self.crashed.set(true);
    }

    fn show_console_message(&self, _webview: WebView, level: ConsoleLogLevel, message: String) {
        say!("[s1 console {level:?}] {message}");
    }
}

/// Avalia JS no WebView e espera o resultado (spin do loop até o callback
/// chegar ou o timeout estourar). APIs: WebView::evaluate_javascript +
/// Servo::spin_event_loop (ledger, reconferência S1).
fn eval_js(
    webview: &WebView,
    servo: &Servo,
    js: &str,
    timeout: Duration,
) -> Result<JSValue, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    webview.evaluate_javascript(js, move |result| {
        let _ = tx.send(result);
    });
    let deadline = Instant::now() + timeout;
    loop {
        servo.spin_event_loop();
        match rx.try_recv() {
            Ok(Ok(value)) => return Ok(value),
            Ok(Err(err)) => return Err(format!("{err:?}")),
            Err(_) if Instant::now() > deadline => return Err("timeout".to_string()),
            Err(_) => std::thread::sleep(Duration::from_millis(1)),
        }
    }
}

/// Screenshot de desenvolvimento (restrição 3: só em spike/verificação, sob
/// a feature `dev-screenshot`).
#[cfg(feature = "dev-screenshot")]
fn screenshot(webview: &WebView, servo: &Servo, path: &str) {
    if let Some(parent) = std::path::Path::new(path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let (tx, rx) = std::sync::mpsc::channel();
    webview.take_screenshot(None, move |result| {
        let _ = tx.send(result);
    });
    let deadline = Instant::now() + Duration::from_secs(20);
    let result = loop {
        servo.spin_event_loop();
        match rx.try_recv() {
            Ok(result) => break result,
            Err(_) if Instant::now() > deadline => {
                eprintln!("[s1] FALHA: timeout no screenshot de desenvolvimento");
                std::process::exit(1);
            }
            Err(_) => std::thread::sleep(Duration::from_millis(1)),
        }
    };
    match result {
        Ok(img) => match img.save(path) {
            Ok(()) => say!(
                "[s1] OK: screenshot em {path} ({}x{})",
                img.width(),
                img.height()
            ),
            Err(err) => {
                eprintln!("[s1] FALHA: salvar screenshot: {err}");
                std::process::exit(1);
            }
        },
        Err(err) => {
            eprintln!("[s1] FALHA: screenshot de desenvolvimento: {err:?}");
            std::process::exit(1);
        }
    }
}

fn main() {
    let t0 = Instant::now();
    // Provedor de criptografia ANTES de criar o Servo (prewarm_tls acessa o
    // conector; sem provedor default, panic — connector.rs:400-411). Mesmo
    // padrão de servoshell (ports/servoshell/lib.rs:44-48).
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("erro instalando provedor de criptografia");

    let args: Vec<String> = std::env::args().skip(1).collect();
    let page_url = args.first().cloned().unwrap_or_else(|| {
        "file:///home/daniel/shellkit/spikes/s1-web/dist/index.html".to_string()
    });
    #[cfg_attr(not(feature = "dev-screenshot"), allow(unused_variables))]
    let screenshot_path = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| "docs/evidence/S1/s1-harness-render.png".to_string());

    // --- calloop: o loop mestre (passo 4). Ping source para registrar o
    // caminho acordar-por-fonte; get_signal para o waker e para o wake
    // externo de outra thread.
    let mut event_loop: CalloopEventLoop<'_, ()> =
        CalloopEventLoop::try_new().expect("calloop EventLoop::try_new falhou");
    let signal = event_loop.get_signal();
    let (ping_handle, ping_source) = ping::make_ping().expect("make_ping falhou");
    let t0_for_ping = t0;
    event_loop
        .handle()
        .insert_source(ping_source, move |(), &mut (), _data: &mut ()| {
            say!(
                "[s1 calloop] ping recebido t={}ms",
                t0_for_ping.elapsed().as_millis()
            );
        })
        .expect("insert_source(ping) falhou");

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
        .event_loop_waker(Box::new(CalloopWaker(signal.clone())))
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

    // --- Fase 1: esperar o load completar (timeout 60 s), com calloop mestre.
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        pump(&mut event_loop, &servo, Duration::from_millis(20));
        if matches!(delegate.load_status.get(), Some(LoadStatus::Complete)) {
            break;
        }
        if delegate.crashed.get() {
            eprintln!("[s1] FALHA: crash durante o load");
            std::process::exit(1);
        }
        if Instant::now() > deadline {
            eprintln!(
                "[s1] FALHA: timeout esperando load (status {:?})",
                delegate.load_status.get()
            );
            std::process::exit(1);
        }
    }
    say!("[s1] load Complete");

    // --- Fase 2: frames para o React renderizar e pintar.
    let frames_before = delegate.frames.get();
    let settle_deadline = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < settle_deadline {
        pump(&mut event_loop, &servo, Duration::from_millis(20));
        if delegate.frames.get() > frames_before + 2 {
            break;
        }
    }
    say!("[s1] frames pintados: {}", delegate.frames.get());

    // --- Fase 2b: wake externo (passo 4). Duas evidências:
    // (A) Ping source: main envia ping; o próximo dispatch retorna já com o
    //     evento (muito antes do timeout).
    // (B) wake cross-thread: outra thread chama LoopSignal::wakeup aos
    //     ~300 ms; um dispatch de 400 ms retorna cedo, mostrando que o
    //     wakeup interrompe o poll sem bloquear o loop.
    ping_handle.ping();
    let ping_start = Instant::now();
    if let Err(err) = event_loop.dispatch(Duration::from_millis(200), &mut ()) {
        eprintln!("[s1] FALHA: calloop dispatch (ping): {err}");
        std::process::exit(1);
    }
    servo.spin_event_loop();
    say!(
        "[s1] ping em processo: dispatch retornou após {}ms (timeout era 200ms)",
        ping_start.elapsed().as_millis()
    );
    let wake_signal = signal.clone();
    let wake_thread = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        say!(
            "[s1] wake externo enviado t={}ms (LoopSignal::wakeup)",
            t0.elapsed().as_millis()
        );
        wake_signal.wakeup();
    });
    let wake_start = Instant::now();
    if let Err(err) = event_loop.dispatch(Duration::from_millis(400), &mut ()) {
        eprintln!("[s1] FALHA: calloop dispatch (wake): {err}");
        std::process::exit(1);
    }
    let wake_latency = wake_start.elapsed();
    servo.spin_event_loop();
    wake_thread.join().expect("wake thread panic");
    say!(
        "[s1] wake externo: dispatch retornou após {}ms (timeout era 400ms; wake às ~300ms)",
        wake_latency.as_millis()
    );

    // --- Fase 3: sonda via evaluate_javascript (Rust → JS → Rust).
    // Aguarda a matriz de suporte completa (10 probes; o ResizeObserver
    // dispara em até ~2 s).
    let mut matrix_ready = false;
    let matrix_deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < matrix_deadline {
        match eval_js(
            &webview,
            &servo,
            "(window.__s1Matrix || []).length",
            Duration::from_secs(2),
        ) {
            Ok(JSValue::Number(n)) if n >= 10.0 => {
                matrix_ready = true;
                break;
            }
            Ok(other) => say!("[s1] matriz (parcial): {other:?}"),
            Err(e) => say!("[s1] eval falhou: {e}"),
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    if matrix_ready {
        say!("[s1] matriz completa (10 itens)");
    } else {
        say!("[s1] AVISO: matriz não completou em 10 s");
    }

    let probe_js = "JSON.stringify({\
        readyState: document.readyState,\
        title: document.title,\
        hasRoot: !!document.getElementById('root'),\
        heading: (document.querySelector('h1') || {}).textContent || null,\
        probe: (document.getElementById('probe') || {}).textContent || null,\
        ticks: (document.getElementById('ticks') || {}).textContent || null,\
        matrix: window.__s1Matrix || null\
    })";
    match eval_js(&webview, &servo, probe_js, Duration::from_secs(10)) {
        Ok(JSValue::String(s)) => {
            say!("[s1] sonda JS: {s}");
            if let Err(err) = std::fs::write("docs/evidence/S1/s1-matrix.json", &s) {
                say!("[s1] AVISO: não consegui gravar s1-matrix.json: {err}");
            }
        }
        Ok(other) => say!("[s1] sonda JS (inesperado): {other:?}"),
        Err(e) => {
            eprintln!("[s1] FALHA: evaluate_javascript: {e}");
            std::process::exit(1);
        }
    }

    // --- Fase 4: screenshot de desenvolvimento (restrição 3: só aqui).
    #[cfg(feature = "dev-screenshot")]
    screenshot(&webview, &servo, &screenshot_path);

    // --- Fase 5: IME (passo 5). Foca o campo, envia preedit (Update) e
    // commit (Commit); o valor composto sai via evaluate_javascript.
    say!("[s1] IME: focando campo de busca");
    eval_js(
        &webview,
        &servo,
        "document.getElementById('search').focus()",
        Duration::from_secs(5),
    )
    .expect("focar campo falhou");
    webview.set_focused(true);
    pump(&mut event_loop, &servo, Duration::from_millis(50));
    webview.notify_input_event(InputEvent::Ime(ImeEvent::Update("ca".to_string(), None)));
    pump(&mut event_loop, &servo, Duration::from_millis(100));
    webview.notify_input_event(InputEvent::Ime(ImeEvent::Update("caf".to_string(), None)));
    pump(&mut event_loop, &servo, Duration::from_millis(100));
    webview.notify_input_event(InputEvent::Ime(ImeEvent::Commit("café IME".to_string())));
    pump(&mut event_loop, &servo, Duration::from_millis(200));
    let ime_value = eval_js(
        &webview,
        &servo,
        "document.getElementById('search').value",
        Duration::from_secs(5),
    );
    match &ime_value {
        Ok(JSValue::String(v)) => say!("[s1] IME: value={v:?} (esperado \"café IME\")"),
        other => {
            eprintln!("[s1] FALHA: IME não compôs: {other:?}");
            std::process::exit(1);
        }
    }
    #[cfg(feature = "dev-screenshot")]
    screenshot(
        &webview,
        &servo,
        &std::path::Path::new(&screenshot_path)
            .with_file_name("s1-ime.png")
            .to_string_lossy(),
    );

    // --- Fase 6: reinício com reidratação (passo 6). O gatilho real de
    // notify_crashed (ConstellationToEmbedderMsg::Panic, servo.rs:939-945)
    // não tem rota pública limpa em processo único — critério (c) PARCIAL
    // por essa justificativa (risco conhecido do plano). O caminho
    // recriar-WebView + reidratar é demonstrado aqui.
    let rehydrate = match &ime_value {
        Ok(JSValue::String(v)) => v.clone(),
        _ => unreachable!(),
    };
    say!("[s1] reinício: estado a reidratar = {rehydrate:?}");
    let delegate2 = Rc::new(HarnessDelegate {
        load_status: Cell::new(None),
        crashed: Cell::new(false),
        frames: Cell::new(0),
    });
    let webview2 = WebViewBuilder::new(&servo, rendering_context.clone())
        .delegate(delegate2.clone())
        .url(Url::parse(&page_url).expect("URL do bundle inválida"))
        .build();
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        pump(&mut event_loop, &servo, Duration::from_millis(20));
        if matches!(delegate2.load_status.get(), Some(LoadStatus::Complete)) {
            break;
        }
        if Instant::now() > deadline {
            eprintln!("[s1] FALHA: timeout no load do WebView2");
            std::process::exit(1);
        }
    }
    say!("[s1] reinício: WebView2 load Complete");
    eval_js(
        &webview2,
        &servo,
        "document.getElementById('search').focus()",
        Duration::from_secs(5),
    )
    .expect("focar campo (webview2) falhou");
    let restore_js = format!("document.getElementById('search').value = {rehydrate:?};");
    eval_js(&webview2, &servo, &restore_js, Duration::from_secs(5)).expect("reidratar falhou");
    let restored = eval_js(
        &webview2,
        &servo,
        "document.getElementById('search').value",
        Duration::from_secs(5),
    );
    match &restored {
        Ok(JSValue::String(v)) if v == &rehydrate => {
            say!("[s1] reinício: UI recuperada, value={v:?} (igual ao estado salvo)")
        }
        other => {
            eprintln!("[s1] FALHA: reidratação não recuperou o estado: {other:?}");
            std::process::exit(1);
        }
    }
    // Descarta o WebView antigo: o novo é o dono da UI.
    drop(webview);
    drop(delegate);
    say!("[s1] nota (c): notify_crashed só dispara via ConstellationToEmbedderMsg::Panic (servo.rs:939-945); sem rota pública limpa em processo único ⇒ critério (c) PARCIAL; recriar+reidratar demonstrado.");

    if delegate2.crashed.get() {
        eprintln!("[s1] AVISO: crash registrado durante a execução");
        std::process::exit(1);
    }
    say!("[s1] frames totais: {}", delegate2.frames.get());
    say!("[s1] SUCESSO");
}
