# M5 — Perfis de energia reais no QuickSettings

Data: 2026-12-16 (UTC).

## Escopo e fontes

### Domicílio (`referecias/domicile`)

- `platform/system/backlight/src/read-backlight.ts:10-20,69-95`: ordem
  `firmware → platform → raw` e nível `raw/max`, já seguidos pelo Shellkit.
- `platform/system/backlight/src/set-brightness.ts:1-5,93-110`: em hardware
  presente, a escrita deve usar logind `Session.SetBrightness` no system bus,
  assinatura `ssu`, com raw recalculado a cada leitura.
- `platform/system/backlight/src/host-backlight.ts:7-16`: UI usa nível 0–1 e o
  watch confirma a mudança.
- Busca textual por `PowerProfiles|ActiveProfile|power-profiles|power-saver|
  powerprofiles` em `referecias/domicile`, extensões ts/tsx/js/rs/cc/h: **sem
  correspondências**. Portanto a fonte para perfis de energia é o daemon real,
  não uma API inventada a partir do domicílio.

### power-profiles-daemon

Context7 `/git_gitlab_freedesktop_org/upower_power-profiles-daemon`:

- `ActiveProfile` é `s`, readwrite, no system bus e sujeito a polkit.
- `Profiles` é `aa{sv}`; cada dicionário tem `Profile` e drivers.
- Valores documentados: `power-saver`, `balanced`, `performance`.
- Nome desconhecido ou indisponível é recusado pelo daemon; AccessDenied é
  falha de autorização, não sucesso.

Fonte viva: `power-profiles-introspection-20261216.log` confirma PPD 0.30,
`ActiveProfile="performance"` e três perfis. `power-profile-active-before-20261216.log`
e `power-profiles-list-20261216.log` preservam as leituras independentes.

## Brilho: NÃO IMPLEMENTADO nesta máquina

`brightness-backlight-20261216.log` mostra `/sys/class/backlight` vazio. Não há
dispositivo para prova física de escrita. O domínio continua
`supported:false`; nenhum slider ou valor foi fabricado.

## Implementação de energia

- `read_power` lê `Profiles` e extrai somente a chave `Profile` de cada entrada.
- `active_power_profile` e `set_power_profile` usam **system bus** (antes
  usavam session bus, onde o nome não existe).
- `set_power_profile` grava e relê `ActiveProfile`; retorna o valor confirmado.
  `Failed`/`InvalidArgs` viram `Refused`; demais erros, `Unavailable`.
- RPC retorna `{accepted:true, profile:<relido>}` e `publish_power_profile`
  emite `state.set` imediato para `power/profile`.
- QuickSettings apresenta Economia, Equilibrado e Desempenho somente para ids
  reais, com `aria-pressed` do perfil confirmado, busy e erro visível.

## Verificação já executada

- `power-profiles-snapshot-20261216.json`: lista real dos três perfis e
  `active_profile=performance`.
- Teste `power_set_profile_aplica_no_daemon_quando_presente`: grava somente o
  perfil já ativo (idempotente), relê `performance`, verifica `state.set` e
  recusa perfil inexistente. **Verde**, sem alteração efetiva de estado.
- Typecheck React e **18/18**, incluindo os três botões reais.

## Aceite físico e destaque ativo

**APROVADO pelo dono**: primeiro “certo, funcionou perfeitamente” para a troca
de perfil e, depois da marcação visual, “perfeito. Aprovado”.

- `power-profiles-manual-initial-20261216.log`: RPC real confirma
  `balanced`, `power-saver` e retorno a `performance`, com snapshots do PPD.
- `power-profiles-manual-20261216.log`: snapshot inicial e ciclo
  `performance → balanced → performance`; `powerprofilesctl get` ao final
  retorna `performance`.
- O botão ativo tem fundo azul, texto branco, negrito, `✓`,
  `aria-pressed=true` e `data-shellkit-power-active=true`. O cálculo usa
  somente `power.profile === profile`; não usa `powerTarget` nem o último clique.
- O teste React “destaca o ativo do snapshot” valida `balanced` ativo e os
  outros inativos. Assim, uma mudança publicada pelo snapshot segue o mesmo
  caminho, seja originada no Shellkit ou não.

O log manual preservado mostra as mudanças via RPC `power.setProfile`. Não há
uma prova isolada de que o ciclo tenha sido feito pelo CLI externo; portanto a
sincronização externa é garantida pelo caminho snapshot/React e pelo teste,
mas não é reivindicada como um segundo aceite físico separado.

## Testes dependentes de hardware corrigidos

O dono observou que Wi-Fi/Bluetooth não podem ser presumidos sempre ligados.
Os dois testes Wi-Fi afetados foram ajustados:

- `wifi_leitura_tolera_pontos_de_acesso_obsoletos`: registra SKIP se não houver
  dispositivo, se o rádio estiver desligado ou se não existir AP real para a
  prova; não exige uma lista vazia como se fosse falha do hardware.
- `network_wifi_acoes_no_networkmanager_real`: continua verificando parâmetros
  e o toggle idempotente; somente `RequestScan` recebe SKIP quando
  `WirelessEnabled=false`. O teste nunca liga o rádio para se autoativar.

Bluetooth não ganhou skip porque os testes atuais não dependem de telefone ou
adaptador próximo: Agent1 usa objeto de teste e RPC cobre apenas parâmetros.
Descoberta, Pair e RemoveDevice físicos continuam exclusivamente manuais e
explicitamente acionados pelo dono.

## Gates finais

- `cargo test --workspace`: **VERDE, sem nenhum skip na linha de comando**;
  51 testes do shellkitd, 30 do services e todos os demais
  (`power-profiles-workspace-20261216.log`). Os SKIP de pré-condição ficam nos
  testes, com mensagens honestas quando aplicáveis.
- `bash tools/evidence/sdk-ci.sh`: **VERDE**, 21 core + 18 React
  (`power-profiles-sdk-ci-20261216.log`).
- Clippy do escopo: **VERDE** (`power-profiles-clippy-20261216.log`).
- fmt: **VERDE** (`power-profiles-fmt-20261216.log`).
- Ledger: **512 ok / 0 falhas** (`power-profiles-ledger-20261216.log`).
- No-readback estático: **VERDE** (`power-profiles-no-readback-20261216.log`);
  runtime não executado.
- `git diff --check`: limpo.
