# M4 — evidência da entrega para teste TTY

Atualizado em 2026-12-11. Este relatório registra a preparação, as correções
pós-reprovação e as verificações automatizadas. **Não é um relatório de GO do
M4; nenhuma das correções foi validada em DRM/KMS físico.**

## Veredito

**TESTE MANUAL REPROVADO; M4 NÃO ESTÁ GO.**

O backend `shellkitd session`, o launcher, os atalhos, o roteiro e o coletor
foram implementados e compilados. Page flips físicos reais foram observados nas
duas saídas. O teste manual de 2026-12-10 encontrou:

1. imagem DRM girada/invertida em relação à orientação física do monitor;
2. ausência de cursor nativo e, depois, apenas uma seta desenhada na cena;
3. **GNOME extremamente lento/travado ao retornar da VT, exigindo reinício**;
4. ordem dos monitores invertida no GDM após a sessão.

Em 2026-12-11 foram implementadas correções de orientação/cursor e uma
mitigação do ciclo de VT que pode estar relacionada ao travamento e à ordem dos
monitores. Elas passaram nos gates automatizados, mas **nenhum novo teste
TTY/DRM foi executado**. OQ-7 continua aberta: a restauração segura do GNOME e
a preservação da ordem dos monitores são hipóteses, não resultados observados.

O comando automatizado de 60 s não foi executado com sucesso. Não há medição
válida de jitter/perdas p50/p95/p99 em hardware, nem aceite manual.

## Entrega

- `crates/shellkitd/src/session.rs`: libseat, udev, DRM/KMS, GBM/EGL/GLES,
  libinput, conectores no startup em extend horizontal e apresentação por
  `GbmBufferedSurface`.
- `frame_submitted()` é chamado no evento `DrmEvent::VBlank`; o `PendingPresent`
  devolvido fecha as métricas no page flip, não no submit.
- `OutputBackend::{Nested,Drm}` reutiliza o mesmo Servo, compositor, modelo de
  janelas e input.
- `tools/test-tty.sh`: preflight de GPU/driver/NVIDIA, VT livre com `openvt`,
  logs e JSON, PID do filho e restauração da VT por trap.
- Atalhos Rust: `Ctrl+Shift+Q` encerra, `Ctrl+Shift+E` reinicia a UI,
  `Ctrl+Shift+U` alterna emergência e `Ctrl+Alt+F1…F7` troca VT no modo session.
- `docs/M4/MANUAL-TTY.md` e `docs/M4/CHECKLIST.md`: procedimento leigo e
  resultados visíveis esperados.
- Hotplug após startup, mirror, seleção de single-output e layout dinâmico ficam
  explicitamente fora desta entrega.

## Correções pós-reprovação — 2026-12-11

- **Orientação:** `SHELLKIT_DRM_TRANSFORM=0` e `Transform::Normal` são o padrão.
  A transformação continua apenas na projeção de `render()`, sem duplicá-la em
  `render_texture_from_to()`. O launcher completo também propaga a variável pelo
  `sudo`/`openvt`.
- **XCursor real:** `crates/shellkitd/src/cursor.rs` usa `xcursor 0.3.12`, tema e
  herança do sistema, aliases do `cursor-icon`, tamanho nominal mais próximo,
  escala do bitmap/hotspot, frames animados e fallback explícito `default`/24 px.
  `Cursor::None` oculta o cursor; nested e DRM compartilham o mapeamento Servo →
  `CursorIcon`.
- **DRM sem retângulos:** cada frame vira `GlesTexture` por
  `ImportMem::import_memory(..., Fourcc::Argb8888, ...)`, com cache por
  ícone/frame/transformação. Para saída girada, pixels já carregados e hotspot
  recebem a transformação inversa na CPU, como o Domicile; não há readback.
  O antigo filtro que descartava retângulos nas bordas foi removido; o recorte
  visual do cursor parcialmente fora da saída aguarda validação física.
- **Ciclo de VT/GNOME:** com a VT inativa, `frame_once()` só despacha
  calloop/libseat; não produz frames nem executa `servo.spin_event_loop()`.
  Isso evita manter Servo/WebRender competindo pela GPU com o compositor da VT
  ativa. A retomada faz `libinput.resume()` e `drm.activate(true)` antes de
  liberar frames; o encerramento faz `libinput.suspend()` e `drm.pause()` no
  `Drop`. A sequência tem testes com dispositivos falsos. **O travamento real
  do GNOME e a ordem dos monitores só podem ser avaliados no teste físico.**
- **Launcher:** `tools/test-tty-quick.sh` continua sendo o comando curto, com
  saída automática e atalhos de emergência. Ambos os launchers preservam `HOME`,
  `XCURSOR_*` e caminhos XDG para root carregar o mesmo tema do usuário.

## Comando para o dono

Somente quando o dono autorizar a validação da OQ-7:

```bash
./tools/test-tty-quick.sh
```

Esse primeiro teste dura 10 s. Ele deve seguir `docs/M4/MANUAL-TTY.md` e
devolver o checklist, o log e o JSON correspondentes. Se o GNOME ficar lento,
travar ou exigir reinício, a candidata está reprovada e novos testes devem
parar.

**Não medir 60 s antes do aceite visual e do retorno seguro ao GNOME.** Depois
desse aceite, a janela cronometrada usa:

```bash
SHELLKIT_SECONDS=60 ./tools/test-tty-quick.sh
```

## Gates automatizados da correção — 2026-12-11

Todos os comandos abaixo terminaram com exit 0. Warnings exibidos vêm das
dependências Servo já existentes; não foram tratados como prova de sucesso por
si sós.

| Verificação | Resultado | Evidência |
|---|---|---|
| `cargo test -p shellkit-web -p shellkitd` | **34 testes: 10 + 24, 0 falhas**; inclui pixels/hotspot rotacionados, animação, fallback, orientação padrão e ciclo de VT | `cursor-fix-cargo-test-20261211.log` |
| `cargo clippy -p shellkit-web -p shellkitd --lib --bins --message-format short -- -D warnings` | exit 0 no escopo M4 | `cursor-fix-clippy-20261211.log` |
| `cargo build -p shellkitd --message-format short` | binário normal compilado para o trace | `cursor-fix-build-20261211.log` |
| `cargo build -p shellkitd --features dev-screenshot --message-format short` | binário final compilado | `cursor-fix-build-dev-screenshot-20261211.log` |
| `bash tools/fmt-gate.sh` | VERDE | `cursor-fix-fmt-gate-20261211.log` |
| `bash tools/api-check.sh --verify-ledger` | **290 ok, 138 avisos informativos, 0 falhas** | `cursor-fix-api-check-20261211.log` |
| `NO_READBACK_TRACE_BIN=…/shellkitd bash tools/evidence/no-readback.sh` | estático + runtime VERDE; controle negativo 2; caminho normal 0; 509 submits | `cursor-fix-no-readback-20261211.log` |
| `bash -n tools/test-tty.sh tools/test-tty-quick.sh` e `git diff --check` | exit 0, sem saída | `cursor-fix-shell-syntax-20261211.log`, `cursor-fix-diff-check-20261211.log` |
| `SHELLKIT_SECONDS=3 ./tools/test-tty.sh minimal nested` | exit 0; 167 submits em 3,01110388 s; JSON válido | `cursor-fix-smoke-nested-20261211.log`, `tty-20261211-020158.log`, `.metrics.json` |

O gate runtime de `no-readback` usou o build normal, no qual a sonda existe.
Depois dele, o binário de entrega foi reconstruído com `dev-screenshot`; as
capturas continuam fora do caminho normal de apresentação.

SHA-256 do binário final com `dev-screenshot`:

```text
4a7f1eb95645f5d369525f86334dc6c483b18abd65eba69e08e56715385c99f9
```

`file` confirmou ELF x86-64. Evidência:
`cursor-fix-shellkitd-dev-screenshot-20261211.sha256` e `.file.txt`.
O binário usado no smoke nested, antes do rebuild final, tinha SHA-256
`af993744aaffa02b4d4d0b5faf3cd5f4a46ce851e0c837f3df0a49dc925ddb20`.

**Nested não prova vblank, DRM/KMS, libseat, troca de VT, orientação física,
cursor XCursor em DRM, restauração do GNOME ou funcionamento com dois
monitores.** Não houve execução TTY nesta sessão.

## Teste manual do dono — resultados brutos relatados

- Primeira execução (`tty-20261210-181618.log`): desktop abriu em duas saídas,
  `DP-3` e `HDMI-A-1`, mas o dono relatou tela preta com cursor de terminal
  piscando. O log provou que o processo não morreu: seguiu vivo até o
  interrupt manual. Causa encontrada depois: `drm::Mode::vrefresh()` estava
  tratado como mHz, gerando intervalo de ~16.666 s por frame. Corrigido e
  coberto pelo teste `session::tests::refresh_hz_para_intervalo_ns`.
- Execuções instrumentadas (`tty-20261210-213351.log`,
  `tty-20261210-222719.log`): o primeiro `queue_buffer` completou nas duas saídas,
  sem page flip seguinte; a causa do intervalo foi confirmada pelo marcador
  `stage=sleep:in`. Após a correção, `tty-20261210-223512.log`,
  `tty-20261210-223532.log` e `tty-20261210-223547.log` registram page flips
  reais e sequência de vblank.
- Orientação: fotos do dono mostraram barra na base com texto invertido e,
  em outra rotação, barra na lateral. A aplicação da transformação estava
  duplicada (`render()` e `render_texture_from_to()`); foi corrigida para
  aplicar apenas em `render()`. Em 2026-12-11 o padrão também passou a `Normal`.
  **Nenhuma das correções foi validada pelo dono.**
- Cursor: a foto confirmou que o retângulo de teste aparecia como quadrado
  branco; depois houve uma seta escalonada provisória. Em 2026-12-11 ambos foram
  substituídos por texturas XCursor reais com hotspot, escala e animação.
  **Ainda não houve aceite visual.**
- Binário corrompido (`tty-20261210-224114.log`): `exec format error` e
  `openvt: não foi possível desalocar o console`. O artefato foi reconstruído,
  validado como ELF, e o launcher agora rejeita binário não-ELF.
- Falhas restantes relatadas: GNOME trava ao voltar da VT (`OQ-7`) e ordem
  dos monitores alterada na tela de login do GDM. A mitigação do ciclo de VT
  está implementada e testada apenas em unidade; **novo teste físico depende de
  autorização do dono e deve começar pelo roteiro curto de 10 s.**

## Pendências obrigatórias antes de GO

1. Autorização humana para validar a candidata da OQ-7 com o teste curto de
   10 s; nenhuma execução autônoma do agente.
2. Validar orientação, XCursor/hotspot/animação e recorte nas bordas.
3. Confirmar GNOME responsivo e ordem dos monitores preservada; se houver
   lentidão/travamento, reprovar e parar antes de qualquer nova medição.
4. Somente após esse aceite, medir 60 s com uma saída e, se houver hardware,
   repetir com duas saídas no startup; não extrapolar resultados.
5. Revisar move, resize, titlebar, CSD/SSD, reinício e encerramento no relato
   manual.
