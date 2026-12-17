# ADR-0026: Sessão TTY como usuário + logind (supersede o ADR-0025)

Status: ACEITO (2026-12-18, dono: "pivotar para o modelo usuário+logind" e "o
shellkit na tty deve substituir a sessão (fica dono de `org.freedesktop.Notifications`)").
Supersede o ADR-0025 (bus privado + `setpriv`), que tratava sintoma.

Contexto: no modo `session` o `shellkitd` subia como **root** (`sudo` + `openvt`).
Root não usa o bus de sessão do usuário (notificações/tray/portais
`unavailable`) nem o `pactl` do usuário (áudio recusada pelo `XDG_RUNTIME_DIR` de
outro uid). O ADR-0025 contornou isso com um bus D-Bus privado dono do usuário +
`setpriv` no `pactl`, mas a causa raiz permaneceu: **o compositor não era o dono
da sessão**. Na referência (domicile, `docs/TTY-SESSION.md`) o compositor roda
como o **usuário sem privilégio** e o **logind** é quem concede DRM master, o VT
e o input — "logind owns DRM master. The engine makes no master ioctls" — via
`Manager.GetSessionByPID(0)` + `Session.TakeControl` + `Session.TakeDevice` no
bus de sistema. O `shellkitd` já usa `LibSeatSession`
(`crates/shellkitd/src/session.rs:30,87,412`), o mesmo mecanismo.

Decisão:

1. **O `shellkitd` da sessão TTY roda como o usuário que invocou a sessão**, não
   como root. O libseat/logind concede DRM master, o VT e os dispositivos de
   input porque o usuário está autenticado na sessão de login dele (getty →
   logind). O launcher deixa de usar `sudo`/`openvt` para o compositor.

2. **A camada de serviços roda como o usuário**: o bus de sessão é o do usuário
   (`DBUS_SESSION_BUS_ADDRESS` da sessão de login) e o `pactl` fala com o
   pipewire do usuário. **Removidos** o bus privado e o `setpriv` do `pactl`
   (ADR-0025) — desnecessários quando tudo é o usuário.

3. **O shellkit é o desktop da sessão**: ele é o dono de
   `org.freedesktop.Notifications`, do tray watcher e do backend de portais no
   bus de sessão do usuário (modelo domicile — o compositor *é* o servidor de
   notificações de apps e sites). Onde já houver outro dono do nome na mesma
   bus (ex.: `gnome-shell` de uma sessão gráfica concorrente), o `serve()`
   continua honesto com `DO_NOT_QUEUE` (`owned=false`) em vez de tomar o nome à
   força; para o shellkit *ser* o dono, ele precisa ser a sessão desktop ativa.

4. **Pré-condição de execução**: a VT precisa ter uma **sessão de login do
   logind** (getty). Numa VT livre sem login, o logind não concede master ao
   usuário e o modelo não se aplica.

Alternativas rejeitadas:

- **ADR-0025 (bus privado + `setpriv`)**: contornava o root mas mantinha o
  compositor root e a identidade dos serviços desalinhada; acrescentava
  encanamento sem resolver a posse da sessão.
- **Manter root e rebaixar só os serviços**: compositor root continua não sendo
  dono da sessão; mais plumagem, mesma fratura de identidade.
- **Rodar root e conceder ACLs na mão** (o estado atual, `grant_render_node_access`
  replicando o logind): é exatamente o que o logind já faz ao usuário; reinventa
  com mais superfície.

Consequências:

- **O caminho KMS validado no M4 foi validado como root**; agora roda como
  usuário via libseat/logind. Exige **nova validação física** (master, modeset,
  troca de VT, teardown, input) antes de dar a sessão TTY por estável.
- **Notificações**: se um `gnome-shell` concorrente já for dono de
  `org.freedesktop.Notifications` no mesmo bus, o shellkit fica `owned=false`
  até essa posse se resolver; o design é o shellkit como dono.
- O `grant_render_node_access`/`revoke_render_node_access` baseados em
  `SUDO_UID` deixam de ter papel (o logind já dá o acesso ao usuário); a
  remoção/ajuste faz parte da implementação.
- `SHELLKIT_RETURN_VT` e o `openvt` do launcher deixam de ser o caminho; o VT é
  do logind.
- APIs/comandos novos ou removidos vão para o `docs/API-LEDGER.md` e o
  `docs/TOOLS.md` (R1). Este ADR não altera SPEC, gates, ADR-0023/0024.
