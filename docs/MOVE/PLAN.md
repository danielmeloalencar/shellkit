# Spike decisivo — fluidez de move/resize com Servo + Smithay

Data: 2026-12-10 (UTC) · Status: **CONCLUÍDO — GO para A / NO-GO para B** · Decisão final: ADR-0016; relatório: `docs/MOVE/REPORT.md`.

## Restrição do dono

Nenhum Chromium. O comparativo será feito apenas com o Servo pinado
(`b58f3fe6cd17713d80fa1d04bc96c9d4e8072039`) e o Smithay pinado
(`57e69728632a5bff49a1f278d5fc1559e847e57e`). Se o modelo (b) exigir o cc/viz
do Chromium, ele é **NO-GO neste projeto**; não se troca o motor.

O custo de patch não é critério de decisão (ADR-0015), mas hole-punch, readback
no caminho de apresentação, demo falso e contato upstream continuam proibidos.

## Pergunta do spike

Qual dos dois modelos entrega o feel do domicile no Servo pinado?

1. **A — Rust-autoritativo:** a web propõe posição; o Rust atualiza modelo e
   hit-test antes do pump; `translate3d` acompanha o ponteiro; mudança só de
   `x/y` não configura o cliente; handoff SSD usa o mesmo controlador.
2. **B — CSS/layout-autoritativo:** a caixa CSS dirige o visual na thread de
   composição; configure é paced e separado; resize pode mostrar o último frame
   esticado sem esperar o cliente redesenhar. A autoridade só muda se B ganhar
   com evidência e ADR novo.

## Consulta obrigatória antes de implementar B

`docs/MOVE/FEASIBILITY.md` registra a consulta R9/R1: display lists do Servo,
propriedades dinâmicas do WebRender, ponte caixa→configure e o que exige patch.
O subagent de research produz a primeira versão; o agente a confere contra as
fontes antes de escrever código em `third_party/servo`.

## Critérios de saída (igualdade de condições)

- Cliente Wayland real, mesmo binário `shellkitd`, bundle e resolução.
- Titlebar da web medida pela página e informada ao `InputRouter`; o cliente Wayland
  não recebe o press inicial no caso A.
- `offset = cursor - borda da titlebar ≈ 0 px` durante todo o drag; p95 de
  ponteiro→`backend.submit` ≤ 16,67 ms; nenhum slide ou salto no release.
- Configure por mudança de tamanho/estado com no máximo 3 seriais sem ack;
  coalescência e timeout de 500 ms (preparação; resize/stretching não são
  reivindicados se não houver evidência).
- Handoff `xdg_toplevel.move/resize`: serial validado, leave sem release, mesmo
  controlador do shell; resize sem alterar tamanho nesta fase.
- Gates: fmt/clippy/test, ledger, no-readback estático+runtime, época e os
  examples `minimal` e `from-scratch`.

## Evidência

- JSON por modo + log bruto com saída do cliente em `docs/evidence/MOVE/`.
- Sequência de frames durante o drag e, se disponível, vídeo curto gerado a
  partir desses frames; tudo marcado como captura do proxy aninhado.
- `docs/MOVE/REPORT.md` com veredito GO/NO-GO/PARIAL e números A/B.
- `docs/architecture/WINDOW-MOVE.md` separa VERIFICADO e NÃO VERIFICADO.

## Limites de honestidade

- p95 medido até `backend.submit`; leitura do DOM e captura ocorrem depois.
- Ausência de reflow interno só é afirmada se houver marcador runtime; caso
  contrário, registra-se zero escritas de geometria CSS no trecho medido e o
  custo interno do Servo fica NÃO VERIFICADO.
- Nenhum resultado do proxy é apresentado como prova de vblank/scanout físico;
  DRM/multi-saída continuam no M4.
