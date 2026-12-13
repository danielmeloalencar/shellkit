# M4 — mudança de estratégia de teardown (ADR-0018)

Data: 2026-12-13 · Patch Smithay: `f4478cd7` · Status: **IMPLEMENTADO E VERIFICADO OFFLINE; VALIDAÇÃO FÍSICA ÚNICA PENDENTE**.

## Run `154509`: aceite visual, mas não foi a sonda `0x10`

O dono relatou: "teste feito voltou tudo normal, responsivo". Esse aceite visual
é registrado, mas não altera os ioctls. O artefato prova:

```text
before=0
requested=0
active=0
restored=0
...
Failed to restore previous state. Error: Invalid argument (os error 22)
Failed to drop drm master state. Error: Invalid argument (os error 22)
shellkitd/openvt finalizado com código 8
```

Não existem `tty-154509.dmesg*`: a run não forneceu a rejeição interna do kernel.
Para não repetir sonda, o humano escolheu a mudança de estratégia e refinou:

- não restaurar FB/estado alheio no exit;
- liberar master antes da libseat pausar/trocar de VT;
- retorno por libseat/logind, sem `openvt` duplicado;
- restore/rearm somente no resume;
- uma única validação com `0x10`+dmesg; se falhar, PARAR + ADR/Mesa.

Decisão completa: `docs/adr/0018-teardown-kms-sem-restore-alheio.md`.

## Implementação

- Smithay `f4478cd7`: `Drop` atômico/legacy não restaura mais snapshot/FB de
  outro processo; snapshots e sondas antigas foram removidos.
- `master_owned` separa posse da capacidade `privileged`; acquire/release são
  idempotentes e suportam `pause → activate → pause → Drop`.
- Shellkit: `RemoveDrmSource → PauseDrmDevice → ClearOutputs → DropDrmDevice →
  ReturnVt → RemoveSessionSource`.
- `SHELLKIT_RETURN_VT` devolve a VT por libseat depois de liberar master.
- `openvt` não usa `-w`: não executa o `change_vt` de retorno que produzia exit 8.
- O status real vai para `tty-*.shellkitd.exit`; `chvt` só ocorre como emergência
  se não houve teardown libseat. O PID temporário fica no diretório de evidência
  e é removido, evitando criar `/tmp/opencode` root-owned em runs futuras.

Série final: somente
`patches/smithay/0001-drm-leave-KMS-restore-to-the-session-owner.patch`.
As sondas/filtros `0001`–`0003` anteriores foram retirados da série.

## Verificação executada

```text
$ bash -n tools/test-tty.sh tools/test-tty-quick.sh
(sem saída; exit 0)

$ source tools/env.sh && CARGO_TARGET_DIR="$SMITHAY_TARGET_DIR" \
  cargo check --manifest-path third_party/smithay/Cargo.toml -p smithay --lib
    Checking smithay v0.7.0 (/home/daniel/shellkit/third_party/smithay)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.93s
(exit 0)

$ CARGO_TARGET_DIR="$SMITHAY_TARGET_DIR" cargo test \
  --manifest-path third_party/smithay/Cargo.toml -p smithay --lib \
  --no-default-features --features backend_drm
...
test backend::drm::device::fd::tests::master_pause_resume_and_drop_are_idempotent ... ok
...
test result: ok. 49 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ cargo test -p shellkitd --bin shellkitd
...
test session::tests::teardown_libera_master_e_retorna_vt_antes_de_liberar_a_sessao ... ok
test session::tests::retomada_rearma_modeset_antes_de_liberar_frames ... ok
...
test result: ok. 36 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Integridade da série, aplicada num clone limpo do pin e comparada byte a byte ao
diff de trabalho:

```text
$ git clone --quiet --no-hardlinks referecias/smithay \
  /home/daniel/.cache/shellkit/verification/smithay-teardown-f4478cd7
$ git -C /home/daniel/.cache/shellkit/verification/smithay-teardown-f4478cd7 \
  apply /home/daniel/shellkit/patches/smithay/0001-drm-leave-KMS-restore-to-the-session-owner.patch
$ cmp teardown-expected.diff teardown-actual.diff
(sem saída; exit 0)

$ git -C third_party/smithay diff --shortstat <pin> -- '*.rs'
 4 files changed, 68 insertions(+), 196 deletions(-)
```

Uma tentativa de `cargo test -p smithay --lib` com todas as features falhou em
`src/xwayland/xwm/mod.rs` (E0283/E0782), fora do diff desta tarefa. Ela não é
apresentada como verde nem foi remendada; o gate DRM acima é explícito. Logs:
`teardown-smithay-tests-20261213.log` (falha XWayland),
`teardown-smithay-check-20261213.log`,
`teardown-smithay-drm-tests-20261213.log` e
`teardown-shellkitd-tests-20261213.log`.

## Pendência física obrigatória

Nenhuma run foi feita com esta implementação. A única validação NVIDIA deve
confirmar: nenhum atomic restore no exit, uma única liberação master, retorno
libseat sem exit 8, pause/resume e retorno ao nosso VT, GNOME sem tela preta e
sem colunas. Essa run também terá `drm.debug=0x10` e dmesg; se falhar, não haverá
nova tentativa NVIDIA.
