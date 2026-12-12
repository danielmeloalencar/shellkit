# Restauração atomic: propriedades imutáveis — diagnóstico e correção local

Data: 2026-12-12 · Sessão 23r · Base Smithay:
`57e69728632a5bff49a1f278d5fc1559e847e57e`.

## Veredito

**Causa do `EINVAL` na restauração atomic confirmada; correção local implementada
e testada. Reteste físico NÃO EXECUTADO; M4 continua NÃO GO.**

Este resultado não declara corrigidos o `DRM_IOCTL_DROP_MASTER = EINVAL`, o exit
8 variável do `openvt` ou as colunas duplicadas. Essas investigações continuam
independentes. Não houve mudança de apresentação, scheduling, ordem de teardown,
readback ou `glFinish`.

## Evidência física anterior, agora decodificada

As runs `tty-20261212-150434` e `tty-20261212-151607` contêm o request completo
(`Previous state`) e os ioctls da mesma execução. Ambas repetem:

```text
Failed to restore previous state. Error: Invalid argument (os error 22)
Failed to drop drm master state. Error: Invalid argument (os error 22)
```

A run `150434` terminou com `openvt` **exit 0**, apesar das duas falhas; a
`151607` terminou com **exit 8**. Portanto, exit 0 não é evidência de teardown
limpo e exit 8 não é necessário para reproduzir os dois `EINVAL`.

O decodificador em Python (stdlib, comando reproduzido no histórico da sessão)
leu os arrays do log e os campos `prop_id`, `flags` e `name` das respostas
`DRM_IOCTL_MODE_GETPROPERTY` no strace. Saída bruta completa:
`drm-immutable-request-decoding-20261212.txt`. Resumo verbatim:

```text
run=150434
objects=20 ... properties=393 sum_counts=393
immutable_occurrences=57
first_immutable=index:0 property:8 name:type flags:0xc
plane_61_property_8=('type', 12)
...
run=151607
objects=20 ... properties=393 sum_counts=393
immutable_occurrences=57
first_immutable=index:0 property:8 name:type flags:0xc
plane_61_property_8=('type', 12)
```

Os requests têm 20 objetos e 393 pares propriedade/valor. Há 57 ocorrências de
propriedades imutáveis. A primeira é a propriedade `type` (ID 8) do plane 61,
com flags `0xc`; o bit `0x4` é `DRM_MODE_PROP_IMMUTABLE`. O request rejeitado tem
`flags=0x400` (`ALLOW_MODESET`) e 20 objetos; o `DROP_MASTER` seguinte também
retorna `EINVAL` nos dois traces.

SHA-256 dos seis artefatos brutos preservados no commit `41c4ea5`:

```text
ae88c87f67e919ae07e0026a88601bec2ea7148f2168efbebb33cbf1bdd31020  tty-20261212-150434.log
1687cf35777ed69033c973fbd863fed1e0962c943dcb5c1839c81e1f921f5b7d  tty-20261212-150434.ioctl.strace
8cd3fbb9c264f3100a442a8b10729f0ad08c47d0971b0ec9536100061f88cc0a  tty-20261212-150434.metrics.json
9b6d5862b9ad2139260dae494db17e176d33bc3b6f8da1eca734dc2dca2d8bab  tty-20261212-151607.log
2644ef36298e0dee9e7cf164a175541ce4611bd5a1c40c89ada1fd91f6843984  tty-20261212-151607.ioctl.strace
c896660530745b972a0fde908787b10972c111ab4f569fb2ad9703724d94cbec  tty-20261212-151607.metrics.json
```

## Causa na fonte pinada

No Smithay pinado, `AtomicDrmDevice::new` usa `add_props` para guardar todos os
`PropertyValueSet`; `AtomicDrmDevice::drop` adicionava todos esses pares a um
`AtomicModeReq` e fazia `atomic_commit(ALLOW_MODESET, req)`. Não havia filtro por
`property::Info::mutable()`.

O `drm-rs 0.14.1` do lock expõe `property::Info::mutable()` em
`control/property.rs:84-91` e `AtomicModeReq::add_raw_property` em
`control/atomic.rs:21-58`. As assinaturas e fontes estão no API-LEDGER.

Na fonte Linux v6.12, `drm_atomic_set_property` converte uma validação falsa em
`-EINVAL`, e `drm_property_change_valid_get` retorna falso imediatamente para
`DRM_MODE_PROP_IMMUTABLE`, mesmo se o valor for igual ao snapshot. Recortes
verbatim e URLs: `linux-v6.12-drm-property-validation.txt`. Assim, os 57 pares
imutáveis explicam conclusivamente o `EINVAL` da restauração; não é necessário
supor framebuffer inválido nem alterar a sequência KMS.

## Correção local

Commit `cfa1bed02e7f00797aff27aa24d47f5caee59f3b` na branch
`shellkit/patches` de `third_party/smithay`; série exportada:

`patches/smithay/0001-drm-skip-immutable-properties-when-restoring-state.patch`
(SHA-256 `2af1f13550d95cec9aa8cba0a6a28fcf203e6fc8668658d3559897d418a0f651`).

A restauração consulta os metadados de cada propriedade e chama
`add_raw_property` somente quando `info.mutable()` é verdadeiro. Se a consulta de
metadados falhar, a propriedade não entra no request (não se presume mutável).
O erro do `atomic_commit` continua sendo propagado/logado como antes; nenhum erro
é suprimido. O snapshot completo, os valores, `ALLOW_MODESET`, a ordem
`RemoveDrmSource → ClearOutputs → DropDrmDevice → RemoveSessionSource`, o callback
libseat com `Weak` e o comportamento de `PauseSession` permanecem inalterados.

As três dependências do workspace (`shellkitd`, `shellkit-web` e
`shellkit-compositor`) apontam para `third_party/smithay`; `referecias/smithay`
continua intacta. Medição sob ADR-0012:

```text
1 file changed, 60 insertions(+), 9 deletions(-)
```

Nenhum patch novo no Servo; ADR-0013, ADR-0016 e ADR-0017 preservados.

## Regressão red/green

O teste opera no `AtomicModeReq` real, sem simular aceite do kernel ou hardware.
Com a adição incondicional antiga recriada somente no clone descartável de
verificação, o teste vermelho mostra a propriedade imutável no request:

```text
left: "AtomicModeReq { objects: [61], count_props_per_object: [1], props: [property::Handle(8)], values: [1] }"
right: "AtomicModeReq { objects: [], count_props_per_object: [], props: [], values: [] }"
test result: FAILED. 0 passed; 1 failed; ... 81 filtered out
```

Bruto: `drm-immutable-restore-smithay-test-red-20261212.log`.

Comando verde:

```bash
source tools/env.sh
CARGO_TARGET_DIR="$SMITHAY_TARGET_DIR" cargo test \
  --manifest-path third_party/smithay/Cargo.toml -p smithay --lib restore_ -- --nocapture
```

Saída:

```text
running 2 tests
test backend::drm::device::atomic::tests::restore_skips_immutable_properties ... ok
test backend::drm::device::atomic::tests::restore_keeps_mutable_properties ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 80 filtered out
```

Bruto: `drm-immutable-restore-smithay-tests-green-20261212.log`.

## Integridade da série e gates locais

Aplicação com `git am` em clone limpo do pin produziu diff binário idêntico ao
clone de trabalho; ambos os clones ficaram limpos após a verificação:

```text
2af1f13550d95cec9aa8cba0a6a28fcf203e6fc8668658d3559897d418a0f651  patches/smithay/0001-drm-skip-immutable-properties-when-restoring-state.patch
3a15c7115180156078d21914510d233059195613cbcec914315c656f59cd7ab7  -  # third_party/smithay
3a15c7115180156078d21914510d233059195613cbcec914315c656f59cd7ab7  -  # clone limpo + git am
```

| Verificação | Resultado | Evidência |
|---|---|---|
| `cargo test --locked -p shellkitd` | 36 passed, 0 failed | `drm-immutable-restore-shellkitd-tests-20261212.log` |
| Build normal e `--features dev-screenshot` | exit 0 | `drm-immutable-restore-build-standard-20261212.log`, `drm-immutable-restore-build-20261212.log` |
| Clippy escopado: compositor, web lib e shellkitd bin, `-D warnings` | exit 0 | `drm-immutable-restore-clippy-scoped-20261212.log` |
| `tools/fmt-gate.sh` e fmt do Smithay | VERDE / exit 0 | `drm-immutable-restore-fmt-20261212.log`, `drm-immutable-restore-smithay-fmt-20261212.log` |
| `tools/api-check.sh --verify-ledger` | 322 ok, 157 avisos, 0 falhas | `drm-immutable-restore-ledger-20261212.log` |
| No-readback estático + runtime | VERDE; controle 2, normal 0, 531 submits | `drm-immutable-restore-no-readback-20261212.log` e logs runtime/selftest |
| `git diff --check` nos dois repositórios | exit 0 | comandos da sessão |

Uma tentativa adicional de Clippy com `dev-screenshot` e `-D warnings` reprovou
somente dois casts `u32 -> u32` preexistentes nos testes de screenshot em
`crates/shellkitd/src/main.rs:2631-2632`; bruto preservado em
`drm-immutable-restore-clippy-20261212.log`. Eles não foram alterados por esta
tarefa e não substituem o gate Clippy escopado verde acima.

Binário físico com `dev-screenshot`, reconstruído após o gate runtime sem a
feature:

```text
8ad7320b85fb4d1112b3b6058f0f60da78be059a68e5cd920490dd85cc66177c  /home/daniel/.cache/shellkit/shellkit-target/debug/shellkitd
```

## Limite e próxima ação

**Não houve execução TTY com este binário.** O patch remove a causa comprovada
do atomic `EINVAL`, mas somente a próxima run física pode confirmar o commit de
restauração. O `DROP_MASTER EINVAL` permanece aberto: o trace não contém um drop
anterior, o `SET_MASTER` inicial antecede o attach do tracer e a origem da perda
de master não foi provada. Não se deve suprimir esse erro nem alterar master por
suposição.

Após reboot, o dono deve executar **uma** vez:

```bash
SHELLKIT_SECONDS=5 RUST_LOG=smithay::backend::drm=trace SHELLKIT_TRACE_IOCTL=1 ./tools/test-tty-quick.sh
```

Preservar `.log`, `.metrics.json` e `.ioctl.strace`. Verificar separadamente:
(1) restore atomic sem `EINVAL`; (2) `DROP_MASTER` sem `EINVAL`; (3) retorno ao
console sem colunas duplicadas, relatado pelo dono. Esta run curta é diagnóstico,
não gate de latência nem aceite visual automático. Só depois dela faz sentido
testar aberturas consecutivas ou capturar o `SET_MASTER` inicial, se o drop ainda
falhar.
