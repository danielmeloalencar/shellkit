# M4 — sequência e perdas com fonte explícita (ADR-0019)

Data: 2026-12-13 · Status: **IMPLEMENTADO E TESTADO EM UNIDADE; PROVA FÍSICA MESA PENDENTE**.

## Contrato por saída

```json
{
  "frames_lost": 2,
  "frames_lost_source": "vblank_timestamp_count",
  "drm_sequence_valid": false,
  "jitter_source": "vblank_timestamps"
}
```

- `drm_sequence`: lacuna real `wrapping_sub - 1`, inclusive wrap de `u32`.
- `vblank_timestamp_count`: intervalos de refresh sem page-flip, medidos pelos
  timestamps de flips consecutivos e o refresh real da saída.
- `none`: sem evento DRM; nested mantém `frames_lost: null`.

As duas contagens são acumuladas desde o primeiro evento. Se qualquer `seq=0`
aparece, a saída passa inteira para `vblank_timestamp_count`, sem misturar uma
série seq-based anterior com a alternativa. `drm_sequence_valid: false` continua
visível; não há contador de sequência sintético.

## Verificação executada

```text
$ cargo test -p shellkitd --bin shellkitd
...
test metrics::tests::drm_zero_sequence_counts_missed_vblanks_by_timestamps ... ok
test metrics::tests::drm_zero_sequence_invalidates_previously_counted_losses ... ok
test metrics::tests::drm_sequence_wrap_counts_real_gap ... ok
test metrics::tests::drm_sequence_gap_counts_loss_once ... ok
...
test result: ok. 38 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Casos brutos:

- `40 → 43` com intervalo 10 ms e timestamps 1,00→1,03 s: duas perdas seq-based;
- `0 → 0` nos mesmos tempos: duas oportunidades sem flip por timestamps;
- sequência válida seguida de `seq=0` e novo intervalo: toda a saída usa a fonte
  `vblank_timestamp_count`;
- `u32::MAX-1 → 1`: delta 3, duas perdas reais.

Log bruto: `metrics-shellkitd-tests-20261213.log`.

## Pendências físicas

A run `154509` manteve `seq=0`, reforçando a limitação já vista nos 7.085
eventos da run `002823`. A alternativa por timestamps precisa ser observada no
JSON da validação NVIDIA. A prova seq-based exige Mesa (VM virtio-gpu ou
Intel/AMD), com `seq != 0`, `frames_lost_source=drm_sequence` e uma lacuna real
controlada. Nenhuma dessas duas provas físicas foi executada nesta etapa.
