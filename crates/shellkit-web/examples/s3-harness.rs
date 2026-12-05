/*!
S3 harness: zero-copy + frame clock + topologia.

Rota A (PLAN.md): contexto EGL compartilhado (`EGLContext::new_shared`) com o
`GlesRenderer` do backend winit; `RenderingContext` custom desenha num FBO+
textura GL; a textura é importada no Smithay (`GlesTexture::from_raw`) e
exibida como quad — sem readback de pixels. O `RefreshDriver` do Servo é
ligado ao frame clock do loop winit (callbacks `observe_next_frame` disparados
a cada submit), o que destrava animações CSS (lição S1).

Mede: jitter do loop de apresentação vs 60 Hz (p50/p95/p99) e frames perdidos
em 60 s, sem carga (página estática) e com carga (animação CSS contínua).
Verifica animação CSS amostrando `getComputedStyle().transform` em dois
instantes.

Uso (requer display Wayland/X11):
  CARGO_TARGET_DIR=/home/daniel/shellkit/.target \
    cargo run --release -p shellkit-web --example s3-harness
*/

use std::cell::Cell;
use std::io::Write;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dpi::PhysicalSize;
use servo::{
    ConsoleLogLevel, DeviceIntRect, EventLoopWaker, JSValue, LoadStatus, RefreshDriver,
    RenderingContext, RgbaImage, Servo, ServoBuilder, WebView, WebViewBuilder, WebViewDelegate,
};
use smithay::backend::egl::EGLContext;
use smithay::backend::renderer::gles::{GlesRenderer, GlesTexture};
use smithay::backend::renderer::{Frame, Renderer};
use smithay::backend::winit;
use smithay::utils::{Physical, Rectangle, Size, Transform};
use surfman::Error as SurfmanError;
// `::winit` (não `winit`): o nome `winit` está sombreado pelo
// `use smithay::backend::winit;` deste harness.
use ::winit::event_loop::pump_events::PumpStatus;

macro_rules! say {
    ($($arg:tt)*) => {{
        println!($($arg)*);
        let _ = std::io::stdout().flush();
    }};
}

// ---------------------------------------------------------------------------
// RefreshDriver ligado ao frame clock (winit submit loop)
// ---------------------------------------------------------------------------

/// Frame clock do harness: Servo registra callbacks via
/// `RefreshDriver::observe_next_frame`; o loop principal os dispara a cada
/// frame apresentado (tick), simulando o vsync da saída.
#[derive(Default)]
struct WinitFrameClock {
    pending: Mutex<Vec<Box<dyn Fn() + Send + 'static>>>,
    ticks: AtomicU64,
}

impl WinitFrameClock {
    /// Dispara todos os callbacks registrados desde o último tick.
    fn tick(&self) {
        let callbacks: Vec<Box<dyn Fn() + Send + 'static>> = {
            let mut pending = self.pending.lock().unwrap();
            std::mem::take(&mut *pending)
        };
        self.ticks.fetch_add(1, Ordering::Relaxed);
        for callback in callbacks {
            callback();
        }
    }
}

impl RefreshDriver for WinitFrameClock {
    fn observe_next_frame(&self, start_frame_callback: Box<dyn Fn() + Send + 'static>) {
        self.pending.lock().unwrap().push(start_frame_callback);
    }
}

// ---------------------------------------------------------------------------
// RenderingContext custom sobre EGL compartilhado (FBO + textura)
// ---------------------------------------------------------------------------

/// `RenderingContext` que renderiza num FBO+textura criados num contexto EGL
/// compartilhado com o `GlesRenderer` do Smithay. `present` é no-op (o swap
/// cabe ao loop winit); a textura é consumida pelo Smithay via
/// `GlesTexture::from_raw` — zero-copy, sem readback.
struct EglRenderingContext {
    size: Cell<PhysicalSize<u32>>,
    egl: EGLContext,
    gleam_gl: Rc<dyn gleam::gl::Gl>,
    glow_gl: Arc<glow::Context>,
    fbo: Cell<u32>,
    texture: Cell<u32>,
    depth_rb: Cell<u32>,
    refresh_driver: Option<Rc<dyn RefreshDriver>>,
}

impl EglRenderingContext {
    /// Cria um contexto EGL compartilhado com `shared` (contexto do
    /// `GlesRenderer`), carrega gleam/glow e aloca FBO+textura+depth.
    fn new(
        shared: &EGLContext,
        size: PhysicalSize<u32>,
        refresh_driver: Rc<dyn RefreshDriver>,
    ) -> Result<Self, String> {
        let display = shared.display().clone();
        let egl = EGLContext::new_shared(&display, shared)
            .map_err(|e| format!("EGLContext::new_shared: {e}"))?;
        unsafe {
            egl.make_current()
                .map_err(|e| format!("make_current: {e}"))?;
        }
        let gleam_gl = unsafe {
            gleam::gl::GlesFns::load_with(|s| {
                smithay::backend::egl::get_proc_address(s) as *const _
            })
        };
        let glow_gl = unsafe {
            glow::Context::from_loader_function(|s| {
                smithay::backend::egl::get_proc_address(s) as *const _
            })
        };
        let ctx = Self {
            size: Cell::new(size),
            egl,
            gleam_gl: gleam_gl.clone(),
            glow_gl: Arc::new(glow_gl),
            fbo: Cell::new(0),
            texture: Cell::new(0),
            depth_rb: Cell::new(0),
            refresh_driver: Some(refresh_driver),
        };
        ctx.allocate_framebuffer(size);
        Ok(ctx)
    }

    /// Aloca (ou realoca) FBO + textura de cor + renderbuffer de profundidade.
    /// Mesmo padrão do `Framebuffer` do Servo
    /// (components/shared/paint/rendering_context.rs).
    fn allocate_framebuffer(&self, size: PhysicalSize<u32>) {
        let gl = &self.gleam_gl;
        let fbos = gl.gen_framebuffers(1);
        let fbo = fbos[0];
        gl.bind_framebuffer(gleam::gl::FRAMEBUFFER, fbo);

        let texture = if self.texture.get() != 0 {
            // realocação: reutiliza o id, troca o storage
            gl.bind_texture(gleam::gl::TEXTURE_2D, self.texture.get());
            self.texture.get()
        } else {
            let texs = gl.gen_textures(1);
            let tex = texs[0];
            gl.bind_texture(gleam::gl::TEXTURE_2D, tex);
            tex
        };
        gl.tex_image_2d(
            gleam::gl::TEXTURE_2D,
            0,
            gleam::gl::RGBA as gleam::gl::GLint,
            size.width as gleam::gl::GLsizei,
            size.height as gleam::gl::GLsizei,
            0,
            gleam::gl::RGBA,
            gleam::gl::UNSIGNED_BYTE,
            None,
        );
        gl.tex_parameter_i(
            gleam::gl::TEXTURE_2D,
            gleam::gl::TEXTURE_MAG_FILTER,
            gleam::gl::NEAREST as gleam::gl::GLint,
        );
        gl.tex_parameter_i(
            gleam::gl::TEXTURE_2D,
            gleam::gl::TEXTURE_MIN_FILTER,
            gleam::gl::NEAREST as gleam::gl::GLint,
        );
        gl.framebuffer_texture_2d(
            gleam::gl::FRAMEBUFFER,
            gleam::gl::COLOR_ATTACHMENT0,
            gleam::gl::TEXTURE_2D,
            texture,
            0,
        );

        let depth_rb = if self.depth_rb.get() != 0 {
            gl.bind_renderbuffer(gleam::gl::RENDERBUFFER, self.depth_rb.get());
            self.depth_rb.get()
        } else {
            let rbs = gl.gen_renderbuffers(1);
            let rb = rbs[0];
            gl.bind_renderbuffer(gleam::gl::RENDERBUFFER, rb);
            rb
        };
        gl.renderbuffer_storage(
            gleam::gl::RENDERBUFFER,
            gleam::gl::DEPTH_COMPONENT24 as gleam::gl::GLenum,
            size.width as gleam::gl::GLsizei,
            size.height as gleam::gl::GLsizei,
        );
        gl.framebuffer_renderbuffer(
            gleam::gl::FRAMEBUFFER,
            gleam::gl::DEPTH_ATTACHMENT,
            gleam::gl::RENDERBUFFER,
            depth_rb,
        );

        gl.bind_texture(gleam::gl::TEXTURE_2D, 0);
        gl.bind_renderbuffer(gleam::gl::RENDERBUFFER, 0);
        gl.bind_framebuffer(gleam::gl::FRAMEBUFFER, 0);

        // libera o FBO antigo (textura/depth foram realocados in-place)
        let old_fbo = self.fbo.replace(fbo);
        if old_fbo != 0 && old_fbo != fbo {
            gl.delete_framebuffers(&[old_fbo]);
        }
        self.texture.set(texture);
        self.depth_rb.set(depth_rb);
    }

    /// Id da textura de cor (para importação no Smithay).
    fn texture_id(&self) -> u32 {
        self.texture.get()
    }
}

impl RenderingContext for EglRenderingContext {
    fn prepare_for_rendering(&self) {
        self.gleam_gl
            .bind_framebuffer(gleam::gl::FRAMEBUFFER, self.fbo.get());
    }

    /// Stub exigido pelo trait: retorna `None` — nenhum readback de pixels
    /// (restrição 3 da SPEC; ver gate `tools/evidence/no-readback.sh`).
    fn read_to_image(&self, _source_rectangle: DeviceIntRect) -> Option<RgbaImage> {
        None
    }

    fn size(&self) -> PhysicalSize<u32> {
        self.size.get()
    }

    fn resize(&self, size: PhysicalSize<u32>) {
        assert!(size.width > 0 && size.height > 0, "size inválida: {size:?}");
        if self.size.get() == size {
            return;
        }
        self.size.set(size);
        unsafe {
            let _ = self.egl.make_current();
        }
        self.allocate_framebuffer(size);
    }

    /// No-op: o swap de buffers cabe ao loop winit (Smithay), não ao Servo.
    fn present(&self) {}

    fn make_current(&self) -> Result<(), SurfmanError> {
        unsafe { self.egl.make_current() }.map_err(|_| SurfmanError::Failed)
    }

    fn gleam_gl_api(&self) -> Rc<dyn gleam::gl::Gl> {
        self.gleam_gl.clone()
    }

    fn glow_gl_api(&self) -> Arc<glow::Context> {
        self.glow_gl.clone()
    }

    fn refresh_driver(&self) -> Option<Rc<dyn RefreshDriver>> {
        self.refresh_driver.clone()
    }
}

// ---------------------------------------------------------------------------
// Waker do calloop (padrão S1/S2)
// ---------------------------------------------------------------------------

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
            eprintln!("[s3] FALHA: calloop dispatch: {err}");
            std::process::exit(1);
        }
        servo.spin_event_loop();
    }
}

struct HarnessDelegate {
    load_status: Cell<Option<LoadStatus>>,
    frames: AtomicU64,
    paint_requested: Cell<bool>,
}

impl WebViewDelegate for HarnessDelegate {
    fn notify_new_frame_ready(&self, webview: WebView) {
        self.frames.fetch_add(1, Ordering::Relaxed);
        // Padrão servoshell: frame pronto ⇒ embedder pinta.
        webview.paint();
        self.paint_requested.set(true);
    }

    fn notify_load_status_changed(&self, _webview: WebView, status: LoadStatus) {
        say!("[s3] load_status: {status:?}");
        self.load_status.set(Some(status));
    }

    fn notify_crashed(&self, _webview: WebView, reason: String, _backtrace: Option<String>) {
        eprintln!("[s3] notify_crashed: {reason}");
        std::process::exit(1);
    }

    fn show_console_message(&self, _webview: WebView, level: ConsoleLogLevel, message: String) {
        say!("[s3 console {level:?}] {message}");
    }
}

fn eval_js(
    webview: &WebView,
    servo: &Servo,
    event_loop: &mut calloop::EventLoop<'_, ()>,
    js: &str,
    timeout: Duration,
) -> Result<JSValue, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    webview.evaluate_javascript(js, move |result| {
        let _ = tx.send(result);
    });
    let deadline = Instant::now() + timeout;
    loop {
        pump(event_loop, servo, Duration::from_millis(20));
        match rx.try_recv() {
            Ok(Ok(value)) => return Ok(value),
            Ok(Err(err)) => return Err(format!("{err:?}")),
            Err(_) if Instant::now() > deadline => return Err("timeout".to_string()),
            Err(_) => std::thread::sleep(Duration::from_millis(1)),
        }
    }
}

fn percentile(sorted: &mut [f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let idx = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[idx]
}

/// Fase de medição: apresenta frames por `duration`, registrando os
/// instantes de submit. Retorna (jitter p50/p95/p99 em ms vs 16.667 ms,
/// submits, esperados 60 Hz, frames atrasados > 1.5 período).
fn measure_phase(
    backend: &mut winit::WinitGraphicsBackend<GlesRenderer>,
    winit_evt: &mut winit::WinitEventLoop,
    servo: &Servo,
    event_loop: &mut calloop::EventLoop<'_, ()>,
    ctx: &EglRenderingContext,
    frame_clock: &WinitFrameClock,
    delegate: &HarnessDelegate,
    smithay_tex: &mut Option<GlesTexture>,
    duration: Duration,
    label: &str,
) -> (f64, f64, f64, u64, u64, u64) {
    const PERIOD: Duration = Duration::from_nanos(16_666_667); // 60 Hz
    let size = backend.window_size();
    let damage = [Rectangle::from_size(size)];
    let start = Instant::now();
    let mut timestamps: Vec<Instant> = Vec::new();
    let mut late = 0u64;

    while start.elapsed() < duration {
        let tick_start = Instant::now();
        // dispatch_new_events retorna PumpStatus::Exit quando a janela foi
        // fechada (o callback dispara em QUALQUER evento — não usar para
        // deteção de fechamento; ledger "S3").
        if matches!(winit_evt.dispatch_new_events(|_| {}), PumpStatus::Exit(_)) {
            break;
        }
        pump(event_loop, servo, Duration::from_millis(1));

        // paint síncrono já ocorreu no callback do delegate durante o pump
        delegate.paint_requested.take();

        {
            let (renderer, mut fb) = backend.bind().map_err(|e| e.to_string()).unwrap();
            if smithay_tex.is_none() {
                // importa a textura do contexto Servo no renderer Smithay.
                // ATENÇÃO: o GlesTexture TAKES posse — ao ser droppado, o
                // Smithay DELETA a textura GL. Ela pertence ao
                // EglRenderingContext, então o wrapper vive o run todo
                // (criado na 1ª bind, nunca droppado dentro das fases).
                let tex = unsafe {
                    GlesTexture::from_raw(
                        renderer,
                        Some(gleam::gl::RGBA8),
                        false,
                        ctx.texture_id(),
                        Size::<i32, smithay::utils::Buffer>::from((
                            ctx.size().width as i32,
                            ctx.size().height as i32,
                        )),
                    )
                };
                *smithay_tex = Some(tex);
            }
            let mut frame = renderer
                .render(&mut fb, size, Transform::Normal)
                .map_err(|e| e.to_string())
                .unwrap();
            frame
                .clear(
                    [0.05, 0.05, 0.07, 1.0].into(),
                    &[Rectangle::from_size(size)],
                )
                .map_err(|e| e.to_string())
                .unwrap();
            let tex = smithay_tex.as_ref().unwrap().clone();
            let dst = Rectangle::<i32, Physical>::from_size(Size::from((size.w, size.h)));
            let src = Rectangle::<f64, smithay::utils::Buffer>::from_size(Size::from((
                ctx.size().width as f64,
                ctx.size().height as f64,
            )));
            frame
                .render_texture_from_to(
                    &tex,
                    src,
                    dst,
                    &damage,
                    &[],
                    Transform::Normal,
                    1.0,
                    None,
                    &[],
                )
                .map_err(|e| e.to_string())
                .unwrap();
            drop(frame);
            drop(fb);
        }
        backend
            .submit(Some(&damage))
            .map_err(|e| e.to_string())
            .unwrap();
        timestamps.push(Instant::now());

        // frame clock: dispara os callbacks do RefreshDriver do Servo
        frame_clock.tick();

        // pacing para ~60 Hz
        let elapsed = tick_start.elapsed();
        if elapsed < PERIOD {
            std::thread::sleep(PERIOD - elapsed);
        }
        let _ = late;
    }

    // jitter vs período
    let mut intervals: Vec<f64> = timestamps
        .windows(2)
        .map(|w| (w[1] - w[0]).as_secs_f64() * 1000.0)
        .collect();
    intervals.sort_by(|a, b| a.partial_cmp(b).unwrap());
    // atraso = intervalo > 1.5 * período
    for iv in &intervals {
        if *iv > 25.0 {
            late += 1;
        }
    }
    let p50 = percentile(&mut intervals.clone(), 0.50) - 16.667;
    let p95 = percentile(&mut intervals.clone(), 0.95) - 16.667;
    let p99 = percentile(&mut intervals.clone(), 0.99) - 16.667;
    let submits = timestamps.len() as u64;
    let expected = (duration.as_secs_f64() / 0.0166667) as u64;
    say!(
        "[s3] medição {label}: submits={submits} (esperado ~{expected}) jitter p50={p50:.2}ms p95={p95:.2}ms p99={p99:.2}ms tardios(>25ms)={late}"
    );
    (p50, p95, p99, submits, expected, late)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // provedor de criptografia antes de Servo::build (lição S1/S2)
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("erro instalando provedor de criptografia");

    // --- backend winit (Smithay) ---
    let (mut backend, mut winit_evt) =
        winit::init::<GlesRenderer>().map_err(|e| format!("winit init: {e}"))?;
    let size = backend.window_size();
    let phys = PhysicalSize {
        width: size.w as u32,
        height: size.h as u32,
    };
    say!("[s3] janela {}x{}", size.w, size.h);

    // --- frame clock + contexto EGL compartilhado ---
    let frame_clock = Rc::new(WinitFrameClock::default());
    let shared = backend.renderer().egl_context();
    let ctx = Rc::new(EglRenderingContext::new(shared, phys, frame_clock.clone())?);
    say!(
        "[s3] contexto EGL compartilhado OK; textura={}; gleam+glow carregados",
        ctx.texture_id()
    );

    // --- Servo ---
    let mut event_loop: calloop::EventLoop<'_, ()> =
        calloop::EventLoop::try_new().expect("calloop try_new falhou");
    let signal = event_loop.get_signal();
    let servo = ServoBuilder::default()
        .event_loop_waker(Box::new(CalloopWaker(signal.clone())))
        .build();
    servo.setup_logging();

    // página com animação CSS contínua (prova de frame clock)
    let page = r#"<!doctype html><html><head><style>
@keyframes spin { from { transform: rotate(0deg); } to { transform: rotate(360deg); } }
#box { width: 200px; height: 200px; background: #d24; animation: spin 2s linear infinite; }
</style></head><body><div id="box"></div>
<script>
window.__sample = function() {
  return getComputedStyle(document.getElementById('box')).transform;
};
</script></body></html>"#;
    let url = format!("data:text/html,{}", urlencoding(page));

    let delegate = Rc::new(HarnessDelegate {
        load_status: Cell::new(None),
        frames: AtomicU64::new(0),
        paint_requested: Cell::new(false),
    });
    let webview = WebViewBuilder::new(&servo, ctx.clone() as Rc<dyn RenderingContext>)
        .delegate(delegate.clone())
        .url(url::Url::parse(&url).map_err(|e| format!("url: {e}"))?)
        .build();

    // --- espera load ---
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        pump(&mut event_loop, &servo, Duration::from_millis(20));
        if matches!(delegate.load_status.get(), Some(LoadStatus::Complete)) {
            break;
        }
        if Instant::now() > deadline {
            eprintln!("[s3] FALHA: timeout no load");
            std::process::exit(1);
        }
    }
    say!("[s3] load Complete");

    // --- prova de frame clock: animação CSS anda? ---
    let t0 = eval_js(
        &webview,
        &servo,
        &mut event_loop,
        "window.__sample()",
        Duration::from_secs(10),
    )
    .map_err(|e| format!("sample t0: {e}"))?;
    // deixa a animação rodar (loop de tick + pump) por 1.5 s
    let anim_deadline = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < anim_deadline {
        if matches!(winit_evt.dispatch_new_events(|_| {}), PumpStatus::Exit(_)) {
            break;
        }
        pump(&mut event_loop, &servo, Duration::from_millis(5));
        frame_clock.tick();
    }
    let t1 = eval_js(
        &webview,
        &servo,
        &mut event_loop,
        "window.__sample()",
        Duration::from_secs(10),
    )
    .map_err(|e| format!("sample t1: {e}"))?;
    let s0 = match t0 {
        JSValue::String(s) => s,
        other => format!("{other:?}"),
    };
    let s1 = match t1 {
        JSValue::String(s) => s,
        other => format!("{other:?}"),
    };
    let animating = !s0.is_empty() && s0 != s1;
    say!(
        "[s3] animação CSS: t0='{s0}' t1='{s1}' => {}",
        if animating {
            "ANIMANDO (frame clock OK)"
        } else {
            "CONGELADA (frame clock FALHOU)"
        }
    );

    // wrapper da textura no Smithay: vive o run todo (ver measure_phase)
    let mut smithay_tex: Option<GlesTexture> = None;

    // --- medição sem carga (animação pausada) ---
    let _ = eval_js(
        &webview,
        &servo,
        &mut event_loop,
        "document.getElementById('box').style.animation='none'; 'ok'",
        Duration::from_secs(10),
    );
    let (p50a, p95a, p99a, suba, expa, latea) = measure_phase(
        &mut backend,
        &mut winit_evt,
        &servo,
        &mut event_loop,
        &ctx,
        &frame_clock,
        &delegate,
        &mut smithay_tex,
        Duration::from_secs(60),
        "sem carga (estático)",
    );

    // --- medição com carga (animação contínua) ---
    let _ = eval_js(
        &webview,
        &servo,
        &mut event_loop,
        "document.getElementById('box').style.animation='spin 2s linear infinite'; 'ok'",
        Duration::from_secs(10),
    );
    let (p50b, p95b, p99b, subb, expb, lateb) = measure_phase(
        &mut backend,
        &mut winit_evt,
        &servo,
        &mut event_loop,
        &ctx,
        &frame_clock,
        &delegate,
        &mut smithay_tex,
        Duration::from_secs(60),
        "com carga (animação CSS)",
    );

    say!(
        "[s3] RESUMO: animando={} frames_delegate={} ticks_clock={}",
        animating,
        delegate.frames.load(Ordering::Relaxed),
        frame_clock.ticks.load(Ordering::Relaxed)
    );
    say!(
        "[s3] JSON: {{\"animating\":{},\"static\":{{\"p50\":{p50a:.3},\"p95\":{p95a:.3},\"p99\":{p99a:.3},\"submits\":{suba},\"expected\":{expa},\"late\":{latea}}},\"load\":{{\"p50\":{p50b:.3},\"p95\":{p95b:.3},\"p99\":{p99b:.3},\"submits\":{subb},\"expected\":{expb},\"late\":{lateb}}}}}",
        animating
    );
    println!("S3 harness OK");
    Ok(())
}

/// percent-encoding mínimo para data: URL
fn urlencoding(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
