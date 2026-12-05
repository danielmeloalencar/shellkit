# STATE

Atualizado: 2026-12-05 (UTC) · Sessão: 2 (fechamento do S1) · Modelo: Qwen 4 (strata-local)

## Tarefa atual

M1 — spike **S1** (React no `WebView`) · Status: **CONCLUÍDO = GO** (relatório em `docs/spikes/S1/REPORT.md`; harness + bundle versionados; matriz publicada; calloop, IME e reinício medidos). Próximo: **S2** (a ponte aguenta?), seção 6 da SPEC.

M0 foi **CONCLUÍDO** nesta sessão: gate G1 registrado (ADRs 0001/0002/0004/0005/0009 ACEITOS), builds padrão refeitos pós-apt (Servo com media OK 9m25s; anvil com `udev` OK 1m59s), `doctor.sh` VERDE com 0 avisos, **S0 = GO**, OQ-3 fechado.

## Feito (com evidência)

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

- Critério (c) do S1 (reinício após `notify_crashed`) ficou **PARCIAL**: recriar-`WebView` + reidratar demonstrado, mas o gatilho real (`ConstellationToEmbedderMsg::Panic`, servo.rs:939-945) não tem rota pública limpa em processo único. Não bloqueia (SPEC: só bloqueia layout básico/loop); recuperação de falha completa fica com o handshake S2 + decisão sobre multiprocess (só com ADR).
- `no-readback.sh` parte runtime: pendente até existir `shellkitd` (M2+).
- Flake de teardown: SIGSEGV (exit 139) só nas runs com caminho de falha (runs 2–9); sucesso (10, 12) sai limpo. Monitorar no S3.

## Próxima ação exata

**Iniciar S2** (seção 6 da SPEC: "a ponte aguenta?" — os dois mecanismos de
eventos; protocolo `shell://` nasce aqui, RESTRIÇÃO 1 do S1). Plano:
`docs/spikes/S2/PLAN.md` a criar; R1 antes de código (ledger). Depois
S3/M2 (contexto GL compartilhado — pré-requisito bloqueante do S4b; não
pular) e S4b com patches locais (ADR-0010: nada upstream).

## Decisões tomadas

- Toolchain do workspace: **1.99.1** (proposta com evidência de build; SPEC 3.3).
- Gate G1 decidido pelo humano (2026-12-05): ver ADRs ACEITOS acima.
- **ADR-0010 ACEITO (2026-12-05):** proibido issue/PR/qualquer contato upstream em servo/servo ou smithay; patches **locais** em `third_party/<projeto>` (branch `shellkit/patches`) + série em `patches/<projeto>/`, upstreamáveis em forma, sem submissão. Issue #50537 retirada. Consequência aceita: revalidar/rebasear a série a cada atualização de pin; MPL-2.0 segue valendo nos arquivos patchados. Restrição 2 (≤ 400 linhas, áreas permitidas) continua valendo.
- Builds padrão (com media/udev) são o estado corrente do ambiente; contornos da sessão 1 (`default_base`, anvil sem udev) ficam só como histórico.

## Riscos novos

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
- Rota A depende de textura GL no grupo de compartilhamento do WebRender — vira pré-requisito do S3 para o S4b (ROADMAP, registro de riscos).
- **ADR-0010:** sem via upstream, o patch da rota A (e futuros ajustes em
  Servo/Smithay) é manutenção 100% local — a cada atualização de pin, a
  série em `patches/` é rebaseada e revalidada (`api-check --verify-ledger`).
  Custo aceito pelo humano; automatizável.