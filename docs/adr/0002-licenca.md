# ADR-0002: Licença do shellkit

Status: **ACEITO** (decisão do humano, 2026-12-05; gate G1; SPEC e OQ-2)
Decisão registrada: Apache-2.0 no código original; patches sob a licença do
destino; exemplos MIT.

## Contexto

- O Servo (pinned em `referecias/servo`) é **MPL-2.0** (arquivos com cabeça
  "This Source Code Form is subject to the terms of the Mozilla Public
  License, v. 2.0"; ver e.g.
  `components/paint/webrender_external_images.rs:1-3`).
- O Smithay (pinned em `referecias/smithay`) é **MIT**.
- O shellkit integra os dois e adiciona código próprio (crates, packages,
  examples). A licença do código original ainda não foi decidida.

## Decisão proposta

- **Código original do shellkit: Apache-2.0** (inclui concessão de patentes
  — relevante porque o projeto toca compositor, gráficos e serviços de
  sessão; Smithay, MIT, é compatível).
- **Patches enviados a montante (Servo, Smithay):** sob a licença do projeto de
  destino (MPL-2.0 para Servo; MIT/compatível para Smithay), mantidos como
  série em `patches/` (ADR-0004).
- **Nenhum código MPL-2.0 do Servo é copiado para crates do shellkit sem
  marcar o arquivo como MPL-2.0** (arquivo derivado permanece MPL-2.0);
  integração por dependência (`cargo` path/git dep) é o caminho padrão.
- `examples/` podem ser MIT (exemplos são conveniência, não mecanismo).

## Alternativas

- **MPL-2.0 para tudo:** compatível com o Servo, mas sem cláusula de
  patentes e menos usual para frameworks de aplicação.
- **MIT puro:** o mais permissivo, mas sem proteção de patentes e com
  atrito maior para contribuir de volta ao Servo.
- **Licença dual (MIT/Apache-2.0):** complexidade sem ganho claro neste
  tamanho.

## Consequências

- Antes do primeiro código de `shellkitd` (M1) o humano precisa fechar a
  escolha (gate G1); até lá, nenhum código de licença ambígua é commitado
  fora de docs/tools (que ficam na licença que o humano escolher).
- Se a escolha for diferente da proposta, este ADR é substituído por um
  novo número (ADRs não são editados depois de aceitos).