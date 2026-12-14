# ADR-0021 — Pulo do M4 e início do M5

Data: 2026-12-14 (UTC) · Decisor: humano (retomada do ADR-0020; confirmado nesta
sessão com a escolha "Formalizar pulo e iniciar M5") · Status: **ACEITO**.

## Contexto

O ADR-0020 suspendeu o M4 após as runs físicas finais `tty-20261214-012802` e
`tty-20261214-012909`. O mecanismo ficou provado (teardown sem `EINVAL`, master
uma vez, retorno por libseat, exit 0, clientes por dmabuf/GPU, `no-readback`
estático+runtime no release, input→present e jitter dentro dos gates), mas o gate
de produto commit→present reprovou: p95 41,69/41,62 ms na run principal e
45,66/45,58 ms na repetição, contra 33,4 ms do ADR-0017 e 16,67 ms do alvo
estrito. Também ficaram sem evidência o pause/resume manual, o drag offset e a
prova seq-based em Intel/AMD (OQ-8).

O ADR-0020 exigia "decidir explicitamente o destino do M4" antes de avançar e
rejeitou "avançar para M5 agora". Na retomada ("outro momento"), o humano
confirmou a decisão de formalizar o pulo do M4 e iniciar o M5. Este ADR é essa
decisão explícita; ele não altera gates nem reescreve o ADR-0017.

## Decisão

1. Marcar o M4 como **PULADO** no roadmap: não é `CONCLUÍDO` e não há GO de
   produto. O estado técnico (teardown, pipeline DRM, métricas, harnesses e
   série de patches) fica preservado para uma retomada futura.
2. **Não alterar** SPEC 6.3, ADR-0017 nem qualquer gate. Os valores medidos
   (41,69/41,62 ms e 45,66/45,58 ms) permanecem como reprovação registrada, não
   como número aceito ou meta atingida.
3. OQ-9 (latência) e OQ-8 (prova seq-based em Intel/AMD) permanecem como
   pendências humanas. Nesta fase: nenhuma nova run NVIDIA, nenhuma sonda
   Smithay e nenhuma sequência sintética.
4. Iniciar o M5 pelo spike S5 — snapshots somente leitura dos serviços de
   sistema na máquina real, conforme a seção 8 do spec. Serviço ausente vira
   `supported: false`, nunca erro; `status` sempre
   `'loading' | 'ready' | 'unavailable'` (SPEC 7.3).
5. A ordem do roadmap é preservada formalmente: o pulo é uma decisão humana
   explícita, registrada aqui, e substitui o "fechar M4" como condição para
   iniciar o M5. Nenhuma etapa é marcada como concluída sem evidência.

## Alternativas

- **Retomar o M4 agora** (decidir gate, pause/resume e seq-based): rejeitada
  neste momento; o humano optou por seguir para a próxima fase.
- **Marcar M4 GO pelo aceite visual**: rejeitada; a SPEC 6.3 define gate
  quantitativo e o p95 medido o reprova.
- **Elevar o gate commit→present para ~46 ms**: rejeitada; seria maquiagem e
  mudaria decisão humana anterior sem novo ADR de gate.
- **Avançar para M5 sem registro do destino do M4**: rejeitada; R5 e o próprio
  ADR-0020 exigem ADR e decisão explícita.

## Consequências

- `docs/ROADMAP.md`: M4 passa a `PULADO POR DECISÃO HUMANA — NÃO GO`; M5 passa a
  `EM ANDAMENTO` com o S5 como primeira tarefa.
- `docs/OPEN-QUESTIONS.md`: OQ-9 fica respondida pelo pulo (sem fechamento do
  gate); OQ-8 continua pendente.
- Nenhuma alegação de produto GO é feita sobre o M4. Reparações de latência e a
  prova seq-based exigem novo ADR humano antes de qualquer trabalho autônomo.
- O S5 segue o regime R1/R9: nenhuma API de crate externo (por exemplo `zbus`)
  entra no código sem fonte consultada na versão do `Cargo.lock` e entrada no
  `docs/API-LEDGER.md` com `arquivo:linha`.
