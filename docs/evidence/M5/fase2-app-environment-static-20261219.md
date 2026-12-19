# M5 Fase 2 — ambiente de sessão para apps ativados por D-Bus (investigação estática)

Data: 2026-12-19. **Nenhum app foi lançado nesta investigação** (o agente não
tem tty/gráfico): `WAYLAND_DEBUG=1`, `GTK_A11Y=none`/`NO_AT_BRIDGE=1` e
`app --new-instance` estão **NÃO EXECUTADOS**. Esta é uma investigação de
código e configuração, com causa apontada por `arquivo:linha`, não uma prova
de que a correção fecha o sintoma.

## Evidência bruta coletada

```
$ bash tools/portal-routing.sh status
== arquivos ==
[portal]
DBusName=org.freedesktop.impl.portal.desktop.shellkit
Interfaces=org.freedesktop.impl.portal.FileChooser;org.freedesktop.impl.portal.Settings;org.freedesktop.impl.portal.Screenshot
UseIn=shellkit
/home/daniel/.config/xdg-desktop-portal/portals.conf: ausente (roteamento desligado)
== frontend ==
pid=2681 (/usr/libexec/xdg-desktop-portal)
== nome do backend ==
org.freedesktop.impl.portal.desktop.shellkit: sem dono

$ grep -n 'dbus-update-activation-environment\|WAYLAND_DISPLAY\|XDG_CURRENT_DESKTOP\|XDG_SESSION_TYPE' tools/test-tty.sh tools/test-tty-quick.sh
tools/test-tty.sh:270:    if [[ -n "${WAYLAND_DISPLAY:-}" ...
tools/test-tty.sh:321:    unset WAYLAND_DISPLAY DISPLAY
tools/test-tty.sh:322:    export XDG_SESSION_TYPE=wayland

$ systemctl --user show-environment | grep -E 'WAYLAND_DISPLAY|XDG_CURRENT_DESKTOP|XDG_SESSION_TYPE'
WAYLAND_DISPLAY=wayland-0
XDG_CURRENT_DESKTOP=GNOME
XDG_SESSION_TYPE=wayland

$ ls -l /usr/bin/dbus-update-activation-environment
-rwxr-xr-x 1 root root 14560 dez  5 20:30 /usr/bin/dbus-update-activation-environment

$ grep -n 'WAYLAND_DISPLAY\|XDG_CURRENT_DESKTOP' crates/shellkitd/src/apps.rs
110:        .env("WAYLAND_DISPLAY", socket_name)
116:        .env("XDG_CURRENT_DESKTOP", "shellkit")
```

## Causa apontada (com `arquivo:linha`)

1. **Apps lançados diretamente pelo shell funcionam; ativados por D-Bus não
   herdam o ambiente.** `crates/shellkitd/src/apps.rs:110-116` aplica
   `WAYLAND_DISPLAY=<socket do shellkit>` e `XDG_CURRENT_DESKTOP=shellkit` ao
   `Command` de `spawn_app` — por isso foot/Chrome/Edge abrem (aceite anterior).
   Já `gnome-text-editor`, `gnome-clocks`, `kwrite` e `gnome-disks` são
   aplicações GApplication single-instance: o `.desktop` (`Exec=gnome-text-editor
   %U`, `Exec=kwrite %U`) faz o D-Bus ativar o nome, e o **dbus-daemon** é quem
   herda/fornece o ambiente da ativação, não o `shellkitd`.

2. **O launcher da sessão TTY não publica o ambiente no D-Bus/systemd.**
   `tools/test-tty.sh:321-322` só faz `unset WAYLAND_DISPLAY DISPLAY` e
   `export XDG_SESSION_TYPE=wayland`. Não há chamada a
   `dbus-update-activation-environment` em `tools/` nem em `crates/`.
   `systemctl --user show-environment` nesta máquina traz
   `WAYLAND_DISPLAY=wayland-0` e `XDG_CURRENT_DESKTOP=GNOME` (ambiente da
   sessão GNOME), que não é o socket do shellkit nem o desktop shellkit.

3. **Roteamento de portais desligado na TTY.** O arquivo
   `shellkit.portal` existe (`UseIn=shellkit`), mas `portals.conf` está ausente
   (`tools/portal-routing.sh status`). Mesmo com o backend Settings servido
   desde o boot (Fase 1f), o frontend `xdg-desktop-portal` (pid 2681) não tem
   critério para escolher o backend shellkit sem `XDG_CURRENT_DESKTOP=shellkit`
   no ambiente da sessão. Isso explica por que apps GTK4/Qt tentam gnome/gtk
   e esperam pelos timeouts deles.

## Correção proposta (NÃO aplicada — depende da confirmação física)

No `run_session` de `tools/test-tty.sh`, depois de publicado o socket
`SHELLKIT_SOCKET` e antes/depois de iniciar o `shellkitd`:

```bash
/usr/bin/dbus-update-activation-environment --systemd \
  WAYLAND_DISPLAY="$SHELLKIT_SOCKET" \
  XDG_CURRENT_DESKTOP=shellkit \
  XDG_SESSION_TYPE=wayland
```

e reverter no `cleanup()` com
`dbus-update-activation-environment --systemd --unset WAYLAND_DISPLAY XDG_CURRENT_DESKTOP XDG_SESSION_TYPE`
(medida reversível; não altera o modelo de sessão do ADR-0026). Só ligar o
`portals.conf` (`tools/portal-routing.sh enable`) depois que o frontend
estiver com o ambiente correto — e com aprovação do dono, pois mexe fora do
repo.

**Não é ADR:** trata-se de exportar variáveis de ambiente para a sessão do
usuário e o D-Bus, não de mudar quem concede DRM master/VT (ADR-0026) nem de
alterar gates. Se a prova física exigir mudar o modelo de sessão (por exemplo,
rodar um `gnome-session` compatível), aí sim abrir ADR novo antes de agir.

## O que falta para fechar (dono, na tty3 com o binário `bbc72f86…ca`)

- `WAYLAND_DEBUG=1 gnome-text-editor` e `WAYLAND_DEBUG=1 gnome-clocks`:
  registrar onde o cliente para (antes do `wl_registry`, no `GApplication`
  `Register` ou no primeiro surface).
- `WAYLAND_DEBUG=1 kwrite` e `gnome-disks`, com e sem `--new-instance`,
  `GTK_A11Y=none NO_AT_BRIDGE=1`: medir o tempo até o primeiro surface.
- Confirmar se o app ativado por D-Bus realmente recebe `WAYLAND_DISPLAY`.
- Só então aplicar a correção proposta e repetir A/B.
