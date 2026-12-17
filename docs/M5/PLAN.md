# M5 — Serviços de sistema e integração (plano)

Data: 2026-12-14 (UTC) · Status: EM ANDAMENTO · Marco: M5 (Tamanho G)
Dependências fechadas: **S5 = GO** (`docs/spikes/S5/REPORT.md`), ADR-0006
(push primário + long-poll de re-sincronização), ADR-0014 (catálogo SDK-DX v2),
ADR-0013 (sem novos patches no Servo). M4 foi **pulado** por ADR-0021 sem
alterar gates; nada aqui reabre o M4.

## Objetivo e critérios de saída (ROADMAP M5 + SPEC 7.2/7.3/7.4 e 8)

Quick settings, notificações e tray funcionando em sessão real, com um app
Flatpak abrindo diálogo de arquivo. Critérios concretos:

1. Os domínios do catálogo SPEC 7.2 passam a ter fonte real no Rust: snapshot
   e patches publicados pelo `shellkitd` (Rust é dono do estado; a web recebe
   snapshot + patches e envia comandos tipados).
2. Todo hook do catálogo existente (`useNetwork`, `useBluetooth`, `useAudio`,
   `usePower`, `useBrightness`, `useNightLight`, `useTheme`, `useNotifications`,
   `useTray`, `useSession`, `useIdle`, `useClipboard`) retorna
   `status: 'loading' | 'ready' | 'unavailable'` e `supported: false` quando o
   hardware/serviço falta, sem lançar; ações retornam Promise com erro tipado
   (`code`, `message`).
3. Ações de escrita (`connect`, `pair`, `setVolume`, `set`, `launch`) têm teste
   real em hardware/VM — não só `MockDesktop`. Onde a ação ainda não existe,
   ela é tipada e rejeita com `unsupported` documentado.
4. Notificações: o compositor passa a ser dono de
   `org.freedesktop.Notifications`; tray: host de StatusNotifierItem e
   DBusMenu. Portais: backend próprio de FileChooser/Settings/captura.
5. Gates: `fmt-gate.sh`, clippy `-D warnings`, `cargo test --workspace`,
   `sdk-ci.sh`, `api-check --verify-ledger` 0 falhas, `no-readback.sh`
   (estático; runtime com o binário de apresentação quando houver),
   `git diff --check`.
6. Evidência bruta em `docs/evidence/M5/`, relatório em `docs/M5/REPORT.md`,
   decisões humanas em ADR/OQ antes de agir.

## Estado atual que se reaproveita

- `crates/shellkit-services` (S5): snapshot imutável de 9 domínios com
  `status`/`supported`; zbus 6.6.0 já no lock, vendorizado e com 12 assinaturas
  no `docs/API-LEDGER.md` seção S5. **Somente leitura e granularidade grossa**
  (ex.: `network` tem `connectivity`/`state`, ainda não tem `wifi.networks`;
  `audio` tem servidor/versão, ainda não tem `nodes`/`streams`).
- `crates/shellkit-protocol`: `ShellSnapshot` já tem `Option<...>` para todos os
  domínios de serviço (`brightness`, `connectivity`, `wifi`, `ethernet`,
  `bluetooth`, `audio`, `power`, `notifications`, `tray`, `clipboard`, `idle`,
  `input`, `theme`, `night_light`, `wallpaper`, `shortcuts`); `None` = domínio
  indisponível. Os tipos (`BrightnessState`, `WifiState`, `AudioState`,
  `PowerState`, `TrayState`, ...) já existem e são gerados para TS via ts-rs.
- `packages/core`/`packages/react`: `shellActions(handle)` já centraliza as
  ações; os hooks do catálogo existem e leem a store por seletor;
  `MockDesktop` dá paridade em navegador comum. Falta ligar ao snapshot real.
- `ShellState::register_method` em `crates/shellkit-web/src/shell_protocol.rs`
  é a tabela de RPC; `shellkitd` já registra `windows.*`/`apps.*`/`shell.*`.

## Arquitetura

```
crates/shellkit-services/   leituras e escritas de sistema (zbus/sysfs/CLI).
                            Sem decisão de política; erros tipados.
crates/shellkit-state/      NOVO: modelo de domínio puro e conversão
                            services::Snapshot -> protocol::{...State}.
                            Testável sem GPU nem D-Bus (P1: extração M5).
crates/shellkitd/           ponte: uma thread/tarefa de serviços publica
                            snapshot inicial no ShellState e patches
                            state.set/state.remove quando um domínio muda;
                            registra RPCs de serviço na mesma tabela.
                            NUNCA bloqueia o loop principal (AGENTS: serviços
                            falam com a thread principal por canais).
crates/shellkit-protocol/   fonte única dos tipos; ts-rs gera protocol.ts.
packages/core + react       hooks e ações já tipados passam a ler os campos
                            reais; MockDesktop usa o mesmo formato.
```

Fluxo (SPEC 4.3/6.1): Rust publica snapshot no `shell.hello`; mudanças viram
`state.set`/`state.remove` por push coalescido (ADR-0006); long-poll só
re-sincroniza após gap. A web envia comandos tipados; Rust decide e publica o
novo estado — a web nunca mantém cópia autoritativa.

## Decisões e restrições

- **Domicile:** reaproveitar decisões de mecanismo de sistema (zbus, sysfs,
  pactl/pw-cli, SNI/DBusMenu, dono de Notifications). **Diferença preservada:**
  eles usam Chromium; o shellkit usa Servo e jamais usará Chromium. Nada de
  motor, `<webview>` ou extensões entra daquela árvore (`referecias/` é
  somente leitura, R9).
- **OQ-10 (audio):** `pactl` não existe nesta máquina; `pw-cli` é provisório
  para leitura. Antes de implementar `useAudio` de escrita, humano decide
  crate `pipewire` vs protocolo pulse vs CLI. Até lá, ações de áudio são
  `unsupported` tipado.
- **R1/R9:** nenhuma API nova entra sem fonte consultada na versão do lock e
  entrada no ledger com `arquivo:linha`. zbus já está verificado na seção S5;
  leituras mais ricas (Wi-Fi, nós de áudio, dispositivos Bluetooth, bateria)
  e qualquer método de escrita exigem novas verificações.
- **Notificações/tray:** o dono atual do nome é o GNOME nesta máquina. O
  servidor próprio do shellkit só roda na sessão do shellkit; não disputar o
  nome com a sessão GNOME em desenvolvimento (registrar limitação).
- Sem readback de pixels; sem novo patch no Servo (ADR-0013/ADR-0010).
- Um spike/tarefa por vez, com orçamento R10 (150 chamadas ou 4 h).

## Passos (commits pequenos, R4)

1. [x] Plano + `docs/STATE.md` (este arquivo).
2. [x] `crates/shellkit-state`: modelo puro e conversões do snapshot do S5 para
   os tipos do protocolo; `None` quando `supported == false`. Três testes sem
   GPU/D-Bus (só preenche brilho, conectividade e presença de áudio; domínios
   sem leitura completa ficam `None`). 5 APIs próprias no ledger. Evidência:
   `docs/evidence/M5/state-*`.
3. [x] `shellkitd`: thread de serviços com leitura inicial síncrona (para o
   `shell.hello`) e refresh a cada 3 s por canal `mpsc`; o loop drena sem
   bloquear e só publica `state.replace` quando o snapshot realmente muda.
   Prova nested exit 0 com `[m5] initial service snapshot` e
   `[m5] state.replace service domains` reais. Nenhuma mudança de valor foi
   observada nos 7 s da prova, então o caminho "mudou ⇒ patch" fica como
   implementado e não observado (não reivindicado como medido). Evidência:
   `docs/evidence/M5/bridge-*`.
4. [x] RPCs de serviço e leituras ricas — **parcial por decisão de escopo**:
   Wi-Fi (`GetDevices` + `Device.Wireless`/`AccessPoint`, SSID UTF-8,
   `secured` por Flags/Wpa/Rsn), bateria via `GetDisplayDevice` do UPower
   (`Type`/`State` 0 ⇒ `present=false`, nunca 0% inventado), RPC
   `services.snapshot` (leitura dos 8 domínios) e 20 ações de escrita
   rejeitando com `unsupported` tipado (testes em `rpc_service_tests`).
   **Fora deste passo, por decisão registrada:** nós/streams de áudio e
   escrita de áudio (OQ-10), lista de notificações (passo 6), perfis salvos
   de Wi-Fi (acompanha `wifi.connect`), Ethernet (sem leitura ainda) e
   Bluetooth `powered` (passo do host de tray/BlueZ ObjectManager).
   Cada API nova verificada no ledger antes do código. Evidência:
   `docs/evidence/M5/rpc-*`, `rich-snapshot-20261214.json`,
   `bridge-rich-nested-20261214.log`, `dbus-types-20261214.txt`.
5. [x] JS: os hooks já liam os campos genéricos do contrato, então o passo
   virou **paridade comprovada**: fixture `realSessionState` no formato EXATO
   da ponte (sem backlight, sem Wi-Fi, sem bateria; áudio presente) prova que
   `useWifi`/`usePower`/`useBrightness` ficam honestos (`present=false` ⇒
   `unavailable`; bateria ausente ⇒ `hasBattery=false/percent=null`, nunca 0%);
   e um shell que responde `unsupported` como o Rust prova que
   `setPowerProfile`/`setVolume`/`connectWifi`/`setBrightness`/`setDnd`
   rejeitam com erro tipado. 13/13 testes React; `sdk-ci.sh` VERDE (typechecks,
   15 core, 13 React, builds, lint, render gate). Evidência:
   `docs/evidence/M5/sdk-ci-20261214.log`, `react-tests-20261214.log`.
6. [x] Servidor de notificações e host de tray — **entregues** (ações:
   2026-12-15). `crates/shellkit-services/src/notifications.rs`
   serve `org.freedesktop.Notifications` (Notify/Close/sinais; caps
   `["body"]` honestos) e a thread de serviços do `shellkitd` mantém a
   conexão viva, fundindo `owned_by_shellkit`/`list`/`dnd` no snapshot a cada
   ciclo. `shellkit_state::notifications` publica o domínio SOMENTE quando o
   nome é nosso — a lista de outra sessão nunca chega à web. Prova nested
   nesta máquina (GNOME é o dono): `[m5] notifications server: owned=false` e
   domínio ausente no `state.replace` — comportamento esperado e honesto; a
   rota com dono próprio é coberta pelos testes do servidor e da conversão.
   Teste de contrato na sessão real com nome próprio por processo:
   `cargo test -p shellkit-services notifications`. Leitura de sinais por um
   cliente segue não coberta.
   **Tray: watcher + leitura de itens entregues.** `crates/shellkit-services/
   src/tray.rs` serve `org.kde.StatusNotifierWatcher` (interface do domicile,
   fonte verbatim) com `RegisterStatusNotifierItem`/`RegisterStatusNotifierHost`
   e propriedades/sinais; `address()` cobre nome, caminho (libappindicator) e
   `nome/caminho`; itens são lidos por `Properties.GetAll` por ciclo
   (provisão reversível em vez de `NameOwnerChanged`), `Passive` não é
   publicado e ilegível é removido. Nomes watcher + host; `shellkit_state::tray`
   publica o domínio somente com `owned_by_shellkit`; menus (DBusMenu) ainda
   NÃO lidos — `menu` sai vazio (o caminho existe em `menu_path`). Prova
   nested nesta máquina: `tray watcher: owned=true` (não havia watcher na
   sessão GNOME), `services changed` com `tray owned=true items=[]` e
   `state.replace` publicando `tray`. Correção honesta registrada: o S5
   detectava o watcher pelo nome errado (`org.freedesktop.*`); o protocolo
   KDE usa `org.kde.StatusNotifierWatcher`. Teste de contrato com item real
   na sessão: `cargo test -p shellkit-services tray`.
   **DBusMenu: leitura entregue.** `read_menu` chama `AboutToShow(0)` (relê
   uma vez se `true`) e `GetLayout(0, -1, [])` (assinatura `iias`, layout
   `(ia{sv}av)`), caminha a árvore com o enum `Variant` (Structure/Dict/Array),
   pula invisíveis/separadores, achata na ordem de leitura com teto de
   profundidade 8 e desescapa rótulos (`&&`/`__`/`_`). `TrayItem.menu` agora
   carrega as entradas reais (`TrayMenuEntryRecord`), mapeadas para
   `TrayMenuEntry` no contrato. **A rota GetLayout sobre um item real de
   aplicativo segue NÃO TESTADA** (não há app de tray nesta máquina); o
   caminho `/NO_DBUSMENU` ⇒ menu vazio é coberto pelo teste de contrato, e a
   conversão é coberta por teste de unidade.
   **Ativação entregue.** `TrayWatcher::activate(connection, id, action)` com
   `call_noreply` (`Activate`/`SecondaryActivate`/`ContextMenu` conforme
   `action`, origem (0,0) — clientes Wayland não posicionam janelas; sem
   token xdg-activation nesta fase) e mapa `id → (bus, path)` mantido pela
   leitura. RPC `tray.activate` real no `shellkitd` (`id`, `action`;
   `unsupported` quando não somos o host, `not_found` para item inexistente),
   fora da lista `unsupported`. Teste de contrato: `Activate` no item de
   teste conta (entrega assíncrona com teto de 2 s) e item inexistente erra.
   Evidência: `docs/evidence/M5/notifications-test-20261214.log`,
   `integration-*`, `tray-*`, `menu-*`, `activate-*`,
   `tray-sources-20261214.txt`.
   **Ações de notificação + perfil de energia (entregues 2026-12-15):**
   RPC `notifications.notify/dismiss/invoke/clear/setDnd` no servidor
   NOSSO (célula Arc com o handle; emissões `NotificationClosed`/
   `ActionInvoked` em thread spawnada — nunca bloqueia o loop; estratégia
   do domicile: o shell aperta, o servidor avisa; invoke não remove);
   servidor de outra sessão ⇒ `unsupported` honesto. Leitura de sinais por
   cliente agora coberta por teste de listener no bus real
   (`emissoes_chegam_a_um_listener_na_sessao_real`). `power.setProfile`
   grava `ActiveProfile` do power-profiles-daemon (UPower 1.90.9 NÃO tem
   SetProfile — introspecção viva na evidência); end-to-end **NÃO
   EXECUTADO** (o daemon perdeu o nome do bus na máquina; SKIP honesto no
   teste). Evidência: `service-actions-20261215.md`.
    **Energia aprovada (2026-12-16):** PPD 0.30 recuperado no system bus;
    `Profiles` real alimenta o QuickSettings e `ActiveProfile` é relido após a
    escrita. Perfil ativo ganha marca visual baseada somente no snapshot.
    Aceite físico com três perfis e retorno a performance; React 18/18.
    Backlight não implementado por ausência de dispositivo. Evidência:
    `power-profiles-20261216.md`. Testes Wi-Fi dependentes de rádio/AP agora
    registram SKIP honesto por pré-condição; workspace verde sem flags de skip.
   **Prova integrada com nome próprio: CONCLUÍDA (2026-12-15).** O wrapper
   `tools/evidence/notification-proof.sh` usa `dbus-run-session` para isolar o
   barramento (sem disputar o GNOME), o `shellkitd` obtém
   `org.freedesktop.Notifications`, e o `NotificationCenter` real do minimal
   exerce notify/dismiss/invoke/clear/setDnd por cliques DOM. Um cliente externo
   envia `Notify` e dois listeners comprovam `ActionInvoked(id,"ok")` e
   `NotificationClosed(id,reason=2)`. A introspecção revelou e o bloco corrigiu
   o contrato do sinal: `NotificationClosed` é `uu`, não `u`; reason 3 no
   `CloseNotification` também tem teste. `GetCapabilities` agora anuncia
   `actions`. Evidência: `notifications-integrated-20261215.md` e
   `notification-proof-*.log`. A prova DOM foi complementada por aceite manual
   APROVADO com `notify-send` no `foot` (`notification-manual-approval-*`);
   captura PNG automatizada ficou NÃO EXECUTADA sem `dev-screenshot`.
   **Quick settings — ações Wi-Fi (2026-12-15):** RPC
   `wifi.setEnabled` grava `WirelessEnabled` no NetworkManager real e
   `wifi.scan` chama `RequestScan(a{sv})` quando há DeviceType=2. Escrita
   idempotente `true→true` confirmada por nova leitura; ausência de placa ⇒
   `not_found`, sem sucesso inventado. `requested=true` não afirma LastScan.
   O preset só mostra toggle/scan com `wifi.present`; teste React cobre os dois
   estados. Follow-up com placa: APs obsoletos ignorados, `Strength=u8`
   corrigido, contrato JS→Rust alinhado a `wifi.*` e **RequestScan físico
   ACEITO**. feedback visual aprovado; `wifi.connect`/`disconnect` implementados com perfil
    salvo ou AP protegido por senha efêmera (sem log); prova física PROVADA com
    `connect→snapshot ativo→disconnect→snapshot nulo`. Evidência:
   `network-actions-20261215.md` (seção 5), `network-stale-ap-*.log` e
   `network-wifi-rpc-contract-green-20261215.log`.
    **Senha e perfil salvo (2026-12-15):** quick settings tem input de senha,
    limpo ao clicar, e lista `Redes salvas` com `Esquecer`. `wifi.forget` usa
    `Settings.Connection.Delete()`, `WifiReading.saved` e `known` derivados da
    lista real de perfis. Red/green em state/RPC/core/React; snapshot real com
    EDMILSON. Evidência: `wifi-password-20261215.md`.
    **Bluetooth (2026-12-15):** leitura real do ObjectManager com
    `Powered`/`Discovering` e dispositivos; RPC setPowered e descoberta;
    preset com lista/erros. Red/green em state/RPC/core/React. Descoberta e
    toggle físicos ficam para validação manual com aprovação. Evidência:
    `bluetooth-quick-settings-20261215.md`.
    **Feedback de descoberta (2026-12-16):** `Discovering` relido/publicado
    imediatamente; `discoveryTarget` mantém “Buscando dispositivos…” até o
    snapshot confirmar, com timeout de 12 s. `publish_bluetooth_field` também
    publica `powered` relido. Testes Rust 1/1 e React 16/16. Evidência:
    `bluetooth-discovery-feedback-20261216.md`.
    **Descoberta própria aprovada (2026-12-16):** conexão D-Bus persistente em
    `OnceLock`; snapshots mantêm `discovering=true` e o Shellkit encontra o
    Infinix SMART 8 sem GNOME Settings. Dispositivos anônimos ficam visíveis
    pelo path e lista vazia mantém o texto de busca. Aceite do dono: “agora
    funciona”. Evidência: `bluetooth-discovery-persistent-20261216.md`.
    **Pareamento aprovado (2026-12-16):** Agent1 `DisplayYesNo` próprio,
    `bluetooth.pairing` e `Device1.Pair`; confirmação explícita no telefone e no
    shell. Layout dos painéis corrigido para não cobrir Confirmar/Cancelar e
    passkeys redigidos no log. `Paired=true` confirmado por busctl. Evidência:
    `bluetooth-pairing-20261216.md`.
    **Despareamento aprovado (2026-12-16):** `bluetooth.forget` chama
    `Adapter1.RemoveDevice` no adaptador do Device1 validado. Desparear só em
    pareados; após o clique do dono, snapshots ficam vazios e o ObjectManager
    não contém mais o telefone. Evidência: `bluetooth-unpair-20261216.md`.
7. [x] Tema/night light, portais (FileChooser/Settings/captura), clipboard e
   arrastar e soltar com gate próprio. Cada um com ADR/OQ se exigir decisão.
   - **Clipboard (web → seleção do Wayland): FECHADO e aprovado pelo dono**
     (`clipboard-physical-approval-20261214.txt`; commits 8649164/bff91f1).
     Caminho inverso (ler seleção alheia na web) segue opt-in, fora do aceite.
   - **Tema/night light (leitura): entregue.** `gsd-color` (`NightLightActive`,
     `Temperature`) e gsettings (`color-scheme`, `accent-color`) em
     `crates/shellkit-services`; ponte pura publica `night_light`/`theme` no
     contrato; agendamento não lido fica `None`. Serviço ausente ⇒ domínio
     `None` (`supported: false`). Escrita de tema continua `unsupported`
     (ADR-0014: [P] só entra no catálogo por novo ADR).
   - **Arrastar e soltar (mecanismo): entregue.** `WaylandDndGrabHandler`
     instala o `DnDGrab` do Smithay (padrão anvil); gate próprio com dois
     clientes Wayland reais (`dnd_grab.rs`: `start_drag` → `enter` → conteúdo
     no fd no drop). Sem catálogo JS (ADR-0014). Sem teste físico com apps.
     **2026-12-15 (ADR-0022, decisão humana):** correções app↔app
     (`cancelled` reseta `dnd_active`; release sobre o WebView chega ao
     Smithay) + arraste desktop→app só texto (`startDrag(text)`, fonte
     `Source` do compositor, RPC `dnd.startDrag`); gate com 3 testes;
     app→desktop = OQ-11.
   - **Ações de serviço (notificações + power): entregues** — ver passo 6
     (2026-12-15); hooks do catálogo já liam os campos do contrato e os
     testes de paridade do passo 5 cobrem o `unsupported` tipado.
   - **Portais (ADR-0023): backend FileChooser + diálogo web entregues**
     (2026-12-15) — modelo do domicile: o shell é o backend do
     xdg-desktop-portal real (nome `org.freedesktop.impl.portal.desktop.shellkit`,
     nunca o frontend); fila + `OpenFile`/`SaveFile`/`SaveFiles` +
     `Request.Close` + respostas 0/1/2; evento `portal.request` + RPC
     `portal.answer`; diálogo demo no minimal. **Prova física end-to-end
     (busctl):** escolha ⇒ `ua{sv} 0 1 "uris" as 1 "file:///tmp/a.txt"`,
     caminho vazio ⇒ 2, Cancelar ⇒ 1. Posse estrita de nome compartilhada
     (`request_owned_name`) endurece notifications/tray também. Filtros do
     spec e withdraw à web ficam para bloco seguinte; roteamento = OQ-12.
   - **Portais — bloco 2 (ADRs 0023/0024) COMPLETO (T1–T5):** Settings/captura,
      filtros/withdraw e roteamento foram entregues e provados via frontend
      real. Firefox (host) e **KWrite Flatpak** abriram o diálogo; o arquivo
      escolhido abriu no KWrite e o dono aprovou. Evidências:
      `docs/evidence/M5/portal-t5-proofs-20261215.md` e
      `portal-t5-flatpak-findings.md`. Interativo/PickColor/Screencast,
      `choices` e PermissionStore ficam fora, com recusa honesta.
8. [ ] Gates finais, relatório com veredito e evidência bruta; commit.

## Riscos e mitigções

- **Granularidade do S5:** o snapshot atual não preenche `WifiState`,
  `AudioState.nodes`, `BluetoothState.devices` nem `BatteryState.percent`.
  Mitigação: passo 4 amplia as leituras com R9/R1; até lá os campos ficam
  `None` (não inventados).
- **Bloqueio do loop:** D-Bus síncrono na thread principal travaria o
  compositor. Mitigação: thread/tarefa própria + canal (regra de arquitetura).
- **Conflito de dono de nome:** GNOME já possui `Notifications` e portais na
  máquina de desenvolvimento. Mitigação: rodar em sessão própria para prova;
  nunca matar a sessão do usuário para "testar".
- **Ações em hardware:** `connect`/`pair`/`set` exigem teste real. Mitigação:
  prova em VM/hardware com evidência; sem isso, `unsupported` e pendência.
- **Toolchain/zbus:** versão 6.x removeu a API blocking; usar `zbus::block_on`
  uma vez e proxies sem cache (já validado no S5).

## Bloco portais 2 (2026-12-15, decisão do dono: "os dois no mesmo bloco")

Escopo aprovado nesta sessão: **completar FileChooser (filtros + withdraw)
e entregar Settings/captura**, mais o **roteamento OQ-12 aprovado**
(ADR-0024). Commits separados por assunto (R4). Fontes consultadas antes
(R9): domicile @ `ec602506` (`platform/portals/settings/src/lib.rs`,
`platform/portals/screenshot/src/lib.rs`), xdg-desktop-portal **1.20.3**
(tag exata instalada; `docs/evidence/M5/portal-routing-sources-20261215.md`),
Smithay pinado (`wayland/image_copy_capture`, `wayland/image_capture_source`),
wayland-protocols 0.32.13 do lock (XMLs staging ext-image-copy-capture /
ext-image-capture-source; feature `staging` necessária no cliente).

Tarefas (em ordem):

- [x] **T1 — FileChooser: filtros do spec + withdraw.** Parse de `filters`
  `a(sa(us))` e `current_filter` `(sa(us))` (assinaturas validadas no
  frontend 1.20.3, `file-chooser.c:328-365`); requisição publicada carrega
  os filtros; resposta pode incluir `current_filter` selecionado
  (`file-chooser.c:100-107` repassa ao app); `withdraw` (`Request.Close`)
  notifica a web (evento `portal.withdraw {id}`) para fechar o diálogo.
  Diálogo demo no minimal com seletor de filtro. Testes no bus real.
- [x] **T2 — Settings backend.** `org.freedesktop.impl.portal.Settings`
  v2 (Read/ReadOne/ReadAll + sinal `SettingChanged`; modelo do domicile):
  `org.freedesktop.appearance` (`color-scheme` u32 1=dark/2=light vindo da
  leitura real de tema; `accent-color` (ddd) do accent lido) e
  `org.gnome.desktop.interface` (`color-scheme` "prefer-dark"/"prefer-light"
  para GTK3). Chaves não lidas (contrast, reduced-motion, ícones, cursor,
  fontes) ⇒ erro para o frontend tentar o próximo backend (nada inventado).
  Alimentado pelo snapshot de tema da thread de serviços; mudança ⇒ sinal.
- [x] **T3 — Roteamento (ADR-0024).** `tools/portal-routing.sh
  enable|disable|status`; `shellkit.portal` + `portals.conf`;
  `XDG_CURRENT_DESKTOP=shellkit` no `spawn_app`. OQ-12 já registrado como
  RESOLVIDO.
- [x] **T4 — Captura (Screenshot, não-interativo).** Mecanismo do SPEC:
  `ext-image-copy-capture-v1` (Smithay pinado tem o módulo; verificado).
  Compositor: `ImageCaptureSourceState` + `OutputCaptureSourceState` +
  `ImageCopyCaptureState`; `frame` enfileira; o loop principal preenche o
  buffer com o FBO do Servo (a cena inteira da rota A) via `read_to_image`
  **sob `dev-screenshot`** (restrição 3; sem a feature ⇒ `frame.fail`
  honesto). Cliente de captura em thread própria (wayland-client para o
  próprio socket; `staging` feature) aloca shm, espera `ready`, grava PNG.
  Backend D-Bus `impl.portal.Screenshot.Screenshot` não-interativo ⇒
  `{uri}`; interativo/PickColor/Screencast ficam registrados para depois.
  Gate com cliente Wayland real (padrão `dnd_grab.rs`).
- [x] **T5 — Provas físicas + gates + relatório.** Com o roteamento ligado,
  `portal_frontend_proof` exercitou OpenFile/filtros/withdraw, Settings e
  Screenshot pelo frontend real; Firefox (host) comprovou escolha/cancel e o
  **KWrite Flatpak** abriu o arquivo escolhido, fechando o critério com
  aceite do dono. TextEditor (GTK4) congela antes do portal e gedit usa
  diálogo nativo: dívidas registradas, não bloqueantes. Gates do passo 5 +
  ledger + STATE/ROADMAP; roteamento desligado ao final.

Fora deste bloco (registrado, nada inventado): FileChooser `choices`
(combo de opções do app), Screenshot interativo/PickColor, Screencast
(PipeWire), permissões/PermissionStore do Screenshot.

## Saída

Relatório `docs/M5/REPORT.md` com o que passou e o que ficou pendente, gates
verdes, evidência bruta e ADRs/OQs para qualquer decisão humana. Marco só é
marcado `CONCLUÍDO` quando todos os critérios acima estiverem provados.
