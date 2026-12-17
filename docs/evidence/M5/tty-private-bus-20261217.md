# M5 TTY — bus de sessão privado e `pactl` como usuário (ADR-0025)

Data: 2026-12-17. Tarefa: corrigir áudio e notificações do Quick Settings na
sessão TTY (`test-tty.sh … session`), onde o `shellkitd` roda como root.

## Falha original (evidência bruta)

`docs/evidence/M4/tty-20261217-230805.log` (cabeçalho `Usuário: root (uid=0)`),
repetida em todos os ciclos da run:

- Áudio: `"audio":{"status":"unavailable",...,"reason":"XDG_RUNTIME_DIR
  (/run/user/1000) is not owned by us (uid 0), but by uid 1000! ... Connection
  refused"}` — `run_pactl` herdava o uid 0.
- Notificações/tray/portais/night light: `[m5] notifications server
  indisponível: I/O error: failed to receive message` e
  `"notifications":{"status":"unavailable",...,"reason":"session bus: I/O error:
  failed to receive message"}` — o launcher não repassa
  `DBUS_SESSION_BUS_ADDRESS`; o zbus cai no bus do GNOME (`vendor/zbus/src/
  address/mod.rs:71-100`), que root não mantém e cujo dono é o GNOME.
- `notify-send` de um app na tty aparecia no GNOME (tty2): o app (uid 1000) cai
  no bus padrão = o do GNOME, que é dono de `org.freedesktop.Notifications`.

O modo nested (uid 1000, variável definida) dá verde — áudio `ready`,
notificações `owned=false` — isolando a falha no caminho TTY.

## Decisão (ADR-0025, opção A)

1. Launcher `session` sobe um `dbus-daemon --session` **dono do usuário**
   (`setpriv --reuid $SUDO_UID --regid $SUDO_GID --init-groups`,
   `/usr/bin/dbus-daemon`) e exporta `DBUS_SESSION_BUS_ADDRESS` no ambiente do
   `shellkitd`; os apps herdam via `spawn_app`. O `cleanup()` mata o bus.
2. `run_pactl`/`start_audio_watcher` envolvem o `pactl` com `setpriv` quando
   `SUDO_UID`/`SUDO_GID` existem e são não-root (mesma identidade do
   `spawn_app`). Sem isso, nested segue direto.

## Verificado (comando + saída)

### Áudio — testes de regressão (rebaixamento de privilégio do `pactl`)

```
$ cargo test -p shellkit-services --lib pactl
running 4 tests
test audio::tests::pactl_identity_exige_uid_gid_numericos_e_nao_root ... ok
test audio::tests::invalid_actions_are_refused_before_pactl ... ok
test audio::tests::pactl_roda_direto_sem_identidade_de_sudo ... ok
test audio::tests::pactl_rebaixa_para_o_usuario_com_setpriv_quando_ha_sudo_uid ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 32 filtered out
```

Suíte completa do crate: `cargo test -p shellkit-services` → **36 passed; 0
failed**. `cargo clippy -p shellkit-services --lib -- -D warnings` → exit 0.
`cargo fmt -p shellkit-services -- --check` mantém apenas 4 diffs **pré-
existentes** (linhas 302/309/325/970, código não tocado; o `fmt-gate.sh` oficial
não cobre `shellkit-services`); o código novo está fmt-clean.

### Launcher — sintaxe e mecânica do bus privado

```
$ bash -n tools/test-tty.sh && bash -n tools/test-tty-quick.sh   # OK (sem saída)
```

Mecânica do bus (rodada como uid 1000; o launcher real usa `--init-groups`, que
exige root — aqui `--keep-groups`, ortogonal à utilidade do bus):

```
$ bash /tmp/opencode/bus-sanity2.sh
addr=unix:path=/tmp/dbus-L2ZZksetLG,guid=f5b79ead362f886eb2e55a5a6b2369ad
pid=42408 alive=sim
socket=/tmp/dbus-L2ZZksetLG existe=sim dono=daniel
```

O bus sobe, o endereço é capturado e o socket fica com o dono do uid — os apps
(uid 1000) o alcançam; o `shellkitd` root também conecta. `dbus-daemon --help`
(D-Bus 1.16.6) confirma `--session/--print-address/--print-pid/--nofork/
--nopidfile`.

## NÃO EXECUTADO (bloqueio ambiental + exige a TTY do dono)

- **Posse end-to-end `owned=true` contra o bus privado**: a tentativa nested
  (`/tmp/opencode/validate-private-bus30.sh`) ficou travada no `collect()`
  inicial (`crates/shellkitd/src/main.rs:4503`) porque **`bluetoothd` está
  `inactive`** e `org.bluez` não responde (`busctl --system tree org.bluez` dá
  timeout; `read_bluetooth` espera o timeout D-Bus). Isso é **ambiental** — as
  runs TTY das 23:08 do mesmo dia mostravam `bluetooth` `ready` — e não tem
  relação com o launcher nem com o `pactl`. Restaurar o bluetooth
  (`sudo systemctl start bluetooth` ou equivalente) antes de julgar a run.
- **Run TTY real do dono**: exige a tty3 + sudo. Comando:
  `SHELLKIT_SECONDS=60 ./tools/test-tty-quick.sh` (ou `from-scratch`). O log em
  `docs/evidence/M4/tty-<timestamp>.log` deve mostrar
  `[m5] notifications server: owned=true`, `[m5] tray watcher: owned=true` e
  `[shellkit-services] portal backend: owned=true`, com o áudio `ready`.

## Observações honestas

- Terminals manuais abertos direto na tty3 (fora do launcher) não herdam
  `DBUS_SESSION_BUS_ADDRESS`; só apps lançados **pelo** shellkit usam o bus
  privado.
- Com o bus isolado, um app que resolva o frontend `xdg-desktop-portal` no bus
  privado não o encontra (o frontend vive no bus do GNOME); o `PortalDialog` do
  `minimal` usa o RPC próprio do shell (`portal.answer`), não o frontend.
- O socket do bus privado fica em `/tmp/dbus-XXXX`; o `cleanup()` o remove.
- `dbus-run-session` cru não serve: rodado como root criaria um bus dono do
  root, que os apps uid 1000 não alcançam. Por isso o bus é criado como o
  usuário via `setpriv`.
