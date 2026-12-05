# Issue upstream da rota A (SPEC 5.1) — rascunho registrado

Criada em 2026-12-05 via `gh issue create` após ADR-0001 ACEITO (gate G1).
URL: https://github.com/servo/servo/issues/50537

## ⚠️ RETIRADA (2026-12-05, ADR-0010)

Por decisão humana registrada no `docs/adr/0010-patches-locais-sem-upstream.md`,
issue/PR/qualquer contato upstream em servo/servo ou smithay é **proibido**.
Esta issue foi **retirada** (fechada + corpo substituído por "Withdrawn by
the author. No upstream contribution is planned; work continues locally.");
nenhum comentário próprio foi feito (não há a apagar). Evidência da retirada:
`docs/evidence/S4a/issue-withdrawn.txt`. O arquivo abaixo é mantido apenas
como registro histórico do que foi publicado; **não é mais plano de trabalho**
— a rota A segue com patch local em `third_party/servo` + série em
`patches/servo/`.

---

Title: Expose embedder-provided external images to the WebView (e.g. Wayland client surfaces as scene textures)

Body:

## Use case

I am building a Linux desktop shell ("shellkit") that embeds Servo as the
single UI policy layer: the web scene *is* the desktop, and Wayland client
windows are composited as textures inside that scene — no hole-punching, no
pixel readback (zero-copy via dmabuf/EGL import on the compositor side).

Today the Servo embedding API (`components/servo`) does not expose the
external-image machinery, so an embedder cannot push its own GL textures
into the web render pipeline. The only ways to get pixels into the scene are
WebGL, media, or WebGPU — all owned by Servo internals.

## What exists today (servo @ b58f3fe6)

- `WebRenderExternalImageApi` (`components/shared/paint/lib.rs:553`) has
  exactly three implementors: WebGL
  (`components/paint/webrender_external_images.rs:82`), media
  (`components/media/media-thread/lib.rs:214`), WebGPU
  (`components/webgpu/canvas_context.rs:323`).
- Handlers are registered through a closed enum
  `WebRenderImageHandlerType { WebGl, Media, WebGpu }`
  (`components/shared/paint/lib.rs:560`) via
  `WebRenderExternalImageHandlers::set_handler` (`lib.rs:626`), wired in
  `Painter::new` (`components/paint/painter.rs:155-190`, passed to WebRender
  at `:270`).
- `PaintAPI::add_image` (`lib.rs:392`) and
  `SerializableImageData::External(ExternalImageData)` (`lib.rs:755/761`)
  already carry external image data.
- Direct precedent: `WebGLExternalImages::lock_swap_chain`
  (`webrender_external_images.rs:42-56`) imports a surfman `SurfaceTexture`
  via `RenderingContext::create_texture`
  (`components/shared/paint/rendering_context.rs:68`) and returns
  `ExternalImageSource::NativeTexture`.
- But the embedder facade (`components/servo/lib.rs:82`) re-exports only the
  render contexts: there is no path for an embedder to register a handler or
  call `add_image`.

## Proposal

1. **Embedder handler** (`components/shared/paint` + `components/paint`):
   add a `WebRenderImageHandlerType::Embedder` variant and a generic handler
   implementing `WebRenderExternalImageApi` by delegating `lock`/`unlock` to
   a boxed callback supplied by the embedder. The callback returns a GL
   texture id created in the context shared with WebRender — the same
   pattern `lock_swap_chain` already uses.
2. **Embedder API** (`components/servo`): let `ServoBuilder`/`WebView`
   register that handler and expose typed `add_image`/`delete_image` that
   forward to `PaintAPI`.
3. **Minimal DOM hook — reuse the canvas path**: instead of a new element,
   let the embedder bind an external image id to an existing `<canvas>`
   (e.g. via a script/constellation message), so the canvas's
   `rendering_context` holds an `image_key` backed by the embedder image
   (cf. `htmlcanvaselement.rs:208-222` → `layout/dom.rs:650` →
   `layout/replaced.rs:614-624` → `layout/display_list/mod.rs:933/959` →
   `DisplayListBuilder::push_image`). Estimated total patch: ~200-400 lines
   of Rust, no changes to `style`, and only the minimal binding in
   `script`/`layout`.

## Questions

1. On the WebGL path, how does a canvas display-list item reach an
   `ExternalImageId`? Is the canvas-reuse binding above the minimal change
   to get the same for an embedder image?
2. Is there appetite for an `Embedder` handler variant, or is a different
   shape preferred (e.g. reusing the WebGL handler with externally sourced
   swap chains)?
3. What texture-ownership/lifetime contract should the embedder callback
   respect (e.g. release only after WebRender's last use)?

I am happy to send a small PR implementing (1)+(2)+(3) if the direction is
acceptable.