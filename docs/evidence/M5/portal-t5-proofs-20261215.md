# T5 — Provas físicas via frontend real (bloco portais 2)

Data: 2026-12-15 (UTC). Roteamento ligado (`tools/portal-routing.sh
enable`, ADR-0024, aprovado pelo dono); sessão nested com binário
`dev-screenshot`; backend `owned=true` (log `portal-t5-nested*.log`).
Ferramenta: `crates/shellkit-services/examples/portal_frontend_proof.rs`
(chama `org.freedesktop.portal.Desktop` da sessão, não o backend direto).

## 1. Settings via frontend — PROVADO
`portal_frontend_proof settings` (log `portal-t5-settings.log`):
- `ReadOne org.freedesktop.appearance color-scheme` ⇒ `U32(1)` (dark=1,
  o valor que NOSSO backend aplicou do tema real lido — log
  `[m5] settings portal: scheme=Some("dark")`).
- `ReadOne org.gnome.desktop.interface color-scheme` ⇒ `"prefer-dark"`.
- `ReadAll(appearance)` ⇒.merge: nossa `color-scheme` + `contrast`/
  `accent-color` do backend GNOME — o fallback por chave do frontend
  funciona como projetado (Settings usa a lista de backends).

## 2. Screenshot via frontend — PROVADO
`portal_frontend_proof screenshot` (log `portal-t5-screenshot.log`):
`response=0`, `uri=file:///tmp/shellkit-screenshot-*.png`. PNG 1280×800
RGBA da MESA REAL (shell + diálogo), verificado visualmente
(`portal-t5-screenshot.png` mostra inclusive o diálogo do Firefox aberto).
Cadeia: frontend → backend Screenshot → CaptureRequest → loop → thread
cliente Wayland → sessão image_copy_capture → frame preenchido do FBO do
Servo (dev-screenshot) → PNG → uri. Log: `[m5] capture: frame preenchido
(1280x800)`.

## 3. FileChooser com app REAL (Firefox) — PROVADO (aceite do dono)
O dono operou o Firefox na sessão; o frontend roteou ao nosso backend:
- `pedido id=1 app=firefox-esr ... filtros=23` e `id=2 ... filtros=2`
  (filtros reais do app chegaram ao diálogo web).
- Aceite visual do dono: **"Funcionou nos dois"** — Abrir entregou o
  arquivo ao Firefox; Cancelar fechou sem entrega. Várias rodadas
  (`portal.answer aplicado id=5..10`, incluindo `cancel=true`).

## 4. Filtros do spec (roundtrip) — PROVADO
`portal_frontend_proof open --filters` respondido pelo dono:
`response=0`, `uris=[file:///tmp/a.txt]`, **`current_filter=(Textos,
[(0,"*.txt"),(1,"text/plain")])`** — o filtro escolhido no diálogo voltou
nos results e o frontend repassou ao app (log `portal-t5-open-filters.log`).

## 5. Withdraw (Request.Close) — PROVADO
- `Close` de TERCEIRO processo ⇒ `AccessDenied: Unmatched caller`
  (o frontend exige o mesmo chamador — comportamento correto, registrado).
- `open --self-close` (o próprio chamador fecha após 1.5 s): Close
  aceito; **o diálogo web fechou SOZINHO** (aceite do dono: "o dialogo
  fechou sozinho") + evidência visual antes/depois
  (`portal-t5-screenshot.png` com diálogo × `portal-t5-after-withdraw.png`
  sem diálogo). Backend retirou a requisição sem resposta (withdraw).
- Nota: quem fecha o próprio Request NÃO recebe Response (o frontend não
  emite para o fechador) — a ferramenta não espera Response nesse modo.

## 6. Critério Flatpak — PROVADO (aceite do dono)
`org.kde.kwrite` 26.12.0 (Flatpak Qt) abriu o nosso diálogo via frontend:
`portal-t5-nested4.log` registra `file-chooser pedido id=1
app=org.kde.kwrite`, `portal.answer aplicado id=1 cancel=false` e, após a
escolha, o título do toplevel mudou para `a.txt — KWrite`. Aceite do dono:
**"Funcionou — critério fechado"**. Detalhes e os achados dos outros apps
estão em `portal-t5-flatpak-findings.md`: TextEditor (GTK4) congela no
Ctrl+O antes do portal (bug de integração do compositor); gedit (GTK3) usa
diálogo nativo (não exercita o portal). O mecanismo também foi provado com
Firefox (host).

## 7. Gates do fechamento T5

Saídas brutas nos arquivos `portal-t5-{workspace-tests,clippy,fmt,ledger,
no-readback,sdk-ci}-20261215.log`:

- `cargo test --workspace` ⇒ **0 falhas** (27 services, 48 shellkitd, 7 state,
  15 web, 48 protocol e os gates Wayland do compositor).
- `cargo clippy -p shellkit-services -p shellkit-state
  -p shellkit-compositor -p shellkitd --all-targets -- -D warnings` ⇒
  **VERDE** no escopo; avisos de dependências Servo congeladas não foram
  alterados.
- `bash tools/fmt-gate.sh` ⇒ **VERDE**; `rustfmt --edition 2024 --check
  crates/shellkit-services/examples/portal_frontend_proof.rs` ⇒ limpo.
- `bash tools/api-check.sh --verify-ledger` ⇒ **468 ok / 0 falhas** (avisos
  informativos de linha/assinatura multilinha).
- `bash tools/evidence/no-readback.sh` ⇒ **VERDE, somente estático**; runtime
  NÃO EXECUTADO neste fechamento (sem `NO_READBACK_TRACE_BIN`).
- `bash tools/evidence/sdk-ci.sh` ⇒ **VERDE** (19 core + 13 React, builds,
  imports e render gates).
- `git diff --check` ⇒ limpo.

Diagnóstico separado: `cargo fmt --check -p shellkit-services` reprova
arquivos já commitados e fora deste diff com o rustfmt atual; a saída está em
`portal-t5-fmt-services-preexisting-20261215.log`. Nenhum arquivo alheio foi
reformatado; o exemplo novo passa seu check individual e o gate oficial.

Ao final, a instância nested foi encerrada por SIGTERM no PID exato.
`bash tools/portal-routing.sh status` confirmou `portals.conf` ausente
(roteamento desligado) e nome do backend **sem dono**; o frontend do GNOME
continua ativo.

## Honestidades
- O aceite visual das provas 3–6 é do dono (regra do projeto); os logs e
  capturas corroboram.
- A prova do Screenshot captura a mesa nested (uma saída); recorte por
  saída em sessão DRM multi-monitor fica para bloco futuro.
- O diálogo demo mostra uma requisição por vez (a 2ª substitui a 1ª na
  tela); requisições simultâneas de apps ficam pendentes até Close —
  limitação do example, não do backend (a fila guarda todas).