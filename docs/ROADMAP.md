# ROADMAP

Roadmap vivo do `shellkit`. Complementa `docs/SPEC.md` (o que e como) e `docs/STATE.md` (a tarefa corrente). Este arquivo responde: em que ordem, com quais critérios de saída, e quais decisões e riscos estão em aberto.

Sem datas de propósito: nada aqui foi medido, e prometer prazo sem evidência seria chute. O tamanho relativo de cada marco (P, M, G) é só uma indicação de esforço comparativo. O agente atualiza a **tabela de status** ao fim de cada sessão que muda um marco (checklist de fim de sessão do `AGENTS.md`).

## Status

Legenda: `NÃO INICIADO`, `EM ANDAMENTO`, `BLOQUEADO`, `CONCLUÍDO`. Só marque `CONCLUÍDO` com todos os critérios de saída provados por evidência em `docs/evidence/`.

| Marco | Tema | Tamanho | Status | Atualizado |
|---|---|---|---|---|
| M0 | Fundação e decisões baratas | M | **CONCLUÍDO** | 2026-12-05 |
| M1 | Motor vivo: React no Servo e a ponte | M | **CONCLUÍDO** (S1 = GO; S2 = GO; protocolo gerado; store do core entregue com 10 testes) | 2026-12-05 |
| M2 | Apresentação zero-copy | G | **CONCLUÍDO** (S3 = GO parcial: zero-copy e frame clock provados, jitter medido; topologia=proxy com ADR-0003 ACEITO; soak PARCIAL enquadrado pela OQ-6/ADR-0011; **G2 FECHADO**) | 2026-12-05 |
| M3 | Janelas de clientes na cena | G | **CONCLUÍDO 2026-12-07 (GATE G3 FECHADO); S6/P1 ANTES DE M4** (run14 GO: `foot`+texto, dmabuf, input e época visíveis simultaneamente e validados; 1.000 commits/3 buffers; release pós-unlock; input 0 px; no-readback estático+runtime gleam/glow; série limpa 0001–0005, 590/600; `docs/spikes/S4b/REPORT-G3.md`) | 2026-12-07 |
| M4 | Sessão real (DRM, multi-saída) | M | **PULADO POR DECISÃO HUMANA — NÃO GO (ADR-0021)**: teardown limpo, dmabuf/GPU e no-readback provados nas runs `012802`/`012909`; commit→present p95 41,6–45,7 ms reprova o gate 33,4 ms; gates inalterados. OQ-8 e OQ-9 ficam como pendências para retomada | 2026-12-14 |
| M5 | Serviços de sistema e integração | G | **EM ANDAMENTO** (S5 = GO: snapshot real de 9 serviços; clipboard aprovado; DnD app↔app + desktop→app texto via ADR-0022; ações notificações+power; **bloco portais 2 COMPLETO**: FileChooser filtros/withdraw, Settings, captura via image_copy_capture, roteamento ADR-0024 (OQ-12 resolvido) — tudo provado via frontend real, **critério "app Flatpak abre o diálogo" FECHADO com org.kde.kwrite** + aceite do dono; notificações com nome próprio PROVADAS ponta a ponta em bus isolado (UI real + sinais `uu`; `notification-proof.sh` VERDE + aceite manual com `notify-send` no `foot`); quick settings Wi-Fi com `setWifiEnabled` real idempotente + `RequestScan` físico aceito e contrato `wifi.*` corrigido após prova com placa, feedback visual aprovado, connect/disconnect PROVADOS fisicamente; senha digitada + `wifi.forget`/`saved`/`known`; BlueZ com ciclo completo aprovado sem GNOME (descoberta persistente, Agent1 DisplayYesNo, Pair e RemoveDevice físicos; Device1 ausente após Desparear); PPD com três perfis reais e destaque ativo por snapshot aprovados, backlight ausente; OQ-10 resolvida com CLI `pactl`, áudio rico/sete ações, perfis de placa com nomes amigáveis e ✓ único **APROVADOS pelo dono** (`audio-profiles-approval-20261217.txt`); dívidas: GTK4/TextEditor congela e gedit nativo; **dívida de latência de UI medida na Fase 0**: `bluetooth=50.000,1 ms`, `total=50.329,9 ms` na tty3 — notificações e portal Settings governados por esse ciclo; Fase 1 corrigida e validada na tty3: 11,7–13,3 ms/ciclo, zero domínios `null`, portal no boot e notify em 1 ms com aceite visual) | 2026-12-19 |
| M6 | Segurança de sessão: login, lock, idle | M | NÃO INICIADO | |
| M7 | API estável, acessibilidade, documentação | M | NÃO INICIADO | |
| M8 | Exemplos e release candidate | M | NÃO INICIADO | |
| M9 | Pós-1.0: Vue, Svelte, XWayland | P | NÃO INICIADO | |

## Dependências

```
Trilha Rust:  M0 ──► M1 ──► M2 ──► M3 ──► M4 ──► M5 ──► M6 ──► M7 ──► M8 ──► M9
                │                  ▲
                └─ S4a (leitura) ──┘  informa o ADR-0001 antes do S4b

Trilha JS:           M1 ──► core + MockDesktop + hooks em navegador comum ──► M7
                     (depende só do protocolo definido no S2; roda sem compositor)
```

A trilha JS existe para não ficar parada esperando o compositor: com o protocolo do S2 definido, `@shellkit/core`, `@shellkit/react` e o `MockDesktop` evoluem em um navegador comum. Com um único agente, execute em série pela trilha Rust e intercale a trilha JS entre os spikes pesados.

**Trilha JS — SDK-DX v2 (CONCLUÍDA 2026-12-08, ADR-0014 emendado):** catálogo A–I com 117 capacidades imperativas, 23 hooks e paridade no MockDesktop; tipos ts-rs; `status`/`supported`/`has*`; `shellActions(handle)` isola as 72 ações entre providers; 10 componentes opcionais headless-first; examples `minimal` (preset) e `from-scratch` (zero prontos). Typechecks positivos/negativos, 15 testes core + 9 React, builds, paridade, lint e render gates VERDES localmente e no GitHub Actions run [48145279492](https://github.com/danielmeloalencar/shellkit/actions/runs/48145279492) (`conclusion=success`; `docs/evidence/JS/`). [P] do §3 não entrou; nenhum patch Servo. P1 passo 5 concluído; passo 6 é o próximo.

## Pontos de decisão do humano (gates)

| Gate | Quando | O que se decide | Se for NO-GO |
|---|---|---|---|
| G1 | Fim do M0 | ADR-0001 (leitura da restrição 1) com o veredito do S4a; ADR-0002 (licença) | Sem ADR-0001 aprovado o S4b não começa; a leitura conservadora continua valendo |
| G2 | Fim do M2 | Zero-copy comprovado e topologia de `WebView` (ADR-0003) | Parar: avaliar exportação dmabuf via surfman; se nada for zero-copy, o humano decide o rumo | **FECHADO 2026-12-05:** rota A GO, ADR-0003 ACEITO (T2), ADR-0011 ACEITO |
| G3 | Fim do M3 | Janela cliente na cena, conforme o ADR-0001.Janela na cena + gates de produto (SPEC 6.x/6.y) + critérios de mecanismo do S4b.
Orçamento de patch: 600 linhas por projeto (ADR-0012); estouro segue o fluxo da
restrição 2 (decisão humana, nunca rebaixamento silencioso). | Critério de parada da seção 5.1 do spec |
| G4 | Fim do M6 | Isolamento do lock provado (S7) | Bloqueia qualquer lançamento |

## Marcos

### M0 Fundação e decisões baratas

Objetivo: ambiente reproduzível, ferramentas de consulta validadas e as decisões que custam pouco agora e muito depois.

- [x] S0: SHAs em `docs/PINS.md`, codegraph validado em `docs/TOOLS.md`, builds do Servo, `smallvil` e `anvil`, `tools/doctor.sh`, `tools/api-check.sh` e `tools/evidence/no-readback.sh` — **GO** (sessão 2: builds padrão refeitos pós-apt, OK; veredito e evidências em `docs/spikes/S0/REPORT.md`)
- [x] S4a: viabilidade da rota A por leitura de fonte (em paralelo com o S0, sem compilar) — veredito A GO / B NO-GO / C NO-GO em `docs/spikes/S4a/REPORT.md`
- [x] ADR-0001 proposto com as duas leituras da restrição 1 e o resultado do S4a
- [x] ADR-0002 proposto (licença do shellkit, considerando MPL-2.0 do Servo e MIT do Smithay)
- [x] ADR-0004 (local dos patches) e ADR-0005 (estratégia de CI do compositor)
- [x] `docs/STATE.md`, `docs/API-LEDGER.md` e `docs/OPEN-QUESTIONS.md` criados

Saída: tudo compila; S4a com veredito por rota; ADRs propostos; gate G1 aberto para o humano.

### M1 Motor vivo: React no Servo e a ponte

- [x] S1: bundle React renderiza num `WebView`; matriz de suporte CSS e JS medida; integração do loop com o calloop; IME num campo de busca; reinício do `WebView` após `notify_crashed` — **GO** em 2026-12-05 (`docs/spikes/S1/REPORT.md`); reinício = PARCIAL (sem gatilho público limpa para `notify_crashed` em processo único; recriar+reidratar demonstrado)
- [x] S2: ponte `shell://` com token de capacidade; os dois mecanismos de eventos medidos; escolha em ADR-0006 — **GO** em 2026-12-05 (`docs/spikes/S2/REPORT.md`); critério de memória PARCIAL (crescimento do long-poll sem platô em 30 s, fecha no soak do M2); ADR-0006 ACEITO (push primário, long-poll de re-sincronização)
- [x] `shellkit-protocol` gerando os tipos TypeScript — ts-rs 11, `packages/core/src/generated/protocol.ts` versionado (S2)
- [x] `@shellkit/core` com store, cliente RPC e handshake — cliente RPC + handshake + eventos (S2) e **store entregue 2026-12-05** (`packages/core/src/store.ts`, 10 testes; evidência `docs/evidence/M1/core-store.txt`)

Saída: critérios das seções 6.2 e 11 do spec; relatórios S1 e S2 com veredito.

### M2 Apresentação zero-copy

- [x] S3: `RenderingContext` sobre contexto EGL compartilhado; página visível por textura; `RefreshDriver` ligado ao frame clock — **GO parcial** em 2026-12-05 (`docs/spikes/S3/REPORT.md`); animação CSS anda (S1 fechado); jitter p99 = 10.1 ms sem carga / 2.1 ms com carga (release, 60 s)
- [x] Medições: jitter (p50, p95, p99) e frames perdidos em 60 s — feito com pacing artificial de 60 Hz (vsync físico do aninhado não habilitado; repetir no compositor real, M3+)
- [x] Comparação `WebView` por saída vs único — **PARCIAL (proxy, não 2 saídas físicas)**: 1 janela/2 regiões (winit 0.31-beta não suporta 2 event loops/thread, fonte no ADR); dados em `docs/evidence/S3/topology-t*.log`; **T2 aceito por ADR-0003**, com revalidação no M4 como condição de reversão
- [x] `tools/evidence/no-readback.sh` — estático VERDE no M2; **estático + runtime gleam/glow VERDE no harness G3/run14** (controle negativo com duas leituras detectadas e 10 s sem chamadas). Repetir no `shellkitd` quando existir; o runtime não fez parte do gate G2 histórico
- [x] ADR-0003 (topologia) com dados — **ACEITO pelo humano 2026-12-05** (`docs/adr/0003-topologia-webview.md`; T2 único WebView; limitação do proxy e reversão no M4 com DRM multi-saída real registradas)
- [x] Soak 60 min release RSS+fds (M2/SPEC 6.4) — **PARCIAL com ressalva, enquadrado pelo ADR-0011** (`soak-60min-clean.log`, `exit=0`, 3600 s, processo único): fds Δ0, 224430 eventos/0 gaps, RSS estabiliza ~435 MB após 30 min (2,6 MB/h ≤ ~3 MB/h), 0 quedas em 719 amostras; warm-up aceito, teto do harness ~500 MB; **gate de produto em aberto até `shellkitd`** (RELEASE, push primário, carga realista); OQ-6 resolvida

Saída: gate G2 **fechado 2026-12-05** (zero-copy provado, T2 aceito, jitter medido, soak enquadrado). Nota histórica: obter `gleam`/`glow` do EGL era NÃO VERIFICADO no início do M2 — verificado no S3 (Rota A). **Remanescentes fora do gate G2:** revalidar T2 com DRM multi-saída real no M4 (ADR-0003); gate de produto da SPEC 6.4 em RELEASE com push primário e carga realista quando existir `shellkitd` (ADR-0011). O trace runtime de `no-readback.sh`, antes adiado, foi implementado e passou no harness G3/run14; será repetido no `shellkitd`.


### M3 Janelas de clientes na cena

- [x] S4b conforme o ADR-0001 (rota A) — partes a+b+c, quinto patch de época e demo ponta-a-ponta executados; 590/600 linhas; veredito GO em `docs/spikes/S4b/REPORT-G3.md`
- [x] S6: teclado e mouse roteados entre shell e cliente; hit-test pela geometria lógica autoritativa; atalhos por tabela no Rust (emergência fixa); cursor via `notify_cursor_changed`; grab implícito — **GO 2026-12-08** (`docs/spikes/S6/REPORT.md`, run12): erro 0,00 px nos cantos/centro (geometria padrão, visualOnly e opt-in transformado); `surface_placements` único opt-in, carimbado por frame, latência do canal ~19,4 ms; sem matriz CSS hardcoded; sem patch novo no Servo (590/600, ADR-0013)
- [x] P1 esqueleto andante: um cliente xdg real em `WindowSurface`; hooks `useWindows` e `useApps`; UI de emergência embutida e reinício do shell — **CONCLUÍDO 2026-12-09** (`docs/P1/REPORT.md`; 10/10 passos; aceite visual aprovado; três bundles provados com foot real)
- [x] P1/assets: `shellkitd --desktop <dist>` para nested/session, welcome HTML/CSS embutido sem RPC/token quando ausente, IIFE clássico, navegação somente `shell://` e capturas reais dos caminhos sem args + `examples/minimal/dist` e `examples/from-scratch/dist` — **CONCLUÍDO 2026-12-09** (`docs/evidence/P1/welcome.png`, `launcher-*-*.png`)

Saída: gate G3; um cliente real (por exemplo `foot`) aparece e responde a entrada, com `border-radius`, `opacity`, `transform` e `z-index` corretos (na rota A).
[x] SPEC 6.3: latência medida em release/60 Hz com cliente instrumentado (S6/run12):
    input→present p50/p95/p99 = 4.40/12.14/16.56 ms (p95 ≤ 50 ms); commit→present
    3.40/11.12/15.52 ms (p95 ≤ 1 frame de 16,67 ms); 525 amostras, 0 perdas/coalescência,
    fds 66→66. Correção local ao harness (espera o paint antes do present), sem patch Servo
[x] S4b: input sob rotate/scale chega ao cliente com erro ≤ 1 px nos cantos e centro
    (mapeamento pelo ponto local do layout, não retângulo de tela; 0,00 px em run14)
[x] S4b: release de buffer só após o último uso pelo motor; 1.000 commits com 3 buffers
    sem travar, sem corrupção, fds estáveis; nenhum fence necessário (590/600 linhas)
[x] S4b: frame fica efetivamente DEFERIDO até `display_list_epoch >= image_epoch`;
    provado por pixels azul→azul→vermelho em run14, não apenas por logs
[x] S4b: frame callbacks disparados após present, nunca no commit; cliente sem busy-loop;
    taxa de callbacks acompanha a taxa de paint
[x] G3 separa composição de app real via SHM (`foot`) de zero-copy dmabuf
    (`weston-simple-dmabuf-egl`); SHM não foi contado como prova dmabuf
[x] G3/run14 mostra `foot` com resposta e texto, dmabuf, input e época nos quatro
    quadrantes da mesma captura; sondas por região + validação visual humana
    (`g3-all-panels-run14.png`, `visual-validation-run14.txt`)
[x] SPEC 2/no-readback no harness: estático + trace runtime de 10 s nos loaders
    gleam/glow, controle negativo com duas detecções e apresentação com zero
[x] G3 funde pump do Servo em cada dispatch + RefreshDriver no frame clock; GO inclui
    "sem stall de animação/IPC" (animação e 119 RPC ativas no soak)
[x] Input do demo inverte matriz manualmente; registrado que S6 usará hit-test
    do layout/geométrico autoritativo


### M4 Sessão real

- [x] **Backend `session` implementado:** libseat/udev/libinput, DRM/KMS com
  GBM/EGL/GLES, extend horizontal no startup, apresentação no vblank, atalhos,
  launcher `openvt`, checklist e métricas por saída.
- [x] **Correções físicas posteriores ao primeiro teste reprovado:** orientação,
  cursor, input/hit-test, abertura de clientes, GPU/dmabuf, maximize por saída e
  handoff GTK/CSD tiveram diagnóstico e aceites posteriores. O retorno visual ao
  GNOME e a disposição dos monitores também foram aprovados.
- [x] **Contratos de métrica:** ADR-0017 passou em `001355`; `seq=0` invalida
  perdas explicitamente em `002823`; no-readback runtime local passou na trilha
  dos filtros de restore. Nenhum desses resultados fecha o teardown.
- [x] **Teardown DRM/KMS resolvido:** ADR-0018 e patch `f4478cd7` eliminam
  restore alheio no exit, tornam master idempotente e delegam o retorno à
  libseat. Runs `012802`/`012909`: `EINVAL=0`, falhas de restore/drop-master 0,
  `.shellkitd.exit=0`, launcher exit 0 e retorno à VT3. Não repetir.
- [x] **Validação física executada:** duas runs de 60 s com release
  `29410a42…2fa`, `drm.debug=0x10` e dmesg preservado; SuperTuxKart em GPU por
  dmabuf na run principal, move/maximize exercitados e aceite visual do dono.
  Não houve registro de pause/resume manual nem amostras de drag offset.
- [ ] **Bloqueio atual — gate de produto commit→present (OQ-9):** p95
  41,69/41,62 ms na run principal e 45,66/45,58 ms na repetição, contra 33,4 ms
  do ADR-0017 e 16,67 ms do alvo estrito. ADR-0020 suspende o M4 e proíbe
  alterar gates ou repetir a run sem nova decisão humana.
- [ ] **Pendência seq-based (OQ-8):** prova em Intel/AMD físico; virtio entregou
  `seq=0` e `EOPNOTSUPP`. NVIDIA reporta perdas por
  `vblank_timestamp_count`, sem sequência inventada.
- [ ] CI do compositor conforme o ADR-0005.
- Multi-saída: extend horizontal inicial implementado; mirror, hotplug,
  single-output e layout dinâmico fora do escopo desta entrega.

Saída (não atingida): o desktop de teste roda numa sessão real em hardware ou VM.
**M4 PULADO por decisão humana (ADR-0021): GO técnico parcial, NO-GO de produto pelo gate de latência; gates inalterados e nenhuma alegação de GO. OQ-8/OQ-9 ficam pendentes para retomada.**
Evidência: `docs/evidence/M4/final-physical-acceptance-20261214.md`,
`docs/evidence/M4/REPORT.md`, `claude/VERIFICATION.md`; decisões pendentes:
`docs/OPEN-QUESTIONS.md` (OQ-8 e OQ-9).

### M5 Serviços de sistema e integração

- [x] S5 = **GO (2026-12-14)**: snapshots somente leitura de rede, Bluetooth, áudio, energia, brilho, logind, notificações, tray e desktop entries — 7 serviços com dados reais, 2 ausentes com `supported: false`; `docs/spikes/S5/REPORT.md` e `docs/evidence/S5/`. OQ-10 (backend de áudio) fica para a tarefa de ações.
- [ ] Ações em cada serviço, hooks correspondentes e `supported: false` onde o hardware falta
- [ ] Notificações (servidor próprio), tray (StatusNotifierItem e DBusMenu), tema, night light
- [x] Clipboard e arrastar e soltar entre apps, com gate próprio — **clipboard aprovado pelo dono** (2026-12-14); **DnD app↔app + desktop→app (texto) APROVADO FISICAMENTE pelo dono** (2026-12-15, ADR-0022; `dnd_grab.rs` 3 testes; KWrite↔Kate + botão "arrastar"→KWrite; app→desktop = OQ-11)
- [x] Backend de portais (FileChooser com filtros/withdraw, Settings e captura
    não-interativa), roteamento ADR-0024 e provas via frontend real; app Flatpak
    `org.kde.kwrite` abriu o arquivo escolhido (T1–T5, 2026-12-15)
- [ ] Cada serviço da tabela do spec exposto por hook do catálogo (SPEC 7.3), com ação de
    escrita testada em hardware/VM (connect Wi-Fi real, pair real, set brilho real)
- [x] Áudio OQ-10 resolvida com CLI `pactl`; leitura rica, sete ações, watcher,
    Quick Settings e perfis de placa com nomes amigáveis; **aceite manual aprovado**
    (`docs/evidence/M5/audio-profiles-approval-20261217.txt`)


- [x] **Dívida de latência de UI — medida e corrigida na Fase 1 (2026-12-19).**
  Fase 0 (`docs/evidence/M5/phase0-timing-20261218.md`): `collect()` sequencial
  publicava o primeiro dado real só depois de 50 s na tty3; `bluetooth`
  consumia 50.000,1 ms (2 × `service_start_timeout=25000ms`) e o total
  50.329,9 ms — atraso governava notificações e portal Settings, não apenas o
  boot. Fase 1: guarda de nome, timeout 2 s, paralelismo, `state.set` por
  domínio, notify em tempo real e tema no boot; `total` local caiu para 24,4 ms
  (`docs/evidence/M5/fase1-gates-20261219.md`). **Revalidado na tty3
  (`tty-20261219-024204.log`): 20 ciclos de 11,7–13,3 ms e zero domínios
  `null` — latência de UI fechada. Aceite de notificação fechado em
  `tty-20261219-024906.log` com GNOME deslogado: `owned=true`,
  `notifications latency ms=1` e confirmação visual do dono.**

Saída: quick settings, notificações e tray funcionando em sessão real, e um app Flatpak abre o diálogo de arquivo.

### M6 Segurança de sessão: login, lock, idle

- [ ] S7: com a sessão travada nenhum evento chega a clientes e nenhum buffer de cliente é composto nem capturável
- [ ] Modo `greeter` sob greetd e autenticação PAM (ADR-0008)
- [ ] Idle com inibidores (`useIdle`)
- [ ] Teste de que a senha nunca aparece em log

Saída: gate G4 com testes automatizados de isolamento.

### M7 API estável, acessibilidade, documentação

- [ ] Congelar `shellkit-protocol` v1, `@shellkit/core` e `@shellkit/react`
- [ ] `MockDesktop` completo e documentação para devs (guia de início de 15 minutos)
- [ ] S8: acessibilidade; escopo decidido em ADR-0007
- [ ] Catálogo SPEC 7.3 completo no MockDesktop; lint de imports prova que o gnome-like
    não usa nada fora de @shellkit/react


Saída: um dev novo cria o `minimal` seguindo só a documentação.

### M8 Exemplos e release candidate

- [ ] `examples/minimal`, `examples/gnome-like`, `examples/xfce-like`
- [ ] `gnome-like` entrega a lista completa de funcionalidades da seção 1 do spec
- [ ] Número de linhas registrado como métrica (não é gate)
- [ ] Revisão de legibilidade contra a seção 7.1 do spec
- [ ] Lista inteira da seção 1 do spec exercitada via catálogo público; soak SPEC 6.y repetido


Saída: lista de funcionalidades inteira funcionando em sessão real.

### M9 Pós-1.0 (sem prioridade)

- [ ] Adaptadores Vue e Svelte sobre o `@shellkit/core`
- [ ] XWayland
- [ ] Itens da seção 1.1 do spec que o humano decidir promover

## Registro de decisões (ADRs)

| ADR | Tema | Quem decide | Quando | Informado por | Status |
|---|---|---|---|---|---|
| 0001 | Leitura da restrição 1 (cena web contra camadas com descritor de efeitos) | Humano | G1, antes do S4b | S4a | **ACEITO** (2026-12-05) |
| 0002 | Licença do shellkit | Humano | G1, antes do primeiro código do `shellkitd` | Licenças do Servo (MPL-2.0) e do Smithay (MIT) | **ACEITO** (2026-12-05) |
| 0003 | Topologia de `WebView` | Agente propõe, humano aprova | G2 | S3 | **ACEITO (2026-12-05)** (T2 único WebView; reversão no M4 com DRM multi-saída real; `docs/adr/0003-topologia-webview.md`) |
| 0004 | Local e fluxo dos patches | Agente propõe, humano aprova | Fim do M0 | Seção 3.1 do spec + S0 | **ACEITO** (2026-12-05) |
| 0005 | Estratégia de CI do compositor | Agente propõe, humano aprova | Fim do M0 | S0 | **ACEITO** (2026-12-05) |
| 0006 | Transporte de eventos da ponte | Agente | Fim do M1 | S2 | **ACEITO** (2026-12-05, push primário + long-poll de re-sincronização; `docs/adr/0006-transporte-de-eventos.md`) |
| 0007 | Escopo de acessibilidade | Humano | M7 | S8 | PENDENTE |
| 0008 | Login via greetd | Agente propõe, humano aprova | M6 | S5 e S7 | PENDENTE |
| 0009 | Gates de produto (latência 6.3, memória 6.4, catálogo 7.4, invariantes 5.3) | Humano | Fim do M0 | Spec 5.3/6.x/6.y/7.3 | **ACEITO** (2026-12-05) |
| 0010 | Patches locais, sem submissão upstream (proibido issue/PR em servo/servo e smithay) | Humano | Imediato (decisão 2026-12-05) | Decisão humana; issue #50537 retirada | **ACEITO** (2026-12-05) |
| 0011 | Gate de memória: warm-up, teto empírico e re-medição de produto (emenda SPEC 6.4) | Humano | Imediato (decisão 2026-12-05) | S3 (soak limpo) + OQ-6 | **ACEITO** (2026-12-05) (`docs/adr/0011-gate-memoria-warmup.md`) |
| 0012 | Orçamento orientativo de patch: 600 linhas de Rust por patch set, por projeto (emenda SPEC 2/2.2, AGENTS, ADR-0001) | Humano | Decisão 2026-12-06 | S4b: gancho `canvas-reuse` em 395/400; demo G3 e invariantes 5.3 pendentes | **ACEITO** (2026-12-06) (`docs/adr/0012-orcamento-600.md`) |
| 0013 | S6/P1 sem novos patches no Servo; se API faltar, PARAR e pedir novo ADR de orçamento | Agente | Decisão 2026-12-07 | G3 fechado com série em 590/600 | **ACEITO** (2026-12-07) (`docs/adr/0013-s6-sem-novo-patch-servo.md`) |
| 0014 | Camadas de DX: capacidades primeiro (catálogo §3 do SDK-DX v2), componentes prontos opcionais headless-first; gate from-scratch | Humano | Solicitação da camada DX; emenda v2 2026-12-08 | SPEC 7.1–7.4 + briefing trilha JS | **ACEITO + EMENDADO v2** (2026-12-08) (`docs/adr/0014-camadas-dx.md`, `docs/SDK-DX.md`) |
| 0015 | Orçamento aberto para o spike decisivo de move/resize; custo não é critério, fluidez é | Humano | Decisão 2026-12-10 | Servo 590/36, domicile @ ec60250; sem Chromium | **ACEITO** (2026-12-10) (`docs/adr/0015-orcamento-fluidez.md`) |
| 0016 | Manter geometria autoritativa no Rust após A vencer B por evidência | Agente (decisão humana por evidência no ADR-0015) | Fim do spike 2026-12-10 | A p95=5,35/5,72 ms; B p95=17,45 ms | **ACEITO** (2026-12-10) (`docs/adr/0016-geometria-rust-autoritativa-move.md`) |
| 0017 | Gate commit→present em 2 intervalos; 1 intervalo segue referência de excelência | Humano | Diagnóstico de latência M4 | run `213914` e análise de fase/cadeia | **ACEITO** (2026-12-11) (`docs/adr/0017-gate-commit-present-2-intervalos.md`) |
| 0018 | Teardown sem restaurar KMS alheio; master uma vez e VT por libseat | Humano | Falhas de restore/master/openvt no M4 | run `154509` e decisão de não repetir sonda | **ACEITO** (2026-12-13) (`docs/adr/0018-teardown-kms-sem-restore-alheio.md`) |
| 0019 | Perdas por sequência real ou timestamps com fonte explícita | Humano | `seq=0` na NVIDIA | 7.085 eventos na run `002823`; alternativa por timestamps + prova Mesa | **ACEITO** (2026-12-13) (`docs/adr/0019-metricas-perdas-sem-sequencia-nvidia.md`) |
| 0020 | Suspensão do M4 sem alterar gates | Humano | Reprovação de commit→present nas runs finais | p95 41,6–45,7 ms contra gate 33,4 ms | **ACEITO** (2026-12-14) (`docs/adr/0020-suspensao-do-m4-sem-mudar-gates.md`) |
| 0021 | Pulo do M4 e início do M5; gates inalterados | Humano | Retomada do ADR-0020 (2026-12-14) | Decisão de seguir para a próxima fase sem reescrever o gate | **ACEITO** (2026-12-14) (`docs/adr/0021-pulo-do-m4-e-inicio-do-m5.md`) |

## Registro de riscos

| Risco | Efeito | Gatilho de alerta | Mitigação |
|---|---|---|---|
| Ausência de marcador de reflow interno no spike de move | “Sem reflow” pode ser superafirmado | Relatório afirmar ausência de reflow sem evidência | Medir só escritas de geometria CSS; manter custo interno do Servo como NÃO VERIFICADO (`docs/MOVE/REPORT.md`) |
| Embedder sem API para texturas externas no Servo (S4) | Restrição 1 inviável sem mudar `script` ou `layout` | S4a com NO-GO nas rotas A, B e C | S4a antecipado; ADR-0001; critério de parada; nunca rebaixar para hole-punch |
| Compartilhar contexto GL entre Smithay e WebRender (S3) | Zero-copy inviável | Falha ao construir `gleam` e `glow` a partir do EGL, ou artefatos de sincronização | Spike dedicado; plano B por exportação dmabuf do surfman; parar e pedir decisão |
| Cobertura de CSS e JS do Servo (S1) | Parte do design do shell não renderiza | Matriz com FALHA em grid, flex, transform ou animações | **Gatilho disparado no S1** (animações FALHA sem frame clock; backdrop-filter e FontFaceSet ausentes): lista de restrições de design publicada em `docs/spikes/S1/REPORT.md`; patch local só se necessário, upstreamável em forma sem submissão (ADR-0010); frame clock chega no S3/M2 |
| Crescimento de RSS do long-poll de eventos (S2) | Gate de memória de produto (6.4) reprova; shell incha em uso prolongado | Soak 60 min do M2 com crescimento monotônico no release, ou platô alto já no debug | Medido no S2: +18,9 MB/30 s correlaciona com nº de fetches (não com eventos); hipótese GC tardio do Servo; **soak limpo (S3, `soak-60min-clean.log`): 3600 s exit 0, fds Δ0, 224430 eventos/0 gaps, RSS estabiliza ~435 MB após ~30 min (2,618 MB/h), 0 quedas em 719 amostras — PARCIAL como curva, mas **não reprova**: OQ-6 resolvida e ADR-0011 aceitou warm-up + teto ~500 MB; gate de produto §6.4 re-medido em RELEASE com push primário e carga realista quando existir `shellkitd`; se falhar, patch local (ADR-0010) ou decisão humana**; se leak, patch local (ADR-0010); ADR-0006 já reduz exposição (push primário) |
| Servo evolui rápido (branch main) | API do embedding quebra entre SHAs | `api-check --verify-ledger` falha após atualizar o pin | SHAs pinados; atualização só por tarefa dedicada com revisão do ledger |
| Acessibilidade imatura | Produto não atende "desktop completo" | S8 sem leitor de tela lendo o painel | ADR-0007 com o escopo e a limitação documentada |
| Agente sem teto de tentativas | Gasto sem progresso | Spike passa do orçamento da R10 | Relatório PARCIAL obrigatório; humano decide ampliar |
| Estimativas não medidas | Planejamento enganoso | Qualquer prazo sem evidência | Roadmap sem datas; medições entram nos relatórios |

## Regras de manutenção deste arquivo

1. Só o agente que concluiu a evidência marca checkbox; mudou o resultado, desmarque e explique em `docs/STATE.md`.
2. Marco novo ou critério alterado exige ADR (R5), exceto correção de texto.
3. Descobertas que mudam a ordem (por exemplo, um NO-GO) são registradas aqui e no relatório do spike no mesmo commit.
4. Itens fora de escopo ficam na seção 1.1 do spec; promover um deles a marco exige decisão do humano.
