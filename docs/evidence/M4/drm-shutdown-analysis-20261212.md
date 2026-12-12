# Diagnóstico do encerramento DRM/KMS — 2026-12-12

## Veredito local

**CORREÇÃO IMPLEMENTADA; VALIDAÇÃO FÍSICA NÃO EXECUTADA.** Não houve teste TTY
autônomo. A run física `tty-20261212-002823` continua sendo a reprodução oficial
do defeito; nenhuma run posterior foi usada como evidência.

## Cadeia confirmada na fonte pinada

Consultas: `codegraph_codegraph_explore` no Smithay pinado
`57e69728632a5bff49a1f278d5fc1559e847e57e` e leitura do registry do crate `drm`
0.14.1. As assinaturas e referências `arquivo:linha` estão em `docs/API-LEDGER.md`.

1. No encerramento antigo, `DrmBackend::drop` chamava `pause_session`.
2. `DrmDevice::pause` libera o master e marca o dispositivo como inativo, mas não
   limpa a flag `privileged` do `InternalDrmDeviceFd`.
3. O último `InternalDrmDeviceFd::drop` tenta liberar master outra vez e produz a
   mensagem exata observada: `Failed to drop drm master state. Error: ...`.
4. `AtomicDrmDevice::drop` e `LegacyDrmDevice::drop` só restauram o estado anterior
   dos CRTCs quando ainda estão ativos. A pausa antecipada no nosso `Drop`
   suprimia essa restauração, compatível com as colunas de texto multiplicadas
   relatadas pelo dono nas execuções seguintes. A relação visual ainda exige teste
   físico; não é declarada comprovada pelo código.

A referência Domicile (`docs/TTY-SESSION.md:25-47`) separa perda de master na troca
de VT do encerramento/liberação dos dispositivos. Ela foi usada como comparação de
ciclo de vida, não como justificativa para copiar ioctls ou mudar o backend.

## Origem do exit 8

`dpkg-query -S /usr/bin/openvt` identificou `kbd`; `openvt --version` informou
2.7.1. A fonte `legionus/kbd` tag `v2.7.1`, arquivo `src/openvt.c:459-475`, mostra
que o exit 8 pertence ao próprio `openvt`: falha em `change_vt` ao voltar à VT
original ou em `VT_DISALLOCATE`. Trecho bruto obtido com:

```sh
curl -fsSL https://raw.githubusercontent.com/legionus/kbd/v2.7.1/src/openvt.c \
  | nl -ba | tail -n 65
```

Saída: `openvt-exit-8-v2.7.1.txt`. Não existe `exit(8)` no `shellkitd` ou no Servo
pesquisado; o launcher propaga o status do `openvt`.

## Correção e teste de regressão

`shutdown_session` suspende o input e bloqueia novos frames, mas não chama
`DrmDevice::pause`. A troca de VT continua usando `pause_session`, portanto o
comportamento de `PauseSession` não mudou. Com sessão ativa, o `Drop` do Smithay
pode restaurar os CRTCs e liberar master uma vez; se `PauseSession` já ocorreu, a
pausa não é repetida.

O teste `encerramento_nao_pausa_drm_antes_do_drop_restaurar_kms` cobre sessão
inicialmente ativa e inativa:

- RED antes da correção: esperado `["input:suspend"]`, obtido
  `["input:suspend", "drm:pause"]` (`drm-shutdown-test-red-20261212.log`).
- GREEN depois: `["input:suspend"]` nos dois casos
  (`drm-shutdown-test-green-20261212.log`).

## Gates locais

| Comando | Resultado bruto |
|---|---|
| `cargo test -p shellkitd` | 35 passed; 0 failed (`drm-shutdown-test-20261212.log`) |
| `cargo build -p shellkitd --features shellkit-web/dev-screenshot` | exit 0 (`drm-shutdown-build-20261212.log`) |
| `cargo clippy -p shellkitd --all-targets --features shellkit-web/dev-screenshot -- -D warnings` | exit 0 (`drm-shutdown-clippy-20261212.log`) |
| `cargo fmt -p shellkitd -- --check` | exit 0 |
| `bash tools/api-check.sh --verify-ledger` | 314 ok, 153 avisos informativos, 0 falhas (`drm-shutdown-ledger-20261212.log`) |
| `NO_READBACK_TRACE_BIN=$HOME/.cache/shellkit/shellkit-target/debug/shellkitd bash tools/evidence/no-readback.sh` | VERDE estático + runtime: controle negativo 2, caminho normal 0, 517 submits (`drm-shutdown-runtime-no-readback-20261212.log`) |
| `git diff --check` | exit 0, sem saída |

O gate runtime usou o build normal com a sonda. Depois dele, o binário de entrega
foi reconstruído com `shellkit-web/dev-screenshot`:

```text
742658b47ccc322a7dd5fe77ee7c0e43d50fec72f09cefcca7ba9906ad131359  shellkitd
```

Hash em `drm-shutdown-shellkitd-dev-screenshot-20261212.sha256`; build em
`drm-shutdown-final-build-20261212.log`.

## Aceite físico necessário

O dono deve executar **duas vezes consecutivas**, sem reboot entre elas:

```sh
./tools/test-tty-quick.sh
```

Em cada execução, aguardar o encerramento automático. Resultado esperado: retorno à
VT original, exit 0, ausência de `Failed to drop drm master state`, console sem
colunas duplicadas/multiplicadas e segunda abertura normal. Se qualquer sintoma
permanecer, conservar os novos `docs/evidence/M4/tty-*.log` e `.metrics.json` e
não declarar a correção validada.
