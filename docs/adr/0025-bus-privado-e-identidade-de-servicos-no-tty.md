# ADR-0025: Bus de sessão privado e identidade de serviços na sessão TTY

Status: **SUPERSEDIDO pelo ADR-0026** (sessão TTY como usuário + logind).
Registrado como PROPOSTO (2026-12-17) sob a opção A ("vamos diretamente
implementar A"); a implementação revelou que contornava a causa raiz (o
compositor root não era o dono da sessão), então o ADR-0026 pivota para rodar o
compositor como o usuário. Mantido como contexto. Evidência da falha original:
`docs/evidence/M4/tty-20261217-230805.log`
(cabeçalho `Usuário: root (uid=0)`), reproduzida em todos os ciclos da run.

Contexto: no modo `session` o `shellkitd` roda como **root** (o launcher sobe
`sudo` + `openvt`; `test-tty.sh:291` exige `EUID=0`). A thread de serviços vive
nesse mesmo processo root (`crates/shellkitd/src/main.rs:4515-4592`) e chama
`Connection::session()` (notificações, tray, portais) e `pactl` (áudio). Dois
problemas distintos aparecem só nesse caminho:

1. **Sessão D-Bus.** O launcher não repassa `DBUS_SESSION_BUS_ADDRESS` pelo
   `sudo`/`openvt` (`tools/test-tty-quick.sh:28-43`,
   `tools/test-tty.sh:346-359`). Sem a variável, o zbus cai em
   `unix:path=$XDG_RUNTIME_DIR/bus` (fonte vendorizada
   `vendor/zbus/src/address/mod.rs:71-100`) = o bus de sessão do **GNOME** do
   dono. Root conecta nesse socket (o erro é EOF —
   `vendor/zbus/src/runtime/io/reader.rs:164` — não "connection refused") e a
   conexão cai; mesmo que conectasse, o GNOME é dono de
   `org.freedesktop.Notifications` e o `serve()` usa `DO_NOT_QUEUE`
   (`crates/shellkit-services/src/notifications.rs:265-276`), portanto
   `owned=false` para sempre. Resultado no log:
   `notifications/tray/portal/night_light` = `unavailable` e o `notify-send`
   de um app cai no GNOME (tty2), não no shell.

2. **Áudio (`pactl`).** `run_pactl`/`start_audio_watcher` herdam o uid 0. O
   cliente PulseAudio recusa root contra o `pipewire-pulse` do usuário quando o
   `XDG_RUNTIME_DIR` é de outro uid:
   `XDG_RUNTIME_DIR (/run/user/1000) is not owned by us (uid 0), but by uid
   1000! ... Connection refused`. Todos os controles de áudio do Quick Settings
   morrem.

O modo `nested` (uid 1000, `DBUS_SESSION_BUS_ADDRESS` definido) dá verde —
áudio `ready`, notificações `owned=false` — o que isola a falha no caminho TTY.

Decisão (opção A — bus de sessão próprio):

1. **Bus D-Bus privado, dono do usuário que invocou a sessão.** O launcher
   `test-tty.sh` (modo `session`) sobe um `dbus-daemon --session` **como o
   usuário** (`setpriv --reuid $SUDO_UID --regid $SUDO_GID --init-groups`,
   `/usr/bin/dbus-daemon`, D-Bus 1.16.6), captura `--print-address`/`--print-pid`
   e exporta `DBUS_SESSION_BUS_ADDRESS` no ambiente do `shellkitd`. O zbus lê a
   variável **a cada** `Connection::session()`, então a thread de serviços e o
   `collect()` de 3 s passam a usar o bus privado; o shell vira `PrimaryOwner`
   de `org.freedesktop.Notifications`, do tray e do backend de portais
   (`owned=true`). O trap de cleanup do launcher mata o `dbus-daemon`.

2. **Apps herdam o bus.** `spawn_app`/`app_command` já preservam o ambiente
   (só removem `WAYLAND_SOCKET`/`DISPLAY`; `crates/shellkitd/src/apps.rs:109-126`).
   Com `DBUS_SESSION_BUS_ADDRESS` no ambiente do `shellkitd`, todo app lançado
   pelo shell (uid 1000, via o mesmo `setpriv`) conecta no bus privado e o
   `notify-send` aparece no Quick Settings do shell. O socket do bus é dono do
   uid 1000, então os apps o alcançam.

3. **`pactl` baixa para o usuário.** `run_pactl` e `start_audio_watcher`
   (`crates/shellkit-services/src/audio.rs`) envolvem o `pactl` com
   `setpriv --reuid $SUDO_UID --regid $SUDO_GID --init-groups` quando o processo
   é root e `SUDO_UID`/`SUDO_GID` estão definidos — o mesmo padrão de
   `client_identity`/`app_command` do `spawn_app`. Sem `SUDO_UID` (nested, ou
   sessão já não-root), o `pactl` roda direto, como hoje. `setpriv` faz `exec`,
   então o `kill`/`wait` do watcher continua valendo para o `pactl`.

4. **Nested inalterado.** Sem `SUDO_UID`, não há bus privado nem rebaixamento
   de privilégio: o nested segue usando o bus da sessão do dono (`owned=false`,
   áudio como usuário). A prova de notificações do M5 continua usando
   `dbus-run-session` explícito.

Alternativas rejeitadas:

- **B — conectar ao bus do usuário e aceitar o GNOME:** não resolve
  notificações (GNOME é dono do nome; `DO_NOT_QUEUE` nunca o toma). Descartado
  pelo dono.
- **`dbus-run-session` cru no launcher:** rodado como root criaria um bus dono
  do root, que os apps uid 1000 não alcançam (socket owner/root). Por isso o
  bus é criado **como o usuário** via `setpriv`, mantendo o ciclo de vida no
  launcher.
- **Rodar o `shellkitd` inteiro como usuário:** exigiria DRM master sem root
  (libseat/logind) e tocaria o caminho KMS validado no M4 — fora do escopo e de
  risco alto. O compositor permanece root; só a identidade dos serviços muda.

Consequências:

- **Portais de apps externos:** com o bus isolado, um app que resolva o frontend
  `org.freedesktop.portal.Desktop` no bus privado não o encontra (o frontend
  vive no bus do GNOME). O `PortalDialog` do `examples/minimal` usa o RPC
  próprio do shell (`portal.answer`), não o frontend, então o teste do dono não
  é afetado. Consequência registrada; roteamento de portais em dev continua
  regido pelo ADR-0024.
- **Terminals manuais** abertos direto na tty3 (fora do launcher) não herdam
  `DBUS_SESSION_BUS_ADDRESS`; só apps lançados **pelo** shellkit usam o bus
  privado.
- O socket do bus privado fica em caminho temporário (observado
  `/tmp/dbus-XXXX` em experimento como uid 1000); o endereço completo vai em
  `DBUS_SESSION_BUS_ADDRESS`, então apps não precisam adivinhar o caminho.
- APIs/comandos novos (`setpriv` no `pactl`, flags do `dbus-daemon` no
  launcher) vão para o `docs/API-LEDGER.md` e `docs/TOOLS.md` antes do uso (R1).
- Este ADR não altera SPEC, gates, ADR-0023/0024 nem o caminho KMS.
