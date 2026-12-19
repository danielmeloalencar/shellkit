# STATE

Atualizado: 2026-12-19 (UTC) · Sessão: **M5 Fases 0/1 — snapshot de serviços
incremental e não bloqueante. ADR-0026 — pivot da sessão TTY para
usuário + logind: o `shellkitd` roda como o usuário logado no getty (sem
sudo/openvt), o libseat/logind concede DRM master/VT/input, e o shellkit é o
dono de `org.freedesktop.Notifications`. O ADR-0025 (bus privado + `setpriv`)
foi superseded e seu código removido. **ADR-0026 VALIDADO na tty3** em
2026-12-19: `docs/evidence/M4/tty-20261219-021022.log` registra
`notifications server: owned=true`, `tray watcher: owned=true`,
`portal backend: owned=true`, áudio `ready` (`pactl subscribe ativo`) e o
caminho KMS sem privilégio com teardown — ver também
`docs/evidence/M4/tty-20261217-195044.log`. Sessão anterior:
ADR-0025 — áudio e notificações do Quick Settings corrigidos na TTY (bus D-Bus
privado dono do usuário + `pactl` rebaixado via `setpriv`); end-to-end pendente
de run TTY do dono. O backend escolhido foi CLI
`pactl` (`pulseaudio-utils 17.0`), reaproveitando IDs, normalização por canal e
releitura do Domicile `0acdbada…`; o servidor efetivo é `pipewire-pulse 1.4.2`.
O dono aprovou o funcionamento no nested com `--desktop examples/minimal/dist`,
mas reportou que o `<select>` nativo não abria, que o slider disparava um RPC
por movimento e que apenas dois sinks brutos apareciam, sem os nomes amigáveis
do GNOME. Corrigido com seletor em botões, commit do volume só no release e
perfil de placa por porta (`HDMI / DisplayPort — GA106…`, `Saída de linha —
Starship…`), usando `pactl -f json list cards` e `set-card-profile`. O dono
retestou o bundle final e aprovou: "agora está aprovado". Nenhuma crate de áudio
foi adicionada e nenhum hardware foi ativado para testes. Backlight permanece
`supported:false` porque `/sys/class/backlight` está vazio. **M4 PULADO — NÃO
GO; M5 EM ANDAMENTO** (brilho sem dispositivo; demais pendências registradas).
**Startup TTY corrigido (2026-12-18):** removido `collect()` síncrono do thread
principal que travava ~51 s no timeout de ativação D-Bus do `org.bluez`
(`service_start_timeout=25000ms`). Adicionado `Snapshot::loading()` em
`shellkit-services` e usado no `shellkitd` como estado inicial. Thread de
serviços faz a primeira leitura real assincronamente. Evidência:
`docs/evidence/M5/tty-startup-fix-20261218.md`. Startup nested: 0,2 s
(`load_status@203 HeadParsed` vs 51 s antes). **Insuficiente:** a Fase 0 mediu
na tty3 `bluetooth=50.000,1 ms` e `total=50.329,9 ms` — o custo de ~50 s
governava notificações e portal Settings, não só o boot. Corrigido na Fase 1
(guarda `ListNames`, timeout 2 s, paralelismo, `state.set` por domínio, aviso
de notificação em tempo real e tema no boot); medição local pós-fix:
`total=24,4 ms`. Evidência: `docs/evidence/M5/phase0-timing-20261218.md` e
`docs/evidence/M5/fase1-gates-20261219.md`.

## Tarefa atual

**M5 — Serviços de sistema e integração — EM ANDAMENTO.** Portais T1–T5,
notificações e quick settings Wi-Fi estão entregues. Notificações têm prova
DOM + aceite manual com `notify-send` no `foot`. Rede tem 3 APs legíveis, escrita idempotente, `RequestScan` real, feedback
visual **APROVADO** (`wifi-ui-approval-20261215.txt`), 20 testes core e
14 React. Evidências:
`docs/evidence/M5/notifications-integrated-20261215.md`,
`notification-manual-approval-20261215.txt` e
`docs/evidence/M5/network-actions-20261215.md` (seção 5 = hardware),
`docs/evidence/M5/wifi-password-20261215.md` (senha e perfil salvo) e
`docs/evidence/M5/bluetooth-quick-settings-20261215.md`. O follow-up de
feedback está em `docs/evidence/M5/bluetooth-discovery-feedback-20261216.md`;
a prova física sem GNOME e a conexão persistente estão em
`docs/evidence/M5/bluetooth-discovery-persistent-20261216.md` e
`docs/evidence/M5/bluetooth-pairing-20261216.md` (Agent1, aceite físico e layout)
e `docs/evidence/M5/bluetooth-unpair-20261216.md` (RemoveDevice e objeto ausente).
Energia e destaque ativo: `docs/evidence/M5/power-profiles-20261216.md`.
Áudio: `docs/evidence/M5/audio-20261217.md` (OQ-10 resolvida; leitura/ação
idempotente reais), `docs/evidence/M5/audio-ui-fix-20261217.md` (seletor e
slider) e `docs/evidence/M5/audio-profiles-20261217.md` (perfis/portas com
nomes amigáveis, **aceite manual APROVADO — `audio-profiles-approval-20261217.txt`**).
Pendências do M5: brilho só poderá ser escrito quando houver dispositivo.
Dívidas de cliente: GTK4 congela (TextEditor) e renderização
deslocada; gedit nativo — follow-up separado.

## Próxima ação exata

**M5 Fases 0/1 FECHADAS.** ADR-0026 validado; latência de serviços validada na
tty3 (`tty-20261219-024204.log`: 20 ciclos de 11,7–13,3 ms, zero domínios
`null`, portal no boot) e notificações aceitas em `tty-20261219-024906.log`
(`owned=true`, `[m5] notifications latency ms=1`, `notify-send` visível —
aceite visual do dono: "Sim, apareceu"). Evidências:
`docs/evidence/M5/fase1-final-tty-validation-20261219.md` e
`docs/evidence/M5/fase1-notify-acceptance-20261219.md`. Depois da medição, o
log de latência foi movido depois do dedupe (commit `a2bbc177`, binário
`a2bbc177102d6fe5f445270bf477158558dd0535aa6e2b0f0741a4504b60565b`) — só
diagnóstico/teste; a funcionalidade aceita é a do binário `8094df31…9b`.

Próxima ação: **Fase 2 — dívida de apps**, se o dono quiser fechar: A/B com
`WAYLAND_DEBUG=1`, `GTK_A11Y=none NO_AT_BRIDGE=1` e `--new-instance` em
gnome-text-editor/gnome-clocks/kwrite/gnome-disks, antes de aplicar a correção
de `dbus-update-activation-environment` proposta em
`docs/evidence/M5/fase2-app-environment-static-20261219.md` (mudança do modelo
de sessão exige ADR). Brilho permanece somente leitura/supported:false nesta
máquina; testes de hardware continuam com SKIP honesto quando a pré-condição
falta. Nenhum gate do M4/ADR-0017/0020/0021/OQ-9 foi tocado.

## Bloqueio do passo 7 (clipboard) — diagnosticado e corrigido em 2026-12-14

O dono reportou "nao cola nada em nenhum app" na sessão aninhada
(`clipboard-nested-manual-20261214.log`: foot conectou e virou janela, mas nada
colava). Causa raiz: `SeatHandler::focus_changed` do `shellkit-compositor` era
vazio; o Smithay só entrega a seleção ao cliente com *clipboard focus*
(`seat_data.rs:142-171`), e esse foco só é atualizado por
`set_data_device_focus`. O foco de teclado chegava (instrumentação
`[DEBUG-clip2]` com `focused=true`, removida), mas a oferta nunca era enviada.
Fix: `focus_changed` agora mapeia a superfície focada ao `Client` e chama
`set_data_device_focus` (padrão do anvil `anvil/src/state.rs:312-320`);
`State` passou a guardar o `DisplayHandle`.

Loop de feedback: `crates/shellkit-compositor/tests/clipboard_selection.rs`
conecta um cliente Wayland real (seat, data device, toplevel xdg), cobre as
duas ordens (copiar antes e depois do foco), verifica MIME types e lê o
conteúdo escrito no fd via `receive`. Vermelho antes do fix com a mensagem
"BUG DO DONO: o app focado não recebeu nenhuma oferta" (5,01 s);
verde depois (0,01 s). Evidências em `docs/evidence/M5/clipboard-focus-*`.
Gates: workspace tests, clippy do escopo CI, fmt, ledger 408 ok/0 falhas,
no-readback, sdk-ci e diff-check verdes. `clippy --workspace --all-targets`
continua falhando em examples pré-existentes de shellkit-web (fora do diff).
APIs novas registradas no ledger: `set_data_device_focus`, `DisplayHandle::get_client`
e APIs do cliente de prova. Logs permanentes sem conteúdo (só bytes):
`[m5] clipboard.copy aplicado` e `[comp] clipboard: seleção entregue`.

Na sessão física seguinte o dono confirmou que **Kate → foot funciona**, mas
"clicar no copiar no topo do desktop e tentar colar em qualquer programa não
cola nada"; o log mostrou zero `[m5] clipboard.copy aplicado` e 6 erros de
console `shell padrão não configurado`. Segunda causa raiz, no caminho web→Rust:
1. `examples/minimal` chamava `copyToClipboard` do catalog global, que exige
   `setDefaultShell` — o exemplo só tem `<ShellProvider>`; o clique lançava
   antes de qualquer RPC. Corrigido para `useClipboard()` (hook vinculado ao
   contexto).
2. Mesmo chegando, o JS envia `{ content, mimetype }` (`actions.ts:216`) e o
   handler Rust lia `text` — copiaria string vazia. Corrigido para `content`.

Testes de regressão: `rpc_service_tests::clipboard_copy_usa_a_chave_de_payload
_do_catalogo` (seam real: registra o RPC e inspeciona a fila de WebCommand) e
`catalog.test.mjs` (payload `{content,mimetype}`). Ambos verdes; sdk-ci,
workspace tests, clippy do escopo CI, fmt, ledger 409 ok/0 falhas,
no-readback e diff-check verdes. Evidências `clipboard-web-contract-*`.

**Aceite físico APROVADO pelo dono: "agora funcionou. Aprovado"** — sessão
aninhada com binário `e46bc048…`: 3× `[m5] clipboard.copy aplicado bytes=46`
e `[comp] clipboard: seleção entregue mime=text/plain;charset=utf-8 bytes=46`
(`clipboard-physical-approval-20261214.txt`). Clipboard do passo 7 FECHADO.
Observação honesta: o caminho inverso (seleção de cliente externo lida pela
web) continua opt-in/não implementado — não foi testado nem afirmado aqui.

**Passo 7 (tema/night light, leitura) implementado em 2026-12-14.** Fontes
reais consultadas e salvas em `theme-night-light-sources-20261214.txt`
(introspecção de `org.gnome.SettingsDaemon.Color`: `NightLightActive`/`b`,
`Temperature`/`u`; gsettings `color-scheme`/`accent-color`). `shellkit-services`
passa a ler ambos; sem gsd-color/gsettings o domínio fica `supported: false`
com razão. `shellkit-state` publica `NightLightState` e `ThemeState` na ponte;
`schedule` permanece `None` (agendamento ainda não lido — nada inventado).
Escrita de tema segue `unsupported` (ADR-0014). Testes: `theme_scheme_*` e
`night_light_e_tema_publicam_leitura_real_e_limpam_quando_ausentes`; gates
verdes (workspace, clippy, fmt, ledger 409 ok/0 falhas, no-readback, sdk-ci,
diff-check). **Verificado em sessão aninhada** (binário `61831453…`,
`theme-night-light-nested-20261214.log`): `night_light` ready com
`active=false, temperature=6500` e `theme` ready com `scheme=dark,
follow_system=false, accent=blue`, ambos batendo com as fontes lidas;
`state.replace` marca `night_light=true, theme=true`. Sem teste físico do dono
(domínios somente leitura).

**Passo 7 (arrastar e soltar) implementado em 2026-12-15.** Mecanismo:
`WaylandDndGrabHandler::dnd_requested` instala `DnDGrab::new_pointer`/
`new_touch` e `DndGrabHandler` com o padrão vazio (sem estado de ícone;
ADR-0014 mantém DnD fora do catálogo JS). Gate próprio com dois clientes
Wayland reais (`tests/dnd_grab.rs`): origem faz `start_drag` com o serial do
botão, alvo recebe `wl_data_device.enter` com a oferta e o conteúdo é escrito
no fd no drop — verde em 0,01 s. As iterações vermelhas do harness (movimento
depois da assertion, `receive` sem `step`, origem sem escrever no fd) estão em
`dnd-grab-iterations-20261215.txt`. Sem teste físico com apps reais; sem
residual de instrumentação. Gates verdes (workspace, clippy, fmt, ledger
423 ok/0 falhas, no-readback, sdk-ci, diff-check). Restam no passo 7:
**portais** (FileChooser/Settings/captura — exigem ADR/OQ e sessão D-Bus
isolada, pois o GNOME já é dono dos portais nesta máquina).

**Passo 7 (DnD correções + desktop→app) implementado em 2026-12-15 (ADR-0022,
decisão humana: "fase B no mesmo trabalho, só texto").** Análise: o domicile
**não** resolve desktop↔app (`KNOWN-GAPS.md:85-90`; o `DeskDragHandler` dele é
código Chromium/aura, fora do `wl_data_device`) — design próprio sobre o
Smithay pinado, com a trait pública `Source`. Entregue:

1. **Correções app↔app:** `DndGrabHandler::cancelled` reseta `dnd_active`
   (antes ficava preso em grab cancelado); release sobre o WebView durante
   `dnd_active` agora é encaminhado ao Smithay (antes o grab ficava pendurado
   e o próximo drop saía na posição errada); `dnd_active` só é marcado após o
   grab instalar de fato; instrumentação `[DEBUG-dnd]` removida (logs
   permanentes `[comp] dnd: ...`). O trabalho de roteamento não commitado da
   sessão anterior (`dnd_active`, `pointer_motion_hit`, motion-over-WebView)
   entrou no commit `b02dbe8`.
2. **Desktop→app (texto):** `DesktopTextSource` (fonte `Source` do próprio
   compositor) + `Compositor::start_server_drag` (grab `DnDGrab` com
   `GrabStartData` sintetizado, focus `None`); RPC `dnd.startDrag` payload
   `{ text }` (chave espelhada por `dnd_start_text`); capacidade de catálogo
   `startDrag(text)` (emenda ao ADR-0014: sai da lista [P] só como função
   imperativa, sem hook — ação sem estado reativo); botão esquerdo
   fisicamente pressionado é validado no loop (nunca grab zumbi); botão demo
   "arrastar" no `examples/minimal`.
3. **Gate:** `dnd_grab.rs` agora com 3 testes verdes (cliente↔cliente,
   cancelamento com `wl_data_source.cancelled`, arraste sintetizado do
   desktop com conteúdo no fd e release encerrando o grab); testes serializados
   (mutex) porque `WAYLAND_DISPLAY` é global do processo.
4. **App→desktop (entregar drop à web): FORA** — OQ-11 (drop sem alvo cancela,
   honesto).
5. Gates: fmt-gate VERDE, clippy escopo limpo (avisos só em examples
   congelados de shellkit-web, fora do diff), workspace 0 falhas (43 shellkitd
   + 3 dnd_grab), ledger **435 ok/0 falhas**, no-readback estático VERDE,
   sdk-ci VERDE, core 19 testes. Evidência: `docs/evidence/M5/dnd-adr0022-*`
   e os diagnostics nested da sessão anterior (`dnd-route/routing2/smithay/
   test2/diag/physical-nested-20261215.log`, com `dropped validated=true` e
   kwrite aberto — ponteiro real na janela nested, não injeção automatizada).
6. **Teste físico do dono APROVADO ("agora funcionou", 2026-12-15):** run
   nested com apps reais — Fase B: `desktop→app entregue
   mime=text/plain;charset=utf-8 bytes=41` no KWrite (título virou "Sem
   título *"); Fase A: 2 arrastes KWrite→Kate com `validated=true
   target=true` e texto inserido no Kate. Releases sobre o desktop
   cancelam honesto (`alvo=false`, OQ-11). Causa raiz do desktop→app
   fechada nesta trilha: o release era pinado à rota do press (web) e o
   drop morria sem alvo — corrigido para hit-test durante o grab
   (`8ff87a0`). Evidência: `docs/evidence/M5/dnd-fisico-aprovado-20261215.log`.
   Instrumentação temporária `[m5-dnd]` removida após a prova.

O M4 foi **pulado** por decisão humana (ADR-0021), sem alterar SPEC 6.3,
ADR-0017 ou qualquer gate. GO técnico parcial; NO-GO de produto pelo gate
commit→present (p95 41,69/41,62 ms e 45,66/45,58 ms contra 33,4 ms). O modo
`shellkitd session` usa libseat/udev/libinput e DRM/KMS com GBM/EGL/GLES; uma
GPU e todos os conectores do startup em extend horizontal, recortando a textura
do mesmo WebView. As runs `012802`/`012909` provaram teardown limpo (master uma
vez, `EINVAL=0`, retorno por libseat, exit 0), dmabuf/GPU e aceite visual do
dono; não houve registro de pause/resume manual nem amostras de drag offset.
`frames_lost` usou `vblank_timestamp_count` com `drm_sequence_valid=false`,
sem sequência inventada. Nenhuma nova run NVIDIA será executada nesta fase.
OQ-9 (latência) ficou respondida pelo pulo, sem fechamento do gate; OQ-8
(prova seq-based em Intel/AMD) continua pendente para retomada futura.

Estado físico já observado pelo dono:
1. **Aprovado em `tty-20261211-034323.log`**: orientação, mouse, teclado, clique,
   cursor, áudio e retorno responsivo ao GNOME. A ordem dos monitores não foi
   confirmada explicitamente.
2. **Reprovado no JSON da mesma execução**: commit→present p95 32,668/34,114 ms
   nas duas saídas (gate 16,67 ms); drag offset p95 146,777 px (346 amostras).
   Input→present p95 34,695/35,133 ms passou no gate de 50 ms.
3. **Métricas de perda não confiáveis**: todos os page flips registraram
   `seq=0`; `frames_lost: 0` é consequência do cálculo atual, não prova de zero
   perdas. O launcher terminou com exit 8 e `Failed to drop drm master state ...
   os error 22`, apesar do JSON válido.

Candidata de sincronização do arraste:
1. **Regressão de primeiro frame**: `run_move_proof` não tenta mais cinco frames
   nem deixa o `eval_json` posterior curar a amostra. Sem correção, a amostra 2
   falha por submit sem nova display list pintada
   (`drag-first-frame-red-20261211.log`).
2. **Sincronização antes do present**: com ponteiro pendente, `frame_once`
   aguarda `installed_epoch_count` avançar no wait existente de até 13 ms. O
   cursor continua independente, não há readback nem patch novo no Servo, e o
   ADR-0016 permanece: geometria autoritativa no Rust. O throttle da RPC não foi
   alterado nesta investigação.
3. **Nested verde**: handoff p95 11,554 ms e transform p95 11,973 ms, ambos com
   40 amostras e offset p95/máximo 0; minimal e resize também passaram. Uma
   tentativa de restringir a espera a `InteractiveGrab` foi rejeitada porque
   reprovou transform.
4. **Gates verdes**: build, 25 testes `shellkitd`, Clippy `-D warnings`,
   `fmt-gate.sh`, ledger 293 ok/0 falhas, `no-readback.sh` estático+runtime
   (controle 2, caminho normal 0, 513 submits) e `git diff --check`.
5. **Aceite visual em TTY/DRM APROVADO pelo dono ("está ótimo")** com o binário
   SHA-256 `11c0ee312424e37cefe6754dfca3555e2f6f4b7b9cef510676f36b199f23a790`.
   Evidências: `tty-20261211-123359`, `123420`, `123442` e
   `drag-visual-acceptance-20261211.txt`. As três execuções confirmam o hash e
   page flips nas duas saídas, mas têm `sample_counts.drag_offset=0` e repetem
   `seq=0` e launcher exit 8. A ordem dos monitores não foi confirmada.
6. **Duas medições físicas de 60 s com aceite visual**: `130003` teve 234
   amostras de drag, offset p95 42,678 px e commit→present p95 33,769/33,761 ms;
   `130128` não coletou drag e teve commit→present p95 32,894/32,925 ms. Ambas
   passaram input→present, mas reprovaram commit→present e repetiram `seq=0` e
   exit 8. O dono aprovou ambas visualmente, inclusive ordem dos monitores e
   retorno ao GNOME (`physical-60s-acceptance-20261211.txt`).
7. **Abertura de clientes CORRIGIDA e aceita (run `141500`, binário
   `1f162a98…3735372`)**: Chrome, Edge e SuperTuxKart abriram toplevels reais
   ("sim. todos abriram"). Causa da falha original: `spawn_app` sem ambiente
   Wayland/PATH correto; agora usa `setpriv` com `SUDO_UID`/`SUDO_GID`, remove
   `DISPLAY`/`WAYLAND_SOCKET`, acrescenta `/usr/games`, herda stderr e ajusta o
   dono do socket (run `134055` reproduziu a falha; logs em `docs/evidence/M4/`).
8. **Lag do SuperTuxKart diagnosticado: renderização por CPU (llvmpipe)**, não
   no compositor (que já é GPU). O global `zwp_linux_dmabuf` era v3 sem
   `main_device`; o Mesa do cliente não acha o render node e cai para
   llvmpipe+SHM (evidência: stdout.log do jogo e `kind=shm` em nested e TTY).
   Correção: global v4 com `DmabufFeedback` (receita anvil winit.rs:148-189;
   ledger 2026-12-11). **Reteste físico pendente** com binário `a72d7dcf…ea4`.
9. **Maximize pegava os dois monitores** (session): `set_maximized` usava a
   mesa inteira; corrigido para a saída que contém o centro da janela
   (`WindowModel::set_outputs` + teste). O "travamento" ao maximizar é
   consequência do llvmpipe em 3840×1080.

Diagnóstico completo, Domicile, resultados brutos e pendências:
`docs/evidence/M4/REPORT.md`.

**TRILHA JS SDK-DX v2 CONCLUÍDA (2026-12-08, sessão 15, decisão humana):**
o contrato é o **catálogo de capacidades** (`docs/SDK-DX.md` v2, ADR-0014
emendado): função imperativa + hook reativo sobre o mesmo core/store, tipos
ts-rs do `shellkit-protocol`, MockDesktop com paridade, componentes opcionais
headless-first e os dois examples exigidos. A auditoria final completou
`useRecentApps`, `supported` uniforme, os 10 presets e o isolamento de ações
por provider com `shellActions(handle)`. Gates locais e GitHub Actions verdes
(run 48145279492); evidência `docs/evidence/JS/`. [P] ficou fora; nenhum patch
Servo ou contato upstream. O P1 foi concluído na sessão 16; segue o M4.

**P1 CONCLUÍDO (2026-12-09, sessão 16):** plano e decisões de escopo em
`docs/P1/PLAN.md`. Escopo decidido pelo humano: nasce `crates/shellkitd`
(modo nested) extraindo o mecanismo do s6-harness para biblioteca (harnesses
congelados, não tocados); `useApps` com o crate `freedesktop-desktop-entry`
(verificar fonte na versão do lock antes de usar — R9.5); `useWindows` com
subconjunto funcional (focus/close/setGeometry/raise/minimize/maximize) e erro
tipado `unsupported` para o resto do catálogo até M4/M7. ADR-0013 vigente:
sem novos patches no Servo.

M0 foi **CONCLUÍDO** (sessões anteriores): gate G1 registrado (ADRs 0001/0002/0004/0005/0009 ACEITOS), builds padrão refeitos pós-apt (Servo com media OK 9m25s; anvil com `udev` OK 1m59s), `doctor.sh` VERDE com 0 avisos, **S0 = GO**, OQ-3 fechado.

## Feito (com evidência)

- **M5 FASE 0/1 — SNAPSHOT INCREMENTAL E NÃO BLOQUEANTE (2026-12-19).**
  Fase 0: instrumentação `[m5-svc] dominio=X ms=Y` em `collect()` e medição
  REAL na tty3 pelo dono (`docs/evidence/M4/tty-20261219-021022.log`, hash do
  binário confere): `bluetooth=50.000,1 ms` (duas ativações de 25 s:
  `RegisterAgent` + `GetManagedObjects`), `total=50.329,9 ms`; nenhum outro
  domínio com timeout. Fase 1: (a) guarda `ListNames` em bluetooth, NM,
  UPower/PPD e logind, (b) timeout de 2 s por domínio (pior sadio medido
  311,9 ms), (c) `join!` num único `zbus::block_on`, (d) `ServiceUpdate` +
  `state.set` por domínio (boot segue `state.replace`), (e) listener de
  notificações publicando no ato do `Notify`/`Close`/DND, (f) gsettings lido
  antes do primeiro `collect()` para o portal Settings responder desde o
  boot. Primeira revalidação na tty3
  (`docs/evidence/M4/tty-20261219-023355.log`): **PARCIAL** — boot em 81,9 ms,
  portal respondendo antes da primeira publicação e nenhum bloco de 50 s, mas
  `pactl` bloqueou o executor por 23 s e jogou três domínios a `null`.
  Corrigido em `3500fb6` com `blocking()` para leituras síncronas (thread
  comum, sem runtime novo) e log `[m5] notifications latency ms`; medição
  local final `total=13,15 ms`. 175 testes, clippy, fmt-gate, ledger 538/0,
  sdk-ci, no-readback estático e diff-check verdes. Evidência:
  `docs/evidence/M5/phase0-timing-20261218.md`,
  `docs/evidence/M5/fase1-gates-20261219.md` e
  `docs/evidence/M5/fase1-tty-validation-20261219.md`. Validação final na tty3
  (`tty-20261219-024204.log`, mesmo binário): 20 ciclos de 11,7–13,3 ms, zero
  domínios `null`, portal no boot — **latência fechada**. Notificações
  **ACEITAS** em `tty-20261219-024906.log` com GNOME deslogado:
  `notifications server: owned=true`, `[m5] notifications latency ms=1` e
  aceite visual do dono ("Sim, apareceu"). Evidência:
  `docs/evidence/M5/fase1-final-tty-validation-20261219.md` e
  `docs/evidence/M5/fase1-notify-acceptance-20261219.md`.
- **M5 FASE 2 — INVESTIGAÇÃO ESTÁTICA DO AMBIENTE DE APPS (2026-12-19).**
  Causa apontada (sem launch físico): `crates/shellkitd/src/apps.rs:110-116`
  injeta `WAYLAND_DISPLAY`/`XDG_CURRENT_DESKTOP=shellkit` só em apps que o
  shell inicia; apps ativados por D-Bus (gnome-text-editor, gnome-clocks,
  kwrite, gnome-disks) herdam o ambiente da ativação, e
  `tools/test-tty.sh:321-322` nunca chama
  `dbus-update-activation-environment` — `systemctl --user show-environment`
  traz `WAYLAND_DISPLAY=wayland-0`/`XDG_CURRENT_DESKTOP=GNOME`. Além disso
  `tools/portal-routing.sh status` mostra `portals.conf` ausente e
  `UseIn=shellkit` sem efeito. Correção proposta (env no D-Bus/systemd +
  cleanup), **não aplicada**: depends da prova A/B na tty3. Evidência:
  `docs/evidence/M5/fase2-app-environment-static-20261219.md`.
- **M5 TTY — SESSÃO USUÁRIO+LOGIND (2026-12-18, ADR-0026, supersede o 0025).**
  A sessão TTY passa a rodar o `shellkitd` como o **usuário logado no getty**,
  sem `sudo`/`openvt`: o libseat/logind concede DRM master, o VT e o input, e o
  shellkit é o dono de `org.freedesktop.Notifications`/tray/portais no bus de
  sessão do usuário. Removidos o bus privado e o `setpriv` do `pactl` do
  ADR-0025 (código morto) e a mecânica root-only do launcher (`openvt`/`chvt`/
  `configure_drm_debug`/PID-status). `session.rs` já tolerava o caminho sem
  privilégio (`grant_render_node_access` no-op sem `SUDO_UID`; `return_vt`
  opcional); só o comment obsoleto "root via sudo/openvt" foi corrigido. Gates:
  `cargo build -p shellkitd` exit 0, `cargo test -p shellkitd --bin shellkitd`
  52/52, clippy do escopo limpo, `bash -n` dos dois launchers, `session.rs`
  fmt-clean (os 2 diffs de fmt em `main.rs` são pré-existentes). **Pendente:
  re-validação física do KMS sem privilégio + `owned=true` na tty3** (o dono
  desloga do GNOME, loga no getty e roda `./tools/test-tty-quick.sh` sem sudo).
  Evidência: `docs/adr/0026-sessao-tty-usuario-logind.md`; as runs root que
  motivaram o pivot em `docs/evidence/M4/tty-20261217-02021*`/`-02044*`.
- **M5 TTY — STARTUP NÃO BLOQUEANTE (2026-12-18).** Removido `shellkit_services::collect()`
  síncrono do thread principal que travava ~51 s no timeout de ativação D-Bus
  do `org.bluez` (`service_start_timeout=25000ms`, `Exec=/bin/false` no
  systemd). Adicionado `Snapshot::loading()` em `shellkit-services` (todos
  serviços `unavailable` com razão "não carregado") e usado no `shellkitd` como
  estado inicial. A thread de serviços (já existente) faz a primeira leitura real
  assincronamente e envia pelo canal. Startup nested: 0,2 s (`load_status@203
  HeadParsed`) vs 51 s antes. Gates: workspace 158/158 testes, sdk-ci VERDE,
  ledger 530 ok/0 falhas, no-readback VERDE, fmt/clippy limpos. Evidência:
  `docs/evidence/M5/tty-startup-fix-20261218.md`.
- **M5 TTY — ÁUDIO E NOTIFICAÇÕES DO QUICK SETTINGS CORRIGIDOS NA SESSÃO TTY
  (2026-12-17, ADR-0025).** Na sessão TTY o `shellkitd` roda como root: o
  `pactl` era recusado pelo `XDG_RUNTIME_DIR` de outro uid (áudio morto) e o
  launcher não repassava `DBUS_SESSION_BUS_ADDRESS`, então a camada de serviços
  caía no bus do GNOME (notificações/tray/portais `unavailable`; `notify-send`
  ia pro GNOME). Decisão humana: opção A. Entregue: (1) `test-tty.sh` (session)
  sobe um `dbus-daemon --session` **dono do usuário** via `setpriv` e exporta
  `DBUS_SESSION_BUS_ADDRESS` para o `shellkitd` e os apps (o zbus lê a variável a
  cada conexão — nenhum código Rust do shell mudou para o bus); o `cleanup()`
  mata o bus. (2) `run_pactl`/`start_audio_watcher` envolvem o `pactl` com
  `setpriv --reuid/--regid/--init-groups` quando `SUDO_UID` existe (mesma
  identidade do `spawn_app`); nested segue direto. Gates: `cargo test -p
  shellkit-services --lib pactl` 4/4, suíte do crate 36/36, clippy do escopo
  limpo, `bash -n` dos launchers, mecânica do bus validada (endereço + socket
  dono do uid). **End-to-end `owned=true` pendente na TTY root (ADR-0025)**:
  a run nested de validação travou no `collect()` inicial porque **`bluetoothd`
  está `inactive`** (timeout 25 s). **RESOLVIDO em 2026-12-18 pelo ADR-0026**:
  o `collect()` síncrono foi removido do thread principal (pivot para usuário
  sem privilégio + `Snapshot::loading()`). Evidência:
  `docs/evidence/M5/tty-private-bus-20261217.md`; ADR em
  `docs/adr/0025-bus-privado-e-identidade-de-servicos-no-tty.md`.
- **M5 ÁUDIO — PERFIS DE PLACA COM NOMES AMIGÁVEIS (2026-12-17).** O dono
  mostrou que o GNOME lista quatro saídas (`HDMI / DisplayPort`,
  `HDMI / DisplayPort 2`, `Saída de linha`, `Saída digital (S/PDIF)`) enquanto o
  Quick Settings mostrava só dois sinks brutos. `read_audio` agora lê
  `pactl -f json list cards`, escolhe o melhor perfil de saída por porta
  disponível e publica escolhas `profile:<card>:<profile>` com rótulo
  `porta — placa`; `audio.setDefaultOutput` aceita esse ID e chama
  `pactl -- set-card-profile` com releitura. React 21/21, services 3/3, RPC
  idempotente do perfil ativo. Evidência: `docs/evidence/M5/audio-profiles-20261217.md`.
  Reteste manual pendente.
- **M5 ÁUDIO — UI CORRIGIDA APÓS ACEITE MANUAL (2026-12-17).** O dono aprovou
  o nested com `--desktop examples/minimal/dist`, mas o `<select>` nativo não
  abria no Servo e cada movimento do slider disparava `audio.setVolume`, com a
  releitura reposicionando o controle (`docs/evidence/M5/audio-manual-desktop-20261217.log:514-566`).
  O Quick Settings agora usa botão + lista própria para escolher saída e mantém
  o volume local durante o arraste, enviando o RPC só em `pointerup`/`keyup`/`blur`;
  rótulo com `tabular-nums` e largura fixa. React 21/21 e sdk-ci VERDE.
  Evidência: `docs/evidence/M5/audio-ui-fix-20261217.md`. Reteste manual pendente.
- **M5 ÁUDIO — OQ-10 RESOLVIDA; `pactl` RICO E SETE AÇÕES IMPLEMENTADOS
  (2026-12-17).** Humano decidiu CLI `pactl`
  (`pulseaudio-utils 17.0+dfsg1-2+b1`), reutilizando o modelo do Domicile
  `0acdbada…`: IDs `output:`/`input:`/`playback:`/`recording:`, normalização
  pelo maior canal e releitura obrigatória após escrita. `read_audio` usa
  `pactl -f json info/list`; `shellkit_state` publica nós e streams reais; sete
  RPCs `audio.*` foram registrados; Quick Settings mostra saída default, volume
  e mudo sem mudança otimista. O watcher mantém um `pactl -f json subscribe`
  único e ignora eventos `client`; o polling de 3 s continua como fallback.
  Gates: workspace 0 falhas, targeted 3+1, React 20/20, core 21/21, clippy do
  escopo, fmt, ledger 524/0, no-readback estático e diff-check. Evidência:
  `docs/evidence/M5/audio-20261217.md`. **Honesto:** as ações foram provadas
  reaplicando o estado atual (idempotente), não por transição audível; volume
  usa o maior canal como leitura do Domicile e não há coalescência de pedidos
  enfileirados, apenas serialização. Aceite manual pendente.
- **M5 QUICK SETTINGS WI-FI — AÇÕES ENTREGUES; SCAN FÍSICO PROVADO
  (2026-12-15).** `wifi.setEnabled` grava `WirelessEnabled` no daemon
  real e foi provado idempotente (`true→true` + releitura), sem transição de
  rádio. `wifi.scan` procura DeviceType=2 e chama `RequestScan({})`; sem
  placa responde `not_found` (tipos reais 32/1/13), nunca `requested` falso.
  `QuickSettings` ganhou “Buscar redes” e só mostra ações com `wifi.present`.
  Red `unsupported` → green no RPC real; 14 testes React; workspace 0 falhas
  (49 shellkitd/27 services), clippy escopo, SDK 19+14, ledger 477/0, fmt,
  no-readback estático e diff-check verdes. Evidência:
  `docs/evidence/M5/network-actions-20261215.md`. Follow-up com placa: 3 APs
  legíveis após ignorar objetos obsoletos e corrigir `Strength=u8`; contrato
  JS→Rust alinhado a `wifi.*`; `RequestScan` real aceito (20 core/14 React).
  Feedback visual de toggle/lista/erros **APROVADO** pelo dono com sessão
  manual exit 0 (`wifi-ui-approval-20261215.txt`). `wifi.connect`/`disconnect`
  implementados com perfil salvo ou senha efêmera; prova física PROVADA
  (`wifi-connect-physical-20261215.log`) com Snapshot ativo e depois nulo, sem
  senha em logs.
- **M5 ENERGIA — PERFIS E DESTAQUE ATIVO APROVADOS (2026-12-16).**
  PPD 0.30 no system bus publica três perfis reais; `read_power` expõe a lista,
  `set_power_profile` grava/relê e `publish_power_profile` emite `state.set`.
  QuickSettings mostra Economia/Equilibrado/Desempenho e marca o ativo por
  `power.profile`, independente do último clique. Aceite físico com retorno a
  performance; teste RPC idempotente e React 18/18. Backlight não implementado:
  `/sys/class/backlight` vazio. Evidência:
  `docs/evidence/M5/power-profiles-20261216.md`.
- **M5 BLUETOOTH — DESPAREAMENTO APROVADO (2026-12-16).**
  `bluetooth.forget` valida Device1 e chama `Adapter1.RemoveDevice` no adaptador
  do path. Botão Desparear só em pareados; ação física ocorreu por clique do
  dono. Snapshot ficou `devices=[]`, ObjectManager não tem mais o telefone e
  `Device1.Paired` não existe mais. Evidência:
  `docs/evidence/M5/bluetooth-unpair-20261216.md`.
- **M5 BLUETOOTH — PAREAMENTO PRÓPRIO APROVADO (2026-12-16).**
  Agent1 `DisplayYesNo` na conexão persistente, pergunta real em
  `bluetooth.pairing`, `Device1.Pair` e Confirmar/Cancelar sem aceite automático.
  Sobreposição QuickSettings/notificações corrigida com coluna rolável. Dono
  confirmou o código e respondeu “certom funcionou”; `busctl` posterior lê
  `Paired=true`. Passkeys são redigidos no log. Evidência:
  `docs/evidence/M5/bluetooth-pairing-20261216.md`.
- **M5 BLUETOOTH — DESCOBERTA PRÓPRIA APROVADA (2026-12-16).**
  `OnceLock<Connection>` mantém o cliente D-Bus da descoberta vivo entre o RPC
  e os snapshots. Sem GNOME Settings, `discovering=true` persiste e o Infinix
  SMART 8 aparece; dono confirmou “agora funciona”. Dispositivos sem nome são
  mostrados pelo path. Evidência:
  `docs/evidence/M5/bluetooth-discovery-persistent-20261216.md`.
- **M5 BLUETOOTH — FEEDBACK DE DESCOBERTA CORRIGIDO (2026-12-16).**
  Start/StopDiscovery e Powered retornam valor relido; `state.set` publica
  `discovering`/`powered` imediatamente. `discoveryTarget` mantém “Buscando
  dispositivos…” até o snapshot confirmar, com timeout e erro visível. O log
  desta etapa não é prova de descoberta própria (o GNOME tinha buscado); testes
  Rust 1/1 e React 16/16. Evidência:
  `docs/evidence/M5/bluetooth-discovery-feedback-20261216.md`.
- **M5 QUICK SETTINGS BLUETOOTH — LEITURA E AÇÕES ENTREGUES (2026-12-15).**
  ObjectManager real publica Adapter1 `Powered`/`Discovering` e dispositivos;
  RPC `bluetooth.setPowered`/`startDiscovery`/`stopDiscovery` implementados
  com erros tipados; preset tem descoberta, lista e erros visíveis. Red/green
  em state, RPC, core (21) e React (15), snapshot real `powered=true` e
  `discovering=false`. Evidência: `bluetooth-quick-settings-20261215.md`.
  Descoberta e toggle físicos ficam para validação manual com aprovação.
- **M5 QUICK SETTINGS — SENHA E ESQUECER REDE ENTREGUES (2026-12-15).**
  Campo `type=password` limpo no clique e enviado só ao D-Bus; `wifi.forget`
  remove perfil com `Settings.Connection.Delete()`, `saved`/`known` reais.
  Red/green cobertos em state, RPC Rust, core e React; snapshot real confirma
  `saved=["sertaonet-fibra-EDMILSON_5G"]`. Evidência:
  `docs/evidence/M5/wifi-password-20261215.md`. Perfil não foi apagado por
  automação; ação física de esquecer será acionada pelo dono na UI.
- **M5 NOTIFICAÇÕES COM NOME PRÓPRIO + UI REAL — PROVA INTEGRADA CONCLUÍDA
  (2026-12-15).** `dbus-run-session` isola o bus sem disputar o GNOME;
  `shellkitd` obtém `org.freedesktop.Notifications` (`owned=true`) e publica o
  domínio. `NotificationCenter` entrou no minimal com DND/clear/invoke/dismiss;
  `notification_frontend_proof` envia `Notify` e observa sinais em processos
  externos. `notification-proof.sh` prova notify/dismiss/invoke/clear/setDnd:
  `ActionInvoked id=1 action=ok`, `NotificationClosed id=1 reason=2` e id=2,
  exit 0. Bug de contrato achado e corrigido com red/green:
  `NotificationClosed` agora é `uu`, reason 2 pelo usuário e reason 3 pelo app;
  capabilities incluem `actions`. O GNOME manteve `:1.38`; sem processos
  residuais. Gates: workspace 0 falhas (27 services/48 shellkitd), clippy do
  escopo verde, SDK 19 core + 13 React, ledger 472 ok/0 falhas, fmt oficial e
  cliente verde, no-readback estático verde (runtime NÃO EXECUTADO), diff-check
  limpo. Evidência: `docs/evidence/M5/notifications-integrated-20261215.md`.
  Prova via DOM + aceite manual APROVADO com `notify-send` no `foot`
  (`notification-manual-approval-20261215.txt`); PNG automatizado NÃO
  EXECUTADO sem dev-screenshot.
- **M5 PASSO 7 (PORTAIS — INTEGRAÇÃO + DIÁLOGO WEB, ADR-0023) ENTREGUE COM
  PROVA FÍSICA END-TO-END (2026-12-15).** O backend FileChooser agora está
  integrado ao `shellkitd`: a thread de serviços sobe `start_portal_service`
  (nome próprio com `DO_NOT_QUEUE` via helper `request_owned_name`, que
  endurece também notifications/tray), publica cada requisição como evento
  `portal.request` (listener da fila, `push_event` thread-safe) e responde
  por RPC `portal.answer` (`{id, paths}` ⇒ escolha; `{id, cancel}` ⇒ 1;
  sem backend ⇒ `unsupported`; id inexistente ⇒ `not_found`; paths vazio ⇒
  `invalid_params`). O `examples/minimal` ganhou o diálogo demo
  (`PortalDialog`: título/app/modo + campo de caminho + Abrir/Cancelar).
  **Prova física no bus real (dono opera a janela nested):** `busctl
  OpenFile` ao backend ⇒ diálogo aparece ⇒ dono digita `/tmp/a.txt` e clica
  Abrir ⇒ `ua{sv} 0 1 "uris" as 1 "file:///tmp/a.txt"` (2×); caminho vazio
  ⇒ `ua{sv} 2 0` (rejeição honesta); Cancelar ⇒ `ua{sv} 1 0`. Bug achado na
  prova: o serviço de portal era descartado (só a fila ia para a célula) e o
  nome se perdia — fix `637204e`. Uma instância caiu num assert do Servo
  (`painter.rs:445`, referência congelada) durante resize — fora do bloco.
  Gates: services 15 testes, shellkitd 47, sdk-ci VERDE, fmt VERDE, ledger
  451 ok/0 falhas. **Honesto:** o critério "app Flatpak abre o diálogo"
  segue NÃO EXECUTADO (exige roteamento OQ-12); filtros do spec e withdraw
  para a web ficam para bloco seguinte. Evidência:
  `docs/evidence/M5/portal-e2e-20261215.md`. Commits `971bab5`, `26c9a2b`,
  `637204e`, `f5aaa16`.
- **M5 PASSO 7 (PORTAIS — BACKEND FILECHOOSER, ADR-0023) ENTREGUE
  (2026-12-15).** Domicile consultado antes (regra do dono) e o modelo
  reaproveitado: o shell é o **backend** do xdg-desktop-portal real — possui
  `org.freedesktop.impl.portal.desktop.shellkit`, **nunca** o nome do
  frontend `org.freedesktop.portal.Desktop` (resolve o conflito com o GNOME
  em dev sem bus isolado). Entregue em `crates/shellkit-services/src/portals.rs`:
  fila de requisições (oneshot; `submit/answer/withdraw/set_listening`),
  backend `impl.portal.FileChooser` (`OpenFile`/`SaveFile`/`SaveFiles`,
  assinatura do domicile) com `Request.Close` por handle, respostas 0/1/2
  (escolha → `uris` `file://` via `Url::from_file_path`; relativo ⇒ 2),
  recusa na hora sem escuta e `start_portal_service` com `DO_NOT_QUEUE`
  (só `PrimaryOwner` ⇒ `owned`). Gate com 5 testes no bus real (nomes
  próprios): 13/13 verdes. **Descoberta registrada:** os flags default de
  nome do zbus são permissivos (`ALLOW_REPLACEMENT|REPLACE_EXISTING|
  DO_NOT_QUEUE`, vendor fdo/dbus.rs:91-94) e respostas de sucesso
  `InQueue`/`Exists` não são dono — `notifications`/`tray` usam o default
  (comportamento empírico já correto nesta máquina; endurecimento fica
  registrado para o bloco seguinte). Gates: fmt VERDE, workspace 0 falhas,
  clippy limpo no escopo, ledger +8, no-readback/diff-check. **Honesto:**
  roteamento = OQ-12 (sem ele o backend não recebe chamadas em dev — no-op
  honesto); diálogo web + RPC `portal.answer` = bloco seguinte; filtros do
  spec ficam com o diálogo; critério "Flatpak abre o diálogo" NÃO EXECUTADO.
  Evidência: `docs/evidence/M5/portal-backend-20261215.md`. Commits `c146540`
  (ADR/OQ) e `907bdf3` (mecanismo).
- **M5 PASSO 7 (AÇÕES DE SERVIÇO: notificações + perfil de energia)
  ENTREGUE (2026-12-15).** Domicile consultado antes (regra do dono):
  notificações = o compositor É o servidor `org.freedesktop.Notifications`,
  `dismiss` emite `NotificationClosed` e ação emite `ActionInvoked` (não
  remove) — `platform/core/compositor/src/notifications.rs` +
  `platform/sdk/core/src/desktop/notifications.ts`; domicile NÃO cobre DND
  nem escrita de perfil (rg documentado na evidência). Entregue:
  `NotificationsServer` com métodos do shell (`push/remove/remove_all/has/
  emit_closed/emit_action`) e spawns que nunca bloqueiam o loop; RPC
  `notifications.notify/dismiss/invoke/clear/setDnd` (só no servidor NOSSO;
  de outra sessão ⇒ `unsupported` honesto); `power.setProfile` grava
  `ActiveProfile` do power-profiles-daemon (UPower 1.90.9 NÃO tem
  SetProfile/GetProfiles — introspecção viva com o nome; `Refused` ⇒
  `not_found`, `Unavailable` ⇒ `unsupported`). Gates: serviços 8 testes
  (inclui listener REAL no bus: `emissoes_chegam_a_um_listener_na_sessao_real`),
  shellkitd 46 testes, workspace 0 falhas, fmt VERDE, clippy do escopo sem
  avisos nos crates novos, ledger +8 entradas, no-readback e diff-check.
  **Honesto:** end-to-end de `power.setProfile` **NÃO EXECUTADO** — o PPD
  (pid 2075) perdeu o nome do bus na máquina (introspecção inicial funcionou;
  depois `ServiceUnknown` com o processo vivo; teste SKIP com log); o
  caminho que esta máquina exercita é o `unsupported` tipado. Teste físico
  de notificações exige o nome ser nosso (aqui o GNOME é o dono). Evidência:
  `docs/evidence/M5/service-actions-20261215.md`. Commits `113f6e5`
  (services) e `7cc0371` (RPCs).
- **M5 PASSO 6 (ATIVAÇÃO) — CLIQUE NO ITEM DE TRAY (2026-12-14).**
  `TrayWatcher::activate` mantém mapa `id → (bus, path)` da leitura e clica
  com `call_noreply` (`Activate`/`SecondaryActivate`/`ContextMenu` conforme
  `action`; origem (0,0); sem token xdg-activation nesta fase — decisões
  domicile). RPC `tray.activate` real no `shellkitd`: `unsupported` quando
  não somos o host, `not_found` para item inexistente; saiu da lista
  `unsupported`. Teste de contrato estendido: `Activate` no item de teste é
  contado (entrega assíncrona com teto de 2 s, coerente com no-reply) e item
  inexistente devolve `Err`. Gates: fmt, clippy (services + principal)
  `-D warnings`, `cargo test --workspace` 0 falhas, ledger **394 ok/0
  falhas**, no-readback estático, diff-check; nested exit 0 com
  `tray watcher: owned=true`. Evidência: `docs/evidence/M5/activate-*`.
- **M5 PASSO 6 (DBUSMENU) — LEITURA DE MENUS (2026-12-14).**
  `read_menu` no host de tray: `AboutToShow(0)` (relê uma vez se `true`) e
  `GetLayout(0, -1, [])` (layout `(ia{sv}av)`), caminhada manual da árvore com
  o enum `Variant` da fonte vendorizada (`Structure::fields`, `Dict::iter`,
  `Array`), pula `visible=false` e separadores, achata com teto de
  profundidade 8 e desescapa rótulos (`&&`→`&`, `__`→`_`, `_` de mnemônico
  sai). `TrayItem.menu` agora carrega entradas reais e o contrato recebe
  `TrayMenuEntry` (teste de unidade atualizado). **Rota `GetLayout` contra um
  item real de aplicativo NÃO TESTADA** (sem app de tray nesta máquina);
  `/NO_DBUSMENU` ⇒ menu vazio segue coberto pelo teste de contrato. Clique
  (`Event`) fica para o RPC `tray.activate`. Gates: fmt, clippy (services +
  principal) `-D warnings`, workspace tests (5 services + 6 state), ledger
  **393 ok/0 falhas**, no-readback estático, diff-check; nested exit 0 com
  `tray:true`. Evidência: `docs/evidence/M5/menu-*`, `tray-sources-20261214.txt`.
- **M5 PASSO 6 (TRAY) — WATCHER + LEITURA DE ITENS (2026-12-14).**
  `crates/shellkit-services/src/tray.rs` hospeda `org.kde.StatusNotifierWatcher`
  (interface do domicile, fonte verbatim no ledger) com registro de itens,
  propriedades e sinais; `address()` cobre nome, caminho (libappindicator) e
  `nome/caminho`; itens lidos por `Properties.GetAll` por ciclo (provisão
  reversível), `Passive` não publicado, ilegível removido; nomes watcher +
  host. Teste de contrato na sessão real com item mínimo registrado:
  registro → leitura (id/título/status) → `/NO_DBUSMENU` ⇒ sem menu → item
  inexistente é removido na leitura. Integrado à thread de serviços com
  `owned_by_shellkit`/`items` no snapshot; `shellkit_state::tray` publica
  somente com dono próprio. Prova nested: `tray watcher: owned=true`,
  `services changed` com `tray owned=true items=[]` e `state.replace`
  publicando o domínio. Correção honesta: S5 detectava o watcher pelo nome
  errado (`org.freedesktop.*`); corrigido para `org.kde.*` com o erro e a
  correção registrados no ledger. Menus (DBusMenu) ainda não lidos. Gates:
  fmt, clippy (services + principal) `-D warnings`, workspace tests, ledger
  **390 ok/0 falhas**, no-readback estático, diff-check. Evidência:
  `docs/evidence/M5/tray-*`, `tray-sources-20261214.txt`.
- **M5 PASSO 6 (CONTINUAÇÃO) CONCLUÍDO (2026-12-14): notificações integradas.**
  A thread de serviços do `shellkitd` mantém a conexão de sessão viva com o
  `NotificationsServer` servido e funde `owned_by_shellkit`/`list`/`dnd` no
  snapshot a cada ciclo. `shellkit_state::notifications` publica o domínio
  SOMENTE quando o nome é nosso (a lista de outra sessão nunca chega à web);
  ações de `Notify` são parseadas em pares [chave,rótulo] com ímpar ignorado.
  Prova nested nesta máquina (GNOME é o dono do nome):
  `[m5] notifications server: owned=false` e `notifications` ausente no
  `state.replace` — comportamento honesto esperado; a rota com dono próprio é
  coberta pelo teste de contrato do servidor e pelo teste da conversão
  (`notificacoes_somente_quando_o_servidor_e_nosso`, 5 testes em
  `shellkit-state`). Gates: fmt, clippy (services + principal) `-D warnings`,
  `cargo test --workspace` 0 falhas, ledger **378 ok/0 falhas**, no-readback
  estático, diff-check. Evidência: `docs/evidence/M5/integration-*`.
- **M5 PASSO 6 PARCIAL (2026-12-14): mecanismo do servidor de notificações.**
  `crates/shellkit-services/src/notifications.rs` serve
  `org.freedesktop.Notifications` com `#[interface]` do zbus 6.6.0: `Notify`
  cria/substitui por `replaces_id`, `CloseNotification` remove e emite
  `NotificationClosed` (id inexistente ⇒ `InvalidArgs`),
  `GetCapabilities=["body"]` (honesto: ações chegam com o drawer),
  `GetServerInformation`, sinal `ActionInvoked` declarado. `serve()` pede o
  nome somente na sessão do shellkit. Teste contra a sessão real do barramento
  com nome próprio por processo (`p<pid>`, elemento não pode começar com
  dígito) passa: notify→id 1, replace→id 1, capabilities/info, close ok,
  close inexistente falha. **Tray (SNI/DBusMenu) NÃO INICIADO**; publicar
  `notifications.list` no snapshot e leitura de sinais por cliente ficam para
  a integração no `shellkitd`. 11 suítes de teste no workspace verdes; ledger
  **377 ok/0 falhas**. Evidência: `docs/evidence/M5/notifications-test-*`,
  `notif-*`.
- **M5 PASSO 5 CONCLUÍDO (2026-12-14): paridade JS com o snapshot real.** Os
  hooks já liam os campos genéricos do contrato; o passo provou paridade com
  dois testes novos: (1) fixture `realSessionState` no formato EXATO da ponte
  mostra `useWifi`/`useBrightness` indisponíveis com `present=false`,
  `usePower` com bateria ausente (`hasBattery=false`, `percent=null`, nunca 0%)
  e `useAudio` presente com nós vazios; (2) um shell que responde
  `unsupported` como o Rust faz `setPowerProfile`/`setVolume`/
  `connectWifi`/`setBrightness`/`setDnd` rejeitarem com erro tipado. 13/13
  testes React; `sdk-ci.sh` VERDE completo (typechecks, 15 core + 13 React,
  builds, lint, render gate). Nenhuma mudança de API pública do SDK.
  Evidência: `docs/evidence/M5/sdk-ci-20261214.log`, `react-tests-20261214.log`.
- **M5 PASSO 4 PARCIAL CONCLUÍDO (2026-12-14): leituras ricas + RPCs.**
  `shellkit-services` lê Wi-Fi (`GetDevices` + `Device.Wireless` +
  `AccessPoint`; SSID UTF-8, `secured` por `Flags & 1`/Wpa/Rsn — decisões
  domicile) e bateria (`GetDisplayDevice`; `Type`/`State` 0 ⇒ `present=false`
  em vez de 0% inventado). `shellkit-state::wifi`/`::power` preenchem
  `WifiState`/`PowerState` (bateria desconhecida ⇒ ausente; `known`/`saved`
  vazios). RPC `services.snapshot` devolve os 8 domínios e 20 ações de escrita
  rejeitam `unsupported` tipado (2 testes novos em `rpc_service_tests`).
  Prova nested com `wifi`/`power` no `state.replace`; JSON rico real em
  `docs/evidence/M5/rich-snapshot-20261214.json`. **Fora do passo, por
  decisão:** áudio (OQ-10), notificações (passo 6), perfis salvos Wi-Fi,
  Ethernet, Bluetooth `powered`. Gates: fmt, clippy, `cargo test --workspace`
  0 falhas, ledger **362 ok/0 falhas**, no-readback estático, diff-check.
  Evidência: `docs/evidence/M5/rpc-*`, `dbus-types-20261214.txt`.
- **M5 PASSO 3 CONCLUÍDO (2026-12-14): ponte de serviços no `shellkitd`.**
  Thread própria lê `shellkit_services::collect()` a cada 3 s e envia por
  `mpsc` ao loop principal; leitura inicial síncrona alimenta o `shell.hello`;
  `root_snapshot` chama `shellkit_state::bridge`; `drain_services` só marca
  dirty se o JSON mudou. Prova nested (binário SHA-256
  `61232110…11171`, exit 0, 390 frames/7 s) registrou
  `initial service snapshot: brightness=null, connectivity=full/online,
  audio=present, power=null, wifi=null` e `state.replace service domains:
  brightness=false, connectivity=true, audio=true`. Nenhuma mudança de valor
  foi observada na janela da prova; o caminho "mudou ⇒ patch" está implementado
  mas **não medido**. Gates: build, fmt, clippy escopado `-D warnings`,
  `cargo test --workspace` 0 falhas, ledger 0 falhas (3 entradas novas),
  no-readback estático, diff-check. Evidência: `docs/evidence/M5/bridge-*`.
- **M5 PASSO 2 CONCLUÍDO (2026-12-14): `crates/shellkit-state`.** Modelo puro
  com `brightness`/`connectivity`/`audio`/`bridge`/`empty_snapshot`: só
  preenche brilho (nível observado, `outputs` vazio), conectividade (`online`
  em `full`/`limited`, `kind="unknown"`) e presença de áudio; wi-fi, ethernet,
  Bluetooth (sem `powered`), energia (sem bateria), notificações e tray ficam
  `None` — nenhum valor fabricado. Domínio que vira `unsupported` é limpo no
  snapshot. 3 testes, `cargo test --workspace` 0 falhas, fmt, clippy `-D warnings`,
  ledger 0 falhas (5 APIs próprias novas), no-readback estático, diff-check.
  Evidência: `docs/evidence/M5/state-*`.
- **PLANO M5 CRIADO (2026-12-14):** `docs/M5/PLAN.md` com critérios de saída,
  arquitetura (shellkit-state → shellkitd → protocol → SDK), restrições
  (domicile só mecanismo, sem Chromium; OQ-10 para áudio; R1/R9 para novas
  APIs), 8 passos em commits pequenos e riscos. Nenhum código de serviço
  escrito nesta etapa.
- **S5 = GO (2026-12-14):** `crates/shellkit-services` com snapshot imutável e
  `status`/`supported` por serviço, `zbus 6.6.0` do lock vendorizado e 12 APIs
  no ledger (seção S5), exemplo `s5-snapshot` e JSON real com SHA-256
  `ea1b770e…569d3`: rede `connectivity=full/state=70`, UPower `1.90.9`, perfil
  `performance`, logind `HandleLidSwitch=suspend`, notificações com owner
  `:1.38` (GNOME), PipeWire `1.4.2`, 162 apps XDG; brilho e tray ausentes com
  `supported=false`. Context7 `/z-galaxy/zbus` 6.6.0 consultado (blocking API
  removida na 6.x; `cache_properties(No)`). Decisões do domicile reaproveitadas
  só no mecanismo de sistema; diferença Chromium/Servo preservada. `pactl`
  ausente ⇒ OQ-10 com `pw-cli` provisório. Gates: fmt, clippy `-D warnings`,
  `cargo test --workspace` (0 falhas), ledger 0 falhas, no-readback estático,
  `git diff --check`. Relatório: `docs/spikes/S5/REPORT.md`; evidência:
  `docs/evidence/S5/`.
- **M4 PULADO; M5 INICIADO (2026-12-14, ADR-0021):** decisão humana de
  formalizar o pulo do M4 sem alterar gates e iniciar o M5 pelo S5. ADR criado
  em `docs/adr/0021-pulo-do-m4-e-inicio-do-m5.md`; `docs/ROADMAP.md` marca
  M4 = PULADO / M5 = EM ANDAMENTO e registra o ADR; `docs/OPEN-QUESTIONS.md`
  registra OQ-9 como respondida pelo pulo (gate não fechado) e OQ-8 pendente.
  Nenhum gate alterado, nenhuma nova run NVIDIA e nenhum código de serviço
  escrito ainda. Evidência: este commit de documentação.
- **M4 VALIDAÇÃO FÍSICA FINAL EXECUTADA; M4 SUSPENSO (2026-12-14, ADR-0020):**
  runs `012802`/`012909`, release `29410a42…2fa`, `drm.debug=0x10`, dmesg
  preservado, debug restaurado para 0. Ambas com exit 0, `EINVAL=0`, nenhuma
  falha de restore/drop-master e retorno por libseat. Run principal: 60,0028 s,
  3.601/3.600 submits, 3.599/3.598 presents, 5.512 `dmabuf-imported`, zero
  `shm-imported`, move/maximize, input p95 45,04/44,95 ms, jitter p95 0,037 ms,
  `frames_lost=1` por `vblank_timestamp_count`. Dono: "concluído. Tudo ocorreu
  perfeitamente". **NO-GO de produto:** commit→present p95 41,69/41,62 ms
  (e 45,66/45,58 ms na repetição), contra 33,4 ms do ADR-0017 e 16,67 ms do
  alvo. Duas runs apareceram embora uma fosse planejada; não foi feita outra.
  Evidência: `docs/evidence/M4/final-physical-acceptance-20261214.md`.
- **M4 ENTRYPOINT DE VALIDAÇÃO FINAL (2026-12-14):** `tools/test-m4-final.sh`
  executa a run NVIDIA com um único comando: valida hash do release, força
  `SHELLKIT_SECONDS=60`/`SHELLKIT_DRM_DEBUG=0x10`, remove tracing/RUST_LOG e
  chama o launcher. `bash -n` e `git diff --check` verdes; evidência em
  `docs/evidence/M4/final-validation-wrapper-20261214.md`. **TTY não executada.**
- **M4 GATES OFFLINE FINAIS (2026-12-14, `0c19bce`):** release
  `29410a42…2fa`; `cargo build --release`, fmt, clippy `-D warnings`, 39 testes
  `shellkitd`, 49 testes DRM do Smithay, sdk-ci, ledger 0 falhas, série de patch
  íntegra e no-readback estático+runtime no binário release (controle 2, normal
  0, 481 submits). Evidência: `final-*-20261214.log`,
  `no-readback-shellkitd-release-*.log`. **Nenhuma medição física com a versão
  final; M4 NÃO GO.**
- **M4 VM MESA EXECUTADA; SEQ-BASED PENDENTE INTEL/AMD FÍSICO (OQ-8, 2026-12-14):**
  Debian cloud com SHA-512 oficial, kernel completo e usuário em video/render/
  input. Shellkit escolheu virtio com render node (seleção corrigida, 39 testes),
  abriu Virtual-1@75 Hz, terminou 0 e executou teardown/pipeline. JSON: 298
  submits/presents, `frames_lost=356`, fonte `vblank_timestamp_count`, seq=0 em
  todos os eventos. `GET_SEQUENCE` e `WAIT_VBLANK` retornaram EOPNOTSUPP (95),
  logo seq-based não foi aprovado nem será tentado em outra VM. Harness futuro:
  `tools/evidence/mesa-sequence-proof.sh`. Evidência:
  `docs/evidence/M4/mesa-vm-20261214.md`. Decisão humana: validar NVIDIA agora
  com a alternativa por timestamps.
- **M4 NO-READBACK SHELLKITD ESTÁTICO+RUNTIME VERDE (2026-12-13):** binário
  normal `b4d14d89…367c`; controle negativo com 2 leituras detectadas e caminho
  normal com 0 leituras/520 submits em 10 s, `no-readback-runtime-FIM` e status
  0. Estático passou no mesmo comando. Evidência:
  `docs/evidence/M4/no-readback-shellkitd-20261213.md` e três logs associados.
- **M4 DRAG UNIFICADO E BUNDLES REPRODUZÍVEIS (2026-12-13):** shell-ui usa só
  `useMoveDrag`; instrumentação `__shellkitMoveStats` migrou para o hook e a flag
  `__shellkitMoveControl` foi corrigida. move-proof/test-tty rebuildam os três
  bundles; SHM do cliente usa temp_dir. Handoff p95 12,107 ms, transform 13,063
  e control 18,283 (40 amostras, offset 0), resize e minimal verdes; sdk-ci exit
  0. Falhas intermediárias de SHM/flag preservadas em
  `docs/evidence/M4/drag-unified-20261213.md`. **Aceite físico de drag/maximize
  continua na validação única.**
- **M4 PERDAS COM FONTE EXPLÍCITA (ADR-0019, 2026-12-13):** coletor mantém
  lacuna seq-based e intervalos sem flip por timestamps desde o primeiro evento.
  `frames_lost_source` escolhe `drm_sequence`, `vblank_timestamp_count` ou `none`;
  NVIDIA com seq=0 tem número por timestamps sem inventar sequência; nested
  permanece null. Wrap u32 e transição válida→zero cobertos; 38 testes shellkitd
  verdes. Evidência: `docs/evidence/M4/metrics-frames-lost-20261213.md`.
  **Alternativa NVIDIA e prova seq-based em Mesa ainda não executadas fisicamente.**
- **M4 PIPELINE DRM IMPLEMENTADO OFFLINE (2026-12-13):** depth por CRTC limita
  pendente+enfileirado a 2; N+1 renderiza com N pendente e `frame_submitted`
  submete o próximo no flip. `wait_flip`/`pending_flag` removidos; fila cheia
  dorme no poll, fila com vaga usa timeout zero; callbacks DRM só após flip real.
  Métricas de input/commit ficam por saída quando a fila está cheia; logs
  distinguem `queued_ns` de flip. Teste `0→1→2→1→0` e 37 testes shellkitd verdes.
  Evidência: `docs/evidence/M4/pipeline-drm-20261213.md`. **Nenhuma TTY nem
  medição de latência com a mudança; alvo 16,67 ms não reivindicado; M4 NÃO GO.**
- **M4 TEARDOWN REESCRITO POR DECISÃO HUMANA (ADR-0018, 2026-12-13):** patch
  Smithay único `f4478cd7` remove restore/snapshot de outro processo nos `Drop`
  atômico/legacy; `master_owned` torna acquire/release idempotentes com resume.
  Shellkit libera master antes de ClearOutputs/DropDrmDevice e retorna a VT por
  libseat antes de remover o notifier. `openvt` não tem `-w`/retorno; status real
  fica em `.shellkitd.exit` e `chvt` só cobre emergência. Gates: Smithay check,
  49 testes DRM, 36 shellkitd, bash -n e série idêntica em clone limpo. Full test
  Smithay com XWayland falhou fora do diff e ficou registrado. Evidência:
  `docs/evidence/M4/teardown-strategy-20261213.md`. **Não executado em TTY;
  validação única com `0x10`+dmesg continua pendente; M4 NÃO GO.**
- **M4 COLETA DECISIVA PREPARADA, TTY NÃO EXECUTADA (2026-12-13, `c0f8bfe`):**
  `test-tty-quick.sh` encaminha `SHELLKIT_DRM_DEBUG`/`SHELLKITD_BIN`; o launcher
  rebuilda shell-ui/minimal/from-scratch em toda execução (como o usuário original
  sob sudo), registra hashes, confirma `drm.debug=0x10`, preserva dmesg inicial/final
  e restaura debug=0 no trap. Falha de debug/dmesg impede uma coleta válida.
  Gates: `bash -n` e diff-check limpos; `cargo build -p shellkitd` exit 0 (41,65 s);
  smoke nested exit 0 com 167 submits/3,007 s e os três builds JS. Binário SHA-256
  `10ac2388305e68373b99020ba28fcd84c1a01b4a14e689bf77054cedf307422a`; minimal
  `4175fca286b4e7c06ffac86c2af644f7294e3ead119618cda8dcc2eba6ba39c8`.
  Evidência: `docs/evidence/M4/drm-debug-harness-20261213.md`, logs `132941` e
  `drm-debug-harness-*`. **Nenhuma escrita sysfs/dmesg root/troca de VT executada;
  nenhuma conclusão de teardown; M4 NÃO GO.**
- **M4 REPRODUÇÃO ESTÁVEL: RUN `065207` (2026-12-13):** request de 20 objetos/320
  props idêntico em estrutura às runs `194900`/`064446`, diferindo apenas nos IDs de
  `MODE_ID`/`GAMMA_LUT`; probes, `EINVAL`, perda de master e exit 8 se repetem. O
  artefato não contém mensagens do kernel, então não fornece a rejeição interna.
  Evidência: `docs/evidence/M4/tty-20261213-065207-analysis.md`. **M4 NÃO GO.**
- **M4 REQUEST ATÔMICO CAPTURADO: RUN `064446` (2026-12-13):** o filtro com
  `device::atomic=trace` capturou o request atual: 20 objetos/320 props, estrutura
  idêntica à run `194900` exceto os IDs de `MODE_ID`/`GAMMA_LUT`. Todos os blobs/FBs
  dentro do request resolvem; `NV_HDCP_TOPOLOGY` está fora dele. O kernel v6.12.121
  não rejeita propriedades pela ausência do bit `ATOMIC` no caminho do ioctl, então
  filtrar esse conjunto não é justificado. A causa do `EINVAL` exige `drm.debug=0x10`.
  Evidência: `docs/evidence/M4/tty-20261213-064446-analysis.md`. **M4 NÃO GO.**
- **M4 SONDA DE RESTORE: RUN `062814` VÁLIDA, CAUSA AINDA ABERTA (2026-12-13):** o
  dono executou o binário `10ac2388…7422a`; o log tem 25 linhas `restore-probe`. Os
  blobs `FB_ID=160`, `MODE_ID=162/163` e `GAMMA_LUT=172/173` resolveram. Os únicos
  não-resolvidos foram `NV_HDCP_TOPOLOGY=158/166`, provavelmente filtrados do request
  como imutáveis; portanto não provam a causa do `EINVAL`. O fd era master antes/após
  o restore e deixou de ser master antes do `DROP_MASTER`, sem outro ioctl de card0 no
  intervalo. O exit 8 é do `openvt` quando `change_vt` falha; o thread principal do
  `shellkitd` saiu 0. Próxima medição: trace do `AtomicModeReq` filtrado. Evidência:
  `docs/evidence/M4/tty-20261213-062814-analysis.md`. **M4 NÃO GO.**
- **M4 SONDA DE RESTORE: DUAS TENTATIVAS INVÁLIDAS E GUARD CORRIGIDO
  (2026-12-13):** o dono executou duas runs curtas em TTY real. `051519` usou o
  binário antigo `048683f8…23cb` e não contém a sonda. `055100` usou o binário da
  sonda `20e728f3…65d7`, mas `tracing::enabled!(DEBUG)` consultou o dispatcher do
  `tracing`, não o logger `log`/`env_logger` efetivamente configurado; o strace não
  tem `AUTH_MAGIC` nem `GETFB2`, logo não mediu IDs/master. A guard passou a
  `tracing::log::log_enabled!(tracing::log::Level::Debug)`, o patch Smithay 0003
  foi amendado (`815e330e`, SHA `bdd378a5…db57bdd`) e o novo binário debug é
  `10ac2388…7422a`. Gates offline: 3 testes atomic, 83 Smithay, Clippy
  `-D warnings`, build `shellkitd` e integridade da série (`dd2aa155…01ee7`).
  Evidência: `docs/evidence/M4/tty-20261213-051519-invalid-binary.md` e
  `docs/evidence/M4/tty-20261213-055100-invalid-guard.md`. **Nenhuma medição da
  sonda ainda; M4 NÃO GO.**
- **M4 TEARDOWN DRM/KMS: REVISÃO EXTERNA CONVERTIDA EM INSTRUMENTAÇÃO
  (2026-12-13):** a revisão corrigiu a hipótese: em `v6.12.121`,
  `drm_property_change_valid_get` valida blob/objeto antes do dispatch e devolve
  `EINVAL` silencioso se o ID não resolve; `FB_ID`, `MODE_ID` e `GAMMA_LUT` são
  alvos candidatos. O diff externo foi aplicado, compilado e exportado como
  `patches/smithay/0003-drm-probe-restore-ids-and-master-state.patch`; acrescenta
  sonda DEBUG-only de resolução/conteúdo de IDs e do estado de master, sem mudar
  request, commit, master, scheduling ou ordem de teardown. `session.rs` ganhou
  apenas um log por etapa do teardown. Gates: `cargo check --lib` Smithay, 83
  testes Smithay, Clippy `-D warnings`, `cargo check` da raiz, 36 testes
  `shellkitd`, ledger 330 ok/0 falhas e série integral em clone limpo (diff SHA
  `dd2aa155…01ee7` após correção do guard). Evidência: `docs/evidence/M4/claude-review-20261213.md`.
  **Nenhuma TTY executada; M4 NÃO GO.**
- **M4 TEARDOWN DRM/KMS: RUN `194900` DECODIFICADA E HANDOFF EXTERNO PRONTO
  (2026-12-13):** o binário `048683f8…23cb` executou 5 s e encerrou com atomic
  restore `EINVAL`, `DROP_MASTER EINVAL` e openvt exit 8. O request tem 20
  objetos/320 propriedades, zero imutáveis, zero `DPMS` e zero IDs desconhecidos;
  os planes 61/80 restauram `FB_ID=160` com CRTCs 72/91. O dono relatou console
  visualmente restaurado, GNOME responsivo e ausência de colunas duplicadas, mas
  o ioctl comprova que o restore não foi aceito. A leitura do core v6.12.121
  corrige a hipótese anterior: framebuffer de outro processo não implica lookup
  `NULL`, pois FB não é objeto sujeito a lease no IDR consultado; a candidata
  restante é ID ausente/stale no instante do restore, ainda não provada. O pacote
  `claude/` contém prompt, fontes/recortes pinados, hashes, evidência compacta,
  launchers e decoder independente de cwd. Decoder reproduz byte a byte as 320
  propriedades, `bash -n` e `sha256sum -c claude/SHA256SUMS` passam; nenhuma TTY
  foi executada. Evidência: `claude/README.md` e `claude/VERIFICATION.md`.
  **Próxima ação:** revisão externa; nenhuma nova run física até haver correção
  cirúrgica ou instrumentação decisiva baseada nessa evidência. **M4 NÃO GO.**
- **M4 RESTAURAÇÃO ATOMIC: IMUTÁVEIS E `DPMS` CORRIGIDOS LOCALMENTE; NOVO RETESTE
  PENDENTE (2026-12-12, sessão 23s):** a run física única `175249`, com o patch
  `cfa1bed0` e binário `8ad7320b…177c`, reduziu o request de 393 para 324
  propriedades e removeu todas as imutáveis, mas ainda terminou com atomic
  `EINVAL`, `DROP_MASTER EINVAL` e openvt exit 8. A decodificação encontra 12
  planes, quatro CRTCs e quatro conectores, sem framebuffers, e quatro `DPMS=0`.
  Linux v6.12 `drm_atomic_connector_set_property` rejeita `DPMS` na atomic UAPI
  mesmo com valor inalterado (`drm_atomic_uapi.c:688-695`). O segundo patch
  Smithay `1271a70068510f7e8bc8097649a287745e0592bb` preserva o filtro de
  imutáveis e também exclui `DPMS` por `property::Info::name()`; a transformação
  offline remove somente esses quatro pares e gera 320 propriedades, mantendo os
  demais objetos e valores. Não se filtra tudo sem o bit `ATOMIC`. Série
  `0001`+`0002`: 73 inserções/9 deleções, reaplicação íntegra. Red/green cobre
  imutável, `DPMS` e mutável preservada; 83 testes Smithay e 36 `shellkitd`,
  builds normal/dev-screenshot, Clippy escopado, fmt, ledger 325 ok/0 falhas e
  no-readback estático+runtime (controle 2, normal 0, 506 submits) passam.
  Binário final: `048683f883379ddca07c85a7ea7b1824b5541d91893be232bb7a146ba83123cb`.
  Evidência: `docs/evidence/M4/drm-dpms-restore-fix-20261212.md` e artefatos
  `tty-20261212-175249.*`. **Nenhuma TTY com `1271a700`; o aceite do request de
  320 props, DROP_MASTER, exit 8 e console/colunas não estão provados; M4 NÃO GO.**
- **M4 TEARDOWN DRM/KMS: RUN COM `RUST_LOG` INCONCLUSIVA (2026-12-12, sessão
  23q):** após reboot, `144257` não contém `Previous state`, erros KMS ou evento
  de pausa, mas também não tem strace e não registrou o filtro recebido; o exit 8
  persiste. O binário contém as strings do trace. O launcher agora grava
  `RUST_LOG` e `SHELLKIT_TRACE_IOCTL`. `bash -n` e diff-check passam. Evidência:
  `docs/evidence/M4/drm-rust-log-run-20261212.md`. **Nenhuma conclusão de
  sucesso ou supressão; M4 NÃO GO.**
- **M4 TEARDOWN DRM/KMS: IOCTLS FALHOS IDENTIFICADOS (2026-12-12, sessão 23p):**
  a execução única `125543` com strace mostra os dois commits de limpeza com
  retorno 0, o commit de restauração `ALLOW_MODESET` com 20 objetos retornando
  EINVAL e `DRM_IOCTL_DROP_MASTER` retornando EINVAL; são os únicos EINVAL do
  trace. Isso ainda não distingue propriedade inválida de perda de master porque
  os arrays não foram decodificados e o `SET_MASTER` inicial antecede o attach.
  O launcher agora encaminha `RUST_LOG`, ativando `Previous state: {:?}` já
  existente no Smithay sem rebuild ou mudança KMS. `bash -n`, diff-check e ledger
  320/0 passam. Evidência: `docs/evidence/M4/drm-ioctl-trace-analysis-20261212.md`.
  **Próxima coleta exige reboot e uma única run curta; M4 NÃO GO.**
- **M4 TEARDOWN DRM/KMS: DIAGNÓSTICO DE IOCTL INSTRUMENTADO (2026-12-12, sessão
  23o):** `SHELLKIT_TRACE_IOCTL=1` no launcher acopla `strace` somente à thread
  principal após o PID ser publicado, sem trocar o processo supervisionado pelo
  `openvt`, seguir clientes, mudar o binário ou alterar scheduling. O cleanup
  desacopla o tracer e devolve a propriedade do arquivo ao usuário. `bash -n` e
  `git diff --check` passaram; as opções foram executadas com strace 6.13 e
  `/bin/true` (exit 0). **A coleta TTY é NÃO EXECUTADA e não haverá gate de
  latência sob tracing.** Evidência e comando:
  `docs/evidence/M4/drm-ioctl-trace-instrumentation-20261212.md`.
- **M4 TEARDOWN DRM/KMS: ORDEM DOS NOTIFIERS REPROVADA FISICAMENTE (2026-12-12,
  sessão 23n):** o dono reiniciou o computador antes do par e executou `110352`
  e `110503` consecutivamente com `8e8f9cc`/binário `0dd945b2…55bef`. Ambas têm
  o marcador da ordem nova, mas repetem EINVAL na restauração KMS e no
  drop-master, além de exit 8; a primeira abertura após boot limpo já falha.
  O sintoma das colunas não foi relatado nessa rodada e permanece não
  confirmado. Commit→present p95 27,147/27,304 e 26,778/26,825 ms e
  input→present p95 27,038/27,546 e 25,050/25,305 ms passam ADR-0017; perdas
  seguem indisponíveis. Não houve mudança de scheduling. Evidência:
  `docs/evidence/M4/drm-source-order-physical-retest-20261212.md`. **M4 NÃO GO;
  próximo passo é diagnosticar o commit/ioctl EINVAL, sem pausa especulativa.**
- **M4 TEARDOWN DRM/KMS: ORDEM DOS NOTIFIERS CORRIGIDA LOCALMENTE (2026-12-12,
  sessão 23m):** as runs físicas `093508`/`093614` reprovaram a candidata
  `f1b7c2e` (`742658b4…1359`): ambas terminaram com EACCES na restauração KMS,
  EINVAL no drop-master e exit 8; antes da segunda abertura apareceram três
  colunas de texto. O `LibSeatSessionNotifier` mantém a sessão forte e estava
  sobrevivendo ao backend junto das demais fontes do event loop; o callback da
  libseat também mantinha um `Rc` do DRM. Agora o callback usa `Weak`, e o `Drop`
  executa `RemoveDrmSource → ClearOutputs → DropDrmDevice →
  RemoveSessionSource` explicitamente via `LoopHandle::remove`. A pausa de VT
  permanece; o shutdown normal não pausa DRM. Gates: 36 testes, builds normal e
  dev-screenshot, Clippy, fmt-gate, ledger 317/0 e no-readback
  estático+runtime (controle 2, normal 0, 539 submits). Binário:
  `0dd945b20e89a06d25d7be0a0610ce7283ea422bdb2d2c6f79d6d66067755bef`.
  Evidência: `docs/evidence/M4/drm-source-order-analysis-20261212.md`.
  **Nenhuma TTY foi executada pelo agente com esta nova ordem; M4 NÃO GO.**
- **M4 TEARDOWN DRM/KMS: PRIMEIRA CANDIDATA REPROVADA FISICAMENTE (2026-12-12,
  sessão 23l):** o antigo `DrmBackend::drop` chamava `pause_session`; isso liberava
  master antes do `InternalDrmDeviceFd::drop` tentar liberá-lo novamente e marcava
  o dispositivo inativo, suprimindo a restauração dos CRTCs pelos `Drop` atomic e
  legacy. A origem do exit 8 foi confirmada no `openvt` 2.7.1 (`change_vt` ao
  retornar ou `VT_DISALLOCATE`). `shutdown_session` agora suspende input e bloqueia
  frames sem pausar DRM; `PauseSession` continua pausando normalmente. Teste
  red/green cobre estados ativo/inativo. Gates: 35 testes, build, Clippy, fmt,
  ledger 314/0 e no-readback estático+runtime (controle 2, normal 0, 517 submits).
  Binário final com dev-screenshot: `742658b47ccc322a7dd5fe77ee7c0e43d50fec72f09cefcca7ba9906ad131359`.
  Diagnóstico e fontes: `docs/evidence/M4/drm-shutdown-analysis-20261212.md`.
  **O dono executou `093508`/`093614` e reprovou esta candidata: EACCES, EINVAL,
  exit 8 e três colunas antes da segunda abertura. Detalhes na sessão 23m acima.**
- **M4 SEQUÊNCIA DRM ZERO: CONTRATO VALIDADO FISICAMENTE (2026-12-12, sessão
  23k):** run `tty-20261212-002823` (60,013 s, commit `8c3110f`, binário
  `c5692890…c968`; carga do dono: SuperTuxKart aberto, janela movida,
  maximizada e jogada até o fim). Todos os **7.085** page flips entregaram
  `seq=0` (zero não zero), e as duas saídas emitiram o contrato novo:
  `frames_lost: null`, `drm_sequence_valid: false`,
  `jitter_source: "vblank_timestamps"` e resumo `lost=unavailable` — perdas
  **indisponíveis**, nunca zero. Sem regressão de latência: commit→present p95
  25,628/26,035 ms (≤ 33,4 ms, ADR-0017; 2.916/2.901 amostras) e input→present
  p95 27,217/28,367 ms (≤ 50 ms); jitter por timestamps p95 0,043/0,047 ms.
  Evidência bruta: `drm-sequence-physical-validation-20261212.txt`, log/JSON
  `tty-20261212-002823`. **Exit 8/drop-master e no-readback runtime mantêm M4
  NÃO GO.**
- **M4 SEQUÊNCIA DRM ZERO: INVALIDAÇÃO NO CÓDIGO (2026-12-12, sessão 23j):**
  Shellkit, Smithay e `drm 0.14.1` apenas encaminham a sequência; o zero vem em
  `drm_event_vblank.sequence` do kernel/NVIDIA. `OutputMetrics` marca
  `drm_sequence_valid: false`, emite `frames_lost: null` e identifica jitter por
  `vblank_timestamps` após qualquer seq=0; sequência válida mantém o cálculo
  anterior. Dois testes novos cobrem zero inicial e após perdas válidas. Build,
  34 testes, Clippy, fmt, ledger 310/0, no-readback estático e diff-check
  verdes. Binário `c569289022a27e551bec5be70cfa7be53dbf8107bae1ff8da044f8bacfc7c968`.
  Evidência: `drm-sequence-analysis-20261212.txt` e `drm-sequence-*-20261212.log`.
  **Validado fisicamente na sessão 23k.**
- **M4 COMMIT→PRESENT: PASSA NA RUN `001355` (2026-12-12, sessão 23i):** o dono
  executou 60,010 s com o binário `fb578fbf…52b0`. ADR-0017 verde nas duas
  saídas: p95 30,286/33,106 ms ≤ 33,4 ms, com 2.045/2.039 amostras;
  input→present p95 28,526/32,266 ms também passa. Commit→submit domina:
  p95 19,179/20,521 ms, contra submit→flip 14,514/14,387 ms nos eventos de
  commit. Os 689/695 skips por CRTC pendente têm idade p95 11,412/11,623 ms e
  máximos 15,683/16,516 ms; não explicam os picos. Nenhuma mudança de
  scheduling foi aplicada e nenhuma melhoria é reivindicada entre runs; a
  margem da HDMI-A-1 é só 0,294 ms. Evidência bruta: log/JSON `001355`,
  `commit-present-analysis-20261212.txt` e `REPORT.md`. **`seq=0`, exit 8 e
  no-readback runtime mantêm M4 NÃO GO.**
- **M4 DIAGNÓSTICO DO HANDOFF (2026-12-11, sessão 23e):** run
  `tty-20261211-220103` (gnome-disks arrastado pela titlebar do cliente):
  `drag_offset_px` p50 206/1685 · p95 765/2487 (19.997+3.361 amostras) —
  handoff único, release único, 704 `setGeometry` durante o grab, mas a janela
  parou em `rect.x=443` quando o ponteiro estava em `x=2519` (~1800 px de
  divergência). Causa raiz documentada em `docs/M4/HANDOFF-DIAGNOSIS.md`:
  nosso `windows.moveRequest` publica `pointerId: 1`, mas o Servo pinado usa
  `PointerId::Mouse as i32 == 0` (`pointerevent.rs:35-38`) e
  `setPointerCapture` com ID inativo retorna `Ok()` sem capturar
  (`element.rs:4677-4716`) — o drag só acompanha dentro do frame. O domicile
  usa o `pointerId` do `pointerdown` real, `setPointerCapture` e listener
  global de `pointermove` (`useFloatDrag.ts:120-126,165-206`), valida o press
  com `grab_start_data().focus` + `held_buttons` (`xdg_shell.rs:482-508`) e
  ancora o visual no press, não na posição atual do ponteiro.
  Patch aplicado na decisão humana "patch completo" (mesma sessão): detalhes e
  gates em `docs/M4/HANDOFF-DIAGNOSIS.md`. Binário
  `542cba85805789a5b62263ace2f0daf5f819a91e023880dffb079d1a92fd6288`.
  Rodada 2 (`tty-20261211-222601`) com o patch: captura restaurada
  (4 handoffs, 0 rejeições, `pointerId=0`), mas offset p95 1198/2646 px e
  janela parando em 2 releases — a geometria esperava o RPC da web (~12/s).
  Correção 2 aplicada (Rust move em cada motion, RPC atrasado ignorado,
  `windows.moveEnded`); detalhes no mesmo relatório. Binário
  `42a7c8980727a75bba961142495883724e689b61b041aba976a21bc5d7094293`.
  Rodada 3 (`223337/223731`): sintoma persistiu com offset do modelo 0 px.
  Causa: a UI de integração tinha uma implementação paralela antiga e os
  bundles usados no nested/TTY não tinham sido rebuildados. Correção 3 e
  comparação completa com o domicile no mesmo relatório: UI real snapshot-only,
  gate red/green no DOM, bundles reconstruídos e hash do desktop no launcher.
  Binário `79c41f926637284656195fd5ba94d6b6f871e478d690f0a2ba82628ba84b261a`;
  minimal JS `4175fca286b4e7c06ffac86c2af644f7294e3ead119618cda8dcc2eba6ba39c8`.
  **Aceite físico APROVADO na run `231814`** ("Agora sim, está resolvido. Ja
  testei o ./tools/test-tty-quick.sh"): 4 handoffs/releases, 0 rejeições e 0
  RPCs de geometria durante os grabs. Evidência:
  `docs/evidence/M4/handoff-physical-acceptance-20261211.txt`. O defeito do
  handoff está fechado; os demais gates do M4 continuam abertos.

- **M4 VEREDITO DO GATE COMMIT→PRESENT COM DADO SÓLIDO (2026-12-11, sessão
  23e):** run `tty-20261211-213914` (binário `b2ee07e1…33d8`, foot +
  SuperTuxKart renderizando por GPU — 2.904 dmabuf-imported): **2.390
  amostras de commit→present: p50 23,0/23,5 · p95 34,2/34,9 · p99 35,4/36,6
  ms — gate 16,67 ms FALHA com dado conclusivo** (≈ 1,4 intervalo no p50,
  ~2 no p95). Análise física fechada: o jogo commita φ≈8-15 ms após o
  vblank (frame callback pós-present + render dele); a cadeia reativa
  (drenagem+import+paint Servo+render das 2 saídas+fila ≈ 8-12 ms) não cabe
  em T−φ para φ tardios → a fila aterrissa depois do vblank n+1 → flip em
  n+2; a guarda de flip pendente ainda adia presents reativos quando o
  frame alinhado acabou de fila r (δ ≈ 2,1T no p95). Com carga: input→present
  p95 34-34,8 ms (gate 50 ms ✓ passa), 3.284/3.263 frames (54,7 fps —
  intervalos escorregam no p95 do jitter 16,66). Conclusão: o gate ≤ 1
  intervalo exige φ + cadeia ≤ T para p95 — fora de controle do compositor
  (φ é do cliente) e abaixo do custo do Servo paint na rota A (ADR-0001).
  drag_offset: 0 de novo — foot não tem titlebar própria (0 handoffs); o
  sampling precisa de um app GTK (ex.: Font Viewer) arrastado pela titlebar.
  **SPEC 6.3: parar e decidir humano. M4 NÃO GO.**
- **M4 COMPOSIÇÃO REATIVA MEDIDA (2026-12-11, sessão 23e):** run
  `tty-20261211-212447` (binário `b2ee07e1…33d8`, foot + arraste):
  **input→present p50 16,4 / p95 16,7 ms = 1 intervalo — gate ≤ 50 ms PASSA**
  (era 33 ms — 2 intervalos); 3.593/3.588 frames = 59,9 fps; jitter p95
  0,05/0,02 ms (travado no vblank). commit→present: só **7 amostras** (foot
  quase estático — arrastar move a janela no compositor, o conteúdo não
  muda); p50 23,8 / p95 32,8 — amostra insuficiente para o gate; análise
  física: o foot commita φ~10-15 ms após o frame callback, e a cadeia
  reativa (~7-10 ms com Servo na rota A) não cabe em T−φ para commits
  tardios — para commits cedos (φ ≤ ~8 ms) o gate é batível. drag_offset:
  **0 amostras — gap de amostragem**: o arraste foi pelo caminho da web
  (586 `windows.setGeometry`), e o sampling só mede o caminho
  `interactive_grab` (handoff do xdg move do próprio cliente — run 130003
  teve 4 handoffs/234 amostras). Sem mudança de código. **M4 NÃO GO.**
- **M4 COMPOSIÇÃO REATIVA A COMMIT (2026-12-11, sessão 23e, decisão humana
  "a"):** para o gate commit→present ≤ 1 intervalo (SPEC 6.3), o commit do
  cliente agora é processado no meio do intervalo: (1) `Compositor` expõe
  `commit_count` (contador por commit de toplevel com buffer novo,
  `State::commit`) e `commit_poll_fd` (dup do fd do event loop Wayland —
  `Display::as_fd` → `wl_event_loop_get_fd`, wayland-server-0.31.14:73 /
  wayland-backend-0.3.17:385; padrão anvil `Generic(display, READ)`,
  state.rs:699-709); (2) o shellkitd registra o fd como fonte calloop
  (`Generic::new` Level, callback no-op — a drenagem é do dono do
  compositor); (3) `Shell::wait_flip` drena o socket a cada iteração e sai
  cedo no commit **ou** no flip — o frame reativo importa, publica, espera o
  paint do Servo e apresenta no meio do intervalo; (4) `DrmOutput`
  `pending_flag` (por CRTC): `present` pula saídas com flip pendente
  (segundo queue_buffer daria EBUSY) e o handler de vblank libera. O jogo
  commita ~8 ms após nossos frame callbacks (pós-present) — a cadeia
  reativa (import+paint+render+fila) tem ~8,7 ms para caber; borderline
  porém viável. Gates: 2+32 testes, Clippy, fmt, api-check 304/0, no-readback
  estático. Binário:
  `b2ee07e1052d95d0641af1049d7130c4c9002630cecb1bd312ee9029e82a33d8`.
  **Reteste físico (60 s, com arraste) pendente; M4 NÃO GO.**
- **M4 PACING: ALINHAMENTO MEDIDO + ANÁLISE DO GATE (2026-12-11, sessão 23e):**
  run `tty-20261211-200852` (binário `e0e3f563…7207`): alinhamento ao vblank
  CONFIRMADO — 3.588/3.589 frames/60 s (~59,8 fps vs ~50 antes), jitter p95
  **0,05 ms** (era 16-20). Mas commit→present p95 **32,8 ms** (gate 16,67)
  persiste com causa nova e provada: o trabalho por frame consome ~1 intervalo
  inteiro, então um commit no meio do intervalo n só é observado no frame
  seguinte (vblank n+1) e aparece no n+2 — **δ ≈ 2T − φ** (p50 16,5/32,7 e
  p95 32,8 batem com a fórmula; commit_latency só 59 amostras — jogo quase
  estático na rodada; drag_offset 0 — arraste não exercitado). Fórmula
  independe do alinhamento: com observação só no próximo frame alinhado,
  p95 ≈ 2T é estrutural. O gate exige composição **reativa a commit**:
  processar o commit do cliente no meio do intervalo (acordar o loop no
  commit, importar→publicar→Servo pintar→compor→fila na hora). Referência
  domicile: `surface_commit.rs:214` (commit processado sincronamente no
  handler), `submit → viz` imediato (WINDOW-COMPOSITING.md — a conexão
  Wayland é do engine e viz agenda o present por invalidação). Nosso
  equivalente: fonte calloop para o socket Wayland (calloop-wayland-source
  0.4.1 no lock) + ping de commit + present reativo; risco: chain Servo
  (2-13 ms) dentro do que resta do intervalo. **SPEC 6.3: não atingir =
  parar e decidir humano. Sem mudança de código nesta etapa; M4 NÃO GO.**
- **M4 PACING: LOOP DRM ALINHADO AO VBLANK (2026-12-11, sessão 23e):** diagnóstico
  do commit→present p95 ~33 ms (gate SPEC 6.3: ≤ 1 intervalo): o loop principal
  era um sleep livre (`thread::sleep(period)` ancorado ao trabalho, não ao
  monitor) — a fila do flip aterrissava em fase arbitrária contra o KMS e o
  flip completava 1-2 intervalos depois do commit do cliente (p50 ~24 =
  1,5 intervalos; p95 ~33 = 2). Correção (padrão anvil/udev — render dirigido
  pelo evento do DRM): `DrmBackend` cria um `calloop::ping` (ledger S1,
  calloop@0.14.5:42) pingado a cada `DrmEvent::VBlank` com contador
  `AtomicU64`; o tail do `frame_once` no DRM espera o flip atual completar
  (`Shell::wait_flip`, dispatch com timeout = período) em vez de dormir — o
  próximo frame começa alinhado ao monitor e a cadeia commit→fila cabe no
  intervalo (o jogo commita logo após nossos frame callbacks, enviados
  pós-present). Nested mantém o sleep do winit. Gates: 32 testes, Clippy
  `-D warnings`, fmt, api-check 304/0, no-readback estático. Binário:
  `e0e3f56322bd218fd100119bbb676d7f3abe29fc3ed02c7a8e3b3f634b6c7207`.
  **Reteste físico (60 s) pendente; M4 NÃO GO.**
- **M4 ACEITE FÍSICO DO HIT-TEST POR SUPERFÍCIE (2026-12-11, sessão 23d):** o
  dono aprovou o reteste ("aprovado") com o binário `ac2ec60c…07383` via
  `tools/test-tty-quick.sh` — interação em janela normal, cursor correto,
  sem fechamento acidental, maximizado em regressão OK. Run
  `tty-20261211-190521`: GPU do cliente ativa (`dmabuf global v4
  device=57984 formats=672`, ACL concedido), ~50 fps por saída (antes ~37),
  jitter p50 0,0 ms. Registro: `hit-test-acceptance-20261211.txt`. O aceite
  NÃO fecha: commit→present p95 32,892/35,131 ms (gate 16,67), drag offset
  (0 amostras na rodada), `seq=0` (2978×2), exit 8 + drop-master, runtime do
  no-readback. **M4 NÃO GO.**
- **M4 HIT-TEST POR SUPERFÍCIE + CURSOR POR ROTA (2026-12-11, sessão 23d):**
  com a GPU do cliente confirmada ("agora está com gpu"), o dono relatou:
  interação impossível em janela normal (só maximizado), clique/hover caindo
  em outro lugar e cursor de mãozinha; o jogo "fechou sozinho" duas vezes.
  **Causa raiz única** (`tty-20261211-181353/181535/181638.log`): o hit-test
  comparava o local no **espaço da superfície** (matriz da web, buffer do
  cliente) contra `window.rect` (**espaço do layout**) — o STK não
  redimensiona em janela normal (buffer 1280×763 vs rect 480×320), o local
  estoura o rect e o ponteiro cai na **WebView** (mãozinha, hover/cliques no
  chrome); maximizado funciona porque o cliente redimensiona (1920×1043 ≈
  rect). O "fechamento sozinho" era clique mal roteado no fechar da web
  (`windows.close id=w1 send_close=true` → `toplevel-destroyed`).
  Correção (princípio domicile ELEMENTS.md: hit-test no espaço da página,
  transform cadeia página→elemento→superfície é do compositor):
  (1) `InputRouter::set_surface_size` alimentado do import
  (`publish_frames`); (2) `hit_test`/`client_local` verificam o local contra
  o **tamanho da superfície** (fallback: área do cliente — semântica
  anterior); (3) sem placement, mapeamento com escala superfície/área
  (cliente que não redimensiona recebe o local no espaço que renderiza);
  (4) `route_to_grabbed` unificado sem rejeição de bounds (grab pode sair da
  superfície); (5) cursor por rota: cliente → seta padrão, web → cursor da
  página (`pointer_over_client` em `sync_cursor` + present DRM). Sem
  mudança no pacing de configure nem no caminho zero-copy. Matemática do
  Smithay verificada (pointer.rs:85, ledger 2026-12-11): surface-local =
  global − foco → `focus_offset` por evento vale com escala. Gates: 15+32
  testes, Clippy (web --lib + shellkitd --all-targets; examples congelados
  P1 fora do gate), fmt, api-check 304/0, no-readback estático. Binário:
  `ac2ec60c57dea7326b1b6d5ff53920cc897c50312fa3e03e84f9c50e09e07383`.
  **Reteste físico pendente; M4 NÃO GO.**
- **M4 TTY: RENDER NODE ACL + FEEDBACK DMABUF ROBUSTO (2026-12-11, sessão 23c):**
  nested aceito pelo dono como "perfeito" com o binário `a72d7dcf…` (jogo na
  RTX 3060, `OpenGL renderer: NVIDIA…`, `dmabuf-imported` — logs
  `tty-20261211-172932/173403/173428`). Na session o MESMO binário manteve o
  jogo em SHM/llvmpipe: **causa raiz** `libEGL warning: failed to open
  /dev/dri/renderD128: Permissão negada` (`tty-20261211-173009.log:923,935`) —
  no TTY a sessão ativa é a do compositor (root), o logind dá o ACL do device
  a ela, e o cliente (`setpriv`→Daniel, fora do grupo `render`) perde o acesso
  ao render node. Correção (padrão logind/uaccess; referência domicile
  `platform/core/compositor`): (1) `DrmBackend::new` deriva o render node do
  card por sysfs (`DrmNode::dev_path_with_type(Render)`, drm-0.14.1:77) e
  concede `-m u:$SUDO_UID:rw-` (setfacl 2.3.2), revogando no `Drop`;
  (2) `dmabuf_default_feedback` usa o node do DRM (determinístico) e só cai
  para consulta EGL no nested — a EGL da NVIDIA não expõe
  `EGL_EXT_device_enumeration` (domicile dmabuf_import.rs:61-77) — com log
  explícito em todos os ramos (device/formats/v3), padrão
  `advertise_dmabuf` (domicile main.rs:586-613). Gates: 32 testes, Clippy
  `-D warnings`, fmt, api-check 304 ok/0 falhas, no-readback estático VERDE.
  Binário: `7468796bb3cb19222e976411c7ecfd29b5d09c75603a2738bdb27e1792724934`.
  **Reteste físico com `tools/test-tty-quick.sh` pendente; M4 NÃO GO.**
- **M4 ABERTURA + GPU DO CLIENTE + MAXIMIZE + ORIENTAÇÃO NESTED (2026-12-11,
  sessão 23b):** (1) `spawn_app` reescrito (setpriv/ambiente/socket) — run
  `141500` aceita pelo dono ("sim. todos abriram"); gates: 27→29 testes,
  Clippy `-D warnings`, fmt, api-check 301 ok/0 falhas, no-readback estático.
  (2) Gancho `SHELLKIT_SPAWN` agora replica o ambiente do launch real (sem
  `DISPLAY`), provando que o jogo abre no socket do shellkit
  (`tty-20261211-143014.log`). (3) Diagnóstico do lag: `llvmpipe` no nested
  (143014) e na TTY (stdout.log do jogo, mtime 16:35:36) + `kind=shm`; causa
  raiz: global dmabuf v3 sem device. Correção: `create_global_with_default_feedback`
  com `DmabufFeedbackBuilder` (render node via `EGLDevice::try_get_render_node`),
  `Compositor::new` recebe `Option<DmabufFeedback>`; ledger ampliado.
  (4) Maximize por monitor: `WindowModel::set_outputs` + `maximize_target`
  (centro da janela), teste novo; `DrmBackend::output_rects` expõe as saídas.
  (5) Orientação do nested: `NESTED_SERVO_TEXTURE_TRANSFORM = Transform::Normal`
  com teste anti-regressão (`nested-orientation-red/green-20261211.log`).
  Gates finais: 29+2 testes, Clippy, fmt, api-check 0 falhas, no-readback
  estático VERDE (runtime pendente para o binário novo). Binário:
  `a72d7dcf13bc02bce3f4d5ac906ddad186c89ada398409cef47c436e266d0ea4`.
  **Reteste físico pendente; M4 NÃO GO.**
- **M4 60 s: ACEITE VISUAL DAS DUAS RUNS; CLIENTES E MÉTRICAS PENDENTES
  (2026-12-11, sessão 23):** o dono aprovou `tty-20261211-130003` e `130128`,
  inclusive ordem dos monitores e retorno ao GNOME. O único problema funcional
  relatado foi Electron/Chrome/SuperTuxKart não abrirem. Input→present passou;
  commit→present reprovou nas duas. `130003` teve drag offset p95 42,678 px
  (n=234); `130128` não coletou drag. `seq=0` e exit 8 persistem. Evidência:
  logs/JSON das duas runs e `physical-60s-acceptance-20261211.txt`. **M4 NÃO GO.**
- **M4 ARRASTE: REGRESSÃO VERMELHA→VERDE E ACEITE VISUAL TTY (2026-12-11, sessão
  23):** a execução física anterior foi aceita para orientação/input/cursor/
  áudio/retorno ao GNOME, mas reprovou commit→present e offset de arraste. A
  prova de cinco frames foi substituída por gate de primeira display list antes
  do `eval_json`; ela reprova o binário sem correção na amostra 2. A candidata
  aguarda paint do shell no wait de 13 ms antes do present e passa handoff/
  transform/minimal/resize, testes, Clippy, fmt, ledger e no-readback. O dono
  aprovou visualmente o arraste em TTY/DRM ("está ótimo") com o binário SHA-256
  `11c0ee312424e37cefe6754dfca3555e2f6f4b7b9cef510676f36b199f23a790`. Os três
  logs das 12:34 confirmam o binário e as duas saídas, mas não coletaram
  `drag_offset` e repetiram `seq=0` e exit 8. **M4 NÃO GO até a medição de 60 s,
  sequência confiável e encerramento limpo.** Evidência:
  `docs/evidence/M4/REPORT.md`, `drag-first-frame-*-20261211.log`,
  `tty-20261211-1233*.log`, `tty-20261211-1234*.log` e
  `drag-visual-acceptance-20261211.txt`.
- **M4 CANDIDATA DE CORREÇÃO VERDE NOS GATES (2026-12-11, sessão 22):**
  orientação padrão sem transformação; mapeamento Servo → `CursorIcon`
  compartilhado entre nested e DRM; XCursor real no DRM com
  cache/animação/hotspot/rotação e fallback; pausa completa
  de frames/Servo fora da VT; retomada com modeset rearmado e pausa explícita
  no encerramento. Launchers preservam tema e `SHELLKIT_DRM_TRANSFORM=0`.
  Build normal/final, 34 testes, Clippy, fmt, ledger 290/0, no-readback e smoke
  nested passaram. **NÃO EXECUTADO em TTY/DRM; orientação, cursor e GNOME não
  têm aceite físico; OQ-7 segue aberta e M4 NÃO GO.** Relatório e logs finais
  `cursor-fix-*-20261211.*` em `docs/evidence/M4/`.
- **M4 TESTE MANUAL REPROVADO (2026-12-10, sessão 21):** o dono executou o
  backend em TTY/DRM real com duas saídas. Page flips e vblanks físicos foram
  registrados; a causa do congelamento por intervalo de 16.666 s foi corrigida
  e coberta por teste. Foram relatadas orientação incorreta, cursor ausente e
  **travamento do GNOME ao retornar da VT** (`OQ-7`), que exige reinício.
  Novos testes TTY suspensos; M4 segue **NÃO GO**. Correções de rotação/cursor
  ainda não foram validadas pelo dono. Evidência: fotos e logs em
  `docs/evidence/M4/`, decisão pendente em `docs/OPEN-QUESTIONS.md`.
- **M4 ENTREGA PARA TTY REAL (2026-12-10, sessão 20):** backend `session` com
  libseat/udev/libinput, DRM/KMS e GBM/EGL/GLES; extend horizontal no startup;
  apresentação zero-copy da textura do WebView; `frame_submitted` somente no
  vblank; launcher `openvt` com restauração; atalhos de saída/restart/emergência/
  VT; roteiro+checklist; métricas JSON por saída. Build `dev-screenshot`, clippy,
  fmt, 23 testes Rust, ledger 284 ok/0 falhas, no-readback estático+runtime e
  sdk-ci VERDES. Smoke nested 166 submits/3,0038 s com JSON válido. **Nenhum
  teste TTY/DRM físico executado e nenhuma medição de duas saídas: NÃO É GO.**
  Evidência e comandos em `docs/evidence/M4/REPORT.md`.
- **MOVE CORRIGIDO (2026-12-10, sessão 18):** offset zero mantido em arraste
  rápido (passo 20×13 px, 12 amostras: offset 0,00 px, p95 6,41 ms); 40
  amostras (passo 20×13 px): offset 0,00 px, p95 5,90 ms. Throttle RPC a ~60 Hz
  no SDK (`window-drag.ts`, `shell-ui`): visual local imediato por `translate3d`,
  RPC só uma por frame, commit final no release. Cursor nativo ocultado no
  nested (`set_cursor_visible(false)`) e cursor software desenhado na mesma
  cena Web (`pointer.position` pushado antes do pump). Contador de display lists
  instaladas durante o drag: 102 listas em 40 amostras (não "sem reflow
  interno" — custo interno do Servo permanece NÃO VERIFICADO). Gates verdes:
  fmt, clippy escopo (lib+bin), testes Rust (21 pass), ledger 268 ok/0 falhas,
  no-readback estático, sdk-ci (core+React+examples), examples `minimal` e
  `from-scratch` buildados. Evidência em `docs/evidence/MOVE/transform.json`
  (velocidade, bins, epochs). Servo 590/36 sem novo patch.
- **P1 = CONCLUÍDO (2026-12-09, aceite visual aprovado):** `shell-ui` React/iife, `shellkitd --desktop <dist>`, welcome offline, 84 apps XDG reais, `foot` composto em `<WindowSurface>` nos três shells (`shell-ui`, `minimal`, `from-scratch`), RPCs tokenizados, emergência Ctrl+Shift+U, restart real com reidratação e cliente preservado. Corrigidos: `process.env.NODE_ENV` nos bundles Vite, asserções tipadas com `JSValue` (o Servo devolve `Boolean(true)`) e seletor `selWindows` instável que causava React #185. Gates finais VERDES: fmt, clippy, testes Rust/JS, sdk-ci, ledger 256 ok/0 falhas, no-readback estático + runtime com controle negativo; CI remoto `js-sdk.yml` `success` no SHA `371d69d` (run 48233406618); evidência e capturas em `docs/evidence/P1/`, relatório em `docs/P1/REPORT.md`.
- **Trilha JS SDK-DX v2 = CONCLUÍDA (2026-12-08):** ADR-0014 emendado; tipos de
  domínio gerados pelo ts-rs; catálogo A–I com 117 capacidades imperativas e 23
  hooks no MockDesktop; `getInstalledApps()` com
  `{id,name,description?,icon,categories,exec}`; `useRecentApps` e `supported`
  booleano em todos os hooks de
  estado; `shellActions(handle)` como núcleo único das 72 ações, usado pelos
  hooks sem vazamento entre dois `ShellProvider` e sem shell padrão; 10 presets
  opcionais/headless (`Desktop`, `Panel`, `Dock`, `Launcher`, `QuickSettings`,
  `NotificationCenter`, `Tray`, `AltTab`, `LockScreen`, `OSD`), todos
  substituíveis e com `asChild`; `minimal` usa preset e `from-scratch` não usa
  nenhum pronto. Gate `bash tools/evidence/sdk-ci.sh` EXIT=0: 15/15 testes core,
  9/9 React, typechecks limpos, gates negativos rejeitados, builds, import lint
  e render gate VERDES (`c6-sdk-ci.log`/exit). `npm ci` nos quatro projetos com
  0 vulnerabilidades; ledger 241 ok/0 falhas. O workflow
  `.github/workflows/js-sdk.yml` executou o mesmo gate no GitHub com
  `conclusion=success`, run
  **48145279492** no SHA `06f68fd7fd9538fc0082c064475c62f264f04ac3`
  (`c6-github-run.json`/log; https://github.com/danielmeloalencar/shellkit/actions/runs/48145279492).
  Commits `2d61b4e`…`06f68fd` enviados a `origin/main`; itens [P] não incluídos;
  nenhum patch Servo/contato upstream.
- **S6 = GO (2026-12-08, run12):** input/foco de produção em `crates/shellkit-web/src/input_router.rs` (geometria lógica autoritativa, foco, atalhos por tabela com emergência fixa, grab implícito, `surface_placements` único opt-in carimbado por frame) + harness `s6-harness.rs`/`s6-input-client.rs`/página `s6-page`. Erro 0,00 px nos 5 pontos (centro+4 cantos) em geometria padrão, visualOnly:true e opt-in transformado; `placement-stats accepted=5 visualIgnored=1 stale=0 future=0 invalid=0`; latência do canal `rpc_apply_us≈19,4 ms`. Foco web/cliente, teclado desconhecido ao foco (`webview-keys s6|s6`), cursor `Text`, atalhos `Workspace(2)`/`RestartShell`. `foot` real 3→26 commits, `shellkit-input-ok` na captura (`foot.png`, bright_pixels=380). Latência release/60 Hz: input→present p50/p95/p99=4.40/12.14/16.56 ms; commit→present 3.40/11.12/15.52 ms (n=525, 0 perdas/coalescência, fds 66→66, RSS +~5 MB platô). Correção local ao harness: esperar o unlock da imagem externa (ocorre dentro do `paint()`) antes do present, com `frame_clock.tick()` dentro da espera — commit→present p95 caiu de 28,75 ms (run10, reprovado) para 11,12 ms. Gates: fmt/test/clippy EXIT=0; api-check 221 ok/0 falhas; no-readback estático+runtime VERDE (controle negativo runtime 2 detecções, trace 10 s 0 leituras; controle negativo estático EXIT=1); 10 testes JS + typecheck limpo (bad EXIT=2, 4 erros). Integridade: Servo 590/36 árvore limpa, sem matriz CSS hardcoded no hit-test, `surface_placements` único opt-in (`integrity-run12.txt`). Evidência `docs/evidence/S6/` (run12.txt, no-readback-run12.log, api-check-run12.log, cargo-test-run12.log, clippy-run12.log, core-*-run12.log, integrity-run12.txt); relatório `docs/spikes/S6/REPORT.md`.
- **G3 = GO / M3 REVALIDADO (2026-12-07, run14):** suíte `shm dmabuf soak epoch input all`, `EXIT=0`, em `docs/evidence/S4b-g3/run14-full.log` + `run14-full-exit.txt`. `foot` reagiu a teclado/ponteiro (`3->26` commits na fase SHM; `32->53`, delta 21, na `all`); dmabuf isolado teve `38317` pixels coloridos e `kind=dmabuf`; soak terminou `1000/1000/999` commits/callbacks/releases, `corrupcao=0`, `max_pending=1`, `release_antes_unlock=0`, fds 63→63 e pixel final exato; época ficou azul até a display list compatível e input teve 0,00 px em cinco pontos. A captura imutável `g3-all-panels-run14.png` (SHA-256 `9f758ddd…cf36`) mostra foot+texto, dmabuf, input e época simultaneamente e foi validada pelo humano (`visual-validation-run14.txt`). `no-readback-run14.log` fecha estático + runtime: duas leituras detectadas no controle negativo gleam/glow e zero em 10 s/542 submits. Série 0001–0005 reaplicada sobre o pin produziu árvore idêntica à de trabalho (`integrity-final-run14.txt`), 590/600 linhas. Build, testes Rust, clippy, fmt, ledger (203 ok/0 falhas), 10 testes JS e typecheck passaram; relatório em `docs/spikes/S4b/REPORT-G3.md`.
- **G3 iniciado, PARCIAL (2026-12-06, histórico):** plano emendado em `docs/spikes/S4b/PLAN-g3.md`; patch Servo `f8e6d6f0555` tenta agendar o hook externo no `FrameDelayer`, série de 3 patches aplica à base pinada, `cargo check -j 2` exit 0, total Servo 414/600 linhas. Inspeção confirma que o atraso é iniciado em `HTMLCanvasElement::update_rendering`; NÃO está provado que cada commit externo subsequente percorra esse caminho, logo época runtime não provada. G3 completo NÃO EXECUTADO (nenhum harness/compositor/cliente rodado). Relatório em `docs/spikes/S4b/REPORT-G3.md`; evidência em `docs/evidence/S4b-g3/`.

- **S4b partes (a+b+c) = mecanismo + gancho entregues (PARCIAL)**: imagem externa do embedder no Servo patchado — `WebRenderImageHandlerType::Embedder`, trait `EmbedderExternalImageProvider` (lock/unlock + registered/unregistered), bridge `EmbedderExternalImages` (placeholder 0x0, sem panic), registro condicional em `Painter::new`, `ServoBuilder::embedder_external_image_provider` + `Servo::paint_proxy` + reexports; gancho `data-shellkit-external-image` em `<canvas>` reusa o `ImageKey` existente (sem elemento dedicado, sem tocar `layout`) e casou-o ao `ExternalImageId` `Embedder`; commits `5f99059866e` (a+b) e `f02d8868fb0` (c) em `third_party/servo` (branch `shellkit/patches`, base pin `b58f3fe6cd1`); série `patches/servo/0001-*.patch` + `0002-*.patch` aplica na base em clone temporário; 395/400 linhas no limite da época, 395/600 sob o ADR-0012 (restrição 2); `cargo check -j 2` exit=0; harness `s4b-harness` (`docs/evidence/S4b/s4b-harness.log`, EXIT=0) com registered/resize/unregistered/re-register; ledger seções "S4b" e "S4b parte (c)"; `api-check --verify-ledger` 146 ok/0 falhas; `no-readback` VERDE varrendo código e `patches/**/*.patch` · evidência `docs/evidence/S4b/` · relatório `docs/spikes/S4b/REPORT.md` · infra: `third_party/` fora do git (`.gitignore`; ADR-0004), `shellkit-web` depende de `third_party/servo` (`servo`+`net_traits`+`euclid`, mesma árvore — lockfile)
- **S3 = GO parcial** (fechamento: soak pendente): `EglRenderingContext` (implementa `servo::RenderingContext`) sobre `EGLContext::new_shared` com o `GlesRenderer` winit; WebRender pinta em FBO+textura; Smithay exibe via `GlesTexture::from_raw` + `render_texture_from_to` + `submit` — **zero-copy, sem readback** · `RefreshDriver` (`WinitFrameClock`) ligado ao loop winit destrava animação CSS (t0/t1 matrices diferentes; **S1 fechado**) · jitter release 60 s: sem carga p50/p95/p99 = 0.014/0.734/10.118 ms (3526 submits), com carga = 0.013/0.620/2.065 ms (3583 submits) · harnesses `crates/shellkit-web/examples/s3-harness.rs` e `s3-topology.rs` · evidência `docs/evidence/S3/` (smoke-run-1, full-run-dev-1, release-run-1, topology-t1/t2, no-readback, cargo-vendor) · relatório `docs/spikes/S3/REPORT.md`
- **ADR-0003 ACEITO 2026-12-05** (humano; T2: único `WebView` cobrindo o espaço virtual; 2º WebView custa ~70 MB baseline; jitter equivalente; proxy 1 janela por limitação medida do winit 0.31-beta — 2 event loops/thread não suportados; **limitação do proxy e condição de reversão no M4 com DRM multi-saída real registradas no ADR**) · `docs/adr/0003-topologia-webview.md` · G2 fechado
- **Store do `@shellkit/core` CONCLUÍDA** (`packages/core/src/store.ts`): `ShellStore` com `getSnapshot`/`subscribe` estáveis para `useSyncExternalStore`, `subscribeSelected` (recorte muda só quando o valor muda), `hydrate` (cópia profunda congelada do snapshot do `shell.hello`), `apply` e `consume` (patches `state.replace`/`set`/`remove`, seq duplicata ignorado, lacuna ⇒ `unavailable` + `onGap`, eventos de domínio só avançam o seq), `StoreError` tipado · 10 testes `node --test` em `packages/core/test/store.test.mjs`; `npm run typecheck` limpo; `typecheck:bad` ainda falha com 4 erros (gate negativo preservado); `api-check --verify-ledger`: 114 ok/0 falhas · evidência `docs/evidence/M1/core-store.txt`; ledger com 6 entradas próprias seção M1
- **Decisões humanas de 2026-12-05 registradas com evidência** em `docs/evidence/decisoes-humanas-2026-12-05.txt` (comandos, hashes, push verificado); commit próprio e `git status` limpo · **ADR-0011 ACEITO** (`docs/adr/0011-gate-memoria-warmup.md`), SPEC 6.4 emendada por referência explícita ao ADR, OQ-6 resolvida
- **ADR-0012 ACEITO (2026-12-06, decisão humana; sessão somente de documentação):** orçamento orientativo de patch ampliado de 400 para **600 linhas de Rust por patch set, por projeto**. Medição no ato da decisão: `PIN=$(git -C referecias/servo rev-parse HEAD)` → `b58f3fe6cd17713d80fa1d04bc96c9d4e8072039`; `git -C third_party/servo diff --shortstat "$PIN" HEAD -- '*.rs'` → `9 files changed, 395 insertions(+), 15 deletions(-)` (**395/600**). Para Smithay, `PIN_S=57e69728632a5bff49a1f278d5fc1559e847e57e`, mas `third_party/smithay` **não existe** (`fatal: cannot change to ...`, exit 128): medição **NÃO EXECUTADA**, sem patch set local (0 linhas por ausência, não por medição). Evidência bruta em `docs/evidence/adr-0012-orcamento-600.txt`; ADR em `docs/adr/0012-orcamento-600.md`. Áreas permitidas, gancho mínimo de `script`/`layout` (ADR-0001) e proibição de fork profundo mantidos; estouro de 600 ⇒ PARAR com relatório PARCIAL e novo ADR humano. Nenhum código, build, spike, issue ou PR nesta sessão (ADR-0010).
- Gate `no-readback.sh` VERDE estático com exceção estreita documentada (stub `fn read_to_image`→`None`, exigido pelo trait do Servo; qualquer outro uso continua FAIL) · `docs/evidence/S3/no-readback.txt`
- Ledger S3: ~20 entradas (EGLContext::new_shared/make_current/display/config_id/pixel_format, egl::get_proc_address, GlesRenderer::egl_context/with_context, GlesTexture::from_raw, GlesFrame::render_texture_from_to, WinitGraphicsBackend::bind/window_size/renderer, WinitEventLoop::dispatch_new_events→PumpStatus, gleam/glow loaders, surfman referência, RefreshDriver/RenderingContext traits); 2 assinaturas corrigidas pós-leitura da fonte (R1) · `docs/API-LEDGER.md` seção "S3"
- `cargo vendor --locked vendor` validado (fontes gleam/glow/surfman do lock; R9.5) · registrado em `docs/TOOLS.md` · `vendor/` e `.target/` no `.gitignore`
- s2-harness: modo soak (`S3_SOAK_SECONDS=N`) — long-poll 60 ev/s com amostragem CSV de RSS+fds a cada 5 s; **soak limpo OFICIAL fechado** (`docs/evidence/S3/soak-60min-clean.log`, 23:34:02Z→3600 s, `exit=0`, processo único, binário recompilado; `clean-analysis.txt`): RSS 200328→445636 kB, média 434715 kB em 1800–3600 s, inclinação 2,618 MB/h, 0 quedas em 719 amostras, fds 43→43, 224430 eventos/0 gaps; runs 1/2 sobrepostos descartados (`soak-run1-sobreposto.log`, `soak-60min-release.log`)
- **S2 = GO** (critérios SPEC 6.2): ponte `shell://` completa — `crates/shellkit-web/src/shell_protocol.rs` (assets `shell://app/`, RPC POST com dreno IPC do corpo, long-poll `shell://events?since=`, token de capacidade por WebView com 403 sem token, `session.authenticate` com zeroize) + `crates/shellkit-protocol` (tipos única fonte; ts-rs 11 gera `packages/core/src/generated/protocol.ts`) + `packages/core` (cliente TS tipado; gate de tipos: limpo passa, arquivo com erro deliberado falha com 4 erros TS) + bundle `spikes/s2-web` (iife) + harness `s2-harness.rs` · evidência `docs/evidence/S2/` (`s2-harness-run.log` SUCESSO exit 0, `s2-results.json`) · relatório `docs/spikes/S2/REPORT.md`
- Números do S2 (run de evidência, build debug): RPC 1000 chamadas p50=0.73/p95=1.32/**p99=1.78 ms** (sonda GET sem corpo 0.30 ms); push por eval 1860/1860 gaps 0; long-poll 1848/1848 gaps 0; 403 sem token (rpc+events); authenticate ok/errada rejeitada; navegação fora de shell:// negada pelo delegate; RSS fase i +3,5 MB/30 s, fase ii +18,9 MB/30 s (crescimento correlaciona com nº de fetches — critério de memória PARCIAL, fecha no soak do M2)
- **ADR-0006 ACEITO** (decisor = agente, conforme ROADMAP): push por `evaluate_javascript` primário (coalescido por frame, U+2028/2029 escapados) + long-poll como re-sincronização; streaming `Receiving` documentado, não adotado · `docs/adr/0006-transporte-de-eventos.md`
- Housekeeping (início da sessão): ADR-0010 confirmado existente (`docs/adr/0010-patches-locais-sem-upstream.md`; a "referência pendurada" foi resolvida no commit `7b74a92`); issue servo/servo#50537 reconfirmada **CLOSED** via `gh issue view` · commit `02ed3ba`
- Reconferência R1 do S2: 15 entradas no ledger (métodos do `ProtocolHandler`, `Request`/`RequestBody`/`BodyChunkRequest`/`BodyChunkResponse`, `Response`/`ResponseBody::Receiving` + push em partes, `HttpStatus`, `NavigationRequest::deny`, `request_navigation`, dreno do corpo, ts-rs, `ProtocolRegistry::with_internal_protocols`) · commit `72d3c69`; gate `api-check --verify-ledger`: 88 ok, 0 falhas
- **S1 = GO** (todos os passos do `docs/spikes/S1/PLAN.md`): harness `crates/shellkit-web/examples/s1-harness.rs` (bundle Vite/React iife num `WebView` com `SoftwareRenderingContext`, calloop como loop mestre via `LoopSignal`, IME com preedit+commit, reinício com reidratação) + bundle `spikes/s1-web/` · evidência `docs/evidence/S1/` (run-12 `SUCESSO` exit 0, `s1-matrix.json`, `s1-harness-render.png`, `s1-ime.png`) · relatório `docs/spikes/S1/REPORT.md`
- Matriz de suporte S1 (run-12): grid, flex, custom properties, transform, opacity, border-radius, ResizeObserver **OK**; backdrop-filter e fontes (sem FontFaceSet) **PARCIAL**; animações CSS **FALHA** (sem frame clock no spin headless — é do S3/M2) · 9 lacunas viraram restrições de design no REPORT (destaque: módulos ES em `file://` falham ⇒ bundle clássico ou `shell://` no S2; `EventLoop::run` do calloop tem timeout por dispatch, não orçamento)
- Workspace Rust criado: `Cargo.toml` (members `crates/shellkit-web`, `exclude = ["referecias"]`), `rust-toolchain.toml` 1.99.1; crate `shellkit-web` (servo por caminho com features `bundled,harfrust,js_jit,aws-lc-rs`; calloop 0.14; rustls 0.23 provider default instalado antes de `Servo::build` — padrão servoshell `ports/servoshell/lib.rs:44-48`) · commit `be2041f`
- Reconferência pré-código do S1: 28 entradas no ledger (embedding + calloop wake, antes NÃO VERIFICADO) · commit `2a9834e`; seção "S1 passos 4–6" acrescentada (calloop `try_new/handle/insert_source/dispatch/run/get_signal`, `Ping::ping` eventfd, gatilho `notify_crashed`, provider rustls) · gate `api-check --verify-ledger`: **78 ok, 0 falhas**
- Gate G1 registrado como ACEITO: ADR-0001 (conservadora + rota A; exceção script/layout ≤ 400 linhas na época, emendada para 600 pelo ADR-0012; preferir canvas-reuse — elemento dedicado só se insuficiente, e aí PARAR para aprovação de orçamento), ADR-0002 (Apache-2.0; patches sob licença do destino; exemplos MIT), ADR-0004 (third_party/ + patches/), ADR-0005 (CI winit aninhado + GL software; VM fallback), ADR-0009 (gates de produto) · `docs/adr/`, commit `70e095d`
- Correções de ambiente: lista apt (`libfreetype-dev`; removido `libgstreamer-plugins-good1.0-dev`) e `doctor.sh` (pkg-config `libudev`) · commit `7d6060c`
- Builds padrão refeitos e OK: Servo com media (`servo-build-default.log`, 9m25s, `servoshell --version` → 0.9.0-b58f3fe6cd1) e anvil com `udev` (`smithay-anvil-udev-build.log`, 1m59s) · S0 = GO (`docs/spikes/S0/REPORT.md`)
- Ferramentas: `doctor.sh` VERDE (0 avisos), `api-check --verify-ledger` 0 falhas, `no-readback.sh` VERDE estático · `docs/evidence/S0/tools-run.txt`
- Issue upstream da rota A aberta e **retirada** na mesma data, por decisão humana (ADR-0010: proibido contato upstream): servo/servo#50537 fechada + corpo substituído por aviso de retirada; único comentário existente é de terceiro (não removido). Evidência: `docs/evidence/S4a/issue-withdrawn.txt`; rascunho marcado RETIRADA em `docs/spikes/S4a/upstream-issue.md`; contratos emendados (SPEC 5.1/restrição 2/linha S4a, AGENTS.md, ADR-0001/0004 com nota de subscrição parcial) · commits `f78c9aa` e `7b74a92`
- Ambiente JS verificado: node v26.14.0, npm 11.21.3, bun, pnpm, yarn disponíveis
- Housekeeping (sessão 3): ADR-0010 confirmado existente em `docs/adr/0010-patches-locais-sem-upstream.md` (não `0010-sem-upstream.md`; a referência pendurada foi resolvida no commit `7b74a92` — SPEC 5.1, AGENTS e ADRs apontam para o arquivo real). Issue servo/servo#50537 reconfirmada **CLOSED** via `gh issue view 50537 --repo servo/servo` (estado consultado em 2026-12-05); nada a fazer além de não reabrir/comentar

## Falhando ou pendente

- **M4 PULADO — pendência de produto registrada (ADR-0021; OQ-9 respondida sem fechar o gate):** commit→present p95
  41,69/41,62 ms na run `012802` e 45,66/45,58 ms na `012909`, contra gate
  33,4 ms e alvo 16,67 ms. Input→present e jitter passaram. Humano decidiu parar sem alterar gate nem repetir run.
- **M4 pendência mecanística (OQ-8):** prova seq-based em Intel/AMD físico;
  virtio entregou seq=0 e `EOPNOTSUPP`. NVIDIA reporta perdas por
  `vblank_timestamp_count`, sem sequência inventada.
- **M4 evidência ausente nas runs finais:** não há evento de pause/resume manual
  nem amostra de drag offset; o retorno final por libseat e o aceite visual do
  dono estão registrados, mas não fecham essas duas verificações específicas.
- **Soak M2 60 min = PARCIAL (com ressalva)** (`soak-60min-clean.log`, `exit=0`, 3600 s, processo único): RSS estabiliza em ~435 MB após ~30 min (2,6 MB/h na última meia hora), fds 43→43, 224430 eventos/0 gaps — curva monotônica (0 quedas/719 amostras) e +245 MB no total. **Enquadrado pelo humano via ADR-0011**: warm-up limitado, não reprova; teto do harness ~500 MB. Runs 1 e 2 sobrepostos descartados. Gate de produto §6.4 em aberto até `shellkitd`.
- **ADR-0003 ACEITO** (G2 fechado): revalidação no M4 com DRM multi-saída real é condição de reversão, registrada no ADR; não reverter sem novo ADR.
- Topologia **PARCIAL** em proxy 1 janela (winit 0.31-beta: 2 event loops/thread não suportados — fonte citada); medição com 2 saídas físicas fica para o compositor real (M3+) ou quando o winit suportar.
- Critério de memória do S2 **PARCIAL** → fecha com o soak acima (SPEC 6.4).
- **G3 (histórico resolvido):** época, 1.000 commits, input, separação SHM/dmabuf, composição simultânea e `no-readback` runtime foram executados e fechados como GO na run14. Runs 11–13 continuam só como histórico de sondas insuficientes; não sustentam o veredito. Ressalvas que seguem: jitter com pacing artificial (M4) e input injetado/matriz manual (S6 fará hit-test autoritativo).
- Critério (c) do S1 (reinício após `notify_crashed`) ficou **PARCIAL**: recriar-`WebView` + reidratar demonstrado, mas o gatilho real (`ConstellationToEmbedderMsg::Panic`, servo.rs:939-945) não tem rota pública limpa em processo único. Não bloqueia (SPEC: só bloqueia layout básico/loop); recuperação de falha completa fica com o handshake S2 (feito: `shell.hello` + seq/snapshot) + decisão sobre multiprocess (só com ADR).
- `no-readback.sh`: estático + runtime gleam/glow **FECHADO no harness G3** (`no-readback-run14.log`, EXIT=0; controle negativo com duas detecções e trace normal com zero), repetido no `shellkitd` no P1 e revalidado localmente na trilha dos filtros M4 (controle 2, caminho normal 0, 506 submits). A validação de produto RELEASE/SPEC 6.4 permanece um gate separado da depuração de teardown.
- Flake de teardown: SIGSEGV (exit 139) só nas runs com caminho de falha (S1 runs 2–9; runs de debug do S2); sucesso sai limpo. Monitorar no S3.

## Decisões tomadas

- **S5 = GO (2026-12-14, veredito por evidência):** zbus 6.6.0 e decisões de
  mecanismo do domicile (sem nada de Chromium) fecham o spike de leitura;
  áudio segue com `pw-cli` provisório em OQ-10 até decisão sobre o backend.
- **ADR-0021 ACEITO (2026-12-14, humano):** M4 pulado sem alterar gates; M5
  iniciado pelo S5. OQ-9 respondida pelo pulo (gate não fechado) e OQ-8
  pendente para retomada (`docs/adr/0021-pulo-do-m4-e-inicio-do-m5.md`).
- **ADR-0017 ACEITO (2026-12-11, humano):** gate de commit→present reescopado
  de 1 para **2 intervalos (33,4 ms a 60 Hz)**, com base em 2.390 amostras
  (run `213914`, p95 34,9 ms) e na análise física: φ (fase do commit, do
  cliente) + cadeia reativa (piso do Servo paint na rota A) não cabem em 1
  intervalo; o valor de 1 intervalo segue como referência de excelência.
  SPEC 6.3 e `docs/M4/CHECKLIST.md` emendados. Rejeitado maquiar a métrica
  (§6.3). O gate de 1 intervalo volta ao M5+ se a rota A mudar.
- **ADR-0018/0019 ACEITOS (2026-12-13, humano):** teardown sem restore alheio,
  master uma vez e VT por libseat; perdas por sequência real ou timestamps com
  fonte explícita, sem valor inventado.
- **ADR-0020 ACEITO (2026-12-14, humano):** M4 suspenso após reprovação do gate
  de latência nas runs finais; nenhum gate alterado, nenhuma nova run NVIDIA e
  nenhum início de M5 nesta fase. Retomada depende de decisão sobre OQ-8/OQ-9.

- **Spike de move (2026-12-10, humano + agente):** custo de patch Servo deixou de
  ser restrição por ADR-0015, mas a escolha do modelo foi por evidência de
  fluidez: A venceu (5,35/5,72 ms) e B reprovou (17,45 ms). ADR-0016 mantém a
  geometria autoritativa no Rust; nenhuma autoridade CSS foi adotada e nenhum
  patch novo no Servo foi necessário. Plano/relatório em `docs/MOVE/`.
- **Escopo do P1 (2026-12-08, humano):** (a) nasce `crates/shellkitd` em modo
  nested, extraindo o mecanismo do s6-harness para módulos de biblioteca
  (`shellkit-web/render.rs`, `external_images.rs`, `crates/shellkit-compositor`);
  harnesses de spike congelados. (b) `useApps` usa o crate
  `freedesktop-desktop-entry` com fonte verificada na versão do lock (R9.5).
  (c) `useWindows`: focus/close/setGeometry/raise/minimize/maximize funcionais;
  fullscreen/moveToWorkspace/moveToOutput com erro tipado `unsupported` até
  M4/M7. (d) `shellkit-state`/`shellkit-services` ficam para o M5; modelo de
  domínio pequeno vive no shellkitd (R6, reversível). Plano: `docs/P1/PLAN.md`.
- **Emergência = Ctrl+Shift+E / Ctrl+Shift+U (2026-12-08, humano):** o aceite visual mostrou que Ctrl+Alt+F9/F10 é interceptado pelo GNOME/logind como troca de VT e deixa a sessão principal em tela preta no modo aninhado. Decisão humana: `RestartShell` passa a Ctrl+Shift+E (evdev 18) e `ShowEmergencyUi` a Ctrl+Shift+U (evdev 22), fora da faixa de conflito. Continua **fixa no Rust** (a web não sobrescreve; regra preservada). Não é conflito com o spec (que não fixa a tecla exata), por isso sem ADR; registrado aqui e no REPORT S6. No modo aninhado a ação é reconhecida/loggada; o restart real do shell é do `shellkitd`/P1.
- **Correções de teclado/foco do host (2026-12-08, S6 run13/run14):** (a) `key_code()` do Smithay winit já é XKB (evdev+8); o harness subtrai 8 na entrada do host para obter evdev (antes somava +8 de novo → digitação embaralhada); mapa `key_for_evdev`/`code_for_evdev` expandido para o layout US completo. (b) Click-to-focus: pressionar o botão foca o alvo do hit-test (helper `focus_target`, reusado por `windows.focus`). (c) Repetição de tecla: press/release do host encaminhados separados (`pressed_keys`); foot repete nativamente (modelo Wayland, `add_keyboard` 500 ms/30 cps); web tem repetição por software (`tick_webview_repeat`, keydown `repeat=true`), pois o Smithay filtra os repeats do host e o Servo não auto-repete. (d) Emergência com efeito visível no aninhado: `RestartShell`→`WebView::reload`, `ShowEmergencyUi`→overlay; no scripted só registra. Sem patch no Servo. APIs novas no ledger (`reload`, `add_keyboard`, `key_code`, `to_scancode`). Evidência `docs/evidence/S6/run14.txt`.
- **ADR-0006 ACEITO (2026-12-05, agente conforme ROADMAP):** push por `evaluate_javascript` como transporte primário de eventos Rust→JS (coalescido por frame, U+2028/2029 escapados) + long-poll `shell://events?since=` como re-sincronização após gap; streaming `Receiving` documentado, não adotado. Números em `docs/adr/0006-transporte-de-eventos.md`.
- **ADR-0003 ACEITO (2026-12-05, humano):** T2 — um único `WebView` cobrindo o espaço virtual das saídas; recorte por saída no Smithay. Condição de reversão: revalidar no M4 com DRM multi-saída real; se o recorte custar caro ou houver dessincronia, revisitar por ADR. Limitação do proxy (sem vblank físico de 2 saídas) registrada no ADR.
- **ADR-0011 ACEITO (2026-12-05, humano):** emenda a SPEC 6.4 — (a) warm-up ~30 min pode subir; (b) pós-warm-up inclinação ≤ ~3 MB/h, sem subida sustentada além do platô+margem; (c) teto do harness de referência ~500 MB (platô+ margem); (d) gate de produto re-medido em RELEASE com push primário (ADR-0006) e carga realista quando `shellkitd` existir. Estabilidade literal desde t=0 **não** exigida. OQ-6 resolvida; ADR-0006 mantido.
- **ADR-0013 ACEITO (2026-12-07, agente):** S6 e P1 **sem novos patches no Servo**; usar somente a série 0001–0005 (590/600 linhas) e as APIs já registradas. Se faltar API, PARAR, registrar em `docs/OPEN-QUESTIONS.md` e pedir novo ADR de orçamento ao humano — nunca estourar 600 em silêncio (`docs/adr/0013-s6-sem-novo-patch-servo.md`).
- **ADR-0012 ACEITO (2026-12-06, humano):** orçamento orientativo de patch = **600 linhas de Rust por patch set, por projeto** (Servo e Smithay), medido por `git diff --shortstat <pin> HEAD -- '*.rs'` em `third_party/<projeto>`. Mantém áreas permitidas (`components/servo`, `paint`, `shared/*`), só o gancho mínimo de `script`/`layout` já aprovado no ADR-0001 e a proibição de fork profundo; estouro ⇒ PARAR, relatório PARCIAL e decisão humana por novo ADR. Emenda a cláusula ≤400 do ADR-0001 (nota acrescentada, texto histórico preservado) e atualiza SPEC 2/2.2, AGENTS e ROADMAP. Número 0012 porque 0011 já é o ADR do gate de memória. `docs/adr/0012-orcamento-600.md`.
- Toolchain do workspace: **1.99.1** (proposta com evidência de build; SPEC 3.3).
- Gate G1 decidido pelo humano (2026-12-05): ver ADRs ACEITOS acima.
- **ADR-0010 ACEITO (2026-12-05):** proibido issue/PR/qualquer contato upstream em servo/servo ou smithay; patches **locais** em `third_party/<projeto>` (branch `shellkit/patches`) + série em `patches/<projeto>/`, upstreamáveis em forma, sem submissão. Issue #50537 retirada. Consequência aceita: revalidar/rebasear a série a cada atualização de pin; MPL-2.0 segue valendo nos arquivos patchados. Restrição 2 (≤ 600 linhas por projeto, áreas permitidas; ADR-0012) continua valendo.
- **ADR-0004 — decisão do primeiro patch real (2026-12-06, S4b):** `third_party/` fica **fora** do git do shellkit (`.gitignore`); o clone é recriável de `referecias/` @ pin + série `patches/servo/` (comandos em `docs/PINS.md` e `docs/evidence/S4b/series-export.txt`). O que sempre entra no git é `patches/`, como prevê o ADR.
- **S4b parte (c) = opção 1 do ADR-0001 (2026-12-06):** atributo `data-shellkit-external-image` em `<canvas>` casou o `ImageKey` existente ao `ExternalImageId` `Embedder`. Elemento dedicado **não** foi necessário (não houve pedido de aprovação de orçamento). Handler WebGL = rota B NO-GO (S4a), não usado como atalho. Patch set: 395/400 linhas no limite antigo; 395/600 sob o ADR-0012.
- Builds padrão (com media/udev) são o estado corrente do ambiente; contornos da sessão 1 (`default_base`, anvil sem udev) ficam só como histórico.

## Riscos novos

- **M4 sincronização do arraste:** o gate de época evita o polling que mascarava
  o frame, mas não lê pixels nem prova o conteúdo de cada época; a espera de até
  13 ms e o efeito em DRM/KMS precisam de aceite e medição físicos. NVIDIA
  entregou `seq=0`, portanto perdas/jitter baseados nela não são confiáveis.
- **Move/resize:** ausência de reflow interno do Servo no caminho A é
  NÃO VERIFICADA (sem marcador runtime); o medido é zero escrita de geometria
  CSS. Bordas de resize por arraste e tiling/mode do manganese não foram
  implementadas. Números vêm do proxy winit; M4 precisa revalidar com DRM.
- **S2/memória (fechado pelo ADR-0011):** soak limpo estabiliza em ~435 MB
  após ~30 min (2,618 MB/h); não é vazamento ilimitado, mas o gate de produto
  da SPEC 6.4 segue em aberto até medição real com `shellkitd` (RELEASE, push
  primário, carga realista). ADR-0006 reduz exposição (push primário custa
  6,6× menos RSS na mesma taxa).
- **ADR-0003/T2:** o proxy do S3 não mediu vblank físico de duas saídas;
  dessincronia ou custo de recorte no M4 exige novo ADR (condição de reversão
  já acordada).
- **S2/loop:** em processo único a thread principal É a thread do script;
  dormir sem pump atrasa o dreno IPC do corpo (~20 ms/call medido; p99 de
  21,2 ms → 1,87 ms com pump contínuo). O loop mestre do shellkit nunca
  pode dormir sem pump.
- **S1/restrição 1:** módulos ES não carregam de `file://` no Servo pinado
  ("Module fetching failed"); o bundle do shell precisa de script clássico
  (iife, como no harness) ou do protocolo `shell://` (S2). Se o S2 revelar
  custo de CSP/CORS no `shell://`, reavaliar.
- **S1/restrição 2:** animações CSS congelam sem frame clock (RefreshDriver
  da saída, S3/M2); até lá, nenhuma transição de interface pode depender de
  timing CSS para estado.
- **S1/restrição 3:** `EventLoop::run` do calloop não retorna com eventos
  frequentes (timeout é por dispatch); o loop mestre do shellkit deve usar
  `dispatch` com deadline próprio (harness já assim; registrado no ledger).
- **S1/flake:** SIGSEGV em teardown apenas no caminho de falha do harness
  (runs 2–9); caminho de sucesso limpo. Reaparecer no S3 = bug do
  `SoftwareRenderingContext`/teardown do Servo a isolar.
- Checkout do Smithay sem `Cargo.lock`: versões de dependências resolvidas em build time (código pinado por SHA, deps não) — registrado em `docs/PINS.md`; mitigação: gerar lock no clone e versioná-lo em `third_party/` (ADR-0004).
- `api-check --verify-ledger`: deriva de número de linha é informativa (gate = 0 falhas por símbolo ausente); limitação de assinatura multilinha documentada em `docs/TOOLS.md`.
- Rota A depende de textura GL no grupo de compartilhamento do WebRender — **comprovada no S3** (contexto EGL compartilhado + `GlesTexture::from_raw`); resta para S4b/M3 a sincronização com fences (`smithay egl/fence.rs`, `renderer/sync`) no scanout real.
- **Armadilha `GlesTexture::from_raw`**: posse da textura vai para o renderer; droppar o wrapper DELETA a textura GL. Wrapper precisa viver tanto quanto a textura (padrão nos harnesses S3).
- **winit 0.31-beta.4**: 1 event loop por thread ("constructing multiple event loops is not supported", winit/src/event_loop.rs:48) — 2 janelas winit no mesmo processo impossíveis; topologia multi-saída física depende disso (M3+ ou patch local).
- **Jitter medido com pacing artificial** (sleep 60 Hz): vsync físico do aninhado não habilitado; repetir a medição no compositor real (M3+) antes de tratar p99=10 ms como número de produção.
- **ADR-0010:** sem via upstream, o patch da rota A (e futuros ajustes em
  Servo/Smithay) é manutenção 100% local — a cada atualização de pin, a
  série em `patches/` é rebaseada e revalidada (`api-check --verify-ledger`).
  Custo aceito pelo humano; automatizável.
- **S4b/gancho com cliente real (resolvido no G3):** `foot` e o cliente dmabuf
  foram ligados às texturas e os invariantes 5.3 medidos na suíte run14. O
  gancho sozinho continua não sendo prova — a prova é o log/captura validada.
- **S4b/unlock após remoção:** o `ExternalImageId` é mantido no gerenciador
  após unregistADR/novo patch.
- **S4b/lockfile:** as deps de path do servo no `shellkit-web` (`servo` e
  `net_traits`) precisam vir da **mesma** árvore (`third_party/servo`); misturar
  `referecias/` e `third_party/` gera "package collision in the lockfile"
  (mesmo nome+versão, paths diferentes). Desde a correção M4, Smithay também usa
  uma única árvore `third_party/smithay` nos três crates; `referecias/smithay`
  permanece somente como base limpa do pin e da série.
- **ADR-0012/orçamento 600:** série final do Servo mede 590/600 linhas
  (`integrity-final-run14.txt`); folga de 10. Estouro em S6/P1/M4 é porta de
  decisão humana, não margem para fork profundo: PARAR com relatório PARCIAL e
  novo ADR (SPEC 2.2 e ADR-0013).
