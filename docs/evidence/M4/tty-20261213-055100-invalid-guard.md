# Run `tty-20261213-055100` — binário correto, guard da sonda incorreto

## O que a run prova

O binário usado tem o SHA-256 esperado para a sonda:

```text
[05:51:01] SHA256 do binário: 20e728f3b30613ed9acd147a35b2fbb86880797d814ac97885f8426c4bfb65d7
```

O filtro chegou ao processo:

```text
[05:51:01] RUST_LOG: smithay::backend::drm=trace,smithay::backend::drm::device=debug
```

O encerramento reproduziu os três erros e os logs por etapa do teardown:

```text
[m4] teardown concluído step=RemoveDrmSource
[2026-12-13T08:51:09Z DEBUG smithay::backend::drm::device::atomic] Device still active, trying to restore previous state
[2026-12-13T08:51:09Z ERROR smithay::backend::drm::device::atomic] Failed to restore previous state. Error: Invalid argument (os error 22)
[m4] teardown concluído step=DropDrmDevice
[m4] teardown concluído step=RemoveSessionSource
[2026-12-13T08:51:09Z INFO smithay::backend::drm::device::fd] Dropping device: Some("/dev/dri/card0")
[2026-12-13T08:51:09Z ERROR smithay::backend::drm::device::fd] Failed to drop drm master state. Error: Invalid argument (os error 22)
[05:51:09] shellkitd/openvt finalizado com código 8
```

O strace confirma:

```text
grep AUTH_MAGIC tty-20261213-055100.ioctl.strace  -> nenhuma linha
grep GETFB2 tty-20261213-055100.ioctl.strace      -> nenhuma linha
```

Logo, o run não mediu os IDs nem o estado de master. Ele apenas confirma que os
logs de etapa do teardown funcionam e que restore/`DROP_MASTER`/exit 8 persistem.

## Causa da sonda não executar

`setup_logging()` configura o logger global do crate `log` com
`env_logger::Env::default()`; `Servo::setup_logging` está em
`third_party/servo/components/servo/servo.rs:1305-1316`. A sonda usava
`tracing::enabled!(Level::DEBUG)`, que consulta o dispatcher do crate `tracing`
(`tracing-0.1.44/src/macros.rs:1214-1240`). Nesse processo não há subscriber do
`tracing`; os eventos existentes chegam pelo bridge `tracing` → `log`.

Portanto `debug!` emitia logs existentes, mas a guard da sonda avaliava o
dispatcher errado e permanecia falsa.

## Correção

A guard passou a usar o logger efetivamente configurado:

```rust
tracing::log::log_enabled!(tracing::log::Level::Debug)
```

`tracing` reexporta o módulo `log` em `tracing-0.1.44/src/lib.rs:1146-1148`; o
macro `log_enabled!` está em `log-0.4.35/src/macros.rs:391-404`.

O commit do Smithay foi amendado para `815e330e`; o patch exportado é
`patches/smithay/0003-drm-probe-restore-ids-and-master-state.patch`, SHA-256
`bdd378a589ba92b97c3a9313815bd4ccf6e215cd40259fd39789afa23db57bdd`.

## Verificação offline

```console
$ cargo test -j 2 --lib device::atomic --manifest-path third_party/smithay/Cargo.toml
test result: ok. 3 passed; 0 failed

$ cargo test -j 2 --lib --manifest-path third_party/smithay/Cargo.toml
test result: ok. 83 passed; 0 failed

$ cargo clippy -j 2 --lib --manifest-path third_party/smithay/Cargo.toml -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.12s

$ cargo build -j 2 -p shellkitd
Finished `dev` profile [unoptimized + debuginfo] target(s) in 23.53s
```

Binário corrigido:

```text
SHA256 = 10ac2388305e68373b99020ba28fcd84c1a01b4a14e689bf77054cedf307422a
```

Integridade da série com os três patches em clone limpo do pin:

```text
tmp clone diff SHA-256: dd2aa1558aa5d498a6563467a097f855f0ed5ce19c525ffea41beb7afe801ee7
third_party diff SHA-256: dd2aa1558aa5d498a6563467a097f855f0ed5ce19c525ffea41beb7afe801ee7
2 files changed, 182 insertions(+), 12 deletions(-)
```

A próxima run só vale para a sonda se o log reportar SHA-256
`10ac2388…7422a` e contiver as linhas `restore-probe`.
