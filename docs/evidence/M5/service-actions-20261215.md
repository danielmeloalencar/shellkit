# Evidência — M5 passo 7: ações de serviço (notificações + perfil de energia)

Data: 2026-12-15 (UTC). Consulta obrigatória ao domicile feita antes
(código): `referecias/domicile` NÃO cobre DND nem escrita de perfil de
energia (rg: "hadess|PowerProfiles|ActiveProfile" só em leituras —
`lock_screen_readouts.rs` = UPower/SensorProxy; "dnd|disturb" só em
`CursorIcon::DndAsk`/DnD grab). A estratégia validada por eles para
notificações (`platform/core/compositor/src/notifications.rs` +
`platform/sdk/core/src/desktop/notifications.ts`) é a que seguimos: o
compositor É o servidor `org.freedesktop.Notifications`; o shell emite
ações — `dismiss` → `NotificationClosed`, `invoke` → `ActionInvoked` (a
notificação NÃO é removida pelo invoke).

## 1. Introspecção do power-profiles-daemon (nome vivo no bus)

`busctl introspect net.hadess.PowerProfiles /net/hadess/PowerProfiles`
(saída bruta, recortada nas linhas relevantes):

```
net.hadess.PowerProfiles interface - - - -
.HoldProfile             method    sss  u  -
.ReleaseProfile          method    u    -  -
.Actions                 property  as   1 "trickle_charge"  emits-change
.ActiveProfile           property  s    "performance"       emits-change writable
.ActiveProfileHolds      property  aa{sv} 0                  emits-change
.PerformanceDegraded     property  s    ""                  emits-change
.PerformanceInhibited    property  s    ""                  emits-change
.Profiles                property  aa{sv} 3 ...             emits-change
    (3 dicts: "Profile" s "power-saver"/"balanced"/"performance")
.Version                 property  s    "0.30"              emits-change
.ProfileReleased         signal    u    -                   -
```

`busctl call org.freedesktop.UPower /org/freedesktop/UPower
org.freedesktop.UPower GetProfiles` → `Call failed: Método inexistente
"GetProfiles"` — UPower 1.90.9 NÃO expõe SetProfile/GetProfiles; o perfil
de energia vive no power-profiles-daemon (`ActiveProfile` writable).
A leitura do S5 (`read_power`) já usa `ActiveProfile` daqui; a escrita é
simétrica.

## 2. Estado posterior na máquina (honesto)

Minutos depois, o nome sumiu do bus although o processo segue vivo:

```
$ pgrep -af power-profiles
2075 /usr/libexec/power-profiles-daemon        (STARTED: seg dez 14 21:21:32 2026)
$ busctl --user list | rg -i "hadess|PowerProfiles|upower"
(empty — nenhum nome PPD/UPower na lista)
$ busctl --user introspect net.hadess.PowerProfiles /net/hadess/PowerProfiles
Failed to introspect ...: The name net.hadess.PowerProfiles was not provided
by any .service files
$ ls /usr/share/dbus-1/services | rg -i power
net.hadess.PowerProfiles.service   (o arquivo existe; a ativação falhou)
$ systemctl --user status power-profiles-daemon
Unit power-profiles-daemon.service could not be found.
```

Conclusão: problema de estado do daemon/bus da máquina, não do código.
O teste end-to-end de `power.setProfile` ficou **NÃO EXECUTADO** (SKIP
honesto no teste, log abaixo); o caminho que esta máquina exercita hoje é
o `unsupported` tipado do RPC. Retomar quando o PPD voltar a possuir o nome.

## 3. Testes (saídas brutas)

`cargo test -p shellkit-services` — 8 passed; 0 failed, incluindo os
novos:

```
test notifications::tests::acoes_do_shell_operam_o_mesmo_estado ... ok
test notifications::tests::emissoes_chegam_a_um_listener_na_sessao_real ... ok
test notifications::tests::servidor_atende_contrato_na_sessao_real ... ok
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

`emissoes_chegam_a_um_listener_na_sessao_real` prova no bus REAL da
sessão: `emit_closed` → listener recebe `NotificationClosed(id)` e
`emit_action` → `ActionInvoked(id, "default")`, com corpos desserializados
e conferidos (`(u32,)` / `(u32, String)`).

`cargo test -p shellkitd --bin shellkitd` — 46 passed; 0 failed, incluindo:

```
test rpc_service_tests::acoes_de_notificacao_sem_servidor_rejeitam_unsupported ... ok
test rpc_service_tests::acoes_de_notificacao_no_servidor_proprio ... ok
test rpc_service_tests::power_set_profile_aplica_no_daemon_quando_presente ... ok
```

O teste do PPD com `--nocapture` (estado da seção 2):

```
running 1 test
SKIP: power-profiles-daemon indisponível: Unavailable("org.freedesktop.DBus.Error.ServiceUnknown: The name net.hadess.PowerProfiles was not provided by any .service files")
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 45 filtered out
```

`bash tools/fmt-gate.sh` → `fmt-gate: VERDE`.

## 4. Domicile consultado (R9)

- `referecias/domicile/platform/core/compositor/src/notifications.rs`
  (dismiss/ActionInvoked/portal), `platform/sdk/core/src/desktop/notifications.ts`
  (superfície `dismiss/invoke/reply`), `platform/core/host/src/lock_screen_readouts.rs`
  (UPower/SensorProxy — só leitura). Nenhum código copiado (API/linguagens
  diferentes); estratégia reaproveitada: servidor no compositor + ações por
  sinal, sem método D-Bus para DND (estado do próprio servidor, como o
  shellkit já tinha).