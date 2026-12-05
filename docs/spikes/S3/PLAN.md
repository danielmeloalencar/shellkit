# S3 — plano

Status: EM ANDAMENTO (2026-12-05)

## Objetivo

Provar a rota zero-copy do SPEC 4.4/4.6 no modo aninhado (winit): Servo/WebRender desenha em textura GL num contexto EGL compartilhado com o renderer do Smithay; Smithay desenha essa textura como quad na janela winit. Ligar `RefreshDriver` ao frame clock da saída e medir animação CSS + jitter/frames perdidos. Comparar topologias (1 WebView/saída vs 1 WebView cobrindo 2 saídas de resoluções diferentes). Executar gate de readback em runtime e soak de memória (M2).

## Rotas

1. **Rota A (alvo): zero-copy textura compartilhada**
   - Smithay/winit cria `WinitGraphicsBackend<GlesRenderer>` (dono do `EGLDisplay`/contexto principal).
   - Criar contexto EGL compartilhado com o contexto do renderer via `EGLContext::new_shared(renderer.egl_context().display(), renderer.egl_context())`.
   - Construir `gleam::gl::Gl` com `GlesFns::load_with(|s| get_proc_address(s))` (GLES, mesmo perfil do Smithay winit). Construir `glow::Context` com `Context::from_loader_function(|s| get_proc_address(s))`, com o contexto compartilhado current.
   - Implementar `shellkit_web::SharedGlRenderingContext` (implementa `servo::RenderingContext`) usando FBO+textura GL própria (padrão `OffscreenRenderingContext`/`Framebuffer` do Servo). `prepare_for_rendering` bind FBO; `present` = no-op (Servo já desenhou no FBO); expõe `gleam_gl_api`/`glow_gl_api`/`make_current`/`resize`.
   - Importar a textura GL no Smithay via `GlesTexture::from_raw(renderer, None, false, tex_id, size)` (unsafe; textura válida no contexto compartilhado). Renderizar com `GlesFrame::render_texture_from_to` + `WinitGraphicsBackend::submit`.
   - **Critério de zero-copy:** nenhuma chamada de `read_to_image/read_framebuffer_to_image/glReadPixels/ExportMem/take_screenshot` no caminho de apresentação (gate estático+runtime).

2. **Plano B (só se A falhar): exportação dmabuf via surfman**
   - Avaliar `surfman 0.14.0` para exportar dmabuf; consultar fonte vendorizada. Somente se A não funcionar.
   - Se nenhuma rota zero-copy: PARAR, ADR com plano B e pedir decisão humana (não rebaixar para hole-punch/readback).

## Frame clock / RefreshDriver

- Implementar `SmithayRefreshDriver` (`RefreshDriver::observe_next_frame` guarda callbacks; `take_callbacks()` drena). Registrar no contexto de render (`refresh_driver()` Some).
- Loop: `dispatch_new_events` (winit) coleta `WinitEvent::Redraw`/input; no frame: disparar callbacks do refresh driver → `servo.spin_event_loop()` → `webview.paint()` → `render_texture_from_to` do quad → `backend.submit(None)` → medir jitter contra deadline de 16.666ms/refresh da saída.
- Confirmação: animação CSS (`@keyframes`) avança (frames diferentes) — fecha falha do S1.

## Topologia (ADR-0003 dados)

- Medir com 2 "saídas" de resoluções diferentes (duas janelas winit / dois viewports) duas opções:
  - (T1) 1 WebView por saída (duas WebViews, dois contextos/frames).
  - (T2) 1 WebView único cobrindo espaço virtual e recorte por saída.
- Métricas: frame time e jitter p50/p95/p99, frames perdidos em 60s, com e sem carga. Comparar memória (RSS) aproximada.
- Primeiro protótipo usa 1 saída; comparação T1/T2 em harness dedicado.

## Medições / evidência

- `docs/evidence/S3/`: logs de build/run, jitter csv/json, frames perdidos, saída do `no-readback.sh` em runtime, RSS/fds.
- Jitter: registrar `now - next_deadline` por frame por 60s (sem carga e com carga de animação/JS).
- Soak M2: 60 min em RELEASE medindo RSS+fds (`/proc/self/status` VmRSS + contagem de fds `/proc/self/fd`) a cada 10s; tendência monotônica = falha. Se long-poll crescer, usar patch local ou manter push-only (não mistura com trilha JS/store).

## Critérios de parada

- Se contexto compartilhado/GLES não funcionar (artefatos/sync) após tentativa instrumentada: registrar PARCIAL com evidência e avaliar plano B.
- Se nenhuma rota zero-copy: PARAR + ADR + decisão humana.
- Orçamento: 1 spike (R10). Sem patch upstream.

## Comandos previstos

- `cargo vendor --locked vendor` (já executado)
- `cargo test -p shellkit-web`
- `cargo run -p shellkit-web --example s3-harness --features dev-screenshot` (debug)
- `cargo run --release -p shellkit-web --example s3-harness`
- `bash tools/evidence/no-readback.sh`
