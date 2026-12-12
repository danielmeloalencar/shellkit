# Análise do trace `tty-20261212-125543` — 2026-12-12

## Execução

O dono executou uma única abertura com `SHELLKIT_SECONDS=10` e
`SHELLKIT_TRACE_IOCTL=1`, usando o launcher do commit `c4b948b` e o binário
`0dd945b20e89a06d25d7be0a0610ce7283ea422bdb2d2c6f79d6d66067755bef`.
O log confirma `strace: Process 3374 attached`; não houve aviso de tracer
incompleto. O tracer terminou com `+++ exited with 0 +++`; o `openvt` e o launcher
terminaram com código 8, como nas runs anteriores.

Arquivos brutos preservados:

- `tty-20261212-125543.log`;
- `tty-20261212-125543.metrics.json`;
- `tty-20261212-125543.ioctl.strace` (7.966 linhas).

## Fatos estabelecidos pelo trace

Os dois commits de limpeza das superfícies foram aceitos:

```text
12:55:56.490596 ioctl(9</dev/dri/card0>, DRM_IOCTL_MODE_ATOMIC,
  flags=0x400, count_objs=3, ...) = 0
12:55:56.590249 ioctl(9</dev/dri/card0>, DRM_IOCTL_MODE_ATOMIC,
  flags=0x400, count_objs=3, ...) = 0
```

A restauração do estado anterior, com 20 objetos, foi rejeitada:

```text
12:55:56.639810 ioctl(9</dev/dri/card0<char 226:0>>, DRM_IOCTL_MODE_ATOMIC,
  "\x00\x04\x00\x00\x14\x00\x00\x00\x50\x34\x9c\x07\x63\x55\x00\x00
   \x40\x0d\xd5\x07\x63\x55\x00\x00\xd0\x32\x4d\x08\x63\x55\x00\x00
   \xb0\x5b\x63\x08\x63\x55\x00\x00..." => ...) = -1 EINVAL (Argumento inválido)
```

`0x400` é o campo de flags `ALLOW_MODESET` e `0x14` é `count_objs=20`, conforme o
layout consumido pelo `atomic_commit` já registrado. O log do Smithay no mesmo
instante é `Failed to restore previous state`.

A liberação de master também foi rejeitada:

```text
12:55:56.662577 ioctl(9</dev/dri/card0<char 226:0>>,
  DRM_IOCTL_DROP_MASTER, 0) = -1 EINVAL (Argumento inválido)
```

Esses são os únicos dois EINVAL das 7.966 linhas. O trace começa após a abertura
do DRM e não contém o `SET_MASTER` inicial; portanto ele não prova, sozinho, se o
master foi perdido durante a execução. Também não expõe os arrays apontados pelo
`drm_mode_atomic`: apenas seus ponteiros são exibidos. Ainda não se pode
identificar a propriedade inválida nem afirmar que o EINVAL atomic significa
perda de master.

As métricas desta run curta sob tracing não são usadas como novo aceite ADR-0017.
`frames_lost` continua `null` com `drm_sequence_valid=false`; nenhuma perda foi
convertida em zero.

## Diagnóstico seguinte, sem mudar o KMS

O código pinado já emite o request completo antes do commit:

```rust
// referecias/smithay/src/backend/drm/device/atomic.rs:271-272
trace!("Previous state: {:?}", req);
if let Err(err) = self.fd.atomic_commit(AtomicCommitFlags::ALLOW_MODESET, req) {
```

`Servo::setup_logging` constrói `EnvLoggerBuilder::from_env(Env::default())`
(`referecias/servo/components/servo/servo.rs:1180-1191`). O launcher foi ajustado
apenas para encaminhar `RUST_LOG` pelo `sudo`/`openvt`; o binário e a sequência
KMS permanecem inalterados.

Conforme solicitado pelo dono, o computador deve ser **reiniciado antes** da
próxima coleta. Depois do boot, executar uma única vez:

```bash
SHELLKIT_SECONDS=3 RUST_LOG=smithay::backend::drm::device::atomic=trace ./tools/test-tty-quick.sh
```

Não habilitar `SHELLKIT_TRACE_IOCTL` nesta rodada: o objeto necessário já é
impresso pelo Smithay. Preservar o novo `.log` e `.metrics.json`. Esta continua
sendo uma coleta diagnóstica, não aceite. **M4 NÃO GO.**

Verificação local da alteração do launcher:

```text
$ bash -n tools/test-tty.sh tools/test-tty-quick.sh
$ git diff --check
# ambos: exit 0, sem saída
$ tools/api-check.sh --verify-ledger
api-check: 320 ok, 154 aviso(s), 0 falha(s)
```

A saída completa do ledger está em `drm-rust-log-ledger-20261212.txt`. A coleta
com `RUST_LOG` ainda é **NÃO EXECUTADA**.
