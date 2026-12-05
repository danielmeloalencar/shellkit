/*!
S3 harness de topologia (dados do ADR-0003).

Pergunta: 1 WebView por saída (T1) vs 1 WebView único cobrindo as saídas (T2)?

Limitação de plataforma (medida, não suposta): winit 0.31.0-beta.4 NÃO suporta
múltiplos event loops por thread ("constructing multiple event loops is not
supported", winit/src/event_loop.rs:48) — duas janelas winit no mesmo processo
são impossíveis com o backend do Smithay. Este harness usa um PROXY fiel do
custo que importa (Servo/WebRender): UMA janela 1280x800 dividida em duas
"saídas" de resoluções diferentes — A=800x800 (esq.) e B=480x800 (dir.):

- T1: dois WebViews (dois `EglRenderingContext`, duas texturas), um por
  "saída"; cada quad desenhado na sua região.
- T2: um único WebView cobrindo 1280x800 (uma textura, um quad).

Ambos com a mesma página (animação CSS), mesmo frame clock, mesma janela,
mesma medição (30 s por modo): jitter do loop de apresentação vs 60 Hz + RSS.

Uso:
  cargo run --release -p shellkit-web --example s3-topology -- t1
  cargo run --release -p shellkit-web --example s3-topology -- t2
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

/// Regiões das "saídas" na janela 1280x800 (resoluções diferentes).
const OUT_A: (i32, i32, i32, i32) = (0, 0, 800, 800); // x, y, w, h
const OUT_B: (i32, i32, i32, i32) = (800, 0, 480, 800);

// ---------------------------------------------------------------------------
// Frame clock + RenderingContext (mesma base do s3-harness)
// ---------------------------------------------------------------------------

#[derive(Default)]
struct WinitFrameClock {
    pending: Mutex<Vec<Box<dyn Fn() + Send + 'static>>>,
    ticks: AtomicU64,
}

impl WinitFrameClock {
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

    fn allocate_framebuffer(&self, size: PhysicalSize<u32>) {
        let gl = &self.gleam_gl;
        let fbos = gl.gen_framebuffers(1);
        let fbo = fbos[0];
        gl.bind_framebuffer(gleam::gl::FRAMEBUFFER, fbo);

        let texture = if self.texture.get() != 0 {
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

        let old_fbo = self.fbo.replace(fbo);
        if old_fbo != 0 && old_fbo != fbo {
            gl.delete_framebuffers(&[old_fbo]);
        }
        self.texture.set(texture);
        self.depth_rb.set(depth_rb);
    }

    fn texture_id(&self) -> u32 {
        self.texture.get()
    }
}

impl RenderingContext for EglRenderingContext {
    fn prepare_for_rendering(&self) {
        self.gleam_gl
            .bind_framebuffer(gleam::gl::FRAMEBUFFER, self.fbo.get());
    }

    /// Stub exigido pelo trait: retorna `None` — nenhum readback (restrição 3).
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

fn pump(event_loop: &mut calloop::EventLoop<'_, ()>, servo: &Servo, timeout: Duration) {
    let deadline = Instant::now() + timeout;
    loop {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        if let Err(err) = event_loop.dispatch(deadline - now, &mut ()) {
            eprintln!("[s3-top] FALHA: calloop dispatch: {err}");
            std::process::exit(1);
        }
        servo.spin_event_loop();
    }
}

struct HarnessDelegate {
    load_status: Cell<Option<LoadStatus>>,
    frames: AtomicU64,
}

impl WebViewDelegate for HarnessDelegate {
    fn notify_new_frame_ready(&self, webview: WebView) {
        self.frames.fetch_add(1, Ordering::Relaxed);
        webview.paint();
    }

    fn notify_load_status_changed(&self, _webview: WebView, status: LoadStatus) {
        say!("[s3-top] load_status: {status:?}");
        self.load_status.set(Some(status));
    }

    fn notify_crashed(&self, _webview: WebView, reason: String, _backtrace: Option<String>) {
        eprintln!("[s3-top] notify_crashed: {reason}");
        std::process::exit(1);
    }

    fn show_console_message(&self, _webview: WebView, level: ConsoleLogLevel, message: String) {
        say!("[s3-top console {level:?}] {message}");
    }
}

fn rss_kb() -> u64 {
    for line in std::fs::read_to_string("/proc/self/status")
        .unwrap_or_default()
        .lines()
    {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            return rest
                .trim()
                .trim_end_matches(" kB")
                .trim()
                .parse()
                .unwrap_or(0);
        }
    }
    0
}

fn percentile(sorted: &mut [f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let idx = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[idx]
}

const PAGE: &str = r#"<!doctype html><html><head><style>
@keyframes spin { from { transform: rotate(0deg); } to { transform: rotate(360deg); } }
#box { width: 120px; height: 120px; background: #d24; animation: spin 2s linear infinite; }
</style></head><body><div id="box"></div></body></html>"#;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "t1".to_string());
    let t1 = mode == "t1";
    say!(
        "[s3-top] modo: {} (proxy: janela 1280x800, saídas A=800x800 B=480x800)",
        mode
    );

    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("erro instalando provedor de criptografia");

    let (mut backend, mut winit_evt) =
        winit::init::<GlesRenderer>().map_err(|e| format!("winit init: {e}"))?;
    let win = backend.window_size();
    say!("[s3-top] janela {}x{}", win.w, win.h);

    let frame_clock = Rc::new(WinitFrameClock::default());
    let shared = backend.renderer().egl_context();

    // contextos: T1 = dois (A=800x800 e B=480x800); T2 = um só cobrindo a
    // janela toda (1280x800) — a "saída única virtual".
    let (ctx_a, ctx_b): (Rc<EglRenderingContext>, Option<Rc<EglRenderingContext>>) = if t1 {
        (
            Rc::new(EglRenderingContext::new(
                shared,
                PhysicalSize {
                    width: OUT_A.2 as u32,
                    height: OUT_A.3 as u32,
                },
                frame_clock.clone(),
            )?),
            Some(Rc::new(EglRenderingContext::new(
                shared,
                PhysicalSize {
                    width: OUT_B.2 as u32,
                    height: OUT_B.3 as u32,
                },
                frame_clock.clone(),
            )?)),
        )
    } else {
        (
            Rc::new(EglRenderingContext::new(
                shared,
                PhysicalSize {
                    width: win.w as u32,
                    height: win.h as u32,
                },
                frame_clock.clone(),
            )?),
            None,
        )
    };

    let mut event_loop: calloop::EventLoop<'_, ()> =
        calloop::EventLoop::try_new().expect("calloop try_new falhou");
    let signal = event_loop.get_signal();
    let servo = ServoBuilder::default()
        .event_loop_waker(Box::new(CalloopWaker(signal.clone())))
        .build();
    servo.setup_logging();

    let delegate = Rc::new(HarnessDelegate {
        load_status: Cell::new(None),
        frames: AtomicU64::new(0),
    });

    let url = format!("data:text/html,{}", urlencoding(PAGE));
    let url = url::Url::parse(&url)?;

    // WebViews: T1 = um por saída (dois WebViews); T2 = um só cobrindo tudo.
    let webview_a = WebViewBuilder::new(&servo, ctx_a.clone() as Rc<dyn RenderingContext>)
        .delegate(delegate.clone())
        .url(url.clone())
        .build();
    let webview_b: Option<WebView> = if let Some(cb) = ctx_b.clone() {
        Some(
            WebViewBuilder::new(&servo, cb as Rc<dyn RenderingContext>)
                .delegate(delegate.clone())
                .url(url.clone())
                .build(),
        )
    } else {
        None
    };

    // espera load (qualquer webview)
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        pump(&mut event_loop, &servo, Duration::from_millis(20));
        if matches!(delegate.load_status.get(), Some(LoadStatus::Complete)) {
            break;
        }
        if Instant::now() > deadline {
            eprintln!("[s3-top] FALHA: timeout no load");
            std::process::exit(1);
        }
    }
    say!("[s3-top] load Complete");
    let _ = &webview_a;
    let _ = &webview_b;

    // --- medição 30 s ---
    const PERIOD: Duration = Duration::from_nanos(16_666_667);
    let duration = Duration::from_secs(30);
    let rss0 = rss_kb();
    let start = Instant::now();
    let mut timestamps: Vec<Instant> = Vec::new();
    let mut tex_a: Option<GlesTexture> = None;
    let mut tex_b: Option<GlesTexture> = None;
    let mut late = 0u64;

    while start.elapsed() < duration {
        let tick_start = Instant::now();
        if matches!(winit_evt.dispatch_new_events(|_| {}), PumpStatus::Exit(_)) {
            break;
        }
        pump(&mut event_loop, &servo, Duration::from_millis(1));

        {
            let (renderer, mut fb) = backend.bind().map_err(|e| e.to_string()).unwrap();
            // importa texturas (wrapper vive o run todo — posse do Smithay)
            if tex_a.is_none() {
                tex_a = Some(unsafe {
                    GlesTexture::from_raw(
                        renderer,
                        Some(gleam::gl::RGBA8),
                        false,
                        ctx_a.texture_id(),
                        Size::<i32, smithay::utils::Buffer>::from((
                            ctx_a.size().width as i32,
                            ctx_a.size().height as i32,
                        )),
                    )
                });
            }
            if t1 {
                if tex_b.is_none() {
                    let cb = ctx_b.as_ref().expect("ctx_b");
                    tex_b = Some(unsafe {
                        GlesTexture::from_raw(
                            renderer,
                            Some(gleam::gl::RGBA8),
                            false,
                            cb.texture_id(),
                            Size::<i32, smithay::utils::Buffer>::from((
                                cb.size().width as i32,
                                cb.size().height as i32,
                            )),
                        )
                    });
                }
            }
            let mut frame = renderer
                .render(&mut fb, win, Transform::Normal)
                .map_err(|e| e.to_string())
                .unwrap();
            frame
                .clear([0.05, 0.05, 0.07, 1.0].into(), &[Rectangle::from_size(win)])
                .map_err(|e| e.to_string())
                .unwrap();
            // T1: quad A + quad B. T2: quad único cobrindo a janela.
            let (ax, ay, aw, ah) = if t1 { OUT_A } else { (0, 0, win.w, win.h) };
            let dst_a = Rectangle::<i32, Physical>::from_loc_and_size((ax, ay), (aw, ah));
            let src_a = Rectangle::<f64, smithay::utils::Buffer>::from_size(Size::from((
                aw as f64, ah as f64,
            )));
            frame
                .render_texture_from_to(
                    tex_a.as_ref().unwrap(),
                    src_a,
                    dst_a,
                    &[dst_a],
                    &[],
                    Transform::Normal,
                    1.0,
                    None,
                    &[],
                )
                .map_err(|e| e.to_string())
                .unwrap();
            if t1 {
                let (bx, by, bw, bh) = OUT_B;
                let dst_b = Rectangle::<i32, Physical>::from_loc_and_size((bx, by), (bw, bh));
                let src_b = Rectangle::<f64, smithay::utils::Buffer>::from_size(Size::from((
                    bw as f64, bh as f64,
                )));
                frame
                    .render_texture_from_to(
                        tex_b.as_ref().unwrap(),
                        src_b,
                        dst_b,
                        &[dst_b],
                        &[],
                        Transform::Normal,
                        1.0,
                        None,
                        &[],
                    )
                    .map_err(|e| e.to_string())
                    .unwrap();
            }
            drop(frame);
            drop(fb);
        }
        let damage = [Rectangle::from_size(win)];
        backend
            .submit(Some(&damage))
            .map_err(|e| e.to_string())
            .unwrap();
        timestamps.push(Instant::now());

        frame_clock.tick();

        let elapsed = tick_start.elapsed();
        if elapsed < PERIOD {
            std::thread::sleep(PERIOD - elapsed);
        }
    }

    let rss1 = rss_kb();
    let mut intervals: Vec<f64> = timestamps
        .windows(2)
        .map(|w| (w[1] - w[0]).as_secs_f64() * 1000.0)
        .collect();
    intervals.sort_by(|a, b| a.partial_cmp(b).unwrap());
    for iv in &intervals {
        if *iv > 25.0 {
            late += 1;
        }
    }
    let p50 = percentile(&mut intervals.clone(), 0.50) - 16.667;
    let p95 = percentile(&mut intervals.clone(), 0.95) - 16.667;
    let p99 = percentile(&mut intervals.clone(), 0.99) - 16.667;
    let submits = timestamps.len();
    say!(
        "[s3-top] {} (30s): submits={submits} jitter p50={p50:.2} p95={p95:.2} p99={p99:.2} ms; tardios={late}; RSS {rss0}→{rss1} kB (Δ{} kB); frames_delegate={}",
        mode,
        rss1 as i64 - rss0 as i64,
        delegate.frames.load(Ordering::Relaxed)
    );
    println!(
        "S3_TOPO_JSON {{\"mode\":\"{mode}\",\"submits\":{submits},\"p50\":{p50:.3},\"p95\":{p95:.3},\"p99\":{p99:.3},\"late\":{late},\"rss0_kb\":{rss0},\"rss1_kb\":{rss1},\"frames\":{}}}",
        delegate.frames.load(Ordering::Relaxed)
    );
    println!("S3 topology OK");
    Ok(())
}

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
