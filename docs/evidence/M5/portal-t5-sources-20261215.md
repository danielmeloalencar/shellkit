# T5 — Fontes do frontend de portais e assinaturas vivas

Data: 2026-12-15 (UTC). Fonte: xdg-desktop-portal na tag **1.20.3**, a mesma
versão instalada (`1.20.3+ds-1`). Complementa
`portal-routing-sources-20261215.md`, que já registra filtros e roteamento.

## Arquivos pinados consultados

Download por `curl` das URLs `raw.githubusercontent.com/flatpak/
xdg-desktop-portal/1.20.3/src/{xdp-request.c,file-chooser.c}` para
`/tmp/xdp-1.20.3/` (consulta temporária; as conclusões e hashes ficam neste
arquivo versionado):

```text
718dfe269dd739ff2e10066f3b47a2d1b4fe099ab583600713e5af13f1b38136  xdp-request.c
c814911fa868a92c0ff30be0199fd298261c0f38b5db974d1ddaa1637dd1c740  file-chooser.c
```

## Request: token, path, autorização e Response

- `get_token` lê `handle_token` como string (`xdp-request.c:197-200`).
- `xdp_request_init_invocation` guarda o sender, remove o `:` inicial ao
  usar `request->sender + 1`, troca `.` por `_` e monta
  `/org/freedesktop/portal/desktop/request/%s/%s`
  (`xdp-request.c:214-246`, especialmente 220-226).
- `request_authorize_callback` compara o sender da chamada com o dono do
  Request e devolve `G_DBUS_ERROR_ACCESS_DENIED`, mensagem
  `Portal operation not allowed: Unmatched caller`, se forem diferentes
  (`xdp-request.c:142-160`). Por isso o withdraw válido da ferramenta é
  `--self-close`; um terceiro processo só comprova a recusa.
- `xdp_request_on_signal_response` emite `Response` com corpo `(u@a{sv})`
  no path do Request e destinada a `request->sender`
  (`xdp-request.c:36-64`). `xd_request_handle_close` chama o `Close` do
  backend, desexporta o Request e completa o método Close; não emite um
  Response local ao fechador (`xdp-request.c:66-100`).

## Assinaturas vivas na máquina

Comando executado para FileChooser, Settings e Screenshot:

```bash
busctl --user introspect org.freedesktop.portal.Desktop \
  /org/freedesktop/portal/desktop <interface>
```

Saída bruta integral: `portal-t5-introspection-20261215.log`.

```text
org.freedesktop.portal.FileChooser.OpenFile  ssa{sv} -> o
org.freedesktop.portal.Settings.ReadOne      ss      -> v
org.freedesktop.portal.Settings.ReadAll      as      -> a{sa{sv}}
org.freedesktop.portal.Screenshot.Screenshot sa{sv}  -> o
```

As assinaturas de filtros permanecem registradas com `arquivo:linha` em
`portal-routing-sources-20261215.md`: `filters=a(sa(us))`
(`file-chooser.c:324-346`) e `current_filter=(sa(us))`
(`file-chooser.c:349-365`).

## Verificação empírica correspondente

- `portal-t5-open-filters.log`: `response=0`, URI e `current_filter` no
  corpo do Response.
- `portal-t5-withdraw-final.log`: Close aceito pelo próprio chamador e
  withdraw publicado; nenhum Response é esperado nesse modo.
- A tentativa de Close por terceiro processo foi recusada com
  `AccessDenied: Unmatched caller` durante a sessão e está registrada no
  relatório T5; não houve arquivo de saída separado para essa chamada. A
  regra de autorização está confirmada na fonte `xdp-request.c:142-160`.
- `portal-t5-settings.log` e `portal-t5-screenshot.log`: chamadas reais via
  `org.freedesktop.portal.Desktop`, não ao backend direto.
