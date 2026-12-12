# Restauração atomic: `DPMS` legado — reteste, diagnóstico e correção local

Data: 2026-12-12 · Sessão 23s · Base Smithay:
`57e69728632a5bff49a1f278d5fc1559e847e57e`.

## Veredito

**PARCIAL: o filtro de imutáveis funcionou no request físico, mas não era a única
causa do `EINVAL`. A run `175249` prova uma segunda causa, `DPMS` via atomic
UAPI; o patch local seguinte a remove, com red/green e gates locais verdes.
Reteste físico com o novo binário NÃO EXECUTADO; M4 continua NÃO GO.**

`DRM_IOCTL_DROP_MASTER = EINVAL`, openvt exit 8 e colunas duplicadas continuam
investigações separadas. O estado visual do console após `175249` não foi
relatado. Não houve alteração de apresentação, scheduling, ordem de teardown,
sequência KMS, readback ou `glFinish`.

## Reteste físico da correção de imutáveis

A run pós-reboot `tty-20261212-175249` executou uma vez, durante 5,002 s, no
commit shellkit `a83fb276a1406765f6f256d06301872e7893c7e5`, com o binário
correto:

```text
8ad7320b85fb4d1112b3b6058f0f60da78be059a68e5cd920490dd85cc66177c
RUST_LOG=smithay::backend::drm=trace
SHELLKIT_TRACE_IOCTL=1
```

Ela confirma 296 frames submetidos por saída; output 0 apresentou 295 e output 1
apresentou 296. As duas saídas mantêm `frames_lost: null`,
`drm_sequence_valid: false` e `jitter_source: "vblank_timestamps"`. A run curta
sob strace não é gate de latência nem aceite visual.

O request de restauração agora tem 20 objetos e **324** propriedades, contra 393
nas runs anteriores: exatamente 69 ocorrências imutáveis foram removidas e
nenhuma propriedade mutável foi perdida nessa comparação. Apesar disso, o log e
o strace da mesma execução repetem:

```text
Failed to restore previous state. Error: Invalid argument (os error 22)
ioctl(9</dev/dri/card0<char 226:0>>, DRM_IOCTL_DROP_MASTER, 0) = -1 EINVAL
shellkitd/openvt finalizado com código 8
```

Portanto, a explicação anterior “57 imutáveis são a causa do `EINVAL`” era
incompleta. O resultado físico não foi reescrito nem contado como sucesso.

SHA-256 dos artefatos brutos:

```text
53af627ed55577b7f013c51bbd7e65a290c2430fc1ce5c8a539b1d7a18b81ba2  tty-20261212-175249.log
419dfa972abde428581fb95b52fe2a76e5c16c50a4d829aee5190af585079b64  tty-20261212-175249.ioctl.strace
5e43122c741968d169d4d3c91969fe1fd24bd4497c14a0ecebe1a18105fc45f0  tty-20261212-175249.metrics.json
```

## Decodificação correta e segunda causa

O decodificador associa os arrays `objects`, `count_props_per_object`, `props` e
`values` do `Previous state` às respostas `DRM_IOCTL_MODE_GETPROPERTY`. A saída
completa das propriedades sem o bit `ATOMIC` está em
`drm-non-atomic-request-decoding-20261212.txt`.

Os 20 objetos são **12 planes, quatro CRTCs e quatro conectores**. Não há objetos
framebuffer no request; uma leitura anterior que tratou os conectores
`138/143/147/151` como framebuffers estava errada e foi descartada. Há zero
propriedades imutáveis e quatro ocorrências de:

```text
object=138 property=2 name='DPMS' flags=0x8 value=0
object=143 property=2 name='DPMS' flags=0x8 value=0
object=147 property=2 name='DPMS' flags=0x8 value=0
object=151 property=2 name='DPMS' flags=0x8 value=0
```

Na fonte Linux v6.12, `drm_atomic_connector_set_property`, linhas 688–695,
rejeita deliberadamente escrita atômica de `DPMS` com `-EINVAL`; o comentário diz
que ela só pode ser feita pela legacy UAPI. Não existe exceção para valor
inalterado. Recorte verbatim e URL:
`linux-v6.12-drm-property-validation.txt`.

Há 176 ocorrências sem o bit `ATOMIC`, mas ele **não** foi adotado como filtro
geral. O driver NVIDIA aceita em page flips propriedades como `rotation` sem esse
bit; removê-las todas mudaria estado restaurado sem necessidade comprovada. A
correção mínima é contra o `DPMS` explicitamente proibido pelo kernel.

## Referência Domicile

Domicile `ec60250600c9ef1529157184939dd8f70502c6c2` foi consultado como
referência de comportamento, não como autoridade de assinatura Smithay.
`DrmModeset::~DrmModeset` apenas remove o observer e `Relight` força nova leitura
e modeset após retomada; não há restauração whole-device equivalente ao
`AtomicDrmDevice::drop`. O caminho físico usa Chromium Ozone/logind, que detém
DRM master, enquanto shellkit usa Smithay/libseat. Nenhuma mudança de lifecycle
foi copiada ou adotada.

Fontes: `referecias/domicile/platform/core/engine/src/ui/ozone/platform/drm/domicile/drm_modeset.cc:173-213`,
`docs/TTY-SESSION.md` e patches Domicile `0131`/`0034`, já registrados na
investigação anterior.

## Correção local

Commit Smithay `1271a70068510f7e8bc8097649a287745e0592bb` na branch
`shellkit/patches`; patch exportado:

```text
patches/smithay/0002-drm-skip-legacy-dpms-when-restoring-state.patch
SHA-256 d5388b41bff995a924e77db4bd943d9d7a77c8c7117f2080fd0d1aed3a74507b
```

No `Drop`, a mesma consulta `get_property` agora retém somente propriedades
mutáveis que não sejam o `DPMS` legado (`info.name().to_bytes() == b"DPMS"`).
Falha na consulta continua excluindo a propriedade. Nenhum erro do commit é
suprimido. Snapshot, demais valores, `ALLOW_MODESET`, framebuffer/blob handling,
ordem `RemoveDrmSource → ClearOutputs → DropDrmDevice → RemoveSessionSource` e
`PauseSession` permanecem inalterados.

A transformação offline do request físico, registrada em
`drm-dpms-request-transformation-20261212.txt`, é:

```text
input_properties=324
immutable_occurrences=0
dpms_removed=4
output_properties=320
only_dpms_removed=True
all_remaining_mutable=True
all_remaining_values_unchanged=True
```

A série `0001` + `0002` mede **1 arquivo, 73 inserções e 9 deleções** em Rust,
sob ADR-0012. Nenhum patch Servo foi adicionado; ADR-0013, ADR-0016 e ADR-0017
permanecem preservados.

## Regressão red/green

Comando:

```bash
source tools/env.sh
CARGO_TARGET_DIR="$SMITHAY_TARGET_DIR" cargo test \
  --manifest-path third_party/smithay/Cargo.toml -p smithay --lib restore_ -- --nocapture
```

Antes da condição `!legacy_dpms`, o teste novo falhou porque `DPMS` ainda entrava
no request:

```text
left: "AtomicModeReq { objects: [61], count_props_per_object: [1], props: [property::Handle(8)], values: [1] }"
right: "AtomicModeReq { objects: [], count_props_per_object: [], props: [], values: [] }"
test result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 80 filtered out
```

Bruto: `drm-dpms-restore-smithay-test-red-20261212.log`.

Depois da correção:

```text
running 3 tests
restore_keeps_mutable_properties ... ok
restore_skips_immutable_properties ... ok
restore_skips_legacy_dpms ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 80 filtered out
```

Bruto: `drm-dpms-restore-smithay-tests-green-20261212.log`. O teste opera no
`AtomicModeReq` real; não simula aceite do kernel nem hardware.

## Gates locais e integridade

| Verificação | Resultado | Evidência |
|---|---|---|
| Smithay lib completo | 83 passed, 0 failed | `drm-dpms-restore-smithay-all-tests-20261212.log` |
| `cargo test --locked -p shellkitd` | 36 passed, 0 failed | `drm-dpms-restore-shellkitd-tests-20261212.log` |
| Builds normal e `--features dev-screenshot` | exit 0 | `drm-dpms-restore-build-standard-20261212.log`, `drm-dpms-restore-build-dev-screenshot-20261212.log` |
| Clippy escopado: compositor, web lib e shellkitd bin, `-D warnings` | exit 0 | `drm-dpms-restore-clippy-scoped-20261212.log` |
| `tools/fmt-gate.sh` e fmt do Smithay | VERDE / exit 0 | `drm-dpms-restore-fmt-20261212.log`; comando da sessão |
| `tools/api-check.sh --verify-ledger` | 322 ok, 157 avisos, 0 falhas no código; 325 ok, 157 avisos, 0 falhas após as entradas novas | `drm-dpms-restore-ledger-20261212.log` e `drm-dpms-restore-ledger-final-20261212.log` |
| No-readback estático + runtime | VERDE; controle 2, normal 0, 506 submits | `drm-dpms-restore-no-readback-20261212.log` e logs runtime/selftest |
| `git diff --check` nos dois repositórios | exit 0 | comandos da sessão |

A aplicação dos patches `0001` e `0002`, nessa ordem, em clone limpo do pin
produziu diff binário idêntico ao clone de trabalho (`cmp` exit 0):

```text
9248c55df5a3b29c33d1c0794e962ac7490cf86070ac87d94213b962ef003991  working.diff
9248c55df5a3b29c33d1c0794e962ac7490cf86070ac87d94213b962ef003991  reapplied.diff
```

Bruto: `drm-dpms-restore-series-integrity-20261212.txt`.

Binário físico final, reconstruído com `dev-screenshot` após o gate runtime sem
a feature:

```text
048683f883379ddca07c85a7ea7b1824b5541d91893be232bb7a146ba83123cb  /home/daniel/.cache/shellkit/shellkit-target/debug/shellkitd
```

## Limite e próxima ação

**Nenhuma TTY foi executada com o patch `1271a700`.** A remoção de `DPMS` elimina
uma rejeição comprovada, mas só uma run física pode provar que o commit inteiro
passa; blobs/framebuffers e validação do driver não foram presumidos resolvidos.
O `DROP_MASTER EINVAL` permanece sem causa provada: o `SET_MASTER` inicial ainda
antecede o attach do tracer. Exit 8 e colunas não são declarados corrigidos.

Após reboot, o dono deve executar **uma** vez:

```bash
SHELLKIT_SECONDS=5 RUST_LOG=smithay::backend::drm=trace SHELLKIT_TRACE_IOCTL=1 ./tools/test-tty-quick.sh
```

Preservar `.log`, `.metrics.json` e `.ioctl.strace`. Conferir separadamente:
(1) request com 320 propriedades e sem `DPMS`; (2) restore atomic sem `EINVAL`;
(3) `DROP_MASTER` sem `EINVAL`; (4) retorno ao console sem colunas duplicadas,
relatado pelo dono. Esta run é diagnóstico, não gate de latência nem aceite visual
automático. Só depois faz sentido testar execuções consecutivas ou capturar o
`SET_MASTER` inicial se o drop ainda falhar.
