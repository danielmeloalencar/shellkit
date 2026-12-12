# Reteste físico e ordem dos notifiers — 2026-12-12

## Reprovação da candidata `f1b7c2e`

O dono executou duas runs consecutivas com o binário
`742658b47ccc322a7dd5fe77ee7c0e43d50fec72f09cefcca7ba9906ad131359`:

| Run | Abertura/encerramento observado |
|---|---|
| `tty-20261212-093508` | exit 8; `Failed to restore previous state: Permission denied`; `Failed to drop drm master state: Invalid argument` |
| `tty-20261212-093614` | antes da segunda abertura do compositor, três colunas de texto apareceram rapidamente na TTY; ao final repetiu EACCES, EINVAL e exit 8 |

Linhas brutas:

```text
093508:18445 Failed to restore previous state. Error: Permission denied (os error 13)
093508:18446 Failed to drop drm master state. Error: Invalid argument (os error 22)
093508:18453 shellkitd/openvt finalizado com código 8
093614:22888 Failed to restore previous state. Error: Permission denied (os error 13)
093614:22889 Failed to drop drm master state. Error: Invalid argument (os error 22)
093614:22893 shellkitd/openvt finalizado com código 8
```

**Nenhum dos três sintomas foi declarado corrigido.** Remover a pausa explícita do
`Drop` permitiu que o Smithay tentasse restaurar o KMS, mas a tentativa ocorreu sem
master. As colunas na segunda abertura são evidência de restauração ainda
incorreta, não um artefato a ignorar.

## Causa da ordem

1. `LibSeatSessionNotifier` possui o `Rc<LibSeatSessionImpl>` forte; esse interno
   contém a `Seat` e os devices (`libseat.rs:30-58`). `LibSeatSession` contém só
   `Weak`.
2. `DrmDeviceNotifier` e as superfícies possuem referências ao dispositivo DRM.
   O `AtomicDrmDevice::drop` só restaura o estado anterior quando a última
   referência interna é destruída (`atomic.rs:238-276`).
3. `RegistrationToken` do Calloop é `Copy` e **não tem `Drop`**
   (`loop_logic.rs:30-48`). O vetor `_sources` não controla a vida das fontes.
4. As fontes permanecem no event loop depois que o backend sai; guardar tokens no
   vetor não as remove. Nas runs reprovadas, a sessão/master acabou antes da
   restauração atomic, que recebeu EACCES; a liberação posterior recebeu EINVAL.
5. O callback da libseat também mantinha um `Rc<RefCell<DrmDevice>>`, impedindo o
   backend de determinar quando o dispositivo seria destruído.

## Correção candidata

- O callback da libseat usa `Weak<RefCell<DrmDevice>>`.
- O backend guarda o `LoopHandle` e os tokens das fontes libseat/DRM.
- O teardown chama explicitamente `LoopHandle::remove` na fonte DRM, limpa as
  superfícies, faz `take()` do único `Rc<DrmDevice>` forte e só então remove a
  fonte libseat.
- `ordered_teardown` torna a sequência testável; o novo teste exige
  `RemoveDrmSource → ClearOutputs → DropDrmDevice → RemoveSessionSource`.
- Não há alteração de scheduling, métricas, ADRs ou patches no Servo/Smithay.

## Gates locais da nova candidata

- `cargo test -p shellkitd`: **36 passed, 0 failed**
  (`drm-source-order-tests-all-20261212.log`).
- Build normal e com `dev-screenshot`: exit 0
  (`drm-source-order-build-runtime-20261212.log` e
  `drm-source-order-build-dev-screenshot-20261212.log`).
- Clippy `--all-targets --features shellkit-web/dev-screenshot -- -D warnings`:
  exit 0 (`drm-source-order-clippy-20261212.log`).
- `fmt-gate.sh`: VERDE (`drm-source-order-fmt-20261212.log`).
- Ledger: **317 ok, 0 falhas** (`drm-source-order-ledger-20261212.log`).
- No-readback estático+runtime: VERDE; controle negativo 2, caminho normal 0,
  539 submits (`drm-source-order-no-readback-20261212.log`).
- `git diff --check`: exit 0.
- Binário físico com `dev-screenshot`, SHA-256:
  `0dd945b20e89a06d25d7be0a0610ce7283ea422bdb2d2c6f79d6d66067755bef`
  (`drm-source-order-binary-20261212.txt`). O hash do desktop não mudou:
  `4175fca286b4e7c06ffac86c2af644f7294e3ead119618cda8dcc2eba6ba39c8`.

A validação física desta nova ordem continua **NÃO EXECUTADA** até nova ação do
dono. O próximo gate são duas chamadas consecutivas de
`./tools/test-tty-quick.sh`, sem reboot. Em ambas se exige exit 0, retorno à VT
original, segunda abertura sem colunas e nenhum `Failed to restore previous
state`/`Failed to drop drm master state`. O log deve conter o marcador
`DRM destruído com notifier da libseat presente`; sua presença confirma a ordem
executada, mas não substitui o aceite visual nem os exit codes.
