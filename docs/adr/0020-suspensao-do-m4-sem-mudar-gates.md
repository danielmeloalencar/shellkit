# ADR-0020 — Suspensão do M4 sem alterar gates

Data: 2026-12-14 (UTC) · Decisor: humano ("Registre o que for preciso e pare, pois precisamos pular essa fase M4 e continuar em outro momento") · Status: **ACEITO**.

## Contexto

As runs físicas finais `tty-20261214-012802` e `tty-20261214-012909` foram
executadas com o release `29410a42…2fa` e `drm.debug=0x10`:

- o dono relatou: "concluído. Tudo ocorreu perfeitamente";
- teardown DRM/KMS passou: nenhum `EINVAL`, nenhuma falha de restore/drop
  master, libseat retornou à VT de origem e ambos os processos terminaram 0;
- SuperTuxKart foi composto por dmabuf na run principal, com move/maximize;
- input→present p95 ficou abaixo de 50 ms e o jitter ficou em centésimos de ms;
- `frames_lost` usa `vblank_timestamp_count` com `drm_sequence_valid=false`,
  conforme a limitação NVIDIA;
- **commit→present p95 reprovou**: 41,69/41,62 ms na run principal e
  45,66/45,58 ms na repetição. O gate vigente do ADR-0017 é 33,4 ms e o alvo
  mais estrito pedido anteriormente era 16,67 ms.

Também não há registro de pause/resume manual durante a sessão, nem amostras de
drag offset, e a prova seq-based em Intel/AMD permanece pendente (OQ-8).

## Decisão

1. **Suspender o M4 no estado atual**, sem marcá-lo como concluído e sem
   declarar GO de produto.
2. **Não alterar SPEC 6.3, ADR-0017 nem qualquer gate** para acomodar a medição.
3. **Não executar outra run NVIDIA** nesta fase. O resultado já foi reportado.
4. Registrar a decisão sobre latência como OQ-9 para a retomada.
5. Manter o marco M4 como bloqueado/suspenso; M5 não começa nesta sessão.
6. Retomar em momento futuro com decisão humana sobre o gate de latência, o
   pause/resume não registrado e a pendência Intel/AMD da OQ-8.

## Alternativas

- **Marcar M4 GO pelo aceite visual:** rejeitado; SPEC 6.3 define gate
  quantitativo e o p95 medido o reprova.
- **Elevar o gate para 46 ms:** rejeitado; seria maquiagem e mudaria decisão
  humana anterior sem novo ADR de gate.
- **Repetir a medição NVIDIA:** rejeitado; haveria risco de loop e a decisão
  humana foi parar.
- **Avançar para M5 agora:** rejeitado; a ordem do roadmap exige fechar ou
   decidir explicitamente o destino do M4.

## Consequências

- O mecanismo de teardown, pipeline, métricas e harness fica preservado como
  estado técnico disponível para a retomada.
- Nenhuma alegação de produto GO é feita; o relatório final deve apresentar o
  resultado em linguagem simples, separando "funcionou na tela" de "passou no
  gate medido".
- OQ-8 e OQ-9 ficam como entradas de decisão humana, não como trabalho
  autônomo a executar nesta parada.
