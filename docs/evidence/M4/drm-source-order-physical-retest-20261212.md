# Reteste físico da ordem dos notifiers — 2026-12-12

## Protocolo informado pelo dono

O computador foi reiniciado **antes do par de testes** para eliminar contaminação
por execuções anteriores. Depois do reboot, `./tools/test-tty-quick.sh` foi
executado duas vezes consecutivas, sem reboot entre elas. O agente não executou
TTY autonomamente.

Commit: `8e8f9cc11efcf83b0d413548f5a34f40a4ad49a0`.
Binário nas duas runs:
`0dd945b20e89a06d25d7be0a0610ce7283ea422bdb2d2c6f79d6d66067755bef`.
Desktop `shell.js`:
`4175fca286b4e7c06ffac86c2af644f7294e3ead119618cda8dcc2eba6ba39c8`.

## Resultado: REPROVADO nas duas

| Run | Ordem executada | Restauração KMS | Drop master | Launcher |
|---|---|---|---|---|
| `tty-20261212-110352` | marcador presente | `Invalid argument (os error 22)` | `Invalid argument (os error 22)` | exit 8 |
| `tty-20261212-110503` | marcador presente | `Invalid argument (os error 22)` | `Invalid argument (os error 22)` | exit 8 |

Linhas brutas:

```text
110352:50508 Failed to restore previous state. Error: Invalid argument (os error 22)
110352:50509 [m4] DRM destruído com notifier da libseat presente
110352:50510 Failed to drop drm master state. Error: Invalid argument (os error 22)
110352:50512 shellkitd/openvt finalizado com código 8
110503:49327 Failed to restore previous state. Error: Invalid argument (os error 22)
110503:49328 [m4] DRM destruído com notifier da libseat presente
110503:49329 Failed to drop drm master state. Error: Invalid argument (os error 22)
110503:49331 shellkitd/openvt finalizado com código 8
```

A mudança de EACCES para EINVAL e o marcador confirmam que a nova ordem foi
executada com o notifier libseat presente. Ela **não** comprova restauração
correta. A primeira execução após boot limpo já falha, portanto o defeito não
depende de uma execução anterior do Shellkit. Não houve relato visual explícito
sobre colunas nesta rodada; esse sintoma permanece **NÃO CONFIRMADO**, não
resolvido.

## Métricas preservadas

Não houve mudança de scheduling ou de coleta. As duas novas medições de 60 s
passaram os gates ADR-0017, mas não são apresentadas como aceite de teardown:

| Run | Saída | commit→present p95 | input→present p95 | perdas |
|---|---|---:|---:|---|
| `110352` | DP-3 | 27,147 ms | 27,038 ms | indisponíveis (`seq=0`) |
| `110352` | HDMI-A-1 | 27,304 ms | 27,546 ms | indisponíveis (`seq=0`) |
| `110503` | DP-3 | 26,778 ms | 25,050 ms | indisponíveis (`seq=0`) |
| `110503` | HDMI-A-1 | 26,825 ms | 25,305 ms | indisponíveis (`seq=0`) |

`drag_offset` não foi amostrado. Nenhuma perda foi convertida em zero.

## Diagnóstico seguinte

O erro agora ocorre no `AtomicDrmDevice::drop`, no commit `ALLOW_MODESET` que
reaplica as propriedades capturadas na abertura
(`referecias/smithay/src/backend/drm/device/atomic.rs:238-276`). A limpeza das
superfícies não emitiu `Unable to clear state`. Ainda não está provado se o
EINVAL vem de uma propriedade/blob do estado anterior ou de perda de master;
não se deve inventar outra sequência KMS nem reintroduzir `pause()` no shutdown.

**M4 continua NÃO GO.** O próximo passo é obter diagnóstico do commit/ioctl que
retorna EINVAL antes de alterar novamente o teardown.
