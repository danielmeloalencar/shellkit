# STATE

Atualizado: 2026-12-05 (UTC) · Sessão: 4 (S3) · Modelo: Qwen 4 (strata-local)

## Tarefa atual

M2 — spike **S3** (zero-copy + frame clock + topologia) · Status: **GO PARCIAL**, fechando nesta sessão (relatório em `docs/spikes/S3/REPORT.md`): rota A zero-copy comprovada (WebRender→textura→Smithay, sem readback), animação CSS anda com `RefreshDriver` no frame clock (S1 fechado), jitter medido, topologia T1/T2 em proxy → **ADR-0003 PROPOSTO** (aguarda humano). **Soak M2 60 min limpo fechado com veredito PARCIAL (com ressalva)** (fds Δ0, 224430 eventos/0 gaps, RSS estabiliza ~435 MB após 30 min inclinação 2,6 MB/h, mas 0 quedas em 719 amostras e Δ+245 MB impedem PASS literal da SPEC 6.4); gate de produto §6.4 segue em aberto até `shellkitd`. Próximo: decisão humana do ADR-0003 (G2) e da OQ-6; **S4b** (trilha JS/store + patches locais) fica bloqueado até a aprovação do ADR-0003.

M0 foi **CONCLUÍDO** nesta sessão: gate G1 registrado (ADRs 0001/0002/0004/0005/0009 ACEITOS), builds padrão refeitos pós-apt (Servo com media OK 9m25s; anvil com `udev` OK 1m59s), `doctor.sh` VERDE com 0 avisos, **S0 = GO**, OQ-3 fechado.

## Feito (com evidência)

- **S3 = GO parcial** (fechamento: soak pendente): `EglRenderingContext` (implementa `servo::RenderingContext`) sobre `EGLContext::new_shared` com o `GlesRenderer` winit; WebRender pinta em FBO+textura; Smithay exibe via `GlesTexture::from_raw` + `render_texture_from_to` + `submit` — **zero-copy, sem readback** · `RefreshDriver` (`WinitFrameClock`) ligado ao loop winit destrava animação CSS (t0/t1 matrices diferentes; **S1 fechado**) · jitter release 60 s: sem carga p50/p95/p99 = 0.014/0.734/10.118 ms (3526 submits), com carga = 0.013/0.620/2.065 ms (3583 submits) · harnesses `crates/shellkit-web/examples/s3-harness.rs` e `s3-topology.rs` · evidência `docs/evidence/S3/` (smoke-run-1, full-run-dev-1, release-run-1, topology-t1/t2, no-readback, cargo-vendor) · relatório `docs/spikes/S3/REPORT.md`
- **ADR-0003 PROPOSTO** (T2: único `WebView` cobrindo o espaço virtual; 2º WebView custa ~70 MB baseline; jitter equivalente; proxy 1 janela por limitação medida do winit 0.31-beta — 2 event loops/thread não suportados) · `docs/adr/0003-topologia-webview.md` · aguarda aprovação do humano (G2)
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
- Gate G1 registrado como ACEITO: ADR-0001 (conservadora + rota A; exceção script/layout ≤ 400 linhas; preferir canvas-reuse — elemento dedicado só se insuficiente, e aí PARAR para aprovação de orçamento), ADR-0002 (Apache-2.0; patches sob licença do destino; exemplos MIT), ADR-0004 (third_party/ + patches/), ADR-0005 (CI winit aninhado + GL software; VM fallback), ADR-0009 (gates de produto) · `docs/adr/`, commit `70e095d`
- Correções de ambiente: lista apt (`libfreetype-dev`; removido `libgstreamer-plugins-good1.0-dev`) e `doctor.sh` (pkg-config `libudev`) · commit `7d6060c`
- Builds padrão refeitos e OK: Servo com media (`servo-build-default.log`, 9m25s, `servoshell --version` → 0.9.0-b58f3fe6cd1) e anvil com `udev` (`smithay-anvil-udev-build.log`, 1m59s) · S0 = GO (`docs/spikes/S0/REPORT.md`)
- Ferramentas: `doctor.sh` VERDE (0 avisos), `api-check --verify-ledger` 0 falhas, `no-readback.sh` VERDE estático · `docs/evidence/S0/tools-run.txt`
- Issue upstream da rota A aberta e **retirada** na mesma data, por decisão humana (ADR-0010: proibido contato upstream): servo/servo#50537 fechada + corpo substituído por aviso de retirada; único comentário existente é de terceiro (não removido). Evidência: `docs/evidence/S4a/issue-withdrawn.txt`; rascunho marcado RETIRADA em `docs/spikes/S4a/upstream-issue.md`; contratos emendados (SPEC 5.1/restrição 2/linha S4a, AGENTS.md, ADR-0001/0004 com nota de subscrição parcial) · commits `f78c9aa` e `7b74a92`
- Ambiente JS verificado: node v26.14.0, npm 11.21.3, bun, pnpm, yarn disponíveis
- Housekeeping (sessão 3): ADR-0010 confirmado existente em `docs/adr/0010-patches-locais-sem-upstream.md` (não `0010-sem-upstream.md`; a referência pendurada foi resolvida no commit `7b74a92` — SPEC 5.1, AGENTS e ADRs apontam para o arquivo real). Issue servo/servo#50537 reconfirmada **CLOSED** via `gh issue view 50537 --repo servo/servo` (estado consultado em 2026-12-05); nada a fazer além de não reabrir/comentar

## Falhando ou pendente

- **Soak M2 60 min = PARCIAL (com ressalva)** (`soak-60min-clean.log`, `exit=0`, 3600 s, processo único): RSS estabiliza em ~435 MB após ~30 min (2,6 MB/h na última meia hora), fds 43→43, 224430 eventos/0 gaps — mas curva monotônica (0 quedas/719 amostras) e +245 MB no total não satisfazem a literalidade da SPEC 6.4. Runs 1 e 2 sobrepostos descartados. Gate de produto §6.4 em aberto até `shellkitd`.
- **ADR-0003 aguarda aprovação do humano** (G2): propor T2 ou vetar (condições de reversão no próprio ADR).
- Topologia **PARCIAL** em proxy 1 janela (winit 0.31-beta: 2 event loops/thread não suportados — fonte citada); medição com 2 saídas físicas fica para o compositor real (M3+) ou quando o winit suportar.
- Critério de memória do S2 **PARCIAL** → fecha com o soak acima (SPEC 6.4).
- `@shellkit/core` ainda sem **store** (item restante do M1 na trilha JS).
- Critério (c) do S1 (reinício após `notify_crashed`) ficou **PARCIAL**: recriar-`WebView` + reidratar demonstrado, mas o gatilho real (`ConstellationToEmbedderMsg::Panic`, servo.rs:939-945) não tem rota pública limpa em processo único. Não bloqueia (SPEC: só bloqueia layout básico/loop); recuperação de falha completa fica com o handshake S2 (feito: `shell.hello` + seq/snapshot) + decisão sobre multiprocess (só com ADR).
- `no-readback.sh` parte runtime: pendente até existir `shellkitd` (M2+).
- Flake de teardown: SIGSEGV (exit 139) só nas runs com caminho de falha (S1 runs 2–9; runs de debug do S2); sucesso sai limpo. Monitorar no S3.

## Próxima ação exata

1. Commit final do S3 (soak limpo + docs) e **parar para o humano**: aprovar
   ou vetar o ADR-0003 (G2) e responder a OQ-6 (aceitar ~435 MB como teto
   empírico do harness sob long-poll, ou exigir estabilidade literal).
2. Não iniciar S4b antes da aprovação do ADR-0003. Gate de produto SPEC 6.4
   fica para quando `shellkitd` existir.
3. Depois da aprovação: S4b (patches locais ADR-0001/0010 + store do core,
   trilha JS).

## Decisões tomadas

- **ADR-0006 ACEITO (2026-12-05, agente conforme ROADMAP):** push por `evaluate_javascript` como transporte primário de eventos Rust→JS (coalescido por frame, U+2028/2029 escapados) + long-poll `shell://events?since=` como re-sincronização após gap; streaming `Receiving` documentado, não adotado. Números em `docs/adr/0006-transporte-de-eventos.md`.
- Toolchain do workspace: **1.99.1** (proposta com evidência de build; SPEC 3.3).
- Gate G1 decidido pelo humano (2026-12-05): ver ADRs ACEITOS acima.
- **ADR-0010 ACEITO (2026-12-05):** proibido issue/PR/qualquer contato upstream em servo/servo ou smithay; patches **locais** em `third_party/<projeto>` (branch `shellkit/patches`) + série em `patches/<projeto>/`, upstreamáveis em forma, sem submissão. Issue #50537 retirada. Consequência aceita: revalidar/rebasear a série a cada atualização de pin; MPL-2.0 segue valendo nos arquivos patchados. Restrição 2 (≤ 400 linhas, áreas permitidas) continua valendo.
- Builds padrão (com media/udev) são o estado corrente do ambiente; contornos da sessão 1 (`default_base`, anvil sem udev) ficam só como histórico.

## Riscos novos

- **S2/memória:** long-poll de eventos cresce ~0,65 MB/s sem platô em 30 s
  (debug; correlaciona com nº de fetches). Fechar no soak do M2 (SPEC 6.4);
  risco + gatilho na tabela do ROADMAP. ADR-0006 reduz exposição (push
  primário custa 6,6× menos RSS na mesma taxa).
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