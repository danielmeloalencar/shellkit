# ADR-0024: Roteamento de portais em dev (OQ-12 aprovado) — portals.conf + ferramenta enable/disable

Status: ACEITO (2026-12-15, dono: "aprovar roteamento em dev"). Emenda o
fluxo do ADR-0023 (que deixou o roteamento para OQ-12). Evidência da
consulta: `docs/evidence/M5/portal-routing-sources-20261215.md` (fonte do
xdg-desktop-portal na tag exata 1.20.3, a instalada; man page local).

Contexto: o backend do shellkit (ADR-0023) só recebe chamadas do frontend
`xdg-desktop-portal` se o roteamento apontar para ele. O modelo do domicile
(`UseIn=shellkit` + `XDG_CURRENT_DESKTOP=shellkit`) exigiria o env no
processo do **frontend** — na máquina de dev o frontend roda na sessão
GNOME do dono, e mudar o env dele sequestraria todos os portais da sessão.
A fonte da versão instalada (1.20.3) mostra um caminho melhor:

- `portals.conf` com listas por interface **vence** o `UseIn` (deprecated
  na fonte) e não depende do `XDG_CURRENT_DESKTOP` do frontend para
  selecionar o backend casado por nome de arquivo `.portal`.
- A config é lida no startup do frontend; reiniciá-lo relê a config
  (D-Bus o reativa sob demanda).
- `.portal` é procurado em `$XDG_DATA_DIRS` ⇒ instalação por usuário,
  sem root.
- **Sem fallback na chamada**: se o backend preferido não responde, a
  chamada falha (response 2). Settings é exceção (lista por chave).

Decisão:

1. **`~/.local/share/xdg-desktop-portal/portals/shellkit.portal`**
   (persistente; inócuo sem roteamento — `UseIn=shellkit` não casa GNOME):

   ```ini
   [portal]
   DBusName=org.freedesktop.impl.portal.desktop.shellkit
   Interfaces=org.freedesktop.impl.portal.FileChooser;org.freedesktop.impl.portal.Settings;org.freedesktop.impl.portal.Screenshot
   UseIn=shellkit
   ```

2. **`~/.config/xdg-desktop-portal/portals.conf`** (instalado/removido pela
   ferramenta; só existe com roteamento ligado):

   ```ini
   [preferred]
   default=gnome;gtk
   org.freedesktop.impl.portal.FileChooser=shellkit;gnome;gtk
   org.freedesktop.impl.portal.Settings=shellkit;gnome;gtk
   org.freedesktop.impl.portal.Screenshot=shellkit;gnome;gtk
   ```

   O restante da sessão GNOME continua nos backends de sempre.

3. **`tools/portal-routing.sh enable|disable|status`**: `enable` instala o
   `.portal` (se faltar) e o `portals.conf` e reinicia o frontend
   (SIGTERM no pid exato de `/usr/libexec/xdg-desktop-portal`; a próxima
   chamada o reativa com a config nova); `disable` remove o `portals.conf`
   e reinicia o frontend; `status` reporta arquivos, pid do frontend e
   posse do nome do backend. Nunca mata a sessão do usuário nem o backend
   GNOME (`xdg-desktop-portal-gnome` é outro processo).

4. **`XDG_CURRENT_DESKTOP=shellkit` nos apps lançados pelo `shellkitd`**
   (`spawn_app`), modelo do domicile — muda o desktop reportado apenas
   aos apps do shellkit, não à sessão GNOME. Apps sandboxados usam o
   portal de qualquer forma; o env alinha o comportamento dos apps do
   shellkit com o desktop real.

5. **Risco aceito e mitigado:** com roteamento ligado e `shellkitd` fora
   do ar, FileChooser/Screenshot via frontend falham sem fallback
   (response 2). Mitigação: ferramenta enable/disable explícita; `status`
   visível; desligar ao encerrar os testes. Settings mantém fallback por
   chave. O frontend seleciona o backend no startup: ligar o roteamento
   **antes** de subir o `shellkitd` é seguro (a seleção não checa posse do
   nome; a chamada só acontece com o shell no ar).

Alternativas rejeitadas:

- `UseIn` + `XDG_CURRENT_DESKTOP=shellkit` no frontend da sessão GNOME:
  sequestraria todos os portais da sessão do dono (inclusive os que o
  shellkit não implementa) — exatamente o que o ADR-0023 evita.
- `portals.conf` permanente sem ferramenta: quebraria diálogos da sessão
  GNOME sempre que o shellkit não estivesse rodando (sem fallback).
- Bus D-Bus isolado: apps falam o bus da sessão (ADR-0023).

Consequências:

- O critério de saída do M5 ("um app Flatpak abre o diálogo de arquivo")
  fica provável end-to-end via frontend real. **Flatpak não está instalado
  nesta máquina** — a instalação (pacote + runtime + app) é mudança de
  sistema e fica para decisão explícita do dono no momento da prova.
- ADR-0023 permanece (modelo backend); este ADR só adiciona o roteamento.
- Em sessão shellkit real (futura), `XDG_CURRENT_DESKTOP=shellkit` da
  sessão + `shellkit.portal` bastam sem `portals.conf` (UseIn casa); a
  ferramenta de dev não é necessária lá.
- APIs/comandos novos vão para o ledger e TOOLS.md antes do uso (R1).