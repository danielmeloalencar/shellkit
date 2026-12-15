# ADR-0023: Portais — o shellkit é o backend do xdg-desktop-portal (FileChooser primeiro)

Status: PROPOSTO (2026-12-15). Alinhado ao SPEC (tabela de serviços: "Portais |
xdg-desktop-portal (backend próprio: FileChooser, Settings, captura de tela)")
e ao passo 7 do M5/PLAN (aprovado). A decisão de roteamento/empacotamento vai
para OQ-12; o mecanismo é reversível e não afeta nada até existir roteamento.

Contexto: o critério de saída do M5 (ROADMAP) exige "um app Flatpak abre o
diálogo de arquivo". A tabela da SPEC marca portais como "entra na P3" (rótulo
antigo); o ROADMAP M5 e o plano aprovado do M5 (passo 7) os colocam aqui —
este ADR registra a conciliação. O STATE apontava "sessão D-Bus isolada, pois
o GNOME já é dono dos portais nesta máquina".

A referência **domicile** (consultada, regra do dono) valida o modelo que
resolvesse isso sem bus isolado em produção:

- O shell é o **backend** do `xdg-desktop-portal` real: possui o nome
  `org.freedesktop.impl.portal.desktop.domicile` (`platform/core/compositor/src/portals/mod.rs:82`)
  e **não** o nome do frontend `org.freedesktop.portal.Desktop` — o comentário
  de mod.rs:78-81 é explícito: "Owns the backend name, not the frontend's
  `org.freedesktop.portal.Desktop`, so other portal interfaces still reach
  their own backends".
- Todas as interfaces do backend registram num único caminho
  `/org/freedesktop/portal/desktop` (`platform/portals/core/src/lib.rs:18`).
- `org.freedesktop.impl.portal.FileChooser` com `OpenFile`/`SaveFile`/
  `SaveFiles` (`handle: OwnedObjectPath, app_id, parent_window, title,
  options: HashMap<String, OwnedVariant>`) devolvendo `(u32,
  HashMap<String, OwnedVariant>)` (`platform/portals/file-chooser/src/lib.rs:39-106`).
- `org.freedesktop.impl.portal.Request.Close` cancela o diálogo; a chamada
  termina com response `2` (`platform/portals/core/src/request.rs:14-20`).
- Códigos de resposta: `0` sucesso, `1` cancelado pelo usuário, `2` qualquer
  outro fim (`platform/core/protocol/src/lib.rs:2593-2621`).
- Sem ninguém escutando (shell sem diálogo), a requisição é recusada na hora
  (`platform/portals/core/src/queue.rs:54-68, 257-260`).
- Roteamento: desktop file `UseIn=` + `XDG_CURRENT_DESKTOP` do shell
  (mod.rs:84-89) — decisão de empacotamento, vai para OQ-12.

Decisão:

- **Modelo:** o shellkit é backend de portais e possui
  `org.freedesktop.impl.portal.desktop.shellkit`; interfaces em
  `/org/freedesktop/portal/desktop`. O nome do frontend
  `org.freedesktop.portal.Desktop` **nunca** é pedido — em máquina de dev com
  GNOME, não há conflito (o frontend do GNOME continua roteando para os
  backends dele; o nosso backend só recebe chamadas quando o roteamento
  apontar para ele — OQ-12).
- **Escopo deste bloco:** FileChooser (`OpenFile`/`SaveFile`/`SaveFiles` +
  `Request.Close`) com fila de requisições e seam de resposta tipado
  (`Chosen(paths)` → response `0` com `uris` `file://`; `Canceled` → `1`;
  `Withdrawn`/sem escuta → `2`). Filtros/choices do spec (accept_formats,
  filters, current_filter) ficam para o bloco do diálogo web — registrado,
  nada inventado.
- **Diálogo web + RPC `portal.answer`:** bloco seguinte (publicação de
  requisições como evento para a web e resposta por RPC tipado).
- **Settings/captura:** depois do FileChooser (SPEC os lista no mesmo
  backend; o critério de saída do M5 só exige o diálogo de arquivo).
- **`shellkit-services`** hospeda o mecanismo (mesma casa de notificações/
  tray); `shellkitd` integra no próximo bloco.

Alternativas rejeitadas:

- Possuir o frontend `org.freedesktop.portal.Desktop`: conflita com o GNOME
  em dev (NameTaken) e sequestraría todos os portais da sessão; o domicile
  rejeitou exatamente por isso.
- Bus D-Bus isolado em produção: apps falam o bus da sessão; um bus privado
  só serve a testes (o gate usa nomes próprios por processo, padrão do
  repositório).
- Não ter backend: o critério de saída do M5 (Flatpak abre o diálogo) falha.

Consequências:

- `crates/shellkit-services/src/portals.rs`: backend FileChooser + fila +
  Request; gate com chamadas reais no bus da sessão (nomes próprios, sem
  disputa com o GNOME).
- Em máquina de dev sem roteamento (OQ-12), o backend não recebe chamadas —
  no-op honesto; o critério "Flatpak abre o diálogo" só se prova com o
  roteamento decidido.
- Novas APIs no ledger: `ObjectServer::at/remove` (zbus 6.6.0),
  `futures_channel::oneshot::channel` (lock 0.3.34), assinaturas
  `impl.portal.FileChooser`/`Request` (fonte: domicile, citado acima).