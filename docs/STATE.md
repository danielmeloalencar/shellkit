# STATE

Atualizado: 2026-12-05 (UTC) · Sessão: 1 (fechamento) · Modelo: Qwen 4 (strata-local)

## Tarefa atual

M0 — Fundação: spike S0 + spike S4a + bootstrap documental + ADRs 0001/0002/0004/0005 · Status: **EM ANDAMENTO** (S4a concluído; S0 PARCIAL aguardando pacotes apt do humano)

## Feito (com evidência)

- SHAs pinados conferidos (`git rev-parse HEAD`) · `docs/PINS.md`, `docs/evidence/S0/env.txt`
- codegraph validado nas três árvores · `docs/TOOLS.md`
- toolchain 1.99.1 instalada; **proposta de toolchain do workspace: 1.99.1** (Servo compila só com ela; Smithay compila com 1.99.1 e 1.100.1) · `docs/spikes/S0/REPORT.md`
- Servo compila sem media (`--no-default-features --features default_base`, 9m37s) e `servoshell --help` executa · `docs/evidence/S0/servo-build-dummy-media.log`, `servoshell-help.txt`
- smallvil compila (stable e +1.99.1) e **abre aninhado** na sessão Wayland · `smithay-smallvil-build.log`, `smallvil-nested-run.txt`
- anvil compila sem feature `udev` (`egl,winit,x11,xwayland`) · `smithay-anvil-build.log`
- `tools/doctor.sh` VERDE, `tools/api-check.sh --verify-ledger` 0 falhas, `tools/evidence/no-readback.sh` VERDE (estático) · `docs/evidence/S0/tools-run.txt`
- **S4a concluído**: rota A GO (condicional), rotas B e C NO-GO, com cadeia completa arquivo:linha · `docs/spikes/S4a/REPORT.md`, `docs/API-LEDGER.md`
- Bootstrap documental: `STATE.md`, `PINS.md`, `TOOLS.md`, `API-LEDGER.md`, `OPEN-QUESTIONS.md` · este diretório
- ADRs propostos: 0001 (leitura restrição 1), 0002 (licença), 0004 (patches), 0005 (CI) · `docs/adr/`

## Falhando ou pendente

- Build **padrão** do Servo (com GStreamer) e do anvil (com `udev`): bloqueados por pacotes apt que exigem `sudo` (OQ-3). Contornos documentados e funcionando já cobrem o S0 (PARCIAL, não NO-GO). Comandos de correção: `docs/spikes/S0/REPORT.md` (seção "Bloqueios exatos").
- Gate G1: ADR-0001 e ADR-0002 precisam de decisão humana antes do S4b e do primeiro código de `shellkitd`.
- `no-readback.sh` parte runtime: pendente até existir `shellkitd` (M2+).

## Próxima ação exata

1. Humano decide ADR-0001 e ADR-0002 (gate G1) e, se quiser builds completos, roda os `sudo apt install` de `docs/spikes/S0/REPORT.md` (depois: `bash tools/doctor.sh` e refazer os dois builds padrão — S0 vira GO).
2. Agente (sessão 2, com ADR-0001 aprovado): abrir a issue upstream em `servo/servo` da rota A (SPEC 5.1) e planejar S4b; em paralelo, S1 (bundle React no `WebView`) pode começar pois não depende do G1.

## Decisões tomadas

- Toolchain do workspace: **1.99.1** (proposta com evidência de build; SPEC 3.3) — revisitar se o Smithay passar a exigir mais.
- Build do Servo sem media como estado corrente do S0 (`default_base`); build padrão depende de apt.
- Builds do Smithay a partir de clone externo (`~/.cache/shellkit/build/smithay`) porque o checkout não versiona `Cargo.lock` e `referecias/` é somente leitura.

## Riscos novos

- Checkout do Smithay sem `Cargo.lock`: versões de dependências resolvidas em build time (código pinado por SHA, deps não) — registrado em `docs/PINS.md`; mitigação possível: gerar lock no clone e versioná-lo em `third_party/` quando existir (ADR-0004).
- `api-check --verify-ledger`: deriva de número de linha é informativa (gate = 0 falhas por símbolo ausente); limitação de assinatura multilinha documentada em `docs/TOOLS.md`.
- Rota A depende de textura GL no grupo de compartilhamento do WebRender — vira pré-requisito do S3 para o S4b (ROADMAP, registro de riscos).