# T4a — Protocolo de captura no compositor (ext-image-copy-capture-v1)

Data: 2026-12-15 (UTC). Plano: `docs/M5/PLAN.md` (T4). Mecanismo do SPEC 8
("captura usa image_copy_capture") verificado no Smithay pinado: os módulos
`wayland/image_copy_capture` e `wayland/image_capture_source` existem
(baseados no screencopy do cosmic-comp). APIs no ledger.

## Entregue

- `crates/shellkit-compositor`:
  - `OutputCaptureSourceState` + `ImageCopyCaptureState` no `State`;
    handlers completos (`capture_constraints`, `new_session`, `frame`,
    `frame_aborted`, `session_destroyed`, `output_source_created`).
  - Constraints: tamanho = mode corrente da saída; SHM
    `[Abgr8888, Xrgb8888]`; sem dma (nested sem render node DRM próprio).
  - `capture_sessions: Vec<Session>` guarda os owned sessions;
    `Compositor::take_pending_captures()` drena `(SessionRef, Frame)` para
    o shellkitd preencher (a cena vive no FBO do Servo — T4b).
  - `ShmState` agora anuncia `Abgr8888` (bytes R,G,B,A = ordem do
    RgbaImage do Servo; preenchimento sem swizzle).
  - Feature `backend_drm` de repasse (campo `dma` de `BufferConstraints`
    é cfg-dependente); shellkitd a liga.
- `tests/image_capture.rs`: gate com cliente Wayland REAL (padrão
  `dnd_grab.rs`): fonte da saída → sessão → constraints (800×600 +
  formatos) → pool SHM → frame → compositor preenche vermelho sólido →
  `success` → cliente recebe `ready` e **lê os pixels de volta**
  (`[255,0,0,255]`); segundo teste: `frame.fail` chega como `failed`
  (caminho do shellkitd sem `dev-screenshot`).

## Bug raiz achado no gate (armadilha de API, registrada no ledger)

O teste falhava com `failed=BufferConstraints` sem erro de protocolo.
Diagnóstico por instrumentação temporária em `third_party/smithay`
(clone patchável; **revertida**, árvore limpa em `f4478cd7`):
`update_constraints` gravava `Some` (pós-write confirmado), mas o
`CreateFrame` lia `None` do MESMO `Arc<Mutex<SessionInner>>` (ponteiro e
objeto idênticos, mesma thread). Causa: **`impl Drop for Session`**
(image_copy_capture/mod.rs:338) — o handler `new_session` recebia o
`Session` owned e o soltava ao retornar; o Drop envia `stopped`, falha o
frame ativo e faz `inner.constraints.take()`. Fix: guardar o `Session`
em `capture_sessions` (o manager já envia as constraints; `new_session`
só armazena). Sem a instrumentação, o sintoma parecia corrupção de
memória; a fonte mostrou a semântica documentada ("owned wrapper that
sends stopped on drop").

## Verificação (saída bruta em `portal-capture-protocol-tests-20261215.log`)

- `cargo test -p shellkit-compositor --test image_capture` ⇒ **2/2**.
- Suite completa do crate ⇒ 8 testes, 0 falhas (clipboard/dnd sem
  regressão com o formato SHM novo).
- `cargo clippy -p shellkit-compositor --lib --tests -- -D warnings` ⇒
  limpo (1 lint do código novo corrigido: `as_chunks_mut::<4>`).
- `bash tools/fmt-gate.sh` ⇒ VERDE; `git diff --check` ⇒ limpo.
- `bash tools/api-check.sh --verify-ledger` ⇒ **463 ok / 0 falhas**.
- `git -C third_party/smithay status --short` ⇒ vazio (instrumentação
  revertida; nenhum patch novo — ADR-0012 intacto).

## Honesto

- O preenchimento real com a cena do Servo (read_to_image sob
  `dev-screenshot`) é T4b; aqui o gate preenche cor sólida para provar o
  protocolo de ponta a ponta.
- Captura de cursor (`create_pointer_cursor_session`) não implementada
  (handler default falha honesto); Screencast/PipeWire fora deste bloco.
- DMA constraints: `None` — captura SHM apenas (suficiente para o portal
  Screenshot; zero-copy de apresentação não é tocado).