# ADR-0011: Gate de memória — janela de warm-up, teto empírico e re-medição de produto

Status: **ACEITO (2026-12-05, decisão humana)** · Emenda a SPEC 6.4 · Substitui
a leitura literal de "RSS estável desde t=0" adotada até o S3.

## Contexto

O soak limpo do S3 (`docs/evidence/S3/soak-60min-clean.log`, 3600 s, `exit=0`,
processo único) mediu: RSS 200 328 → 445 636 kB, média 434 715 kB em
1800–3600 s, inclinação de 2,618 MB/h na última meia hora, **zero quedas em
719 amostras**, fds 43→43, 224 430 eventos, 0 gaps. A curva estabiliza em
~435 MB após ~30 min, mas cresce monotônicamente até lá. A SPEC 6.4 pede
"RSS e contagem de fds estáveis, sem tendência monotônica de crescimento";
interpretada literalmente desde t=0, a medição é PARCIAL (não PASS, não leak
ilimitado). A OQ-6 registrou a dúvida; o humano decidiu não exigir
estabilidade literal desde o início.

O cenário medido é de pior caso: long-poll contínuo a 60 ev/s, enquanto o
ADR-0006 tornou o **push primário** e o long-poll apenas re-sincronização após
gap. O gate de produto da SPEC 6.4 (RSS de `shellkitd` + processos do Servo)
não pode ser fechado agora porque `shellkitd` ainda não existe.

## Decisão

A regra do gate de memória passa a ser:

1. **(a) Janela de warm-up:** os primeiros ~30 min podem subir; não é exigida
   estabilidade literal desde t=0.
2. **(b) Pós-warm-up:** a curva deve ser plana dentro de tolerância —
   **inclinação ≤ ~3 MB/h** e **sem subida sustentada além do platô + margem**.
3. **(c) Teto do harness de referência:** platô medido + margem ≈ **500 MB**
   (platô ~435 MB observado no S3). Teto é do harness de referência, não
   limite de produção.
4. **(d) Gate de produto:** a SPEC 6.4 deve ser **re-medida em RELEASE**, com
   **push primário (ADR-0006)** e **carga realista**, quando existir
   `shellkitd`. O número de produção vira teto absoluto por novo ADR, com a
   primeira medição real — não por estimativa.

O ADR-0006 permanece em vigor: push primário, long-poll só re-sincronização.
Nada aqui autoriza readback, `glFinish` escondido ou redução de carga para
maquiar medição.

## Alternativas consideradas

- **Exigir estabilidade literal desde t=0:** rejeitada. O soak mede
  long-poll sintético a 60 ev/s, que o ADR-0006 tornou caminho secundário;
  reprovar um gateway de produto com carga que o produto não usa não agrega
  evidência.
- **Patch local no Servo para forçar GC/collect imediato (ADR-0010):** adiado.
  Não há evidência de vazamento ilimitado (fds Δ0, platô claro); o custo de
  manter um patch de motor não se justifica sem medição de produto.
- **Reduzir a carga ou a resolução do soak para "passar":** proibido —
  maquiar medição (SPEC 6.3/6.4).

## Consequências

- O soak limpo do S3 deixa de ser um bloqueio: é enquadrado como **warm-up
  limitado + platô dentro da tolerância** (2,618 MB/h ≤ ~3 MB/h); o veredito
  PARCIAL do relatório é mantido como descrição honesta da curva, não como
  reprovação do gate.
- O gate de produto da SPEC 6.4 continua **aberto** até `shellkitd`; quando
  medido, usa RELEASE e carga realista, não o harness sintético.
- Prova em `docs/evidence/S3/clean-analysis.txt` e
  `docs/evidence/decisoes-humanas-2026-12-05.txt`.
- Se o gate de produto falhar com esses critérios, a resposta é patch local
  (ADR-0010) ou nova decisão humana — nunca rebaixamento de regra sem ADR.
