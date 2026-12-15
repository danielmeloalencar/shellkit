# T4b+c — Captura de tela: cliente Wayland + backend Screenshot

Data: 2026-12-15 (UTC). Plano: `docs/M5/PLAN.md` (T4). Complementa o T4a
(protocolo no compositor, `portal-capture-protocol-20261215.md`).

## Entregue

- `crates/shellkitd/src/capture.rs` (T4b): cliente de captura em thread
  própria — `Connection::from_socket` (sem tocar o env global), registry
  (wl_shm/wl_output/managers ext), fonte da saída → sessão → constraints →
  pool SHM Abgr8888 → frame → `ready` → lê pixels → PNG em arquivo
  temporário. Prazos: 3 s globals/constraints, 5 s frame; erros honestos.
- `crates/shellkitd/src/main.rs` (T4b): canal `CaptureRequest`
  (services → loop); `frame_once` spawna a thread por pedido e drena os
  frames pendentes; `fill_capture_frame` copia o FBO do Servo (a cena
  inteira da rota A) para o buffer SHM **sob `dev-screenshot`**
  (restrição 3); sem a feature ⇒ `frame.fail` honesto. Duas compilações
  verificadas (com e sem a feature).
- `crates/shellkit-services/src/screenshot.rs` (T4c):
  `org.freedesktop.impl.portal.Screenshot` não-interativo servido na mesma
  conexão/nome do backend; seam `CaptureRequest`; resposta `(0, {uri})`;
  `Request.Close` cancela a espera na hora via
  `futures_util::future::select` (resposta 2); sem seam ⇒ 2;
  `interactive=true` ⇒ 2 sem enviar pedido.
- `tools/portal-routing.sh`: Interfaces/conf agora incluem Screenshot.
- `futures-util` promovido a dependência do services (já no lock);
  `futures-channel`/`wayland-client`/`wayland-protocols` (staging) no
  shellkitd (já no lock — nenhum crate novo).

## Verificação (saída bruta em `portal-capture-tests-20261215.log`)

- `cargo test -p shellkit-services` ⇒ **27/27** (3 novos: uri pelo seam,
  Close durante a captura ⇒ 2, recusas sem seam/interativo).
- `cargo test -p shellkitd` ⇒ **48/48** (novo: cliente negocia de ponta a
  ponta com compositor REAL headless e trata o `failed`).
- `cargo test -p shellkit-compositor --test image_capture` ⇒ 2/2 (T4a).
- `cargo check -p shellkitd` e `--features dev-screenshot` ⇒ limpos.
- Clippy do escopo `-D warnings` ⇒ limpo (1 alias não usado removido).
- `bash tools/fmt-gate.sh` ⇒ VERDE; `git diff --check` ⇒ limpo.
- `bash tools/api-check.sh --verify-ledger` ⇒ **468 ok / 0 falhas**.
- `bash tools/evidence/no-readback.sh` ⇒ VERDE (estático; o read_to_image
  novo está sob o cfg positivo exato `dev-screenshot`).

## Honesto

- O PNG com a **cena real** (shell + janelas) ainda não foi gerado: o
  teste do shellkitd prova a negociação e o caminho de falha; o
  preenchimento com o FBO do Servo exige o binário com `dev-screenshot`
  rodando nested — prova física no T5.
- Captura em modo sessão (DRM, múltiplas saídas): o FBO é o espaço virtual
  inteiro; o recorte por saída fica para bloco futuro (nested tem uma
  saída e o tamanho casa).
- Interativo/PickColor/Screencast/PermissionStore: fora deste bloco,
  recusa honesta (registrado no plano e no código).
- `Request.Close` não mata a thread de captura em voo: o PNG pode ser
  gravado e descartado (o protocolo não exige matar; registrado).