# ADR-0012: Orçamento orientativo de patch de 600 linhas de Rust

Status: **ACEITO (2026-12-06, decisão humana)** · Emenda a SPEC 2 (restrição 2) e 2.2, AGENTS.md e ROADMAP.md · Emenda a cláusula de orçamento do ADR-0001.

> Nota de numeração: o número 0011 já está ocupado por
> `docs/adr/0011-gate-memoria-warmup.md` (ACEITO, 2026-12-05). Este ADR é,
> portanto, **0012**. ADRs aceitos não são reescritos: o ADR-0001 recebe
> apenas uma nota de emenda.

## Contexto

O S4b entregou o mecanismo de imagem externa do embedder e o gancho
`canvas-reuse` por atributo `data-shellkit-external-image`, sem elemento
dedicado e sem tocar `layout` (`docs/spikes/S4b/REPORT.md`). O patch set
fechou em **395 inserções / 15 remoções — 395/400 linhas**, ou seja, a 5
linhas do orçamento orientativo anterior (restrição 2, ADR-0001).

A demo ponta-a-ponta com cliente Wayland real (gate G3) e a prova dos
invariantes da SPEC 5.3 (input ≤ 1 px, release/unlock, época por frame,
frame callbacks após present) ainda não rodaram. A integração de um
compositor mínimo, de um cliente instrumentado e da sincronização de
fences pode exigir trabalho no patch set além das 400 linhas. Parar por
uma margem de 5 linhas, ou fatiar artificialmente uma série que é
coerente, não agregaria evidência nem reduziria o risco de fork profundo.

## Decisão

O orçamento orientativo passa de **400 para 600 linhas de Rust por patch
set, por projeto de referência** (Servo e Smithay, medidos
independentemente).

A medição é:

```sh
PIN=$(git -C referecias/servo rev-parse HEAD)
git -C third_party/servo diff --shortstat "$PIN" HEAD -- '*.rs'
PIN_S=$(git -C referecias/smithay rev-parse HEAD)
git -C third_party/smithay diff --shortstat "$PIN_S" HEAD -- '*.rs'
```

A métrica é o número de linhas do `git diff --shortstat` (inserções +
remoções) entre o SHA pinado em `docs/PINS.md` e o HEAD da branch
`shellkit/patches` em `third_party/<projeto>`, restrito a `*.rs`.

**A decisão mantém integralmente:**

- áreas permitidas: `components/servo`, `components/paint` e
  `components/shared/*`;
- `script`/`style`/`layout` somente o gancho mínimo já aprovado no
  ADR-0001 (`data-shellkit-external-image` em `<canvas>`); nada além
  disso sem ADR novo;
- proibido fork profundo (restrição 2); patches locais, sem issues/PRs
  upstream (ADR-0010);
- **estourou 600 → PARAR**: relatório PARCIAL com o diff medido e decisão
  humana por novo ADR. Nunca rebaixar para hole-punch, readback ou demo
  falso para caber no orçamento.

## Alternativas rejeitadas

- **Manter 400 linhas:** forçaria parar no G3 por uma margem de 5 linhas,
  ou fatiar a série de patches de forma artificial — nenhuma das duas
  opções melhora a evidência dos invariantes 5.3.
- **800 linhas ou mais:** aumenta o risco de fork profundo disfarçado de
  série de patches pequenos; 600 mantém a ordem de grandeza de um patch
  upstreamável em forma (ADR-0010).

## Consequências

- Há folga para a demo G3 e para os invariantes 5.3 sem rebaixamento
  arquitetural; a folga é orientativa, não autorização para crescer sem
  necessidade.
- A cláusula de orçamento de **400 linhas do ADR-0001 fica emendada por
  este ADR**; o texto original do ADR aceito é preservado e marcado com
  nota de emenda.
- SPEC.md (tabela da restrição 2, seções 2.2 e 3.1), AGENTS.md
  (restrição 2) e ROADMAP.md (linha do M3 e registro de ADRs) foram
  atualizados com a referência a este ADR.
- Relatórios de spikes e evidências antigas mantêm os números medidos na
  época (395/400); não são reescritos.

## Medição no momento da decisão (2026-12-06)

Comandos executados e saídas brutas (também em
`docs/evidence/adr-0012-orcamento-600.txt`):

```text
$ PIN=$(git -C referecias/servo rev-parse HEAD); echo "PIN_SERVO=$PIN"; git -C third_party/servo diff --shortstat "$PIN" HEAD -- '*.rs'
PIN_SERVO=b58f3fe6cd17713d80fa1d04bc96c9d4e8072039
 9 files changed, 395 insertions(+), 15 deletions(-)

$ PIN_S=$(git -C referecias/smithay rev-parse HEAD); echo "PIN_SMITHY=$PIN_S"; git -C third_party/smithay diff --shortstat "$PIN_S" HEAD -- '*.rs'
PIN_SMITHY=57e69728632a5bff49a1f278d5fc1559e847e57e
fatal: cannot change to '/home/daniel/shellkit/third_party/smithay': Arquivo ou diretório inexistente
Exit code: 128
```

O clone local de Smithay ainda não existe (`third_party/` contém apenas
`servo`; o diretório é recriável a partir de `referecias/smithay` @ pin
conforme ADR-0004). Portanto a segunda medição está **NÃO EXECUTADA**, e
não há patch set local de Smithay: **0 linhas** até que um clone seja
criado por tarefa de patch. Servo está em **395/600**, dentro do novo
orçamento.
