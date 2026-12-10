# ADR-0015 — Orçamento aberto para o spike decisivo de fluidez de move/resize

Data: 2026-12-10 (UTC) · Decisor: **dono do projeto (humano)** · Status: **ACEITO** · Emenda os ADRs 0012 e 0013 somente para esta tarefa.

## Contexto

O comportamento alvo é o de `referecias/domicile` @ `ec60250600c9ef1529157184939dd8f70502c6c2`: o drag acompanha o ponteiro 1:1 na titlebar, a caixa CSS dirige o visual na thread do compositor, o cliente é notificado por configures paced e o resize pode usar o último frame esticado sem esperar o redraw. O requisito de produto é **fluidez/eficiência**, não economia de patch.

O Servo está pinado em `b58f3fe6cd17713d80fa1d04bc96c9d4e8072039` e a série atual mede `590 insertions(+), 36 deletions(-)` (11 arquivos). Sob o ADR-0012 restam 10 linhas; o ADR-0013 proibia novos patches. Não há evidência, no Servo pinado, de que o modelo CSS-autoritativo do domicile caiba nessa folga. Decidir por custo ou pureza arquitetural não é aceitável: é preciso medir os dois modelos.

## Decisão

1. Para o spike decisivo de move/resize, **o número de linhas deixa de ser critério de bloqueio**. Um patch grande no Servo é autorizado se a consulta às fontes pinadas (R1/R9) mostrar que ele é necessário para testar o modelo CSS-autoritativo. A autoridade da geometria **não muda por esta decisão**: só muda por ADR posterior com números de fluidez.
2. A medição continua obrigatória e é registrada antes e depois de cada mudança em `third_party/servo`, com:
   `PIN=$(git -C referecias/servo rev-parse HEAD); git -C third_party/servo diff --shortstat "$PIN" HEAD -- '*.rs'`.
3. Mudanças em `script`/`style`/`layout` deixam de ser automaticamente vetadas para este spike, mas precisam ser mínimas, registradas no `docs/API-LEDGER.md` com `arquivo:linha` da fonte pinada e acompanhadas da evidência que as justifica.
4. A série versionada em `patches/servo/` permanece a fonte da verdade; `referecias/` continua somente leitura. Nenhum issue, PR ou contato upstream (ADR-0010).
5. **Não** são autorizados por este ADR: hole-punch, readback de pixels no caminho de apresentação, screenshot/demo falso, nem apresentar latência simulada como prova real.
6. O spike termina com GO/NO-GO/PARIAL e evidência bruta. Se nenhum modelo entregar o alvo, o agente para e reporta opções ao humano; não escolhe por custo.

## Contexto alternativo

O ADR-0013 continua correto para S6/P1, que não precisavam de patch. Ele é emendado apenas para a tarefa atual: a proibição de novos patches não se aplica ao spike decisivo aqui autorizado. O ADR-0012 continua correto para spikes anteriores; seu teto não é usado para rejeitar este spike.

## Alternativas rejeitadas

- **Manter 590/600 e descartar o modelo (b) sem teste:** rejeitada. Não produziria evidência e escolheria por custo.
- **Adotar CSS-autoritativo imediatamente, sem comparar:** rejeitada. O dono exigiu evidência de fluidez antes da mudança de autoridade.
- **Fazer fork profundo permanente sem série upstreamável:** rejeitada. Custo aberto não elimina a disciplina de patch local em forma (ADR-0004/0010).
- **Relaxar readback/hole-punch para "fazer funcionar":** rejeitada; continuam sendo bugs de arquitetura.

## Consequências

- O patch Servo poderá crescer além de 600 linhas durante este spike; toda mudança será exportada como série e medida.
- O ledger ganhará entradas das APIs descobertas, inclusive as usadas no patch.
- A decisão final de autoridade virá em novo ADR, ancorado em offset, p95, ausência de slide e resize com stretch medidos nos dois modelos.
- O `docs/STATE.md`, `docs/ROADMAP.md` e este ADR serão atualizados com o veredito; commits pequenos e push ao final.

## Evidência da decisão

`docs/evidence/adr-0015-orcamento-fluidez.txt` contém SHAs, comandos e saídas brutas no ato da decisão.
