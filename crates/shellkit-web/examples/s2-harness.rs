//! Harness do spike **S2**: a ponte `shell://` aguenta?
//!
//! Mede (SPEC 6.2): RPC p99 < 5 ms (1000 chamadas, lado JS); 60 eventos/s
//! por 30 s sem perda nos DOIS mecanismos — (i) push por
//! `evaluate_javascript` (`window.__shellkit.push`, coalescido por frame,
//! U+2028/2029 escapados) e (ii) long-poll `shell://events?since=`;
//! requisição sem token → 403; `session.authenticate` recebe/usa/zera sem
//! log; navegação fora de `shell://` negada.
//!
//! Uso:
//! ```sh
//! cargo run -p shellkit-web --example s2-harness
//! ```
//!
//! Loop mestre: calloop com `dispatch` + deadline próprio (lição S1:
//! `EventLoop::run` não retorna com eventos frequentes). Provedor rustls
//! antes de `Servo::build` (lição S1). Render software (S3 troca por GL
//! compartilhado).
//!
//! APIs — todas no ledger (`docs/API-LEDGER.md`, seções "S2 reconferência"
//! e anteriores): ProtocolRegistry/with_internal_protocols/register,
//! ServoBuilder/protocol_registry, ProtocolHandler/load/is_fetchable,
//! Request/current_url/timing_type/method/headers/body, BodyChunkRequest/
//! BodyChunkResponse, Response/ResponseBody/HttpStatus/ResourceFetchTiming,
//! WebViewDelegate/request_navigation, NavigationRequest/allow/deny,
//! WebView/evaluate_javascript, calloop try_new/handle/insert_source/
//! get_signal/dispatch, make_ping.

use std::cell::Cell;
use std::io::Write;
use std::rc::Rc;
use std::time::{Duration, Instant};

use dpi::PhysicalSize;
use servo::protocol_handler::ProtocolRegistry;
use servo::{
    ConsoleLogLevel, EventLoopWaker, JSValue, LoadStatus, NavigationRequest, RenderingContext,
    Servo, ServoBuilder, SoftwareRenderingContext, WebView, WebViewBuilder, WebViewDelegate,
};
use shellkit_web::shell_protocol::{escape_js_line_separators, ShellProtocolHandler, ShellState};
use url::Url;

macro_rules! say {
    ($($arg:tt)*) => {{
        println!($($arg)*);
        let _ = std::io::stdout().flush();
    }};
}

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

/// `dispatch` em ciclo com deadline próprio (lição S1).
fn pump(event_loop: &mut calloop::EventLoop<'_, ()>, servo: &Servo, timeout: Duration) {
    let deadline = Instant::now() + timeout;
    loop {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        if let Err(err) = event_loop.dispatch(deadline - now, &mut ()) {
            eprintln!("[s2] FALHA: calloop dispatch: {err}");
            std::process::exit(1);
        }
        servo.spin_event_loop();
    }
}

struct HarnessDelegate {
    load_status: Cell<Option<LoadStatus>>,
    frames: Cell<u64>,
    nav_denied: Cell<bool>,
    nav_allowed_non_shell: Cell<bool>,
}

impl WebViewDelegate for HarnessDelegate {
    fn notify_new_frame_ready(&self, webview: WebView) {
        self.frames.set(self.frames.get() + 1);
        webview.paint();
    }

    fn notify_load_status_changed(&self, _webview: WebView, status: LoadStatus) {
        say!("[s2] load_status: {status:?}");
        self.load_status.set(Some(status));
    }

    fn show_console_message(&self, _webview: WebView, level: ConsoleLogLevel, message: String) {
        say!("[s2 console {level:?}] {message}");
    }

    /// Nega todo destino fora de `shell://` (SPEC 4.5 / restrição do shell).
    fn request_navigation(&self, _webview: WebView, navigation_request: NavigationRequest) {
        let scheme = navigation_request.url.scheme().to_string();
        if scheme == "shell" {
            self.nav_allowed_non_shell.set(false);
            navigation_request.allow();
        } else {
            say!("[s2] navegação negada: {scheme}:// (fora de shell://)");
            self.nav_denied.set(true);
            navigation_request.deny();
        }
    }
}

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

/// Contagem de fds abertos (/proc/self/fd) — gate de vazamento de descritores.
fn fd_count() -> u64 {
    std::fs::read_dir("/proc/self/fd")
        .map(|d| d.count() as u64)
        .unwrap_or(0)
}

/// VmRSS em kB (gate de memória: "sem crescimento").
fn rss_kb() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            return rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
        }
    }
    0
}

/// Espera uma condição JS até o deadline, **pumping o loop continuamente**:
/// em processo único a thread principal É a thread do script; dormir aqui
/// atrasa o dreno IPC do corpo dos POSTs (~20 ms/call medido no S2 com
/// sleep entre polls). O pump mantém script+net vivos sem custo de sleep.
fn wait_js(
    event_loop: &mut calloop::EventLoop<'_, ()>,
    webview: &WebView,
    servo: &Servo,
    cond: &str,
    timeout: Duration,
) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if let Ok(JSValue::Boolean(true)) = eval_js(webview, servo, cond, Duration::from_secs(2)) {
            return true;
        }
        pump(event_loop, servo, Duration::from_millis(10));
    }
    false
}

fn main() {
    let t0 = Instant::now();
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("erro instalando provedor de criptografia");

    let assets_dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "/home/daniel/shellkit/spikes/s2-web/dist".to_string());
    let page_url = "shell://app/index.html".to_string();
    say!("[s2] assets: {assets_dir}");
    say!("[s2] url: {page_url}");

    let state = ShellState::new(&assets_dir, "hunter2");
    // Método de teste do RPC: ecoa {i}.
    state.register_method(
        "s2.ping",
        std::sync::Arc::new(|_state, params| {
            let i = params.get("i").and_then(|v| v.as_i64()).unwrap_or(-1);
            Ok(serde_json::json!({ "i": i }))
        }),
    );

    let mut event_loop: calloop::EventLoop<'_, ()> =
        calloop::EventLoop::try_new().expect("calloop try_new falhou");
    let signal = event_loop.get_signal();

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

    let mut registry = ProtocolRegistry::with_internal_protocols();
    registry
        .register(
            "shell",
            ShellProtocolHandler {
                state: state.clone(),
            },
        )
        .expect("register shell:// falhou");

    let servo = ServoBuilder::default()
        .event_loop_waker(Box::new(CalloopWaker(signal.clone())))
        .protocol_registry(registry)
        .build();
    servo.setup_logging();

    let delegate = Rc::new(HarnessDelegate {
        load_status: Cell::new(None),
        frames: Cell::new(0),
        nav_denied: Cell::new(false),
        nav_allowed_non_shell: Cell::new(false),
    });

    let webview = WebViewBuilder::new(&servo, rendering_context.clone())
        .delegate(delegate.clone())
        .url(Url::parse(&page_url).expect("url inválida"))
        .build();

    // --- Fase 1: load do bundle via shell://app/.
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        pump(&mut event_loop, &servo, Duration::from_millis(20));
        if matches!(delegate.load_status.get(), Some(LoadStatus::Complete)) {
            break;
        }
        if Instant::now() > deadline {
            eprintln!(
                "[s2] FALHA: timeout no load (status {:?})",
                delegate.load_status.get()
            );
            std::process::exit(1);
        }
    }
    say!("[s2] load Complete (shell://app/index.html servido pelo handler)");

    // --- Fase 2: bundle pronto?
    if !wait_js(
        &mut event_loop,
        &webview,
        &servo,
        "!!window.__s2",
        Duration::from_secs(20),
    ) {
        match eval_js(
            &webview,
            &servo,
            "document.documentElement.outerHTML",
            Duration::from_secs(5),
        ) {
            Ok(JSValue::String(html)) => say!("[s2] DOM: {html}"),
            Ok(other) => say!("[s2] DOM (inesperado): {other:?}"),
            Err(e) => say!("[s2] DOM eval falhou: {e}"),
        }
        match eval_js(
            &webview,
            &servo,
            "Array.from(document.scripts).map(s => s.src + '|' + (s.readyState||'')).join(',')",
            Duration::from_secs(5),
        ) {
            Ok(JSValue::String(s)) => say!("[s2] scripts: {s}"),
            Ok(other) => say!("[s2] scripts (inesperado): {other:?}"),
            Err(e) => say!("[s2] scripts eval falhou: {e}"),
        }
        eprintln!("[s2] FALHA: window.__s2 não apareceu");
        std::process::exit(1);
    }
    say!("[s2] bundle pronto");

    // --- Fase 3: handshake shell.hello (token de capacidade).
    eval_js(&webview, &servo, "__s2.hello();", Duration::from_secs(5)).expect("hello eval falhou");
    if !wait_js(
        &mut event_loop,
        &webview,
        &servo,
        "window.__s2.stats.hello !== null",
        Duration::from_secs(20),
    ) {
        eprintln!("[s2] FALHA: handshake não completou");
        std::process::exit(1);
    }
    say!("[s2] handshake ok");

    // --- M2 soak (S3): S3_SOAK_SECONDS=N → long-poll a 60 ev/s por N
    // segundos, amostrando RSS+fds a cada 5 s (CSV em stdout). Fecha o
    // critério de memória do M2 que o S2 deixou PARCIAL (long-poll cresceu
    // ~0,65 MB/s em debug; agora mede-se em RELEASE por 60 min).
    if let Some(secs) = std::env::var("S3_SOAK_SECONDS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|v| *v > 0)
    {
        say!("[s2] MODO SOAK: {secs}s a 60 ev/s via long-poll");
        eval_js(
            &webview,
            &servo,
            &format!("__s2.resetPoll(); __s2.runPoll({secs});"),
            Duration::from_secs(10),
        )
        .expect("runPoll eval falhou");
        let soak_start = Instant::now();
        let mut pushed = 0u64;
        let mut last_event = Instant::now();
        let mut last_sample = Instant::now();
        let rss0 = rss_kb();
        let fds0 = fd_count();
        println!("soak,elapsed_s,rss_kb,fd_count,pushed");
        let _ = std::io::stdout().flush();
        while soak_start.elapsed() < Duration::from_secs(secs) {
            if last_event.elapsed() >= Duration::from_millis(16) {
                last_event = Instant::now();
                state.push_event("poll", serde_json::json!({ "i": pushed }));
                pushed += 1;
            }
            if last_sample.elapsed() >= Duration::from_secs(5) {
                last_sample = Instant::now();
                let el = soak_start.elapsed().as_secs_f64();
                println!("soak,{el:.1},{},{}", rss_kb(), fd_count());
                let _ = std::io::stdout().flush();
            }
            pump(&mut event_loop, &servo, Duration::from_millis(4));
        }
        // espera o JS completar o runPoll e coleta stats finais
        let stats = eval_js(
            &webview,
            &servo,
            "JSON.stringify(window.__s2.stats.poll)",
            Duration::from_secs(60),
        );
        let rss_end = rss_kb();
        let fds_end = fd_count();
        let el = soak_start.elapsed().as_secs_f64();
        match &stats {
            Ok(JSValue::String(s)) => println!("soak_stats,{s}"),
            other => println!("soak_stats_unexpected,{other:?}"),
        }
        println!(
            "soak_summary,elapsed_s={el:.1},pushed={pushed},rss0={rss0},rss_end={rss_end},rss_delta_kb={} ,fds0={fds0},fds_end={fds_end},fds_delta={}",
            rss_end as i64 - rss0 as i64,
            fds_end as i64 - fds0 as i64,
        );
        say!(
            "[s2] soak concluído: RSS {rss0}→{rss_end} kB (Δ{} kB), fds {fds0}→{fds_end} (Δ{})",
            rss_end as i64 - rss0 as i64,
            fds_end as i64 - fds0 as i64
        );
        return;
    }

    // --- Fase 4: RPC 1000 chamadas (p99 medido no JS).
    eval_js(&webview, &servo, "__s2.runRpc();", Duration::from_secs(5)).expect("runRpc eval");
    if !wait_js(
        &mut event_loop,
        &webview,
        &servo,
        "window.__s2.stats.rpc.count === 1000",
        Duration::from_secs(120),
    ) {
        eprintln!("[s2] FALHA: RPC 1000 não completou");
        std::process::exit(1);
    }
    say!("[s2] RPC 1000 completou");

    // --- Fase 5: session.authenticate (segredo: recebe/usa/zera; sem log).
    eval_js(&webview, &servo, "__s2.runAuth();", Duration::from_secs(5)).expect("runAuth eval");
    if !wait_js(
        &mut event_loop,
        &webview,
        &servo,
        "window.__s2.stats.auth.wrongPasswordRejected",
        Duration::from_secs(30),
    ) {
        eprintln!("[s2] FALHA: authenticate não completou");
        std::process::exit(1);
    }
    say!("[s2] authenticate: senha correta ok, senha errada rejeitada");

    // --- Fase 6: sem token → 403 (rpc e events).
    eval_js(
        &webview,
        &servo,
        "__s2.runNoToken();",
        Duration::from_secs(5),
    )
    .expect("runNoToken");
    if !wait_js(
        &mut event_loop,
        &webview,
        &servo,
        "window.__s2.stats.noToken.rpc403 && window.__s2.stats.noToken.events403",
        Duration::from_secs(30),
    ) {
        eprintln!("[s2] FALHA: 403 sem token não observado");
        std::process::exit(1);
    }
    say!("[s2] sem token: rpc 403 e events 403");

    // --- Fase 7: mecanismo (i) — push por evaluate_javascript, 60 ev/s × 30 s,
    // coalescido por frame, U+2028/2029 escapados.
    eval_js(
        &webview,
        &servo,
        "__s2.installPush(); __s2.resetPush();",
        Duration::from_secs(5),
    )
    .expect("installPush");
    let rss0 = rss_kb();
    let phase_start = Instant::now();
    let mut last_event = Instant::now();
    let mut pending: Vec<serde_json::Value> = Vec::new();
    let mut pushed = 0u64;
    let mut last_rss_sample = Instant::now();
    while phase_start.elapsed() < Duration::from_secs(30) {
        if last_event.elapsed() >= Duration::from_millis(16) {
            last_event = Instant::now();
            let event = state.push_event("push", serde_json::json!({ "i": pushed }));
            pending.push(serde_json::to_value(&event).unwrap());
            pushed += 1;
        }
        if !pending.is_empty() {
            let batch = std::mem::take(&mut pending);
            let json = serde_json::to_string(&batch).unwrap();
            let escaped = escape_js_line_separators(&json);
            let js = format!("window.__shellkit && window.__shellkit.push({escaped});");
            webview.evaluate_javascript(js, |_| {});
        }
        if last_rss_sample.elapsed() >= Duration::from_secs(5) {
            last_rss_sample = Instant::now();
            say!(
                "[s2] RSS fase i t={:.0}s: {} kB",
                phase_start.elapsed().as_secs_f64(),
                rss_kb()
            );
        }
        pump(&mut event_loop, &servo, Duration::from_millis(4));
    }
    let rss1 = rss_kb();
    // espera o JS processar o último lote
    std::thread::sleep(Duration::from_millis(500));
    say!("[s2] mecanismo (i): {pushed} eventos empurrados em 30s; RSS {rss0}→{rss1} kB");

    // --- Fase 8: mecanismo (ii) — long-poll GET shell://events?since=,
    // 60 ev/s × 30 s.
    eval_js(
        &webview,
        &servo,
        "__s2.resetPoll(); __s2.runPoll(30);",
        Duration::from_secs(5),
    )
    .expect("runPoll");
    let rss2 = rss_kb();
    let phase_start = Instant::now();
    let mut last_event = Instant::now();
    let mut pushed2 = 0u64;
    let mut last_rss_sample = Instant::now();
    while phase_start.elapsed() < Duration::from_secs(30) {
        if last_event.elapsed() >= Duration::from_millis(16) {
            last_event = Instant::now();
            state.push_event("poll", serde_json::json!({ "i": pushed2 }));
            pushed2 += 1;
        }
        if last_rss_sample.elapsed() >= Duration::from_secs(5) {
            last_rss_sample = Instant::now();
            say!(
                "[s2] RSS fase ii t={:.0}s: {} kB",
                phase_start.elapsed().as_secs_f64(),
                rss_kb()
            );
        }
        pump(&mut event_loop, &servo, Duration::from_millis(4));
    }
    if !wait_js(
        &mut event_loop,
        &webview,
        &servo,
        "window.__s2.stats.poll.done",
        Duration::from_secs(30),
    ) {
        eprintln!("[s2] FALHA: poll não completou");
        std::process::exit(1);
    }
    let rss3 = rss_kb();
    say!("[s2] mecanismo (ii): {pushed2} eventos no stream em 30s; RSS {rss2}→{rss3} kB");

    // --- Fase 9: navegação fora de shell:// é negada.
    eval_js(
        &webview,
        &servo,
        "__s2.tryNavigate();",
        Duration::from_secs(5),
    )
    .expect("tryNavigate");
    std::thread::sleep(Duration::from_millis(1000));
    pump(&mut event_loop, &servo, Duration::from_millis(200));
    say!(
        "[s2] navegação: negada={} (esperado true)",
        delegate.nav_denied.get()
    );

    // --- Fase 10: resultados.
    let stats = eval_js(
        &webview,
        &servo,
        "JSON.stringify(window.__s2.stats)",
        Duration::from_secs(10),
    );
    let stats_str = match &stats {
        Ok(JSValue::String(s)) => s.clone(),
        other => {
            eprintln!("[s2] FALHA: stats não serializáveis: {other:?}");
            std::process::exit(1);
        }
    };
    say!("[s2] stats: {stats_str}");
    if let Err(err) = std::fs::create_dir_all("docs/evidence/S2")
        .and_then(|()| std::fs::write("docs/evidence/S2/s2-results.json", &stats_str))
    {
        say!("[s2] AVISO: não consegui gravar s2-results.json: {err}");
    }

    // Veredito por critério (SPEC 6.2).
    let v: serde_json::Value = serde_json::from_str(&stats_str).unwrap();
    let p99 = v["rpc"]["p99"].as_f64().unwrap_or(f64::MAX);
    let push_ok = v["push"]["gaps"].as_i64().unwrap_or(-1) == 0;
    let poll_ok = v["poll"]["gaps"].as_i64().unwrap_or(-1) == 0;
    let auth_ok = v["auth"]["ok"].as_bool().unwrap_or(false)
        && v["auth"]["wrongPasswordRejected"]
            .as_bool()
            .unwrap_or(false);
    let notoken_ok = v["noToken"]["rpc403"].as_bool().unwrap_or(false)
        && v["noToken"]["events403"].as_bool().unwrap_or(false);
    let nav_ok = delegate.nav_denied.get();
    let push_received = v["push"]["received"].as_i64().unwrap_or(0);
    let poll_received = v["poll"]["received"].as_i64().unwrap_or(0);
    say!("[s2] critério RPC p99 < 5ms: {} (p99={p99}ms)", p99 < 5.0);
    say!("[s2] critério push sem perda: gaps=0? {push_ok} (recebidos {push_received} de {pushed})");
    say!(
        "[s2] critério poll sem perda: gaps=0? {poll_ok} (recebidos {poll_received} de {pushed2})"
    );
    say!("[s2] critério authenticate: {auth_ok}");
    say!("[s2] critério 403 sem token: {notoken_ok}");
    say!("[s2] critério navegação negada: {nav_ok}");
    say!("[s2] frames totais: {}", delegate.frames.get());
    say!("[s2] RSS final: {} kB (início fase i: {rss0})", rss3);
    let all = p99 < 5.0 && push_ok && poll_ok && auth_ok && notoken_ok && nav_ok;
    if all {
        say!(
            "[s2] SUCESSO (todos os critérios); t={}ms",
            t0.elapsed().as_millis()
        );
    } else {
        say!(
            "[s2] FALHA (algum critério não atingido); t={}ms",
            t0.elapsed().as_millis()
        );
        std::process::exit(1);
    }
}
