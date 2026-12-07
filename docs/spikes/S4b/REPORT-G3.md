# S4b/G3 — relatório de execução (GO)

Data: 2026-12-07 (UTC) · Veredito: **GO para o gate G3/M3**, com as ressalvas
explicitadas abaixo (pacing artificial, input sintético e `no-readback` runtime).

A execução de referência é `docs/evidence/S4b-g3/run10-full.log`, com
`run10-exit.txt = 0`, comando:

```sh
rm -f /run/user/1000/shellkit-g3-0
.target/release/examples/g3-harness shm dmabuf soak epoch input
```

O harness é `crates/shellkit-web/examples/g3-harness.rs`; o cliente/produtor é
`crates/shellkit-web/examples/g3-input-client.rs`. Nenhuma janela, captura ou
saída foi simulada. Não foi compilada variante customizada do Weston.

## Resultado por invariante

| Medição (PLAN-g3 / SPEC 5.3) | Veredito | Evidência bruta (`docs/evidence/S4b-g3/`) |
|---|---|---|
| Composição de app real via SHM | **GO** | `run10-full.log`: `shm-imported ... kind` implícito SHM, `shm-stats commits=30 ... kind=shm`; `client-shm.stderr.log` registra `wl_keyboard`/`wl_pointer`; `g3-shm.png` mostra `foot` com o comando digitado; `foot-keyboard-response commits=3->26 delta=23`. |
| Resposta a teclado e ponteiro no app real | **GO** | `foot-keyboard-texto="echo shellkit-input-ok\n"`; `wl_keyboard#12.key` em `client-shm.stderr.log`; `wl_pointer#14.enter/button` no mesmo log; `g3-foot-selection.png` mostra a seleção produzida pelo arrasto sob `transform`. |
| Zero-copy dmabuf | **GO** | `weston-simple-dmabuf-egl` sem variante customizada: `dmabuf global criado (formatos=672)`, `dmabuf-imported@7576 ... size=256x256 y_inverted=false`, `dmabuf-stats commits=329 ... kind=dmabuf`, `g3-dmabuf.png` com gradiente na orientação correta. A prova é distinta da do `foot`, que é SHM. |
| Guarda GPU: 1.000 commits, três buffers, corrupção e fds | **GO** | `run10-full.log`: `soak-CLIENTE drained=true commits=1000 callbacks=1000 releases=999 corrupcao=0 corruption_lines=0 max_pending=1 fds_cliente_estaveis=true release_antes_unlock=0`; `client-stress.stdout.log` com `DRAINED ... elapsed_ms=...`. Produtor usa três buffers SHM, reescrita somente após `wl_buffer.release` e um commit por `wl_callback.done`, com checksum/padrão por sequência. Amostragem `sample@...`: fds do harness 63→63 e RSS 247564→252828 kB em 60 s, sem crescimento ilimitado. Nenhum fence novo foi adicionado porque não houve corrupção. |
| Ciclo de vida release/drop | **GO** | `release@` do harness sempre precedido por `unlock@`; contagem cruzada `release_antes_unlock=0`, correlacionando a sequência do cliente (`client-stress.stdout.log`) com `unlocked_sequences` do provider. Cada geração possui um `ExternalImageId` próprio; a antiga só é solta quando a display list compatível foi instalada e não há locks pendentes. |
| Época enforced por pixels | **GO** | `run8b-epoch.log` e `run10-full.log`: azul inicial `[32,64,220]`; imagem vermelha publicada na época 4323 com a lista instalada em 4233; captura intermediária com lista em 4248 ainda azul; após a lista atingir 4343, captura vermelha `[220,32,64]`. `epoch-VEREDICTO ENFORCED`. O update futuro fica em `deferred_external_images` e entra na mesma `Transaction` da display list raiz compatível; não é conclusão baseada só em logs. |
| Loop fundido, animação e RPC sem stall | **GO** | `soak-anim ... animando=true` (matrizes CSS diferentes), `soak-RPC n=119 p50=0.33ms p99=0.63ms max=18.92ms`. `frame_done@... label=client-stress callbacks=1` aparece depois de `present@...`, nunca no commit; `max_pending=1` e cliente sem busy-loop. |
| Jitter e presents em 60 s | **REGISTRADO** | `FASE soak-60s: submits=3366 commits=1000 p50=1.05ms p95=5.48ms p99=8.05ms tardios=24`. Números com pacing artificial de 60 Hz (sem vsync físico no compositor aninhado); comparáveis aos do S3, não são número de produção. |
| Input ≤ 1 px sob `rotate(4deg) scale(1.05)` | **GO** | `input-point` centro e quatro cantos com `erro=0.00px`, `input-VEREDICTO max_erro=0.00px (≤1px OK)`, `input-hittest ... resultado=client-input`. Cliente sintético de `wl_pointer`; a inversão manual da matriz é aceita apenas para medir o demo. **S6** substituirá isso pelo hit-test do layout/geometria autoritativa; este gate não prova S6. |
| Ausência de hole-punch e readback no caminho de apresentação | **GO (estático)** | `no-readback-run10.log`: VERDE estático; único `take_screenshot` sob `dev-screenshot`, usado apenas pelas capturas de evidência. O runtime continua sem gate até existir `shellkitd` (ressalva já registrada no projeto). |

## Correção no patch set do Servo

O teste de época mostrou inicialmente que `txn.update_image` adiado sozinho não
impedia a inversão: o provider podia trocar a textura de um mesmo
`ExternalImageId`, e o cenário antigo voltaria a amostrar o conteúdo novo. O
quinto patch corrige o caminho completo:

- `CrossProcessPaintApi::update_external_image` cria
  `ImageUpdate::UpdateExternalImage(WebViewId, ..., Epoch)`.
- `Painter` retém updates futuros em `deferred_external_images` e os aplica na
  mesma transação da display list raiz compatível.
- `PipelineDetails::installed_display_list_epoch` registra a época realmente
  instalada, distinta da época otimista usada por screenshots.
- `WebViewDelegate::notify_display_list_installed` entrega essa época ao
  embedder, e `Servo::next_embedder_external_image_id` permite um ID por geração
  de textura, para que a cena antiga continue referenciando a textura antiga.

Série versionada em `patches/servo/0001..0005`, SHA-256 em
`series-sha256-run9.txt`. Aplicação em clone limpo da base pinada:
`preflight-run9.log`, terminando em `d956208b9612adb4f62ae8d95d717b2c181da16d`.
HEAD de trabalho: `6dbc35c717385135a91c72ba4a5d889565484018`. Orçamento ADR-0012:
`patch-series-run9.txt` → **590 inserções/600**, sem estouro. Nenhum contato
upstream (ADR-0010) e nenhuma alteração em `referecias/`.

## Gates

| Gate | Resultado | Evidência |
|---|---|---|
| Build release dos dois exemplos | EXIT=0 | `build-run10.log` |
| Suíte G3 completa | EXIT=0 | `run10-full.log`, `run10-exit.txt` |
| `cargo test --workspace -j 2` | EXIT=0 | `cargo-test-run10.log`, `cargo-test-run10-exit.txt` |
| `cargo clippy --workspace --all-targets -j 2` | EXIT=0 | `clippy-run10.log`, `clippy-run10-exit.txt` |
| `tools/fmt-gate.sh` | EXIT=0 | `fmt-gate-run10b.log`, `fmt-gate-run10b-exit.txt` |
| `tools/api-check.sh --verify-ledger` | 201 ok, 84 avisos informativos de assinatura, 0 falhas | `api-check-run10.log`, `api-check-run10-exit.txt` |
| `tools/evidence/no-readback.sh` | VERDE estático | `no-readback-run10.log`, `no-readback-run10-exit.txt` |
| Testes e typecheck de `@shellkit/core` | EXIT=0 | `core-test-run10.log`, `core-typecheck-run10.log` |

As 84 assinaturas sinalizadas pelo `api-check` são avisos de limite do gate
(documentado em `docs/TOOLS.md`); nenhum símbolo está ausente e o gate termina
com 0 falhas.

## Ressalvas e próximo marco

1. Vsync/jitter medidos com pacing artificial; repetir no compositor real (M4).
2. Input é injetado no seat, não físico; S6 fará hit-test autoritativo.
3. `no-readback` runtime depende de `shellkitd`.
4. A notificação de época ao embedder usa um `u32`; o tipo `Epoch` interno do
   Servo continua separado, como exige o ledger.
5. Não foi adicionado fence GPU: zero corrupção medida não autoriza custo extra.

Com todos os critérios acima executados, **G3 fecha como GO** e o próximo marco é
M4. Nenhuma pendência desta fase é registrada como "sucesso parcial".
