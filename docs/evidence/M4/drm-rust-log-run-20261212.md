# Run `tty-20261212-144257` com `RUST_LOG` — 2026-12-12

## Protocolo

Depois de reiniciar o computador, o dono executou **uma** vez:

```bash
SHELLKIT_SECONDS=3 RUST_LOG=smithay::backend::drm::device::atomic=trace ./tools/test-tty-quick.sh
```

Arquivos preservados: `tty-20261212-144257.log` e `.metrics.json`. Binário
`0dd945b20e89a06d25d7be0a0610ce7283ea422bdb2d2c6f79d6d66067755bef`; commit
`5cb9a1f`.

## Resultado: INCONCLUSIVO

O log termina com:

```text
[p1] encerrado frames=182
[m4] DRM destruído com notifier da libseat presente
shellkitd/openvt finalizado com código 8
=== Fim do teste (exit code: 8) ===
```

Não contém `Previous state:`, nem `Failed to restore previous state`, nem
`Failed to drop drm master state`. Não contém evento de pausa
(`sessão pausada; DRM master liberado`).

O binário contém as strings esperadas:

```text
Previous state:
Device still active, trying to restore previous state
```

Isso **não** prova sucesso: o filtro pode não ter sido aplicado como esperado, e
não houve strace nesta run para confirmar os ioctls. Também **não** prova
restauração, porque o launcher não registrou o `RUST_LOG` recebido. Nenhum
sintoma visual foi alegado como aceite.

## Correção seguinte

O launcher agora grava `RUST_LOG` e `SHELLKIT_TRACE_IOCTL` no cabeçalho do log.
A próxima coleta deve usar o alvo mais amplo `smithay::backend::drm=trace`,
junto com strace, para confirmar o request e os retornos no mesmo momento.

A run continua diagnóstica. **M4 NÃO GO.**
