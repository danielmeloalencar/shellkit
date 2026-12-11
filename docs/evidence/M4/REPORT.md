# M4 — evidência da entrega para teste TTY

Atualizado em 2026-12-10. Este relatório registra a preparação e as verificações
automatizadas. **Não é um relatório de GO do M4.**

## Veredito

**TESTE MANUAL REPROVADO; M4 NÃO ESTÁ GO.**

O backend `shellkitd session`, o launcher, os atalhos, o roteiro e o coletor
foram implementados e compilados. Page flips físicos reais foram observados nas
duas saídas. Porém, o teste manual do dono encontrou falhas ainda não corrigidas:

1. a imagem DRM ficou girada/invertida em relação à orientação física do
   monitor, inclusive após várias tentativas de `Transform`;
2. o cursor não apareceu como cursor nativo; uma seta desenhada na cena foi
   introduzida e confirmada como visível/mudança pelo dono, mas a sessão não
   foi aceita;
3. **ao retornar à sessão GNOME, o computador fica extremamente lento e trava,
   exigindo reinício**. Isso é OQ-7 e bloqueia novos testes;
4. o GDM passou a apresentar a ordem dos monitores invertida após a sessão.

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

## Comando para o dono

```bash
sudo ./tools/test-tty.sh minimal session
```

Para a janela cronometrada de 60 s:

```bash
sudo env SHELLKIT_SECONDS=60 ./tools/test-tty.sh minimal session
```

O teste deve seguir `docs/M4/MANUAL-TTY.md` e devolver o checklist, o log e o
JSON correspondentes.

## Gates automatizados

Todos os comandos abaixo terminaram com exit 0. As saídas brutas estão neste
diretório.

| Verificação | Resultado | Evidência |
|---|---|---|
| `bash tools/doctor.sh` | VERDE, 0 avisos | `doctor.log` |
| `cargo check -p shellkitd --message-format short` | compilou | `cargo-check.log` |
| `cargo test -p shellkit-web -p shellkitd --message-format short` | 23 testes: 10 + 13, 0 falhas | `cargo-test-rust.log` |
| `cargo clippy -p shellkit-web -p shellkitd --lib --bins --message-format short -- -D warnings` | exit 0; warnings apenas das dependências Servo | `clippy.log` |
| `cargo build -p shellkitd --features dev-screenshot --message-format short` | binário de entrega compilado | `build-dev-screenshot.log`, `shellkitd-dev-screenshot.sha256` |
| `bash tools/fmt-gate.sh` | VERDE | `fmt-gate.log` |
| `bash tools/api-check.sh --verify-ledger` | 284 ok, 133 avisos de linha, 0 falhas | `api-check.log` |
| `NO_READBACK_TRACE_BIN=…/shellkitd bash tools/evidence/no-readback.sh` | estático + runtime VERDE; controle negativo 2 detecções; caminho normal 0 | `no-readback.log`, `no-readback-runtime.log`, `no-readback-selftest.log` |
| `bash tools/evidence/sdk-ci.sh` | VERDE | `sdk-ci.log` |
| `bash -n tools/test-tty.sh` e `git diff --check` | exit 0 | comando registrado neste relatório; sem saída |

O gate runtime de `no-readback` usou o build normal, no qual a sonda existe.
Depois dele, o binário de entrega foi reconstruído com `dev-screenshot`; as
capturas continuam fora do caminho normal de apresentação.

## Smoke nested do launcher

Comando:

```bash
SHELLKIT_SECONDS=3 ./tools/test-tty.sh minimal nested
```

Resultado: exit 0, UI carregada, 166 submits em 3,003787371 s, JSON extraído e
validado pelo launcher. SHA-256 do binário:
`a855a79f4887af266460dcc4923046da676b9d112260248297bd47f1e9cc758b`.

Evidência:

- `tty-20261210-181138.log`
- `tty-20261210-181138.metrics.json`

Os campos de jitter, apresentações físicas e perdas ficaram nulos/zero por
ausência de amostras DRM. **Nested não prova vblank, DRM/KMS, libseat, troca de
VT ou funcionamento com dois monitores.**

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
  aplicar apenas em `render()`. **A correção ainda não foi validada pelo dono.**
- Cursor: a foto confirmou que o retângulo de teste aparecia como quadrado
  branco; foi substituído por seta escalonada. **Ainda não houve aceite visual.**
- Binário corrompido (`tty-20261210-224114.log`): `exec format error` e
  `openvt: não foi possível desalocar o console`. O artefato foi reconstruído,
  validado como ELF, e o launcher agora rejeita binário não-ELF.
- Falhas restantes relatadas: GNOME trava ao voltar da VT (`OQ-7`) e ordem
  dos monitores alterada na tela de login do GDM. **Nenhum novo teste TTY deve
  ser executado até decisão humana.**

## Pendências obrigatórias antes de GO

1. Decisão humana sobre OQ-7 (travamento do GNOME ao retornar da sessão DRM).
2. Validar visualmente a correção da rotação e do cursor sem exigir novo
   reinício da máquina.
3. Confirmar que a ordem dos monitores e a estabilidade do GNOME foram
   restauradas antes de qualquer nova medição.
4. Medir 60 s com uma saída e, se houver hardware, repetir com duas saídas no
   startup; não preencher a segunda medição por extrapolação.
5. Revisar move, resize, titlebar, CSD/SSD, reinício e encerramento no relato
   manual.
