# M4 — evidência da entrega para teste TTY

## Resultado final e suspensão — 2026-12-14 (ADR-0020)

**M4 SUSPENSO POR DECISÃO HUMANA; NÃO GO DE PRODUTO.**
As runs `012802`/`012909` executaram o release final com `drm.debug=0x10` e
dmesg preservado. Teardown limpo: `EINVAL=0`, sem falhas de restore/drop-master,
exit 0 e retorno por libseat. Run principal com SuperTuxKart em GPU por dmabuf,
move/maximize e aceite visual do dono ("concluído. Tudo ocorreu perfeitamente").
Input→present p95 ≤ 50 ms e jitter p95 ~0,037 ms passaram. **Commit→present p95
reprovou**: 41,69/41,62 ms e 45,66/45,58 ms contra 33,4 ms do ADR-0017 e
16,67 ms do alvo. O humano decidiu parar sem mudar gates, sem nova run NVIDIA e
sem iniciar M5. OQ-8 (seq-based Intel/AMD) e OQ-9 (latência) ficam pendentes.
Relatório bruto: `docs/evidence/M4/final-physical-acceptance-20261214.md`.

## Coleta decisiva preparada — 2026-12-13 (`c0f8bfe`)

**TTY NÃO EXECUTADA; M4 NÃO GO.** O launcher agora rebuilda os três bundles JS,
registra hashes, confirma `drm.debug=0x10`, preserva dmesg antes/depois e
restaura debug=0 no trap. Build e smoke nested passaram (167 submits/3,007 s);
o binário permanece `10ac2388…7422a`, sem mudança Rust/KMS nem novo probe. O
comando físico único e os artefatos exigidos estão em
`docs/evidence/M4/drm-debug-harness-20261213.md`. Aguardar o dmesg do dono antes
de escolher qualquer correção de teardown ou mudança de scheduling/VT.

## Estado anterior — 2026-12-13 (run `194900`; handoff externo pronto)

**M4 NÃO GO.** O binário `048683f8…23cb`, já com os filtros de imutáveis e
`DPMS`, executou 5 s na run `194900`. O request de restore tinha 20 objetos/320
propriedades, zero imutáveis, zero `DPMS` e zero IDs desconhecidos, mas continuou
retornando `EINVAL`. `DRM_IOCTL_DROP_MASTER` também retornou `EINVAL` cerca de
32,7 ms depois e o openvt terminou com código 8. As causas exatas dos três erros
não foram fechadas nem devem ser presumidas como uma única cadeia causal.

O dono relatou console visualmente restaurado, GNOME responsivo e ausência das
antigas colunas duplicadas. Esse aceite visual é real, mas não altera o resultado
dos ioctls: outro compositor pode refazer o modeset depois da saída. O trace curto
da thread principal não é gate de latência; preserva perdas indisponíveis quando
`drm_sequence_valid=false` e não contém amostras de input/commit/drag.

Os planes 61/80 restauram `FB_ID=160` com CRTCs 72/91. A cadeia candidata é ID
ausente/stale → `fb=NULL` → plane ativo sem FB → `EINVAL`, mas não está provada.
A leitura do core v6.12.121 também corrige uma afirmação anterior: framebuffer de
outro processo não falha o lookup simplesmente por ser “foreign”; FB não está na
categoria sujeita a lease no IDR consultado. Filtrar `FB_ID` ou tudo sem o bit
`ATOMIC` não é correção aceita, e a escada de restore continua rejeitada/revertida.

O pacote `claude/` contém o prompt, as fontes pinadas, os excerpts e hashes da run,
o decoder reproduzível e os launchers. A próxima ação é obter uma correção
cirúrgica ou uma única instrumentação decisiva; **não pedir outra TTY antes disso**.
Depois da correção, o GO ainda exige teste manual aprovado e medição final de
60 s válida. Ver `claude/README.md`, `claude/VERIFICATION.md` e `docs/STATE.md`.

## Atualização da revisão externa — 2026-12-13

A revisão do pacote `claude/` corrigiu a cadeia acima: um ID de blob/objeto que
não resolve é rejeitado por `drm_property_change_valid_get` antes do
`drm_atomic_plane_check`, com `EINVAL` silencioso. Além de `FB_ID=160`, os blobs
`MODE_ID=164/165` e `GAMMA_LUT=174/175` precisam ser medidos. Foi preparada a
sonda 0003 (DEBUG-only) e um log por etapa do teardown. As duas tentativas de run
curta (`051519`, `055100`) não mediram a sonda: a primeira usou o binário antigo e
a segunda usou o guard `tracing::enabled!`, incompatível com o logger efetivo. O
guard foi corrigido para `tracing::log::log_enabled!`; detalhes e verificações:
`docs/evidence/M4/claude-review-20261213.md` e
`docs/evidence/M4/tty-20261213-055100-invalid-guard.md`.

## Run `062814` — 2026-12-13

A run validou a sonda: 25 linhas `restore-probe`, 300 frames por saída e os três
erros finais persistem. Os candidatos `FB_ID`, `MODE_ID` e `GAMMA_LUT` resolveram;
apenas `NV_HDCP_TOPOLOGY=158/166` retornou `ENOENT`, mas provavelmente está fora do
request filtrado. O fd era master antes/após o restore e não era master no
`DROP_MASTER`; o exit 8 vem do `openvt` quando `change_vt` falha. A causa do
`EINVAL` do restore ainda exige o trace do `AtomicModeReq`. Detalhes:
`docs/evidence/M4/tty-20261213-062814-analysis.md`.

## Run `064446` — 2026-12-13

O trace atômico capturou o request filtrado atual: 20 objetos/320 props, estrutura
idêntica à run `194900` exceto os IDs de `MODE_ID`/`GAMMA_LUT`. Todos os blobs/FBs
dentro do request resolvem; `NV_HDCP_TOPOLOGY` está fora dele. O kernel v6.12.121 não
rejeita propriedade pela ausência do bit `ATOMIC` no caminho do ioctl, então esse
conjunto não deve ser filtrado sem evidência. Próxima medição: `drm.debug=0x10`.
Detalhes: `docs/evidence/M4/tty-20261213-064446-analysis.md`.

A run `065207` reproduz o request e os três erros, mas não preservou mensagens do
kernel. Detalhes: `docs/evidence/M4/tty-20261213-065207-analysis.md`.

## Histórico da investigação de filtros — 2026-12-12 (antes da run `194900`)

**IMUTÁVEIS E `DPMS` SÃO CAUSAS COMPROVADAS DE `EINVAL`; O SEGUNDO PATCH AINDA
NÃO RODOU EM TTY. M4 NÃO GO.** A run física `175249`, com o binário
`8ad7320b…177c` do patch `cfa1bed0`, reduziu a restauração de 393 para **324**
propriedades e não contém nenhuma imutável. Assim, o primeiro filtro funcionou,
mas a hipótese de que imutáveis eram a única causa foi reprovada: o atomic commit
continuou retornando `EINVAL`, seguido de `DRM_IOCTL_DROP_MASTER = EINVAL` e
openvt exit 8. O estado visual do console e as colunas nessa run não foram
relatados.

A decodificação dos mesmos log/strace encontra 20 objetos — 12 planes, quatro
CRTCs e quatro conectores, nenhum framebuffer — e quatro pares `DPMS=0`, um por
conector. Linux v6.12 rejeita explicitamente `DPMS` na atomic UAPI em
`drm_atomic_connector_set_property` (`drm_atomic_uapi.c:688-695`), mesmo com valor
inalterado. Existem 176 ocorrências sem `DRM_MODE_PROP_ATOMIC`, mas esse bit não
virou filtro geral: o driver aceita outras propriedades, como `rotation`, durante
page flips. Somente a proibição com evidência no kernel foi aplicada.

O commit Smithay `1271a70068510f7e8bc8097649a287745e0592bb`, exportado como
`patches/smithay/0002-drm-skip-legacy-dpms-when-restoring-state.patch`, mantém o
filtro de imutáveis e exclui também `DPMS` por `Info::name()`. A transformação
offline do request `175249` remove exatamente quatro pares e preserva os demais
objetos, propriedades e valores: **324 → 320 propriedades**. Snapshot,
`ALLOW_MODESET`, apresentação, scheduling e ordem de teardown permanecem iguais;
o shutdown normal não chama `DrmDevice::pause` e `PauseSession` continua pausando.

Red/green cobre as três condições de restauração; os 83 testes Smithay e 36
`shellkitd` passam. Builds normal/dev-screenshot, Clippy escopado, fmt, ledger
ledger 325 ok/0 falhas e no-readback estático+runtime (controle 2, normal 0, 506
submits) também passam. A série `0001`+`0002` tem 73 inserções/9 deleções e reaplicação em
clone limpo produz diff idêntico. Diagnóstico, comandos, hashes e saídas:
`drm-dpms-restore-fix-20261212.md`.

O novo binário físico tem SHA-256
`048683f883379ddca07c85a7ea7b1824b5541d91893be232bb7a146ba83123cb`.
**Nenhuma TTY foi executada com ele.** A prova offline não garante aceite do
request inteiro pelo kernel/driver. `DROP_MASTER EINVAL` é investigação separada;
a run `150434` já mostrou que exit 0 não prova teardown limpo. O gatilho variável
do exit 8 e as colunas duplicadas continuam sem correção comprovada.

Após reboot, o dono deve executar **uma** vez:

```bash
SHELLKIT_SECONDS=5 RUST_LOG=smithay::backend::drm=trace SHELLKIT_TRACE_IOCTL=1 ./tools/test-tty-quick.sh
```

Preservar `.log`, `.metrics.json` e `.ioctl.strace`. Conferir separadamente:
(1) request de 320 propriedades sem `DPMS`; (2) restore atomic sem `EINVAL`;
(3) `DROP_MASTER` sem `EINVAL`; (4) retorno ao console sem colunas duplicadas,
relatado pelo dono. É diagnóstico, não gate de latência nem aceite visual
automático. Só depois testar execuções consecutivas ou capturar o `SET_MASTER`
inicial se o drop ainda falhar. Não reintroduzir `pause()` no shutdown, suprimir
erros nem alterar scheduling.

## Histórico anterior

Atualizado em 2026-12-11. Este relatório registra a preparação, as correções
pós-reprovação e as verificações automatizadas. **Não é um relatório de GO do
M4: as duas execuções de 60 s obtiveram aceite visual do percurso, exceto pela
falha de abertura de Electron, Chrome e SuperTuxKart. Os gates quantitativos
reprovaram e o encerramento continua com exit 8.**

## Veredito

**ACEITE VISUAL DAS DUAS EXECUÇÕES DE 60 S; ELECTRON/CHROME/SUPERTUXKART NÃO
ABREM; GATES QUANTITATIVOS E ENCERRAMENTO ABERTOS; M4 NÃO ESTÁ GO.**

O backend `shellkitd session`, o launcher, os atalhos, o roteiro e o coletor
foram implementados e compilados. Page flips físicos reais foram observados nas
duas saídas. O teste manual de 2026-12-10 encontrou:

1. imagem DRM girada/invertida em relação à orientação física do monitor;
2. ausência de cursor nativo e, depois, apenas uma seta desenhada na cena;
3. **GNOME extremamente lento/travado ao retornar da VT, exigindo reinício**;
4. ordem dos monitores invertida no GDM após a sessão.

Em 2026-12-11 foram implementadas correções de orientação/cursor e uma
mitigação do ciclo de VT que pode estar relacionada ao travamento e à ordem dos
monitores. O dono executou essa primeira candidata às 02:23 e reprovou a
orientação vertical e o clique no menu Apps. Depois executou a segunda correção
às 03:43 e aprovou orientação, mouse, teclado, clique, cursor, áudio e retorno
responsivo ao GNOME. A ordem dos monitores não foi confirmada explicitamente.

Essa execução de 60,014 s produziu JSON válido e page flips nas duas saídas, mas
reprovou arraste e `commit→present`. Ela também terminou com launcher exit 8 e
`Failed to drop drm master state ... os error 22`. Uma terceira candidata, que
espera a display list do arraste antes do submit, passou nas regressões Nested e
foi aprovada visualmente pelo dono nos retestes das 12:34. Depois, duas
medições de 60 s receberam aceite visual, mas reprovaram commit→present e
expuseram a falha de abertura de Electron/Chrome/SuperTuxKart. OQ-7 permanece
aberta somente para exit 8; ordem dos monitores e retorno ao GNOME foram
aprovados.

## Sequência DRM zero: contrato validado fisicamente na run `002823` — 2026-12-12

O dono executou `./tools/test-tty-quick.sh` no commit `8c3110f`, com o binário
`c5692890…c968`, abriu o SuperTuxKart, moveu e maximizou a janela e jogou durante
os 60,013 s. Os 7.085 page flips continuaram com `seq=0` e nenhum teve sequência
não zero. O contrato passou nas duas saídas: `frames_lost: null`,
`drm_sequence_valid: false`, `jitter_source: "vblank_timestamps"` e resumo
`lost=unavailable`. Perdas seguem **indisponíveis**, não zero.

Também não houve regressão de latência nesta carga: commit→present p95 foi
25,628 ms em DP-3 (2.916 amostras) e 26,035 ms em HDMI-A-1 (2.901), ambos dentro
do ADR-0017; input→present p95 foi 27,217/28,367 ms, dentro de 50 ms. Jitter por
timestamps teve p95 0,043/0,047 ms. Esta é uma nova medição, não uma otimização
atribuída à alteração do coletor. Comando e saída bruta:
`drm-sequence-physical-validation-20261212.txt`; artefatos originais: log e JSON
`tty-20261212-002823`.

O encerramento continua reprovado com `Failed to drop drm master state ... os
error 22` e launcher exit 8. **M4 NÃO GO; próxima tarefa: encerramento, depois
no-readback runtime.**

## Sequência DRM zero: perdas agora ficam explicitamente indisponíveis — 2026-12-12

A cadeia foi conferida nas fontes: `record_vblank` encaminha `metadata.sequence`;
o Smithay faz `EventMetadata { sequence: event.frame, ... }`
(`device/mod.rs:531-554`); e o `drm 0.14.1` do lock copia
`drm_event_vblank.sequence` para `PageFlipEvent.frame`
(`control/mod.rs:1127-1177`). Nenhuma dessas camadas zera o valor: na run
`001355`, o zero veio no evento do kernel/driver NVIDIA. Não foi criada sequência
sintética.

`OutputMetrics` agora distingue sequência desconhecida, válida e inválida. Qualquer
`seq=0` invalida a série de perdas da saída. O JSON passa a trazer
`drm_sequence_valid`, `jitter_source` e `frames_lost: null` quando o driver não
fornece sequência; com sequência válida, perdas e jitter mantêm o cálculo anterior.
Sem sequência, o jitter usa somente timestamps/intervalo KMS e é identificado como
`vblank_timestamps`. O resumo mostra `lost=unavailable`.

Dois testes novos cobrem zero desde o primeiro flip e zero após sequência válida,
incluindo invalidação de perdas já contadas. Build, 34 testes, Clippy, fmt,
ledger 310 ok/0 falhas, no-readback estático e diff-check verdes. Binário
`c569289022a27e551bec5be70cfa7be53dbf8107bae1ff8da044f8bacfc7c968`.
Fontes, comandos e evidência: `drm-sequence-analysis-20261212.txt`,
`drm-sequence-*-20261212.log`, ledger e manual/checklist do M4.

**Reteste físico NÃO EXECUTADO pelo agente.** O driver continuará podendo emitir
`seq=0`; o que se exige no próximo teste é a invalidação explícita, não um número
inventado. M4 continua NÃO GO por encerramento e no-readback runtime.

## Commit→present: run `001355` passa; agendamento não é o gargalo — 2026-12-12

O dono repetiu `./tools/test-tty-quick.sh` com o binário de diagnóstico
`fb578fbf…52b0`. A run `tty-20261212-001355`, de 60,010 s, **passa o ADR-0017
nas duas saídas**: DP-3 p95 30,286 ms (2.045 amostras) e HDMI-A-1 p95
33,106 ms (2.039 amostras), contra 33,4 ms. Input→present também passa:
28,526/32,266 ms. A margem da HDMI-A-1 é somente 0,294 ms; não houve mudança
de scheduling ou otimização desde a run `231814`, portanto não se reivindica
uma melhoria implementada nem reprodutibilidade permanente.

A decomposição por evento mostra:

| saída | parcela | p50 | p95 | p99 |
|---|---|---:|---:|---:|
| DP-3 | commit→submit | 12,006 ms | 19,179 ms | 20,401 ms |
| DP-3 | submit→flip | 8,889 ms | 14,514 ms | 15,936 ms |
| HDMI-A-1 | commit→submit | 12,836 ms | 20,521 ms | 22,237 ms |
| HDMI-A-1 | submit→flip | 8,336 ms | 14,387 ms | 16,440 ms |

Houve 689/695 presents pulados com commit associado, mas suas idades p95 foram
11,412/11,623 ms e os máximos 15,683/16,516 ms. Eles não explicam os picos de
commit→present. A parcela dominante é o trabalho commit→submit, coerente com a
análise física do ADR-0017; não há evidência para alterar o agendamento por CRTC.
Comando e saída bruta: `commit-present-analysis-20261212.txt`.

Persistem `seq=0`, launcher exit 8/drop-master e no-readback runtime pendente.
Frames perdidos continuam **não confiáveis**, apesar de `frames_lost: 0`.
**M4 continua NÃO GO; próxima tarefa: `seq=0`.**

## Commit→present: decomposição commit→submit / submit→flip — 2026-12-11

A run `231814`, já aceita para o handoff GTK/CSD, continua reprovando o ADR-0017:
commit→present p95 33,798/36,026 ms contra 33,4 ms. Antes de mudar o
agendador, os campos `commit_to_flip_ms` dessa run foram reclassificados pelo
código que os produz: eles medem `actual_vblank_ns - submitted_ns`, portanto
são **submit→flip**. A distribuição bruta é:

| saída | n | p50 | p95 | p99 | > 16,67 ms |
|---|---:|---:|---:|---:|---:|
| DP-3 | 3551 | 11,391 ms | 14,740 ms | 15,395 ms | 10 |
| HDMI-A-1 | 3468 | 9,551 ms | 14,601 ms | 16,285 ms | 13 |

Logo, vblank perdido no submit não explica sozinho o p95 de commit→present.
Foi adicionada somente instrumentação em `session.rs`: o log `page-flip` agora
usa o nome correto `submit_to_flip_ms`; um log `commit-present` registra
`commit_to_submit_ms`, `submit_to_flip_ms` e `commit_to_present_ms` no mesmo
evento; e presents pulados por CRTC pendente informam `commit_age_ms` sob
`SHELLKIT_DEBUG_DRM`. Não houve alteração de scheduling, paint, timestamps ou
das amostras JSON.

Gates locais: build normal, 32 testes `shellkitd`, Clippy `-D warnings`,
fmt-gate, ledger 308 ok/0 falhas, no-readback estático e `git diff --check`
verdes. Binário de diagnóstico SHA-256
`fb578fbf955a181a5337777915ba0d03b84169d11109cfaea757d749c1fb52b0`.
Comandos e saída bruta: `commit-present-diagnostics-*-20261211.log` e
`commit-present-diagnostics-baseline-20261211.txt`.

**Reteste TTY NÃO EXECUTADO pelo agente; nenhuma melhoria de latência é
reivindicada. M4 continua NÃO GO.** O dono deve repetir
`./tools/test-tty-quick.sh`; a próxima decisão usa as duas parcelas separadas.

## Reteste TTY e correção da origem do FBO — 2026-12-11

O reteste do dono usou o binário SHA-256
`4a7f1eb95645f5d369525f86334dc6c483b18abd65eba69e08e56715385c99f9`.
`tty-20261211-022339.log` e `.metrics.json` comprovam 559 frames submetidos e
page flips/vblanks nas duas saídas. Portanto, animação e apresentação estavam
ativas. Os sintomas relatados foram texto de cabeça para baixo, barra na base,
menu Apps à esquerda e clique sem resposta.

A inspeção encontrou o desencontro no contrato de coordenadas:

- `EglRenderingContext::read_to_image` (`crates/shellkit-web/src/render.rs:264`)
  já documenta e desfaz a inversão vertical do FBO GL para screenshots;
- `GlesTexture::from_raw` fixa `y_inverted: false`
  (`referecias/smithay/src/backend/renderer/gles/texture.rs:23-40`);
- Nested e DRM chamavam `render_texture_from_to` com `Transform::Normal`,
  apresentando esse FBO sem corrigir sua origem;
- `dispatch_pointer` entrega `(x,y)` top-left diretamente ao Servo
  (`crates/shellkitd/src/main.rs:970-992`). Inverter o input duplicaria a
  correção e quebraria o contrato depois que a imagem ficasse upright.

A correção introduz `SERVO_TEXTURE_TRANSFORM = Transform::Flipped180`, usado
nos dois caminhos de apresentação. Ela inverte somente a amostragem Y da
textura do Servo. A transformação configurada da saída permanece `Normal` por
padrão, o cursor XCursor continua sem esse flip e as coordenadas de input não
foram alteradas.

O teste `presentation_tests::textura_servo_inverte_somente_y_na_amostragem`
verifica o mesmo objeto `Transform` consumido pelos dois call sites. Antes da
correção executou 1 teste e falhou com `left: Normal`, `right: Flipped180`
(`servo-texture-transform-red.log`); depois passou
(`servo-texture-transform-green.log`). Uma invocação anterior com filtro
incompleto executou 0 testes e foi descartada como evidência.

Gates desta candidata: 35 testes Rust (10 `shellkit-web` + 25 `shellkitd`),
Clippy, fmt e build `dev-screenshot` verdes. Smoke nested terminou com 149
submits em 3,0033 s e JSON válido (`tty-20261211-032442.log` e `.metrics.json`).
Binário candidato SHA-256
`0e74419423ec71fe65daee06074a71cf0858077d0fe23fc35f211031a17cf474`.
Evidências `servo-texture-fix-*-20261211.log`.

O Domicile foi comparado sem assumir equivalência indevida. Seu caminho
`DrmCanvas::PresentCanvas` copia um `SkPixmap` top-left para dumb buffers e
faz page flip (`drm_canvas.cc:79-114`); não importa um FBO raw do Servo como o
Shellkit. O reaproveitamento é a separação entre coordenadas top-left de
página/input e rotação física da saída, não um trecho de apresentação GL que
possa ser copiado.

Esta segunda correção foi validada depois pelo dono em TTY: orientação, clique,
demais inputs, cursor e áudio foram aprovados. O áudio não foi atribuído ao
Shellkit sem reprodução isolada e o retorno confirmado foi registrado como OK.
**M4 continuou NÃO GO pelos gates quantitativos. O reteste físico posterior da
candidata de arraste está registrado abaixo.**

## Aceite físico, reprovação do arraste e candidata de primeiro frame — 2026-12-11

### Execução física que permanece reprovada

O dono executou `tty-20261211-034323.log` com o binário SHA-256
`0e74419423ec71fe65daee06074a71cf0858077d0fe23fc35f211031a17cf474` e aprovou
orientação, mouse, teclado, clique, cursor e áudio. O GNOME voltou responsivo,
sem o travamento anterior. A ordem dos monitores não foi explicitamente
confirmada e não deve ser inferida desse aceite.

`tty-20261211-034323.metrics.json` cobre 60,01422323 s, 2.352 submits e 2.350
presents por saída. Os resultados quantitativos são:

| Métrica | `output_id=0` | `output_id=1` | Gate |
|---|---:|---:|---|
| input→present p95 | 34,694690 ms | 35,132681 ms | ≤ 50 ms: **passa** |
| commit→present p95 | 32,667745 ms | 34,114369 ms | ≤ 16,67 ms: **reprova** |
| drag offset p50/p95/p99 | sem amostras | 38,168 / 146,777 / 164,990 px (n=346) | p95 ≤ 0,75 px: **reprova** |

`drag-delay-red-20261211.log` contém a asserção bruta que reprova o offset.
Esse valor compara o modelo Rust com o anchor do grab; ele confirma atraso do
modelo, mas não isola sozinho o atraso da textura exibida. O teste usou GNOME
Tour maximizado, buffer SHM 3840×1080 e handoff entre monitores; o log também
contém `libinput ... lagging behind by 23ms`. Esses fatos delimitam a
reprodução, sem serem tratados como desculpa para o resultado.

Todos os page flips dessa execução registraram `seq=0`. Em
`OutputMetrics::record_drm_present`, `0.wrapping_sub(0).max(1)` força delta 1;
portanto `frames_lost: 0` **não prova ausência de perdas**, e o jitter baseado
nessa sequência não pode ser usado como gate confiável. Os timestamps monotonic
e as latências acima continuam registrados como dados brutos. O launcher terminou
com exit 8 após `Failed to drop drm master state. Error: Invalid argument (os
error 22)`; JSON válido não converte esse encerramento em sucesso.

### Diagnóstico com Domicile e regressão no seam real

`referecias/domicile/shells/manganese/window-management/src/floating/useFloatDrag.ts`
aplica cada `pointermove` imediatamente à posição da janela, sem throttle. O
Shellkit também aplica `translate3d` a cada `pointermove`, mas limita
`windows.setGeometry` a uma RPC a cada 16 ms ou mais. Essa diferença explica
atraso do modelo/métrica; ela não foi alterada e a autoridade da geometria
permanece no Rust conforme ADR-0016.

A inspeção do Servo patchado confirmou que `notify_display_list_installed`
antecede `notify_new_frame_ready`, cujo delegate chama `webview.paint()`. Antes
desta candidata, `frame_once` só esperava paint para imagens externas
publicadas. Assim, o cursor DRM podia usar `last_pointer` atual enquanto a
textura do Servo ainda continha a janela do frame anterior.

A prova antiga (`drag-proof-before-20261211.log`) estava verde com p95 de
5,361073 ms e offset zero, mas tentava até cinco frames e lia o DOM por
`eval_json` depois do submit. Esse pump posterior podia pintar a posição e
aceitar retroativamente uma amostra já apresentada atrasada. A regressão foi
alterada para exigir uma nova display list no primeiro `frame_once`, antes de
qualquer `eval_json`:

- **VERMELHA sem a correção:** amostra 2 submetida sem nova display list
  pintada, embora a leitura posterior já mostrasse `x=140,y=126`
  (`drag-first-frame-red-20261211.log`);
- **correção:** com movimento do ponteiro pendente, o mesmo wait das imagens
  externas também aguarda `installed_epoch_count` avançar, com o teto já
  existente de 13 ms e `frame_clock.tick()` dentro do pump. Não há readback,
  novo patch no Servo ou mudança na autoridade da geometria;
- **VERDE no binário final:** `handoff`, 40 amostras, p95 11,553756 ms e offset
  p95/máximo 0 (`drag-first-frame-handoff-restored-console-20261211.log`);
  `transform`, 40 amostras, p95 11,972987 ms e offset p95/máximo 0
  (`drag-first-frame-transform-restored-console-20261211.log`). `minimal` e
  `resize` também passaram (`drag-first-frame-minimal-valid-console-20261211.log`
  e `drag-first-frame-resize-valid-console-20261211.log`).

Uma tentativa de limitar a espera a `interactive_grab.is_some()` foi rejeitada:
`handoff` passou, mas `transform` falhou na amostra 2 porque o arraste local por
transform não cria `InteractiveGrab` no Rust
(`drag-first-frame-transform-final-console-20261211.log`). Uma execução de
`minimal` com o desktop padrão errado falhou com `rect=null`; foi classificada
como falha do harness e repetida com `SHELLKIT_DESKTOP=examples/minimal/dist`,
não como regressão do produto.

`tools/evidence/move-proof.sh` agora resolve `target_directory` por
`cargo metadata`, em vez de referenciar o diretório antigo `.target/debug`. Os
quatro exit files finais em `docs/evidence/MOVE/` contêm `0`.

### Gates e limites da candidata

No binário final SHA-256
`11c0ee312424e37cefe6754dfca3555e2f6f4b7b9cef510676f36b199f23a790`:

- `cargo test -p shellkitd`: 25 testes, 0 falhas;
- Clippy no escopo M4 com `-D warnings`: exit 0;
- `bash tools/fmt-gate.sh`: VERDE;
- `bash tools/api-check.sh --verify-ledger`: 293 ok, 140 avisos, 0 falhas;
- `no-readback.sh` estático+runtime: VERDE, controle negativo 2, caminho normal
  0, 513 submits;
- `git diff --check`: exit 0.

Evidências: `drag-first-frame-final-*-20261211.log`. A regressão exige uma nova
época instalada, mas não faz readback nem prova pixel a pixel que toda época
contém especificamente aquela janela. Nested não substituiu o reteste físico,
que foi executado pelo dono e está registrado na próxima seção.

## Aceite visual da candidata de arraste — 2026-12-11 12:34

Depois do roteiro curto focado no arraste, o dono respondeu **"está ótimo"**.
Esse retorno fecha o aceite visual da candidata: a janela acompanha o cursor de
forma satisfatória, sem o pequeno atraso relatado anteriormente. Não se infere
desse retorno aceite da ordem dos monitores nem de métricas não coletadas.

Foram preservadas três execuções de aproximadamente 10 s com o binário SHA-256
`11c0ee312424e37cefe6754dfca3555e2f6f4b7b9cef510676f36b199f23a790`:

- `tty-20261211-123359.log` e `.metrics.json`;
- `tty-20261211-123420.log` e `.metrics.json`;
- `tty-20261211-123442.log` e `.metrics.json`.

Os logs confirmam o hash e page flips nas duas saídas. Na execução 123442,
input→present p95 foi 38,774/39,003 ms e passou no gate de 50 ms;
commit→present p95 foi 24,690/33,298 ms e continua acima do gate de 16,67 ms,
mas há somente três amostras de commit por saída. As três execuções têm
`sample_counts.drag_offset=0`: **não fornecem gate quantitativo de arraste**.

Todos os page flips continuam com `seq=0`, portanto perdas/jitter baseados na
sequência seguem não confiáveis. As três execuções também repetiram launcher
exit 8 e `Failed to drop drm master state ... os error 22`. O aceite visual não
apaga essas falhas. As execuções de 60 s solicitadas em seguida estão registradas
na próxima seção.

## Medições de 60 s, aceite visual e falha de clientes — 2026-12-11 13:00

O dono executou duas janelas de aproximadamente 60 s com o mesmo binário SHA-256
`11c0ee312424e37cefe6754dfca3555e2f6f4b7b9cef510676f36b199f23a790` e depois
relatou: **"ambas ocorreram tudo bem, unico problema que aconteceu foi que
aplicacoes electron e chrome nao abrem ainda, nem o supertux cart."**

Esse retorno aprova visualmente o percurso das duas execuções, inclusive ordem
dos monitores e retorno responsivo ao GNOME. Não se infere aceite de resize,
CSD/SSD ou atalhos não relatados individualmente. A falha de abertura de
**Electron, Chrome e SuperTuxKart** fica explícita e é a próxima tarefa de
correção; ainda não há causa diagnosticada.

| Execução | Duração | input→present p95 | commit→present p95 | drag offset p95 |
|---|---:|---:|---:|---:|
| `tty-20261211-130003` | 60,026 s | 35,058/35,040 ms: **passa** | 33,769/33,761 ms (n=223): **reprova** | 42,678 px (n=234, output 0): **reprova** |
| `tty-20261211-130128` | 60,007 s | 37,610/38,300 ms: **passa** | 32,894/32,925 ms (n=188): **reprova** | sem amostras: **não executado** |

A primeira execução teve 3.127 submits/3.125 presents por saída; a segunda,
3.076/3.074. Os arquivos `.log` e `.metrics.json` das duas estão preservados.
Ambas continuam com `seq=0`, portanto `frames_lost: 0` e jitter dependente da
sequência não são gates confiáveis. Ambas também terminaram com launcher exit 8
e `Failed to drop drm master state ... os error 22`.

O aceite visual não transforma esses resultados em GO. As falhas de clientes,
commit→present, drag offset, sequência DRM e encerramento permanecem abertas.
Evidência do relato humano: `physical-60s-acceptance-20261211.txt`.

## Entrega

- `crates/shellkitd/src/session.rs`: libseat, udev, DRM/KMS, GBM/EGL/GLES,
  libinput, conectores no startup em extend horizontal e apresentação por
  `GbmBufferedSurface`.
- `frame_submitted()` é chamado no evento `DrmEvent::VBlank`; o `PendingPresent`
  devolvido fecha as métricas no page flip, não no submit.
- `OutputBackend::{Nested,Drm}` reutiliza o mesmo Servo, compositor, modelo de
  janelas e input.
- `tools/test-tty.sh`: preflight de GPU/driver/NVIDIA, VT livre com `openvt`,
  logs e JSON, PID do filho e restauração da VT por trap.
- Atalhos Rust: `Ctrl+Shift+Q` encerra, `Ctrl+Shift+E` reinicia a UI,
  `Ctrl+Shift+U` alterna emergência e `Ctrl+Alt+F1…F7` troca VT no modo session.
- `docs/M4/MANUAL-TTY.md` e `docs/M4/CHECKLIST.md`: procedimento leigo e
  resultados visíveis esperados.
- Hotplug após startup, mirror, seleção de single-output e layout dinâmico ficam
  explicitamente fora desta entrega.

## Correções pós-reprovação — 2026-12-11

- **Orientação:** `SHELLKIT_DRM_TRANSFORM=0` e `Transform::Normal` são o padrão.
  A transformação continua apenas na projeção de `render()`, sem duplicá-la em
  `render_texture_from_to()`. O launcher completo também propaga a variável pelo
  `sudo`/`openvt`.
- **XCursor real:** `crates/shellkitd/src/cursor.rs` usa `xcursor 0.3.12`, tema e
  herança do sistema, aliases do `cursor-icon`, tamanho nominal mais próximo,
  escala do bitmap/hotspot, frames animados e fallback explícito `default`/24 px.
  `Cursor::None` oculta o cursor; nested e DRM compartilham o mapeamento Servo →
  `CursorIcon`.
- **DRM sem retângulos:** cada frame vira `GlesTexture` por
  `ImportMem::import_memory(..., Fourcc::Argb8888, ...)`, com cache por
  ícone/frame/transformação. Para saída girada, pixels já carregados e hotspot
  recebem a transformação inversa na CPU, como o Domicile; não há readback.
  O antigo filtro que descartava retângulos nas bordas foi removido; o recorte
  visual do cursor parcialmente fora da saída aguarda validação física.
- **Ciclo de VT/GNOME:** com a VT inativa, `frame_once()` só despacha
  calloop/libseat; não produz frames nem executa `servo.spin_event_loop()`.
  Isso evita manter Servo/WebRender competindo pela GPU com o compositor da VT
  ativa. A retomada faz `libinput.resume()` e `drm.activate(true)` antes de
  liberar frames; o encerramento faz `libinput.suspend()` e `drm.pause()` no
  `Drop`. A sequência tem testes com dispositivos falsos. **O retorno responsivo
  ao GNOME já foi aprovado no teste físico; a ordem dos monitores e o
  encerramento limpo continuam pendentes.**
- **Launcher:** `tools/test-tty-quick.sh` continua sendo o comando curto, com
  saída automática e atalhos de emergência. Ambos os launchers preservam `HOME`,
  `XCURSOR_*` e caminhos XDG para root carregar o mesmo tema do usuário.

## Próximo passo

O aceite das duas medições de 60 s já foi registrado. Não repetir TTY agora: o
agente deve primeiro isolar e corrigir a abertura de Electron, Chrome e
SuperTuxKart, com diagnóstico por logs/protocolo e testes reproduzíveis. Testes
físicos continuam sendo executados somente pelo dono. Commit→present, drag
offset, `seq=0` e exit 8 continuam pendências independentes.

## Gates automatizados da correção — 2026-12-11

Todos os comandos abaixo terminaram com exit 0. Warnings exibidos vêm das
dependências Servo já existentes; não foram tratados como prova de sucesso por
si sós.

| Verificação | Resultado | Evidência |
|---|---|---|
| `cargo test -p shellkit-web -p shellkitd` | **34 testes: 10 + 24, 0 falhas**; inclui pixels/hotspot rotacionados, animação, fallback, orientação padrão e ciclo de VT | `cursor-fix-cargo-test-20261211.log` |
| `cargo clippy -p shellkit-web -p shellkitd --lib --bins --message-format short -- -D warnings` | exit 0 no escopo M4 | `cursor-fix-clippy-20261211.log` |
| `cargo build -p shellkitd --message-format short` | binário normal compilado para o trace | `cursor-fix-build-20261211.log` |
| `cargo build -p shellkitd --features dev-screenshot --message-format short` | binário final compilado | `cursor-fix-build-dev-screenshot-20261211.log` |
| `bash tools/fmt-gate.sh` | VERDE | `cursor-fix-fmt-gate-20261211.log` |
| `bash tools/api-check.sh --verify-ledger` | **290 ok, 138 avisos informativos, 0 falhas** | `cursor-fix-api-check-20261211.log` |
| `NO_READBACK_TRACE_BIN=…/shellkitd bash tools/evidence/no-readback.sh` | estático + runtime VERDE; controle negativo 2; caminho normal 0; 509 submits | `cursor-fix-no-readback-20261211.log` |
| `bash -n tools/test-tty.sh tools/test-tty-quick.sh` e `git diff --check` | exit 0, sem saída | `cursor-fix-shell-syntax-20261211.log`, `cursor-fix-diff-check-20261211.log` |
| `SHELLKIT_SECONDS=3 ./tools/test-tty.sh minimal nested` | exit 0; 167 submits em 3,01110388 s; JSON válido | `cursor-fix-smoke-nested-20261211.log`, `tty-20261211-020158.log`, `.metrics.json` |

O gate runtime de `no-readback` usou o build normal, no qual a sonda existe.
Depois dele, o binário de entrega foi reconstruído com `dev-screenshot`; as
capturas continuam fora do caminho normal de apresentação.

SHA-256 do binário final com `dev-screenshot`:

```text
4a7f1eb95645f5d369525f86334dc6c483b18abd65eba69e08e56715385c99f9
```

`file` confirmou ELF x86-64. Evidência:
`cursor-fix-shellkitd-dev-screenshot-20261211.sha256` e `.file.txt`.
O binário usado no smoke nested, antes do rebuild final, tinha SHA-256
`af993744aaffa02b4d4d0b5faf3cd5f4a46ce851e0c837f3df0a49dc925ddb20`.

**Nested não prova vblank, DRM/KMS, libseat, troca de VT, orientação física,
cursor XCursor em DRM, restauração do GNOME ou funcionamento com dois
monitores.** No momento desses gates ainda não havia execução TTY; os retestes
físicos posteriores estão registrados nas seções acima.

## Teste manual do dono — resultados brutos relatados

- Primeira execução (`tty-20261210-181618.log`): desktop abriu em duas saídas,
  `DP-3` e `HDMI-A-1`, mas o dono relatou tela preta com cursor de terminal
  piscando. O log provou que o processo não morreu: seguiu vivo até o
  interrupt manual. Causa encontrada depois: `drm::Mode::vrefresh()` estava
  tratado como mHz, gerando intervalo de ~16.666 s por frame. Corrigido e
  coberto pelo teste `session::tests::refresh_hz_para_intervalo_ns`.
- Execuções instrumentadas (`tty-20261210-213351.log`,
  `tty-20261210-222719.log`): o primeiro `queue_buffer` completou nas duas saídas,
  sem page flip seguinte; a causa do intervalo foi confirmada pelo marcador
  `stage=sleep:in`. Após a correção, `tty-20261210-223512.log`,
  `tty-20261210-223532.log` e `tty-20261210-223547.log` registram page flips
  reais e sequência de vblank.
- Orientação: fotos do dono mostraram barra na base com texto invertido e,
  em outra rotação, barra na lateral. A aplicação da transformação estava
  duplicada (`render()` e `render_texture_from_to()`); foi corrigida para
  aplicar apenas em `render()`. Em 2026-12-11 o padrão também passou a `Normal`.
  A primeira correção foi reprovada; a correção posterior da origem do FBO foi
  aprovada pelo dono em `tty-20261211-034323.log`.
- Cursor: a foto confirmou que o retângulo de teste aparecia como quadrado
  branco; depois houve uma seta escalonada provisória. Em 2026-12-11 ambos foram
  substituídos por texturas XCursor reais com hotspot, escala e animação. O
  cursor foi aprovado pelo dono no reteste físico das 03:43.
- Binário corrompido (`tty-20261210-224114.log`): `exec format error` e
  `openvt: não foi possível desalocar o console`. O artefato foi reconstruído,
  validado como ELF, e o launcher agora rejeita binário não-ELF.
- Falhas relatadas na primeira rodada: GNOME trava ao voltar da VT (`OQ-7`) e
  ordem dos monitores alterada na tela de login do GDM. O retorno responsivo ao
  GNOME foi aprovado na rodada das 03:43. As runs de 60 s posteriores também
  receberam aceite da ordem dos monitores e do retorno. **O próximo trabalho é
  corrigir Electron/Chrome/SuperTuxKart antes de pedir outro reteste físico.**

## Pendências obrigatórias antes de GO

1. Diagnosticar e corrigir a abertura de Electron, Chrome e SuperTuxKart, com
   evidência real dos clientes; não apresentar nested ou mock como aceite DRM.
2. Diagnosticar as medições `130003`/`130128`: commit→present p95 ficou em
   ~33 ms nas duas; drag offset p95 foi 42,678 px na primeira e não foi medido
   na segunda. Obter commit→present p95 ≤ 16,67 ms e offset dentro do gate.
3. Preservar os aceites de orientação, input, cursor, áudio, arraste, ordem dos
   monitores e retorno ao GNOME. Se houver regressão, reprovar e parar.
4. Tornar a sequência DRM válida/invalidada explicitamente antes de usar
   `frames_lost` e o jitter dependente dela como gates; `seq=0` não pode gerar
   zero perdas por implementação.
5. Obter encerramento sem exit 8/`drm master ... os error 22` e revisar resize,
   titlebar, CSD/SSD e reinício no relato manual.
