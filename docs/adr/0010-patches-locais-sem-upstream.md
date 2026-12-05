# ADR-0010: Patches locais, sem submissão upstream

Status: **ACEITO** (decisão do humano, 2026-12-05)
Informado por: decisão direta do humano nesta data; contexto em ADR-0001
(rota A), ADR-0004 (local dos patches) e SPEC 5.1.

## Contexto

O fluxo anterior (ADR-0004 item 5; SPEC 5.1 rota A item 3; relatório do S4a)
previa abrir issue/discussão em `servo/servo` antes de codar e enviar patches
a montante. O humano decidiu encerrar essa via: **nenhum contato upstream**.
A issue servo/servo#50537, aberta pelo agente em 2026-12-05, foi retirada
(fechada + corpo substituído por aviso de retirada; evidência:
`docs/evidence/S4a/issue-withdrawn.txt`). Nenhum novo issue foi aberto para
explicar e nenhum comentário foi feito além do necessário.

## Decisão

1. **PROIBIDO** abrir issue, PR ou qualquer contato upstream em
   `servo/servo` ou `smithay` (e, por extensão, em qualquer projeto de
   referência pinado).
2. Todos os problemas são resolvidos com **patches locais**:
   `third_party/<projeto>` (clone no SHA pinado, branch `shellkit/patches`)
   + série exportada em `patches/<projeto>/` (ADR-0004 permanece válido
   quanto ao local e ao fluxo de exportação).
3. Os patches devem ser **upstreamáveis em forma** (pequenos, sem hacks
   locais, mensagem de commit decente) — **sem submissão**. A forma
   upstreamável é disciplina de qualidade, não promessa de envio.
4. A restrição 2 continua valendo integralmente: orçamento orientativo de
   400 linhas de Rust por patch set e mudanças em `script`/`style`/`layout`
   só com ADR (ADR-0001 fixou a exceção ≤ 400 linhas para o gancho DOM da
   rota A). **Patch local pequeno não é fork profundo** — a restrição 2
   nunca proibiu patch local; proibia fork profundo como plano A.
5. Consequência aceita pelo humano: **manutenção local do patch a cada
   atualização de pin** (revalidar/rebasear a série sobre o novo SHA, com
   `tools/api-check.sh --verify-ledger` e reaplicação da série; ADR-0004
   itens 3-4). **MPL-2.0 segue valendo** nos arquivos patchados do Servo
   (arquivo derivado permanece MPL-2.0; ADR-0002 não muda).

## Escopo da emenda (o que deixou de exigir upstream)

- `docs/SPEC.md`: restrição 2 (tabela da seção 2), seção 5.1 rota A item 3
  ("aceitação upstream plausível: abrir issue ou discussão") e linha S4a da
  seção 11 ("plano de upstream") passam a exigir patch local, sem
  issues/PRs upstream ( este ADR).
- `AGENTS.md`: passa a dizer "patch local, sem issues/PRs upstream
  (ADR-0010)".
- `docs/spikes/S4a/REPORT.md`: a seção "plano de upstream" deixa de exigir
  issue upstream; registra a retirada da #50537.
- `docs/spikes/S4a/upstream-issue.md`: marcado **RETIRADA** (mantido como
  registro histórico do que foi publicado).
- `docs/adr/0001` e `docs/adr/0004`: notas de subscrição parcial apontando
  para este ADR (ADRs aceitos não são reescritos; apenas marcados).

## Alternativas

- **Manter a via upstream (issue + PR):** rejeitada pelo humano — contato
  upstream proibido; o projeto não depende de aceitação externa para andar.
- **Fork remoto publicado como dependência:** possível no futuro sem
  contato com o projeto original (fork próprio), mas fora do escopo atual;
  o fluxo ADR-0004 (third_party/ + patches/) já cobre a necessidade.

## Consequências

- S4b (e qualquer ajuste em Servo/Smithay) usa apenas patches locais; o
  critério de parada da SPEC 5.1 não inclui mais "aceitação upstream".
- Atualização de pin do Servo/Smithay custa rebase/revalidação da série
  local (custo aceito; automatizável).
- Risco assumido: melhorias que o upstream farão não chegam como
  "nosso patch aceito"; a série local é a fonte da verdade das mudanças.
- Nada neste ADR altera licença (ADR-0002) nem a leitura da restrição 1
  (ADR-0001), exceto no ponto da exigência de issue upstream.