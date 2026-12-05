# STATE

Atualizado: 2026-12-05 (UTC) · Sessão: 2 (fechamento) · Modelo: Qwen 4 (strata-local)

## Tarefa atual

M1 — spike **S1** (React no `WebView`) · Status: **INICIADO** (plano em `docs/spikes/S1/PLAN.md`; código do harness ainda não escrito)

M0 foi **CONCLUÍDO** nesta sessão: gate G1 registrado (ADRs 0001/0002/0004/0005/0009 ACEITOS), builds padrão refeitos pós-apt (Servo com media OK 9m25s; anvil com `udev` OK 1m59s), `doctor.sh` VERDE com 0 avisos, **S0 = GO**, OQ-3 fechado.

## Feito (com evidência)

- Gate G1 registrado como ACEITO: ADR-0001 (conservadora + rota A; exceção script/layout ≤ 400 linhas; preferir canvas-reuse — elemento dedicado só se insuficiente, e aí PARAR para aprovação de orçamento), ADR-0002 (Apache-2.0; patches sob licença do destino; exemplos MIT), ADR-0004 (third_party/ + patches/), ADR-0005 (CI winit aninhado + GL software; VM fallback), ADR-0009 (gates de produto) · `docs/adr/`, commit `70e095d`
- Correções de ambiente: lista apt (`libfreetype-dev`; removido `libgstreamer-plugins-good1.0-dev`) e `doctor.sh` (pkg-config `libudev`) · commit `7d6060c`
- Builds padrão refeitos e OK: Servo com media (`servo-build-default.log`, 9m25s, `servoshell --version` → 0.9.0-b58f3fe6cd1) e anvil com `udev` (`smithay-anvil-udev-build.log`, 1m59s) · S0 = GO (`docs/spikes/S0/REPORT.md`)
- Ferramentas: `doctor.sh` VERDE (0 avisos), `api-check --verify-ledger` 0 falhas (41 símbolos), `no-readback.sh` VERDE estático · `docs/evidence/S0/tools-run.txt`
- Issue upstream da rota A aberta (após ADR-0001 ACEITO): **https://github.com/servo/servo/issues/50537** · rascunho `docs/spikes/S4a/upstream-issue.md`, evidência `docs/evidence/S4a/upstream-issue.txt`, commit `f78c9aa`
- Ambiente JS verificado: node v26.14.0, npm 11.21.3, bun, pnpm, yarn disponíveis (para o bundle Vite do S1)

## Falhando ou pendente

- S1 não iniciado no código: harness (Rust), bundle React (Vite), matriz de suporte, calloop, IME e reinício após crash — tudo por fazer (próxima ação).
- `no-readback.sh` parte runtime: pendente até existir `shellkitd` (M2+).
- Resposta upstream à issue #50537: pendente (não bloqueia S1).

## Próxima ação exata

Executar o S1 conforme `docs/spikes/S1/PLAN.md`:
1. Reconferir no checkout e registrar no ledger as APIs pendentes listadas lá (`ServoBuilder`, `Servo::build`, `WebViewBuilder`, `WebView::*`, `WebViewDelegate`, `RefreshDriver`, `InputEvent::Ime`/`ImeEvent`, mecanismo de wake do calloop 0.14.5) — R1 antes de qualquer código.
2. Criar o harness mínimo do spike (bundle único Vite num `WebView` com `SoftwareRenderingContext`; `take_screenshot` apenas como verificação de desenvolvimento).
3. Medir a matriz de suporte (grid, flex, custom properties, transform, opacity, border-radius, backdrop-filter, animações, fontes, `ResizeObserver`) e publicar OK/PARCIAL/FALHA.
4. (a) integração do loop com calloop; (b) IME em campo de busca; (c) reinício do `WebView` após `notify_crashed`.
5. Relatório `docs/spikes/S1/REPORT.md` com veredito e evidência bruta em `docs/evidence/S1/`.

Orçamento R10: 150 chamadas ou 4h. Lembrete: S3 (contexto GL compartilhado) é pré-requisito bloqueante do S4b — não pular M2.

## Decisões tomadas

- Toolchain do workspace: **1.99.1** (proposta com evidência de build; SPEC 3.3).
- Gate G1 decidido pelo humano (2026-12-05): ver ADRs ACEITOS acima.
- Builds padrão (com media/udev) são o estado corrente do ambiente; contornos da sessão 1 (`default_base`, anvil sem udev) ficam só como histórico.

## Riscos novos

- Checkout do Smithay sem `Cargo.lock`: versões de dependências resolvidas em build time (código pinado por SHA, deps não) — registrado em `docs/PINS.md`; mitigação: gerar lock no clone e versioná-lo em `third_party/` (ADR-0004).
- `api-check --verify-ledger`: deriva de número de linha é informativa (gate = 0 falhas por símbolo ausente); limitação de assinatura multilinha documentada em `docs/TOOLS.md`.
- Rota A depende de textura GL no grupo de compartilhamento do WebRender — vira pré-requisito do S3 para o S4b (ROADMAP, registro de riscos).
- Issue #50537 pode não ser aceita upstream: plano B é patch local mantido em `third_party/` (ADR-0001/0004); S4b não começa sem direção definida.