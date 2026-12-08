//! Apresentação zero-copy (padrão S3, extraído do harness para o produto no P1).
//!
//! - [`WinitFrameClock`]: `RefreshDriver` do Servo dirigido pelo loop winit
//!   (destrava animação CSS e a geração de display lists — lição S6: sem tick
//!   dentro da espera do paint, o frame não é gerado).
//! - [`EglRenderingContext`]: `RenderingContext` do Servo sobre um contexto
//!   EGL compartilhado com o `GlesRenderer` do Smithay; o WebRender pinta em
//!   FBO cuja cor é uma textura GL (rota A, ADR-0001).
//!
//! Restrição 3 (SPEC 2): `read_to_image` só lê pixels sob a feature
//! `dev-screenshot`; fora dela o corpo é `None`. A sonda de runtime do gate
//! `tools/evidence/no-readback.sh` (wrapper de `glReadPixels` nos loaders
//! gleam/glow) vive aqui sob `cfg(not(feature = "dev-screenshot"))`.

use std::cell::Cell;
use std::rc::Rc;
#[cfg(not(feature = "dev-screenshot"))]
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::Arc;

use dpi::PhysicalSize;
use servo::{RefreshDriver, RenderingContext, RgbaImage};
use smithay::backend::egl::EGLContext;
use surfman::Error as SurfmanError;

/// Frame clock da saída aninhada: o loop mestre chama [`WinitFrameClock::tick`]
/// a cada frame; os callbacks registrados pelo Servo rodam antes do paint.
#[derive(Default)]
pub struct WinitFrameClock {
    pending: std::sync::Mutex<Vec<Box<dyn Fn() + Send + 'static>>>,
    ticks: std::sync::atomic::AtomicU64,
}

impl WinitFrameClock {
    pub fn tick(&self) {
        let callbacks: Vec<Box<dyn Fn() + Send + 'static>> = {
            let mut pending = self.pending.lock().unwrap();
            std::mem::take(&mut *pending)
        };
        self.ticks
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        for callback in callbacks {
            callback();
        }
    }

    pub fn ticks(&self) -> u64 {
        self.ticks.load(std::sync::atomic::Ordering::Relaxed)
    }
}

impl RefreshDriver for WinitFrameClock {
    fn observe_next_frame(&self, start_frame_callback: Box<dyn Fn() + Send + 'static>) {
        self.pending.lock().unwrap().push(start_frame_callback);
    }
}

// ---------------------------------------------------------------------------
// Sonda do gate de runtime da restrição 3. Só existe no binário sem
// dev-screenshot: nas capturas de evidência a leitura é permitida e não deve
// ser contada como violação do caminho de apresentação.
// ---------------------------------------------------------------------------

#[cfg(not(feature = "dev-screenshot"))]
static TRACED_READ_PIXELS_REAL: AtomicPtr<()> = AtomicPtr::new(std::ptr::null_mut());

#[cfg(not(feature = "dev-screenshot"))]
extern "system" fn traced_gl_read_pixels(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    format: u32,
    type_: u32,
    pixels: *mut std::ffi::c_void,
) {
    eprintln!("[no-readback-trace] glReadPixels chamado");
    let real = TRACED_READ_PIXELS_REAL.load(Ordering::Relaxed);
    if real.is_null() {
        return;
    }
    let real: unsafe extern "system" fn(i32, i32, i32, i32, u32, u32, *mut std::ffi::c_void) =
        unsafe { std::mem::transmute(real) };
    unsafe { real(x, y, width, height, format, type_, pixels) }
}

#[cfg(not(feature = "dev-screenshot"))]
fn trace_gl_loader(symbol: &str) -> *const std::ffi::c_void {
    let real = unsafe { smithay::backend::egl::get_proc_address(symbol) };
    // Substituição ativa apenas no binário sem dev-screenshot.
    if symbol == "glReadPixels" {
        TRACED_READ_PIXELS_REAL.store(real as *mut (), Ordering::Relaxed);
        return traced_gl_read_pixels as *const std::ffi::c_void;
    }
    real
}

/// `RenderingContext` do Servo sobre EGL compartilhado (rota A). A textura de
/// cor do FBO é lida pelo Smithay via `GlesTexture::from_raw` — zero-copy,
/// sem readback no caminho de apresentação.
pub struct EglRenderingContext {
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
    pub fn new(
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
        #[cfg(not(feature = "dev-screenshot"))]
        let gleam_gl = unsafe { gleam::gl::GlesFns::load_with(trace_gl_loader) };
        #[cfg(feature = "dev-screenshot")]
        let gleam_gl = unsafe {
            gleam::gl::GlesFns::load_with(|s| {
                smithay::backend::egl::get_proc_address(s) as *const _
            })
        };
        #[cfg(not(feature = "dev-screenshot"))]
        let glow_gl = unsafe { glow::Context::from_loader_function(trace_gl_loader) };
        #[cfg(feature = "dev-screenshot")]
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

    pub fn texture_id(&self) -> u32 {
        self.texture.get()
    }
}

impl RenderingContext for EglRenderingContext {
    fn prepare_for_rendering(&self) {
        self.gleam_gl
            .bind_framebuffer(gleam::gl::FRAMEBUFFER, self.fbo.get());
    }

    /// Readback SÓ sob `dev-screenshot` (restrição 3: verificação de
    /// desenvolvimento; nunca no caminho de apresentação). Espelha
    /// `Framebuffer::read_framebuffer_to_image` do Servo
    /// (components/shared/paint/rendering_context.rs:719-760).
    #[cfg(feature = "dev-screenshot")]
    fn read_to_image(&self, source_rectangle: servo::DeviceIntRect) -> Option<RgbaImage> {
        unsafe {
            let _ = self.egl.make_current();
        }
        let gl = &self.gleam_gl;
        gl.bind_framebuffer(gleam::gl::FRAMEBUFFER, self.fbo.get());
        gl.bind_vertex_array(0);
        let mut pixels = gl.read_pixels(
            source_rectangle.min.x,
            source_rectangle.min.y,
            source_rectangle.width(),
            source_rectangle.height(),
            gleam::gl::RGBA,
            gleam::gl::UNSIGNED_BYTE,
        );
        // flip vertical (a textura está de cabeça para baixo)
        let source_rectangle = source_rectangle.to_usize();
        let stride = source_rectangle.width() * 4;
        let height = source_rectangle.height();
        for y in 0..height / 2 {
            let (top, bottom) = pixels.split_at_mut((height - y - 1) * stride);
            top[y * stride..(y + 1) * stride].swap_with_slice(&mut bottom[..stride]);
        }
        RgbaImage::from_raw(
            source_rectangle.width() as u32,
            source_rectangle.height() as u32,
            pixels,
        )
    }

    /// Sem readback de pixels fora do modo dev (restrição 3).
    #[cfg(not(feature = "dev-screenshot"))]
    fn read_to_image(&self, _source_rectangle: servo::DeviceIntRect) -> Option<RgbaImage> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;

    #[test]
    fn frame_clock_entrega_callbacks_registrados_no_tick() {
        let clock = WinitFrameClock::default();
        let hits = Arc::new(AtomicU64::new(0));
        for _ in 0..3 {
            let hits = hits.clone();
            clock.observe_next_frame(Box::new(move || {
                hits.fetch_add(1, Ordering::SeqCst);
            }));
        }
        assert_eq!(clock.ticks(), 0);
        assert_eq!(hits.load(Ordering::SeqCst), 0);
        clock.tick();
        assert_eq!(clock.ticks(), 1);
        assert_eq!(hits.load(Ordering::SeqCst), 3);
        // Callbacks são consumidos: um segundo tick sem registro não repete.
        clock.tick();
        assert_eq!(clock.ticks(), 2);
        assert_eq!(hits.load(Ordering::SeqCst), 3);
    }
}
