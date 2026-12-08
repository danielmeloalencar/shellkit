# S4b/G3 — relatório de execução (GO revalidado)

Data: 2026-12-07 (UTC) · Veredito: **GO para o gate G3/M3**, com as ressalvas
explicitadas abaixo (pacing artificial e input sintético até o S6).

A execução funcional de referência é **`run14`**, não mais a `run10` nem a
`run11`. Ela terminou com `run14-full-exit.txt = 0` e incluiu as seis fases:

```sh
CARGO_TARGET_DIR=/home/daniel/shellkit/.target \
LIBCLANG_PATH=/home/daniel/.cache/shellkit/lib \
PATH=/usr/lib/llvm-19/bin:$PATH \
cargo build --release -p shellkit-web --features dev-screenshot \
  --example g3-harness --example g3-input-client -j 2
rm -f /run/user/1000/shellkit-g3-0
.target/release/examples/g3-harness shm dmabuf soak epoch input all
```

Logs: `build-final-run14.log`, `run14-full.log` e `run14-full-exit.txt`, todos em
`docs/evidence/S4b-g3/`. O harness é
`crates/shellkit-web/examples/g3-harness.rs`; o cliente/produtor é
`crates/shellkit-web/examples/g3-input-client.rs`. Nenhuma janela, captura ou
saída foi simulada. Não foi compilada variante customizada do Weston.

## Prova visual simultânea

A captura final preservada é **`g3-all-panels-run14.png`**, SHA-256
`9f758dddf6711b2ac8fefb1d64247235c093f748c1c8cf96a9496205d9decf36`
(`g3-all-panels-run14.sha256`). Ela mostra, ao mesmo tempo:

- superior esquerdo: `foot` com `echo shellkit-all-ok`, saída e prompt `G3>`;
- superior direito: gradiente real do `weston-simple-dmabuf-egl`;
- inferior esquerdo: cliente de input;
- inferior direito: época azul.

O humano respondeu **"Validar run14 (Recommended)"** após ver essa captura;
registro em `visual-validation-run14.txt`. A cópia run14 não é sobrescrita por
novas execuções. O canvas preto do soak é ocultado na fase `all`, pois esse
cliente não participa dela; a época ocupa o quarto quadrante.

A fase `all` também digita no `foot`, exige novos commits e mede conteúdo por
região, não apenas um fundo não preto:

- `all-foot-keyboard-response commits=32->53 delta=21`;
- `all-shm-texto bright_pixels=487 bright_span=130px`;
- `all-dmabuf-gradiente colorful_pixels=30501`;
- `all-RESUMO shm=true dmabuf=true input=true epoch=true`;
- `all-VEREDICTO QUATRO PAINÉIS VISÍVEIS; FOOT COM RESPOSTA E TEXTO`.

A sonda pontual antiga `(280,220)` continua no log apenas como amostra bruta do
fundo do terminal; ela **não** decide `shm_ok`. Foot e dmabuf usam regiões, e
capturas antigas são removidas antes de cada nova captura para impedir falso
positivo por arquivo obsoleto.

## Resultado por invariante

| Medição (PLAN-g3 / SPEC 5.3) | Veredito | Evidência bruta em `run14-full.log` |
|---|---|---|
| Composição de app real via SHM | **GO** | `foot-keyboard-response commits=3->26 delta=23`; `client-shm.stderr.log` registra `wl_keyboard`/`wl_pointer`; `g3-shm.png` e a captura simultânea validada mostram o terminal e o texto digitado. |
| Zero-copy dmabuf | **GO** | `dmabuf-visivel-por-pixels=true colorful_pixels=38317`; `dmabuf-stats commits=274 locks=366 unlocks=366 releases=273 ... kind=dmabuf`. A fase agora exige gradiente em região e `kind=dmabuf`, e retorna erro se faltar qualquer um. |
| Guarda GPU: 1.000 commits, três buffers, corrupção e fds | **GO** | `soak-CLIENTE drained=true commits=Some(1000) callbacks=Some(1000) releases=Some(999) corrupcao=0 corruption_lines=0 max_pending=1 fds_cliente_estaveis=true release_antes_unlock=0`; `FASE soak-60s ... fds=63->63, rss=Some(251092)->Some(256368)`. Produtor usa três buffers SHM, reescrita somente após `wl_buffer.release` e um commit por `wl_callback.done`. |
| Ciclo de vida release/drop | **GO** | `release_antes_unlock=0`; a sequência do cliente é cruzada com `unlocked_sequences` do provider. Cada geração possui um `ExternalImageId`; a antiga só é solta após display list compatível e unlock. |
| Época enforced por pixels | **GO** | `epoch-RESUMO base=4165 instalada_antes=4197 imagem=4287 instalada_defer=4211 instalada_release=4306 esperas=13 azul_inicial=true pixel_antigo_retido=true pixel_novo_liberado=true`; `epoch-VEREDICTO ENFORCED`. Azul permanece enquanto a lista é antiga e vermelho aparece somente após a lista compatível. |
| Loop fundido, animação e RPC sem stall | **GO** | `soak-anim-apos ... animando=true`; `soak-RPC n=119 p50=0.32ms p99=0.69ms max=0.72ms`; callbacks seguem `present@`, nunca o commit; `max_pending=1`. |
| Jitter e presents em 60 s | **REGISTRADO** | `FASE soak-60s: submits=3346 commits=1000 p50=1.07ms p95=4.79ms p99=7.08ms tardios=11`. Pacing artificial de 60 Hz; não é número de produção nem substitui vsync físico no M4. |
| Input ≤ 1 px sob `rotate(4deg) scale(1.05)` | **GO no demo** | Centro e quatro cantos com `erro=0.00px`; `input-VEREDICTO max_erro=0.00px (≤1px OK)`. Cliente sintético e inversão manual da matriz; S6 ainda precisa implementar hit-test pela geometria autoritativa. |
| Ausência de hole-punch e readback | **GO estático + runtime no harness** | `no-readback-run14.log`: controle negativo detecta exatamente duas leituras (gleam+glow); trace normal de 10 s tem zero leituras e `submits=542`; `no-readback: VERDE (estático + runtime gleam/glow)`. |

## Gate `no-readback` e controles negativos

O binário de trace foi recompilado do código final **sem** `dev-screenshot`:

```sh
CARGO_TARGET_DIR=/home/daniel/shellkit/.target \
LIBCLANG_PATH=/home/daniel/.cache/shellkit/lib \
PATH=/usr/lib/llvm-19/bin:$PATH \
cargo build --release -p shellkit-web --example g3-harness -j 2
```

Os loaders gleam e glow recebem wrappers de `glReadPixels`. Em
`no-readback-selftest-run14.log`, uma leitura 1x1 por loader produz exatamente
duas marcações; em `no-readback-runtime-trace-run14.log`, a apresentação normal
produz zero. O gate falha se o controle negativo não for detectado, se o trace
não terminar ou se houver qualquer leitura.

A exceção estática reconhece somente o cfg positivo exato
`#[cfg(feature = "dev-screenshot")]`, além dos stubs `None` e das duas linhas da
sonda. O controle `no-readback-static-negative-run14.log` inseriu temporariamente
`glReadPixels()` sob `cfg(not(feature = "dev-screenshot"))`: resultado
`[FAIL]`, `no-readback: VERMELHO` e exit 1 esperado; o arquivo temporário foi
removido. Sem `NO_READBACK_TRACE_BIN`, a saída diz "somente estático" e "runtime
NÃO EXECUTADO", sem anunciar gate completo.

## O que o quinto patch do Servo garante

O teste de época mostrou que adiar apenas `txn.update_image` não bastava: trocar
a textura de um mesmo `ExternalImageId` permitia que a cena antiga amostrasse
conteúdo novo. O quinto patch cria `ImageUpdate::UpdateExternalImage`, retém
updates futuros em `deferred_external_images` e os aplica na transação da
display list raiz compatível. `PipelineDetails::installed_display_list_epoch`
registra a época realmente instalada, `notify_display_list_installed` a entrega
ao embedder e `next_embedder_external_image_id` fornece um ID por geração. Assim
a cena antiga continua referenciando a textura antiga até seu último unlock.

## Integridade do pin e da série

`integrity-final-run14.txt` registra:

- referência Servo em `b58f3fe6cd17713d80fa1d04bc96c9d4e8072039`;
- trabalho em `6dbc35c717385135a91c72ba4a5d889565484018`, status limpo;
- cinco patches versionados, com SHA-256;
- aplicação limpa dos cinco patches sobre o pin em clone novo;
- árvore aplicada `31b71a81c65fc045c52434fd7980b4d77066481b`, **idêntica** à
  árvore de trabalho;
- `11 files changed, 590 insertions(+), 36 deletions(-)` — **590/600**, sem
  estouro e sem novos patches nesta correção.

A referência contém somente `.codegraph/` não rastreado
(`reference-status-run14.txt`), índice de ferramenta que não participa do HEAD
nem do clone limpo. Nenhum arquivo de `referecias/` foi editado. Nenhum contato
upstream ocorreu (ADR-0010).

## Gates finais

| Gate | Resultado | Evidência em `docs/evidence/S4b-g3/` |
|---|---|---|
| Build release dos dois exemplos com captura | EXIT=0 | `build-final-run14.log` |
| Suíte `shm dmabuf soak epoch input all` | EXIT=0 | `run14-full.log`, `run14-full-exit.txt` |
| Validação visual humana dos quatro painéis | VALIDADA | `g3-all-panels-run14.png`, `visual-validation-run14.txt` |
| `cargo test --workspace -j 2` | EXIT=0 | `cargo-test-run14.log`, `cargo-test-run14-exit.txt` |
| `cargo clippy --workspace --all-targets -j 2` | EXIT=0 | `clippy-run14.log`, `clippy-run14-exit.txt` |
| `tools/fmt-gate.sh` | EXIT=0 | `fmt-gate-run14.log`, `fmt-gate-run14-exit.txt` |
| `tools/api-check.sh --verify-ledger` | 203 ok, 86 avisos informativos, 0 falhas | `api-check-run14.log`, `api-check-run14-exit.txt` |
| `no-readback` estático + runtime gleam/glow | EXIT=0 | `no-readback-run14.log`, selftest e trace run14 |
| Controle estático `cfg(not(dev-screenshot))` | EXIT=1 esperado | `no-readback-static-negative-run14.log` |
| Testes e typecheck de `@shellkit/core` | EXIT=0; 10/10 testes | `core-test-run14*`, `core-typecheck-run14*` |
| Pin + série limpa + orçamento | Árvores idênticas; 590/600 | `integrity-final-run14.txt` |

Os avisos do `api-check` são a limitação conhecida de assinatura multilinha
(documentada em `docs/TOOLS.md`); nenhum símbolo está ausente.

## Histórico que não é prova final

- `run10-full.log`: fechamento anterior, antes da fase simultânea `all` e do
  trace gleam/glow.
- `run11-full.log`: o painel superior esquerdo da fase `all` era cinza; a sonda
  `shm=true` media somente o fundo e foi rejeitada como prova.
- `run12-full.log`: uma colisão de variável global JavaScript impediu mover a
  época depois da fase `input`; o eval passou a logar seu resultado e o hit-test
  foi encapsulado. O teste de regressão `run12-input-all.log` terminou 0.
- `run12c-all.log`: ponto único do gradiente caiu numa transição acinzentada; o
  caminho de falha antigo ainda terminou 139 no teardown.
- `run13-full.log`: `all` passou, mas a fase dmabuf isolada ainda tinha a sonda
  pontual falsa (`dmabuf-visivel-por-pixels=false`). A run14 substituiu essa
  sonda, passou a reprovar dmabuf ausente e eliminou capturas obsoletas.

Essas execuções permanecem como evidência de depuração, não como base do GO.

## Ressalvas e próxima ação

1. Vsync/jitter usam pacing artificial; medir novamente com DRM no M4.
2. Input do G3 é injetado no seat e usa matriz manual; **S6 é o próximo spike**
   para roteamento shell/cliente, hit-test autoritativo, cursor e atalhos.
3. O gate runtime está provado no harness de apresentação; repetir no
   `shellkitd` quando ele existir, sem reabrir retroativamente a evidência run14.
4. A notificação de época ao embedder usa `u32`; o tipo `Epoch` interno do Servo
   continua separado.
5. Não foi adicionado fence GPU: zero corrupção medida não autoriza custo extra.

S6 e P1 seguem o **ADR-0013**: nenhum novo patch no Servo; se faltar API, parar e
pedir decisão humana. Depois de S6/P1 vem M4, que revalida T2 e mede vsync real.
