# Roteamento de portais — fontes consultadas (OQ-12, ADR-0024)

Data: 2026-12-15 (UTC). Decisão do dono: **aprovar roteamento em dev**
(ask_user_question desta sessão; escopo do bloco: "os dois no mesmo bloco" —
completar FileChooser + Settings/captura).

## Máquina

- `dpkg -s xdg-desktop-portal` ⇒ `Version: 1.20.3+ds-1` (instalado).
- `/usr/share/xdg-desktop-portal/portals/`: `gnome-keyring.portal`,
  `gnome.portal`, `gtk.portal`, `kwallet.portal`.
- `flatpak` **não instalado** (`command -v flatpak` vazio) — o critério
  "app Flatpak abre o diálogo" exige instalação (decisão do dono pendente).
- Formato `.portal` (verbatim de `gnome.portal`):

```ini
[portal]
DBusName=org.freedesktop.impl.portal.desktop.gnome
Interfaces=org.freedesktop.impl.portal.Access;...;org.freedesktop.impl.portal.FileChooser;...;org.freedesktop.impl.portal.Screenshot;org.freedesktop.impl.portal.Settings;...
UseIn=gnome
```

## Fonte do frontend na tag exata (1.20.3)

Comandos (curl validado em TOOLS.md):

```bash
mkdir -p /tmp/xdp-1.20.3
curl -fsSL https://raw.githubusercontent.com/flatpak/xdg-desktop-portal/1.20.3/src/xdp-portal-impl.c -o /tmp/xdp-1.20.3/xdp-portal-impl.c
curl -fsSL https://raw.githubusercontent.com/flatpak/xdg-desktop-portal/1.20.3/src/xdg-desktop-portal.c -o /tmp/xdp-1.20.3/xdg-desktop-portal.c
curl -fsSL https://raw.githubusercontent.com/flatpak/xdg-desktop-portal/1.20.3/src/file-chooser.c -o /tmp/xdp-1.20.3/file-chooser.c
```

Descobertas (arquivo:linha na tag 1.20.3):

1. **portals.conf vence UseIn.** `find_portal_implementation`
   (`xdp-portal-impl.c:836`): com config, tenta a lista por interface
   (`find_portal_implementation_iface`) e depois `default`
   (`find_default_implementation_iface`); só sem config cai no
   "Fallback to the old UseIn key" (`xdp-portal-impl.c:860`, com
   `g_warning "via the deprecated UseIn key"`). O backend é casado pelo
   nome do arquivo `.portal` (`impl->source`,
   `find_portal_implementation_by_name`) e precisa declarar a interface em
   `Interfaces=` (`portal_impl_supports_iface`). **Posse do nome D-Bus não
   é checada na seleção.**
2. **Config e desktops são lidos uma vez no startup do frontend.**
   `load_portal_configuration` (`xdp-portal-impl.c:522`) preenche o
   estático `config`; `get_current_lowercase_desktops` cacheia via
   `g_once_init_enter` (`xdp-portal-impl.c:149`) a partir do
   `XDG_CURRENT_DESKTOP` **do próprio processo frontend** — o env do
   chamador não influencia a seleção. Reiniciar o frontend relê a config.
3. **Sem fallback quando o backend preferido falha na chamada.**
   `open_file_done` (`file-chooser.c:216-223`): erro na chamada ⇒
   `g_warning "Backend call failed"` e response fica 2; o frontend não
   tenta o próximo da lista. (SaveFile/SaveFiles idem: 639, 798.)
   **Exceção: Settings** usa `find_all_portal_implementations`
   (`xdg-desktop-portal.c:291`) — a lista completa é passada ao
   `settings_create`, que tenta os backends por chave.
4. **Busca de `.portal` em `$XDG_DATA_DIRS`** (NEWS.md 1.20.1:
   "Search for portal backends in $XDG_DATA_DIRS (#603)"; "Prioritize
   user portal configs over system ones") ⇒
   `~/.local/share/xdg-desktop-portal/portals/shellkit.portal` funciona
   sem root.
5. **Ordem de busca da config** (man `portals.conf.5` instalado +
   `load_portal_configuration`): `$XDG_CONFIG_HOME` → `$XDG_CONFIG_DIRS`
   → sysconfdir → `$XDG_DATA_HOME` → `$XDG_DATA_DIRS` → datadir; em cada
   dir, `DESKTOP-portals.conf` para cada desktop do env antes de
   `portals.conf`; **só o primeiro arquivo encontrado é lido**.
6. **Filtros do FileChooser** (assinaturas oficiais validadas pelo
   frontend): `filters` `a(sa(us))` (`file-chooser.c:328-345`),
   `current_filter` `(sa(us))` (`file-chooser.c:353-365`); nos results o
   frontend repassa `choices` `a(ss)` e `current_filter` `(sa(us))`
   (`file-chooser.c:100-107`); `uris` só `file://`
   (`file-chooser.c:121-127`).
7. **Screenshot no frontend** só é exportado se houver backend de
   `Access` (`xdg-desktop-portal.c:321-343`); com `default=gnome;gtk` o
   Access do GNOME existe ⇒ Screenshot exportado roteando ao nosso.

## Man page instalado

`zcat /usr/share/man/man5/portals.conf.5.gz` — formato `[preferred]`,
`default` e chaves `org.freedesktop.impl.portal.*` com lista separada por
`;`, valores especiais `none` e `*`; exemplo verbatim:

```ini
[preferred]
default=gtk
org.freedesktop.impl.portal.ScreenCast=gnome
```

## Consequência de segurança (registrada no ADR-0024)

Com `portals.conf` preferindo `shellkit` e o `shellkitd` **fora do ar**,
chamadas de FileChooser/Screenshot via frontend falham (response 2, sem
fallback — descoberta 3). Por isso o roteamento é **enable/disable por
ferramenta** (`tools/portal-routing.sh`), não permanente; Settings tem
fallback por chave (descoberta 3, exceção).