# S4b/G3 — plano do demo ponta-a-ponta (marco M3)

Data: 2026-12-06 (UTC) · spike separado (R4/R10) · orçamento R10: 150 chamadas / 4 h.

## Objetivo

Provar, com cliente Wayland **real** (foot) e evidência bruta, o caminho:

```
foot (xdg_toplevel) → wl_buffer dmabuf → Smithay ImportDma → GlesTexture
  → GL texture id no contexto EGL compartilhado → EmbedderExternalImageProvider::lock
  → <canvas data-shellkit-external-image> → WebRender desenha na cena → FBO
  → Smithay apresenta o quad → vblank
```

Sem hole-punch (restrição 1) e sem readback (restrição 3). A janela do cliente é
uma textura dentro do display list, com `border-radius`/`opacity`/`transform`/
`z-index` do CSS aplicados pelo WebRender.

## Decisões de desenho (antes do código)

1. **Base:** `crates/shellkit-web/examples/s3-harness.rs` (contexto EGL compartilhado
   + WebRender em FBO + apresentação por quad) fundido com
   `referecias/smithay/examples/minimal.rs` (compositor aninhado: globals, seat,
   xdg_shell,anel de loop, frame callbacks). Novo example: `g3-harness.rs`.
   Nenhum fork profundo: nenhuma linha nova em `third_party/servo` ou
   `third_party/smithay`; orçamento ADR-0012 permanece 395/600 no Servo, 0 no
   Smithay (sem `third_party/smithay`). O código novo é do shellkit (`crates/`),
   fora do limite de patch set.
2. **Features do Smithay:** adicionar `wayland_frontend` + `desktop` à dependência
   de `shellkit-web` (já tem `backend_winit`, `backend_egl`, `renderer_gl`,
   `use_system_lib`). `wayland_server`/`wayland_protocols` vêm de
   `smithay::reexports` — sem novas deps de crate além das já no lock do Smithay.
3. **Socket:** `shellkit-g3-0` em `$XDG_RUNTIME_DIR`; `foot` lançado com
   `WAYLAND_DISPLAY=shellkit-g3-0`. O `listener.accept()` é feito no mesmo loop do
   winit/calloop (padrão minimal.rs:239-247).
4. **Import:** no `commit` da surface, `on_commit_buffer_handler` atualiza o estado;
   no laço de render (com `&mut renderer`), obter `RendererSurfaceState::buffer()`:
   - se `get_dmabuf(buffer)` Ok → `ImportDma::import_dmabuf` → `GlesTexture`;
   - senão, se `buffer_type` for SHM → `ImportShm::import_shm_buffer` (registrado
     como **fallback**; o relatório distingue dmabuf real de shm com evidência).
   Guardar o `GlesTexture` (dono da textura GL) e um clone do `Buffer` de Smithay.
5. **Ciclo de vida do buffer (invariante 5.3):** `Buffer` de Smithay é `Clone` e
   `Drop` chama `wl_buffer.release` (`utils/wayland.rs:68-79`). O harness **retém
   um clone** até o `unlock` do WebRender; lá solta o clone ⇒ `release` após o
   último uso. Loga `commit@`/`release@`/`unlock@` com timestamps e contadores.
6. **Época:** `image_epoch` e `display_list_epoch` são `AtomicU64` publicados pelo
   provider e pelo delegate; a cada frame o harness loga ambos e verifica
   `image_epoch <= display_list_epoch`. O update via `paint_proxy().update_image`
   carrega a época; a geometria/DOM muda só com `display_list_epoch` maior.
7. **Frame callbacks:** `send_frames_surface_tree` **depois** de `backend.submit`
   (present), nunca no commit — padrão minimal.rs:235-237, invertido para depois
   do submit. Loga `commit@` vs `frame_done@`.
8. **Página:** `data:text/html,` com `<canvas data-shellkit-external-image="foot">`
   dentro de um container com `border-radius: 18px; opacity: .92; transform:
   rotate(4deg) scale(1.05); z-index` e um overlay DOM acima — prova que o CSS
   afeta a textura do cliente dentro da cena.
9. **Instrumentação do cliente:** foot não reporta coordenadas de ponteiro; para o
   invariante de input ≤ 1 px usamos um **cliente sintético mínimo** (wl_pointer
   listener em Rust, via `wayland-client` já no lock do Smithay) acoplado ao mesmo
   compositor, que recebe eventos de ponteiro e reporta as coordenadas recebidas.
   Se não for viável no orçamento, o invariante fica **NÃO PROVADO** e é reportado
   como tal — sem "demo falso" (R3).

## Medições (R7 — todas com saída bruta em `docs/evidence/S4b-g3/`)

| Medição | Como | Critério |
|---|---|---|
| Pipeline ponto-a-ponta | log `dmabuf-imported|tex_id=...|epoch=...` + screenshot real do foot na janela aninhada | cliente real visível dentro da cena web |
| Input ≤ 1 px | cliente sintético com wl_pointer, canteiros+centro sob rotate/scale | erro ≤ 1 px |
| Buffer/unlock | 1.000 commits com 2–3 buffers, log release vs unlock, `fds` contados | release nunca antes do unlock; sem travar/corrupção; fds estáveis |
| Época | log por frame `img<=dl` | nenhum frame com imagem mais nova que o DOM |
| Callbacks | log commit vs frame_done | frame_done sempre após present, sem busy-loop |
| Jitter/vblank | 10 s @60 Hz, p50/p95/p99 vs 16,667 ms | registrar, comparar com S3 |
| Frames perdidos | 60 s, submits vs esperado, >1,5 período | registrar |
| Soak curto | 60 s RSS+fds amostrados | sem crescimento ilimitado |
| Gates | `no-readback.sh`, `api-check --verify-ledger`, fmt/clippy/test | 0 falhas / verdes |

## Orçamento e páralo

- Patch sets: Servo 395/600, Smithay 0/600 — **não novos patches** neste spike.
  Se uma mudança em `third_party/` for necessária, medir `git diff --shortstat`
  antes de continuar; > 600 ⇒ PARAR, PARCIAL, ADR humano.
- R10: 150 chamadas de ferramenta ou 4 h. Estouro ⇒ PARCIAL com o que foi provado.
- Veredito por invariante: GO / NO-GO / PARCIAL / NÃO EXECUTADO, sempre com evidência.

## Fontes consultadas (R9) — ver `docs/API-LEDGER.md` seção "G3"

- `referecias/smithay/examples/minimal.rs` (compositor, seat, xdg, socket, callbacks)
- `referecias/smithay/src/wayland/dmabuf/mod.rs:594,990-1027`
- `referecias/smithay/src/backend/renderer/gles/mod.rs:1277-1325` (`ImportDma`)
- `referecias/smithay/src/backend/renderer/gles/texture.rs:46` (`tex_id`)
- `referecias/smithay/src/backend/renderer/utils/wayland.rs:59-79,316` (`Buffer`/release)
- `referecias/smithay/src/reexports.rs:23,29`
- `third_party/servo` (patch S4b): provider, gancho canvas, `paint_proxy`
