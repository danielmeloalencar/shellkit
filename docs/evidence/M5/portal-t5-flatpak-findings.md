# T5 — Achados de integração com apps Flatpak (critério de saída do M5)

Data: 2026-12-15 (UTC). Contexto: roteamento ligado (ADR-0024), backend
`owned=true`, mecanismo de portal provado end-to-end com Firefox (app host
real via frontend: open com 23 filtros, cancel, withdraw; ver
`portal-t5-*.log` e o aceite do dono). O critério de saída do M5 pede
especificamente "um app **Flatpak** abre o diálogo de arquivo". Flatpak
1.16.6 instalado pelo dono nesta sessão; apps testados abaixo.

## Apps testados

### org.gnome.TextEditor 51.0 (GTK4) — CONGELA no Ctrl+O
- Lança e renderiza como cliente Wayland (`app_id=org.gnome.TextEditor`,
  frames dmabuf publicados/consumidos pelo WebRender).
- **Defeito de renderização**: o conteúdo GTK aparece deslocado dentro da
  moldura (bordas pretas ~22 px esquerda / ~48 px topo) e texto embaralhado
  no header bar — evidência visual `portal-t5-texteditor-desk.png`.
- **Ctrl+O congela o app**: nenhum pedido de portal chega ao backend
  (`grep pedido` no log da sessão: zero para TextEditor), nenhum segundo
  toplevel (diálogo nativo) aparece, nenhum tráfego no journal do frontend.
  O bus do sandbox FUNCIONA: `flatpak run --command=gdbus org.gnome.TextEditor
  call --session ... Properties.Get org.freedesktop.portal.FileChooser version`
  ⇒ `(<uint32 4>,)` imediato. Logo o congelamento é interno ao GTK4 no
  nosso compositor, ANTES de qualquer chamada de portal.
- Cliques também não respondem (eventos de botão são despachados ao
  cliente pelo compositor — log `ponteiro-cliente botao=Some(true/false)` —
  mas o app não reage; provável consequência do mesmo defeito GTK4).
- **Fora do escopo do bloco de portais**: é bug de integração GTK4 do
  compositor (renderização/input), não do mecanismo de portal. Registrado
  como dívida/tarefa de follow-up.

### org.gnome.gedit (GTK3) — NÃO usa o portal
- Lança e renderiza CORRETAMENTE (sem offset; o dono digitou texto —
  teclado funciona; evidência `portal-t5-gedit-desk.png`).
- Ctrl+O / "Abrir" abre o **diálogo nativo GTK** (terceiro toplevel `w3`
  no nosso compositor), NÃO o portal: zero pedidos de portal, zero
  tráfego no frontend. O dono viu "o diálogo do GNOME" — é o file chooser
  nativo GTK3 renderizado dentro da sessão nested.
- Conclusão: gedit não exercita o caminho de portal; não serve para o
  critério. (GTK3 GtkFileChooserDialog nativo, sem portal.)

### org.kde.kwrite 26.12.0 (Qt) — FUNCIONOU ✓ (critério fechado)
- Lança e renderiza como cliente Wayland (`app_id=org.kde.kwrite`, w5).
- Ctrl+O ⇒ **NOSSO diálogo** via portal: log
  `portal: file-chooser pedido id=1 app=org.kde.kwrite modo=Open
  título="Abrir arquivo" filtros=1` + `portal.answer aplicado id=1
  cancel=false`.
- Aceite do dono: **"Funcionou — critério fechado"** — o arquivo escolhido
  abriu no KWrite.
- Confirma a hipótese: Qt funciona no nosso compositor (KWrite/Kate host
  aprovados no DnD, ADR-0022) e usa o portal quando sandboxado
  (`QXdgDesktopPortalFileDialog`, platform theme KDE).

## Estado do critério

- Mecanismo de portal (roteamento → backend → diálogo web → resposta):
  **PROVADO** com app real (Firefox host) via frontend, incluindo filtros
  do spec, cancel e withdraw.
- Critério literal "um app Flatpak abre o diálogo de arquivo":
  **PROVADO (2026-12-15)** com org.kde.kwrite (Flatpak Qt) — diálogo web
  nosso, arquivo entregue ao app, aceite do dono.
- Achados GTK4 (TextEditor congela; renderização deslocada) e gedit
  (diálogo nativo, não exercita o portal) ficam como dívidas/tarefas de
  follow-up — NÃO invalidam o backend de portais (T1–T4); são defeitos de
  integração de clientes específicos, anteriores ao portal.