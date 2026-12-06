# ADR-0001: Leitura da restrição 1 — janelas de clientes na cena web

Status: **ACEITO** (decisão do humano, 2026-12-05; gate G1; SPEC 2.1)
Decisão registrada: leitura conservadora + rota A; exceção script/layout
limitada a 400 linhas; preferir gancho DOM reusando o caminho canvas —
elemento dedicado só se canvas-reuse for insuficiente (nesse caso, parar e
voltar para aprovação de orçamento).
Informado por: spike S4a (`docs/spikes/S4a/REPORT.md`, 2026-12-05)

> **Nota (2026-12-05, ADR-0010):** a consequência "S4b só começa com este
> ADR aprovado + issue upstream aberta (SPEC 5.1)" está **subscrição
> parcial**: issues upstream são proibidas; S4b começa com este ADR
> aprovado + patch local (`third_party/servo` + série `patches/servo/`).
> Ver `docs/adr/0010-patches-locais-sem-upstream.md`.

> **Nota (2026-12-06, ADR-0012):** a cláusula de orçamento de 400 linhas
> desta decisão foi **emendada** pelo ADR-0012 para **600 linhas de Rust por
> patch set, por projeto de referência**, medida por
> `git diff --shortstat <pin> HEAD -- '*.rs'` em `third_party/<projeto>`.
> O texto histórico abaixo é preservado; áreas permitidas, a exceção mínima
> de `script`/`layout` e a proibição de fork profundo permanecem.
> Ver `docs/adr/0012-orcamento-600.md`.

## Contexto

A restrição 1 ("sem hole-punch") tem, na SPEC 2.1, duas leituras possíveis:

1. **Conservadora (atual, vigente):** janelas de clientes Wayland são
   texturas dentro do display list do WebRender; nada de moldura em Rust com
   buraco, nem página com regiões transparentes sobre composição feita em
   Rust.
2. **Camadas com descritor de efeitos:** o Rust compõe camadas de clientes
   e a web descreve efeitos (raio, opacidade, transform) sobre elas — o
   cliente nunca é desenhado "atrás de um buraco" na página, mas a cena web
   deixa de ser o único compositor.

A pergunta prática do S4a foi: a leitura conservadora é implementável sem
fork profundo do Servo?

## Evidência (S4a, verbatim com arquivo:linha no ledger)

- O mecanismo de imagem externa do WebRender existe e tem **três
  implementadores** no Servo (WebGL, Media, WebGpu); o embedder de hoje não
  enxerga esse caminho (`components/servo/lib.rs:82` reexporta só
  render contexts).
- O caminho completo `ImageKey` → display list → `push_image` →
  `ExternalImageSource::NativeTexture` está mapeado, com precedente de
  importação de textura em `WebGLExternalImages::lock_swap_chain`
  (`components/paint/webrender_external_images.rs:42-56`).
- A origem dos pixels (dmabuf de cliente Wayland) tem importação EGL pronta
  no Smithay (`backend/egl/display.rs:135`, `renderer/glow.rs:7`) — sem
  readback.
- Rotas B e C são NO-GO (surfman 0.14.0 sem dmabuf; media exigiria decoder
  falso). A rota A exige patch em `components/shared/paint` +
  `components/servo` (áreas permitidas) **mais** um gancho mínimo em
  `script`/`layout` (exige este ADR; ~200-400 linhas no total).

## Decisão proposta

Adotar a **leitura conservadora** (1) como definição de arquitetura, com a
rota A do S4a como plano de implementação: patch mínimo e upstreamável no
Servo (handler de imagem externa do embedder + gancho DOM mínimo), nunca
hole-punch, nunca readback. O gancho em `script`/`layout` é a exceção
explicitamente aprovada por este ADR, limitada ao orçamento de 400 linhas
(da restrição 2); exceder exige revisão deste ADR.

## Alternativas

- **Camadas com descritor de efeitos (2):** muda o modelo de composição,
  adiciona um compositor paralelo em Rust e enfraquece "política na web".
  Só faz sentido se a rota A for NO-GO — não é.
- **Esperar upstream nativo do Servo:** sem prazo; o projeto inteiro para.
- **Hole-punch temporário "de demo":** proibido pela restrição 1 e pela R3.

## Consequências

- S4b só começa com este ADR aprovado + issue upstream aberta (SPEC 5.1).
- O patch do Servo vira manutenção local em `third_party/servo` até ser
  aceito upstream (ADR-0004); cada atualização de pin do Servo revalida o
  patch.
- Riscos herdados do S3 (contexto GL compartilhado) viram pré-requisito do
  S4b (registrado no ROADMAP).
- Se o humano escolher a leitura 2, este ADR é reescrito e o S4a é
  refeito para o novo alvo.