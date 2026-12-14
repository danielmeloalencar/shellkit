# M4 — validação física NVIDIA final (2026-12-14)

## Aceite relatado pelo dono

> "concluído. Tudo ocorreu perfeitamente"

Este é o aceite visual/humano da interação. Ele não altera os números abaixo.
Não houve nova execução após este relatório.

## Artefatos

Duas execuções completas apareceram, com 7 s de intervalo, embora o plano pedisse
uma única run:

| Run | Duração | Status | SHA-256 do log | SHA-256 do JSON | SHA-256 do dmesg |
|---|---:|---|---|---|---|
| `tty-20261214-012802` | 60,0028 s | exit 0 | `73461e7d5ea0942d944b91d4e231fc48f4054ada9203057b06add1864b2af6ac` | `daec527e27fe83a4bfa1d64d9bbfb0894349695567bc5171767cca076c32d086` | `4ec0383be0986bac99efb18c1c6a17ef74016e1729161fd190ed925f893e1456` |
| `tty-20261214-012909` | 60,0041 s | exit 0 | `c5c7eda49ec67a889d0d999f09899543c6012c0a7e02dd9fa73138b587cd1a79` | `8bf95322edb4724685feda0001297f3e7f3817cb0aa7ebb3c60d410ffaeef5f9` | `efa24c8c5b018230dfe8a0f32f7072c1e2f329442869bc16167f018a199c9ee7` |

Ambas usaram o binário release
`29410a421ab27b33ea66a8205a4edaf19cd765048310d1383697031f46dfd2fa`,
`SHELLKIT_DRM_DEBUG=0x10`, `SHELLKIT_TRACE_IOCTL=0` e `RUST_LOG` desdefinido.
Em ambas: `requested=0x10`, `active=16`, `restored=0`. O `.shellkitd.exit`
de cada uma contém `0`.

## Run principal `012802` — carga real

```text
GPU card0: driver=nvidia
nvidia-drm.modeset=Y
VT de origem: 3; VT livre escolhida: 1
dmabuf global v4 device=57984 formats=672
apps.launch user id=supertuxkart uid=1000 gid=1000 socket=shellkit-1
dmabuf-imported=5512
shm-imported=0
windows.maximize=5
```

Saída do JSON:

```text
duration_s=60.002757424
output 0: frames_submitted=3601 frames_presented=3599
  input p50/p95/p99 = 34.42 / 45.04 / 48.26 ms
  commit p50/p95/p99 = 37.50 / 41.69 / 42.49 ms
  jitter p50/p95/p99 = 0.0003 / 0.0373 / 0.0613 ms
  frames_lost=1, source=vblank_timestamp_count, drm_sequence_valid=false
output 1: frames_submitted=3600 frames_presented=3598
  input p50/p95/p99 = 34.43 / 44.95 / 48.18 ms
  commit p50/p95/p99 = 37.43 / 41.62 / 42.47 ms
  jitter p50/p95/p99 = 0.0003 / 0.0374 / 0.0714 ms
  frames_lost=1, source=vblank_timestamp_count, drm_sequence_valid=false
```

## Repetição `012909`

```text
dmabuf-imported=582
shm-imported=50
windows.maximize=0
output 0: input p95=43.90 ms; commit p95=45.66 ms
output 1: input p95=43.83 ms; commit p95=45.58 ms
frames_lost=1 em cada saída, source=vblank_timestamp_count
```

A repetição teve menos carga de cliente e não exercitou maximize; por isso a
run `012802` é a referência técnica da medição com carga real.

## Teardown e kernel

Em ambas as runs, o encerramento seguiu a ordem do ADR-0018 sem restore alheio:

```text
teardown concluído step=RemoveDrmSource
master liberado antes da VT; restore de FB alheio desativado
teardown concluído step=PauseDrmDevice
teardown concluído step=ClearOutputs
DRM destruído com notifier da libseat presente
teardown concluído step=DropDrmDevice
retorno para VT3 solicitado via libseat
teardown concluído step=ReturnVt
teardown concluído step=RemoveSessionSource
shellkitd finalizado com código 0; openvt não executa change_vt no retorno
=== Fim do teste (exit code: 0) ===
```

Varredura dos dois dmesg:

```text
012802: EINVAL=0, restore_failed=0, drop_master_failed=0
012909: EINVAL=0, restore_failed=0, drop_master_failed=0
```

Os logs do kernel contêm os commits atômicos normais do driver NVIDIA, sem
rejeição. A antiga cadeia `restore EINVAL → DROP_MASTER EINVAL → openvt exit 8`
não reapareceu. Isso é uma prova positiva de que a nova estratégia eliminou
esses erros, não apenas uma ausência por falta de execução.

## O que não foi provado nesta run

- **Pause/resume de VT durante a sessão:** não há `sessao pausada` nem
  `sessao reativada` em nenhum log; o retorno ao final foi via libseat, mas a
  ida/volta manual não foi registrada.
- **Drag offset:** `sample_counts.drag_offset=0` nas duas saídas; o SuperTuxKart
  não fornece a titlebar usada por essa métrica. O handoff real já foi aceito
  na run `231814` e não foi repetido aqui.
- **Prova seq-based em Intel/AMD:** permanece pendente na OQ-8 por decisão
  anterior; a NVIDIA continua com `drm_sequence_valid=false` e perdas declaradas
  por `vblank_timestamp_count`, sem sequência inventada.
- **Latência:** reprovou os dois limites, como mostrado abaixo.

## Veredito

Mecanismo: **PASSA**. Teardown limpo, master uma vez, retorno por libseat, GPU
do cliente por dmabuf, 60 s contínuos, duas saídas, perdas com origem declarada
e runtime sem readback.

Produto: **NÃO PASSA**. SPEC 6.3 / ADR-0017 fixa p95 commit→present ≤ 33,4 ms;
o alvo mais estrito pedido pelo dono era ≤ 16,67 ms. As duas runs ficaram entre
41,6 e 45,7 ms. Input→present passou (≤ 50 ms) e o jitter ficou em centésimos de
ms. Nenhum gate foi alterado e nenhum número foi maquiado.

Conforme a regra "não atingir = GO técnico com NO-GO de produto: parar, reportar
e humano decide", o M4 fica **NÃO GO**. Não houve nova execução depois do
resultado e nenhuma outra run NVIDIA deve ser feita sem decisão explícita.
