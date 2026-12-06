# S4b/G3 — plano do demo ponta-a-ponta (marco M3)

Data: 2026-12-06 (UTC) · spike separado (R4/R10) · orçamento R10: 150 chamadas / 4 h.
Emenda de escopo solicitada pelo humano antes da execução: dmabuf real, guarda de
GPU sob reciclagem, época enforced, loop fundido sem stall e ressalva de input/S6.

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
4. **Import e classificação separada:** no `commit` da surface,
   `on_commit_buffer_handler` atualiza o estado;
   no laço de render (com `&mut renderer`), obter `RendererSurfaceState::buffer()`:
   - se `get_dmabuf(buffer)` Ok → `ImportDma::import_dmabuf` → `GlesTexture`;
   - senão, se `buffer_type` for SHM → `ImportShm::import_shm_buffer` (registrado
   como **fallback**. O relatório separa `composição-app-real (shm)` de
   `zero-copy-dmabuf`. Testar `weston-simple-dmabuf-egl` ou produtor sintético
   dmabuf, além de `foot`. Só classificar zero-copy quando o buffer foi
   identificado como Dma, importado e composto sem readback. Se `foot` só der
   SHM, declarar que foot não prova zero-copy dmabuf.
   Guardar o `GlesTexture` (dono da textura GL) e um clone do `Buffer` de Smithay.
5. **Ciclo de vida do buffer (invariante 5.3):** `Buffer` de Smithay é `Clone` e
   `Drop` chama `wl_buffer.release` (`utils/wayland.rs:68-79`). O harness **retém
   um clone** até o `unlock` do WebRender; lá solta o clone ⇒ `release` após o
   último uso. Rodar **1.000 commits reciclando 2–3 buffers**, detectar
   corrupção com padrão/sequence number verificado pelo cliente/produtor e
   contar fds. `release` antes do `unlock`, corrupção ou travamento reprova. Se
   houver corrupção, adicionar fence explícito antes de release em patch local
   somente após medir `git diff --shortstat <pin> HEAD -- '*.rs'`; teto absoluto
   de 600 linhas por projeto. Servo já usa 395; Smithay não tem clone/patch set,
   logo 0 não é uma medição. >600 ⇒ PARAR, PARCIAL, ADR humano.
6. **Época (enforced, não observacional):** um frame com
   `image_epoch > display_list_epoch` **não pode expor a imagem nova**. Adiar a
   composição/apresentação até `display_list_epoch >= image_epoch`; testar
   deliberadamente imagem antecipada, provar que conteúdo/quad não avançou e
   depois provar liberação do frame ao avançar a display list. Logs por frame
   complementam, mas não substituem enforcement. `paint_proxy().update_image`
   carrega a época testada. Se o pipeline apenas observa epochs, corrigir dentro
   do limite medido ou marcar NO-GO.
7. **Loop e frame callbacks:** fundir `dispatch_new_events` do winit, calloop
   dispatch e `servo.spin_event_loop()` continuamente a cada dispatch (lições
   S1/S2; nenhum sleep pode suspender o pump). Chamar `RefreshDriver` pelo frame
   clock da apresentação. `send_frames_surface_tree` **depois** de
   `backend.submit` (present), nunca no commit. Logar commit/present/frame_done e
   sondar animação CSS contínua e RPC/IPC durante o soak. GO exige **sem stall de
   animação/IPC**, callbacks acompanhando paints e cliente sem busy-loop.
8. **Página:** `data:text/html,` com `<canvas data-shellkit-external-image="foot">`
   dentro de um container com `border-radius: 18px; opacity: .92; transform:
   rotate(4deg) scale(1.05); z-index` e um overlay DOM acima — prova que o CSS
   afeta a textura do cliente dentro da cena.
9. **Instrumentação do cliente:** foot não reporta coordenadas de ponteiro; para o
   invariante de input ≤ 1 px usamos um **cliente sintético mínimo** (wl_pointer
   listener em Rust, via `wayland-client` já no lock do Smithay) acoplado ao mesmo
   compositor, que recebe eventos de ponteiro e reporta as coordenadas recebidas.
   Se não for viável no orçamento, o invariante fica **NÃO PROVADO** e é reportado
   como tal — sem "demo falso" (R3). Inversão manual da matriz de transformação
   é aceitável somente para medir o demo. Registrar que S6 substituirá isso pelo
   hit-test do layout/geométrico autoritativo; o demo não prova S6.

## Medições (R7 — todas com saída bruta em `docs/evidence/S4b-g3/`)

| Medição | Como | Critério |
|---|---|---|
| Composição app real (SHM) | classificar `BufferType::Shm`, `foot` visível como textura no display list | prova composição de app real por SHM, não dmabuf |
| Zero-copy dmabuf | `weston-simple-dmabuf-egl` ou produtor sintético; log Dma + import + `tex_id` + composição sem readback | dmabuf só fica provado com origem e import Dma; se indisponível, PARCIAL/NO-GO, nunca inferir via foot SHM |
| Input ≤ 1 px | cliente sintético com wl_pointer, canteiros+centro sob rotate/scale | erro ≤ 1 px |
| Buffer/unlock + guarda GPU | 1.000 commits com 2–3 buffers, padrão/sequence number, release vs unlock, `fds` | release nunca antes do unlock; zero corrupção/travamento; fds estáveis; corrupção exige fence explícito + nova medição |
| Época enforced | entregar imagem da época N antes da display list N; provar quad/conteúdo não avançar e depois liberar | frame fica DEFERIDO até `display_list_epoch >= image_epoch`; log sozinho não satisfaz |
| Loop fundido/callbacks | pump Servo por dispatch + RefreshDriver no frame clock; animação e IPC/RPC ativos; commit/present/frame_done | sem stall de animação/IPC; frame_done após present, sem busy-loop |
| Jitter/vblank | 10 s @60 Hz, p50/p95/p99 vs 16,667 ms | registrar, comparar com S3 |
| Frames perdidos | 60 s, submits vs esperado, >1,5 período | registrar |
| Soak curto | 60 s RSS+fds amostrados | sem crescimento ilimitado |
| Gates | `no-readback.sh`, `api-check --verify-ledger`, fmt/clippy/test | 0 falhas / verdes |

## Orçamento e páralo

- Patch sets no início deste incremento: Servo 395/600; após a correção de época
  ficou em 414/600; Smithay não tem clone (0 não medido não
  equivale a diff medido). Antes de qualquer mudança em `third_party/`, registrar
  `git diff --shortstat <pin> HEAD -- '*.rs'` do alvo; repetir a medição após
  cada patch. >600 ⇒ PARAR, PARCIAL, ADR humano. Fence somente se a guarda
  revelar corrupção.
- R10: 150 chamadas de ferramenta ou 4 h. Estouro ⇒ PARCIAL com o que foi provado.
- Veredito separado por `composição-app-real (shm)` e `zero-copy-dmabuf`, e por
  invariante: GO / NO-GO / PARCIAL / NÃO EXECUTADO, sempre com evidência bruta.

## Fontes consultadas (R9) — ver `docs/API-LEDGER.md` seção "G3"

- `referecias/smithay/examples/minimal.rs` (compositor, seat, xdg, socket, callbacks)
- `referecias/smithay/src/wayland/dmabuf/mod.rs:594,990-1027`
- `referecias/smithay/src/backend/renderer/gles/mod.rs:1277-1325` (`ImportDma`)
- `referecias/smithay/src/backend/renderer/gles/texture.rs:46` (`tex_id`)
- `referecias/smithay/src/backend/renderer/utils/wayland.rs:59-79,316` (`Buffer`/release)
- `referecias/smithay/src/reexports.rs:23,29`
- `third_party/servo` (patch S4b): provider, gancho canvas, `paint_proxy`
