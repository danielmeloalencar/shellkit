# ADR-0004: Local e fluxo dos patches do Servo/Smithay

Status: **ACEITO** (decisão do humano, 2026-12-05; agente propõe, fim do M0)
Decisão registrada: patches em `third_party/` + série exportada em `patches/`.

> **Nota (2026-12-05, ADR-0010):** o item 5 ("Upstream: patches
> upstreamáveis são enviados ao projeto original (issue primeiro)") está
> **subscrição parcial**: envio a montante e issues são proibidos; patches
> permanecem upstreamáveis **em forma**, sem submissão. Itens 1-4 (clone,
> exportação, build, atualização de pin) seguem valendo integralmente.
> Ver `docs/adr/0010-patches-locais-sem-upstream.md`.

> **Nota (2026-12-06, primeiro patch real — S4b):** a decisão em aberto
> ("`third_party/` pode ficar fora do git do shellkit … decidir no primeiro
> patch real") está **tomada**: `third_party/` fica **fora** do git do
> shellkit (`.gitignore`); o clone é recriável de `referecias/` @ pin + série
> `patches/servo/` (comandos em `docs/PINS.md` e
> `docs/evidence/S4b/series-export.txt`). O que sempre entra no git é
> `patches/`, como prevê o item 2 da decisão.

## Contexto

- `referecias/servo` e `referecias/smithay` são **somente leitura** (R9/AGENTS;
  o S0 confirmou na prática: `mach` e `--locked` não podem escrever nessas
  árvores, e o checkout do Smithay nem tem `Cargo.lock` versionado).
- A rota A do S4a exige patch no Servo (~200-400 linhas; SPEC 5.1 e
  restrição 2), e o S3 pode exigir ajustes em Smithay/surfman.
- O spec (seção 3.1) já prevê `third_party/<projeto>` (clone local, branch
  `shellkit/patches`) e `patches/<projeto>/` (série exportada).

## Decisão proposta

Fluxo completo, validado de fora para dentro:

1. **Clone de trabalho:** `third_party/servo` e `third_party/smithay` são
   clones do SHA pinado (SHA registrado em `docs/PINS.md`), na branch
   `shellkit/patches`. Patches são commits git ali.
2. **Exportação:** cada patch vira também um arquivo `.patch` em
   `patches/<projeto>/` (numerados, na ordem), gerado com
   `git format-patch`. É isso que entra no repositório shellkit (diff
   legível em review).
3. **Build:** os builds que usam patch apontam para `third_party/` (com
   `CARGO_TARGET_DIR` externo, como já registrado em `docs/PINS.md`). As
   árvores `referecias/` continuam intocadas e são a autoridade do pin.
4. **Atualização de pin:** ao mover o SHA, `third_party/` é rebaseado sobre
   o novo SHA, a série é reaplicada, `tools/api-check.sh --verify-ledger`
   reconfere o ledger e o relatório de spike/ADR correspondente é atualizado.
5. **Upstream:** patches upstreamáveis são enviados ao projeto original
   (issue primeiro — SPEC 5.1); enquanto não aceitos, permanecem na série
   local. Nada é editado dentro de `referecias/` em hipótese alguma.

## Alternativas

- **Fork direto com permissão de escrita em `referecias/`:** perde a
  separação referência/código, arruína a verificação de SHA e o gate
  `api-check`. Rejeitado.
- **Patch só como `.patch` (sem clone git):** perde histórico/rebase
  natural; o clone em `third_party/` custa pouco.
- **Vender o patch como dependência registry (fork publicado):** possível
  depois; antes exige licença (ADR-0002) e manutenção de fork remoto.

## Consequências

- `third_party/` e `patches/` passam a existir no repositório (hoje
  ausentes); `third_party/` pode ficar fora do git do shellkit (clone é
  recriável a partir de `referecias/` + série) — decidir no primeiro patch
  real (S4b/S3); o que **sempre** entra no git é `patches/`.
- Custo de atualização de pin sobe um pouco (rebase da série); fica
  documentado e automatizável.