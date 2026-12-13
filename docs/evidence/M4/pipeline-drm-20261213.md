# M4 — pipeline DRM `pending + queued`

Data: 2026-12-13 · Status: **IMPLEMENTADO E TESTADO OFFLINE; LATÊNCIA FÍSICA NÃO MEDIDA**.

## Mudança

O Shellkit não usa mais `pending_flag` nem `Shell::wait_flip`.

Por CRTC, `pipeline_depth` limita:

```text
0 = nenhum frame
1 = um flip pendente
2 = um flip pendente + um próximo frame enfileirado
```

Com profundidade 1, o próximo render chama `queue_buffer`. A fonte do
`GbmBufferedSurface` (`third_party/smithay/src/backend/drm/surface/gbm.rs:290-331`)
prova que ele guarda `queued_fb` sem submeter outro flip. No evento do flip N,
`frame_submitted` promove N e chama `submit()` para N+1; a profundidade volta a 1.

Com profundidade 2, o Shellkit não sobrescreve `queued_fb`. Input/commit ficam
em `pending_input_ns`/`pending_commit_ns` por saída até haver vaga, evitando
perder a associação da métrica quando uma das saídas está cheia.

`queued_ns` mede entrada na fila GBM, não a submissão KMS de um frame que ficou
`queued_fb`. Os logs foram renomeados para `queue_to_flip_ms` e
`commit_to_queue_ms`; `commit_to_present_ms` continua terminando no timestamp
real do flip.

## Loop e callbacks

- Com capacidade, o loop DRM faz `dispatch(Duration::ZERO)` e pode renderizar
  N+1 enquanto N está pendente.
- Com todas as saídas cheias, faz `dispatch(refresh_interval)` e acorda por DRM,
  input, libseat ou commit Wayland. Não espera especificamente o flip do frame
  que acabou de renderizar.
- DRM envia `wl_callback.done` somente depois de `frame_submitted` no evento de
  vblank (`presented_count`), não ao enfileirar. Nested mantém callbacks pós-submit.

## Verificação executada

```text
$ cargo test -p shellkitd --bin shellkitd
...
test session::tests::pipeline_permite_um_frame_a_frente_e_libera_no_flip ... ok
...
test result: ok. 37 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

O teste cobre `0→1→2`, rejeita capacidade em 2 e libera `2→1→0` nos flips.
`rustfmt` e `git diff --check` também passaram. Log bruto:
`pipeline-shellkitd-tests-20261213.log`.

## Limite da evidência

Nenhuma TTY foi executada com o pipeline. Ausência de `EBUSY`, cadência,
commit→present p95 ≤ 16,67 ms e comportamento pause/resume dependem da única
validação física. Não há melhoria de latência reivindicada antes desse dado e
nenhum gate foi alterado: ADR-0017/SPEC 6.3 permanecem; 1 frame é o alvo mais
estrito pedido pelo dono.
