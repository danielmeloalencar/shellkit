# ADR-0019 — Perdas reais por sequência ou por timestamps, com fonte explícita

Data: 2026-12-13 (UTC) · Decisor: humano (resposta à Q1, com complemento) · Status: **ACEITO**.

## Contexto

Shellkit, Smithay e `drm-rs` já encaminham `drm_event_vblank.sequence` sem
alteração. Na NVIDIA, 7.085 page-flips medidos na run `002823` entregaram
`seq=0`; portanto não existe sequência DRM válida para calcular lacunas nesse
driver. Criar uma sequência sintética ou reportar `frames_lost: 0` seria falso.

O humano decidiu validar perdas seq-based em Mesa (VM virtio-gpu ou Intel/AMD)
e, na NVIDIA, oferecer uma alternativa honesta baseada em eventos/timestamps,
rotulada como não sendo sequência.

## Decisão

1. Manter duas contagens independentes desde o primeiro page-flip:
   - **lacuna de sequência DRM:** `sequence.wrapping_sub(previous) - 1`;
   - **intervalos de refresh sem page-flip:** arredondamento da distância entre
     timestamps reais de flips consecutivos pelo refresh da saída, menos um.
2. `frames_lost_source` é obrigatório no JSON:
   - `drm_sequence`: driver forneceu sequência válida;
   - `vblank_timestamp_count`: driver entregou `seq=0` e a contagem é por
     timestamps/refresh;
   - `none`: não há evento DRM (por exemplo nested).
3. `frames_lost` usa a fonte correspondente. Com `seq=0`, não fica mais
   indisponível: reporta os intervalos sem flip medidos por timestamps.
4. `drm_sequence_valid: false` continua declarado na NVIDIA. Nenhuma sequência
   é inventada e nenhuma perda seq-based é reivindicada nesse driver.
5. `jitter_source` permanece separado: `drm_sequence`, `vblank_timestamps` ou
   `none`; a fonte de jitter não é silenciosamente confundida com a de perdas.
6. A prova seq-based deve ocorrer em Mesa. Uma lacuna real controlada deve ter
   delta de sequência e `frames_lost` coerentes. Valores injetados em testes de
   unidade não contam como prova física.

## Definição e limite da alternativa

`vblank_timestamp_count` mede **oportunidades de apresentação sem page-flip**
entre eventos observados. Não mede uma sequência que o driver não entregou e não
deve ser descrito como "perdas por sequência". Pausas de sessão podem produzir
intervalos sem flip e precisam ser lidas no contexto da run; o valor não é
substituído por zero para melhorar o resultado.

## Consequências

- O resumo textual inclui `lost=N (fonte)` e o JSON mantém a contagem e a fonte
  no mesmo objeto por saída.
- Se a sequência deixa de ser válida depois de valores válidos, toda a série da
  saída passa a usar a contagem por timestamps, evitando misturar domínios.
- Wrap de `u32` usa aritmética modular real; zero nunca vira delta artificial 1.
- A limitação NVIDIA e a validação Mesa ficam abertas até a evidência física;
  este ADR não fecha M4 por si só.

## Atualização 2026-12-14 — VM virtio-gpu reprovada para seq-based

A VM Debian/virtio-gpu executou o Shellkit e a alternativa por timestamps, mas
todos os page-flips tiveram `seq=0`. `drmCrtcGetSequence` e `drmWaitVBlank`
retornaram `EOPNOTSUPP (95)`. Logo, ela não satisfaz a prova seq-based prevista
neste ADR. A pendência passa a exigir **Intel/AMD físico**, com driver e critérios
de aceite detalhados na OQ-8 e harness `tools/evidence/mesa-sequence-proof.sh`.
O humano decidiu validar NVIDIA agora com a alternativa por timestamps, sem
aguardar esse hardware e sem declarar a prova seq-based concluída.
