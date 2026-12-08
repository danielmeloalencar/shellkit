# ADR-0013 — S6 e P1 sem novos patches no Servo

Data: 2026-12-07 (UTC) · Decisor: agente (opção reversível e sem ampliação de
orçamento) · Status: **ACEITO**.

## Contexto

O gate G3 fechou com GO e a série `patches/servo/0001..0005` mede
`590 insertions / 600` linhas de Rust. A aplicação dos cinco patches em clone
limpo do pin produziu árvore idêntica à de trabalho
(`docs/evidence/S4b-g3/integrity-final-run14.txt`). Restam 10 linhas de folga
sob o ADR-0012.

O próximo trabalho é S6 (input/foco de produção com hit-test da geometria
lógica, sem a inversão manual do demo) e P1 (esqueleto andante). Ambos poderiam
tentar resolver lacunas com novos patches em `third_party/servo`, o que
estouraria o teto ou o consumiria por inteiro sem margem de correção.

## Decisão

**Não acrescentar patches ao Servo em S6 nem em P1.** O trabalho será feito em
`crates/shellkit-*`, `packages/*` e nos compositores/harnesses do próprio
shellkit, usando somente APIs do Servo já presentes na série 0001–0005 e
registradas em `docs/API-LEDGER.md`.

Se S6/P1 exigir comportamento novo dentro de `components/{servo,paint,shared}`
ou qualquer outra árvore de terceiros:

1. **PARAR** antes de editar `third_party/`;
2. registrar a lacuna em `docs/OPEN-QUESTIONS.md` com a API ausente e a fonte
   consultada (R9/R1);
3. pedir decisão humana por **novo ADR de orçamento** — nunca estourar 600 em
   silêncio e nunca relaxar as restrições 1–6 como atalho.

O orçamento permanece 590/600; a medição é refeita a cada mudança em
`third_party/` e qualquer divergência entre série e árvore é tratada como
falha de integridade (verificação final em
`docs/evidence/S4b-g3/integrity-final-run14.txt`).

## Alternativas consideradas

- **Ampliar o teto agora para 650/700:** rejeitada. Não há demanda concreta de
  API do Servo em S6/P1; ampliar sem evidência enfraquece o ADR-0012.
- **Reservar as 10 linhas restantes para "ajustes":** rejeitada. Dez linhas não
  cobrem uma mudança de hit-test real e incentivam decisão sob pressão.
- **Fazer S6 com injeção de eventos no seat e matriz manual do demo:** rejeitada.
  S6 exige geometria/hit-test autoritativa; o demo do G3 não serve como
  implementação de produção.

## Consequências

- S6/P1 precisam ser desenhados dentro das APIs já disponíveis; se o Servo não
  expuser o que for necessário, o spike termina PARCIAL/NO-GO e sobe ao humano.
- A série versionada continua sendo a única fonte da verdade; `third_party/`
  deve ficar com `git status` limpo em relação a `HEAD` da série.
- Nenhuma nova linha de patch é autorizada por este ADR. Ele não modifica o
  limite do ADR-0012 nem autoriza contato upstream (ADR-0010).
