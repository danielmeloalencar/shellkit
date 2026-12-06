# ADR-0003: Topologia de `WebView` — único `WebView` cobrindo o espaço virtual das saídas

Status: **ACEITO (2026-12-05, decisão humana; G2 fechado)** — proposto pelo
agente no S3 e aprovado pelo humano, com condição de reversão registrada abaixo.

## Contexto

A SPEC 4.4 deixa a topologia em aberto: "um `WebView` por saída versus um
único `WebView` cobrindo o espaço virtual das saídas". Trade-offs declarados
no spec:

- **T1 (um por saída):** custo de render do shell se multiplica pelo número
  de saídas; painéis/janelas que atravessam duas saídas exigem árvores
  coerentes sincronizadas por `seq`.
- **T2 (único):** é preciso recortar uma cena grande por saída, mas some a
  sincronização.

O S3 deveria medir as duas com 2 saídas de resoluções diferentes. **Limitação
de plataforma medida (não suposta):** winit 0.31.0-beta.4 não suporta múltiplos
event loops por thread ("constructing multiple event loops is not supported",
`winit/src/event_loop.rs:48`), e o backend winit do Smithay cria um event loop
por janela — duas janelas no mesmo processo são impossíveis hoje. O harness de
topologia (`crates/shellkit-web/examples/s3-topology.rs`) usa então um **proxy
fiel do custo que importa** (Servo/WebRender por WebView): uma janela 1280x800
dividida em duas "saídas" de resoluções diferentes (A=800x800, B=480x800), com
T1 = dois WebViews/dois contextos EGL compartilhados/duas texturas e T2 = um
único WebView 1280x800/uma textura, mesma página (animação CSS), mesmo frame
clock, mesma janela, 30 s por modo. O recorte por saída (T2) é barato por
construção: `render_texture_from_to` aceita sub-retângulo de origem (provado
nos dois harnesses).

## Evidência (S3, `docs/evidence/S3/topology-t1.log` / `topology-t2.log`)

Condições: release, NVIDIA GLES 3.2, soak de memória do M2 rodando em
background nas DUAS medições (mesmas condições — a comparação é justa; o
absoluto de RSS carrega o soak).

| métrica (30 s, 60 Hz) | T1: 2 WebViews | T2: 1 WebView |
|---|---|---|
| submits (loop de apresentação) | 1777 | 1773 |
| jitter p50 / p95 / p99 (ms vs 16.667) | 0.03 / 0.12 / 1.69 | 0.01 / 0.25 / 1.89 |
| frames tardios (>25 ms) | 4 | 12 |
| RSS baseline pós-load | 263 876 kB | 193 900 kB |
| Δ RSS na medição | +20 176 kB | +12 496 kB |
| frames pintados (delegate) | 3554 (2×~59 fps) | 1773 (~59 fps) |

Leitura:

1. **Jitter é equivalente** entre as topologias (p99 < 2 ms nas duas;
   diferenças são ruído). O custo de render por frame NÃO é decisivo nesta
   escala — WebRender faz damage tracking, e a cena do shell é maiormente
   estática.
2. **O segundo WebView custa ~70 MB de RSS baseline** (263.9 − 193.9 MB:
   pipeline Servo + WebRender + painter por WebView) e ~25% a mais de
   crescimento sob animação dupla. Em um desktop com N saídas, T1 multiplica
   esse custo; T2 paga uma vez.
3. **Sincronização:** T1 exige árvores coerentes por `seq` para conteúdo que
   atravessa saídas (complexidade real de produto); T2 não exige — uma cena,
   recortada por saída.
4. **Mirror/single output:** T2 cobre `useOutputs(single/mirror/extend)` com
   um só caminho de render (mirror = mesma textura nas duas saídas, sem
   segunda cena). T1 desperdiçaria uma cena inteira em mirror.

## Decisão

**T2 adotado: um único `WebView` cobrindo o espaço virtual das saídas**, com
recorte por saída no Smithay (`render_texture_from_to` com sub-retângulo de
origem, já provado no S3). Decisão humana de 2026-12-05. Consequências:

- O Rust (Smithay) mantém o frame clock de cada saída e o scanout por saída;
  um único `RefreshDriver` do Servo é alimentado por qualquer vblank (a cena
  unificada atualiza na taxa máxima; cada saída apresenta o último recorte).
- Janelas/painéis que atravessam saídas funcionam sem sincronização `seq`.
- Custo de memória por saída adicional ≈ 0 (vs ~70 MB por WebView em T1).
- Risco aceito: isolação de falha — um crash do shell derruba todas as saídas
  (mitigação já prevista: UI de emergência + reinício do shell, SPEC P1/P2).

## Limitação da evidência (registrada por decisão humana)

A medição do S3 é um **proxy de uma janela dividida em duas regiões**, não duas
saídas físicas: o winit 0.31-beta não permite dois event loops na mesma thread
(`winit/src/event_loop.rs:48`). O proxy mede o custo de render por WebView
(Servo/WebRender) e o recorte por sub-retângulo, mas **não mediu vblank físico
de duas saídas** — em particular não cobre taxas de refresh heterogêneas nem
dessincronia de apresentação entre monitores. Este é o ponto que a condição de
reversão abaixo endereça; a decisão foi aceita com essa limitação explícita.

## Alternativas consideradas

- **T1 (um WebView por saída):** aceita custo de ~70 MB por WebView e exige
  sincronização por `seq` para conteúdo que atravessa saídas; descartada
  porque o jitter medido é equivalente e o custo de memória se multiplica.
- **Híbrido (cena única + WebViews auxiliares por saída):** descartado por
  adicionar o custo de T1 sem eliminar a sincronização; não há evidência de
  ganho no proxy do S3.
- **T2 (adotado):** uma cena recortada por saída, sem sincronização de
  árvores; custo por saída adicional ≈ 0, com a limitação de evidência
  registrada acima.

## Condição de reversão (acordada com o humano em 2026-12-05)

**Revalidar no M4 com DRM multi-saída real.** Se, no compositor real, o recorte
por saída custar caro ou houver dessincronia entre saídas, **revisitar a
topologia por novo ADR** (não reverta este ADR silenciosamente — R5). O proxy
do S3 não é evidência suficiente para fechar a questão do vblank físico.

Condições adicionais que também exigem revisão por ADR:

- Produto exigir **conteúdo independente por saída** (cada monitor com sua
  própria cena de shell, não recortes de uma cena) → T1, aceitando o custo de
  ~70 MB/saída + sincronização por `seq`.
- Saídas com **taxas de refresh heterogêneas** onde o pacing unificado degrad
  perceptivelmente uma saída → medir de novo com 2 saídas físicas (exige
  multi-event-loop no winit — upstream/patch, ou processo separado por saída).
- O soak/medições reais em hardware com 2 saídas físicas mostrarem jitter
  p99 > 16 ms em T2 (o proxy não cobre vblank físico de duas saídas).

## O que este ADR NÃO decide

- Não decide o mecanismo de recorte multi-saída (Smithay, M3+) nem o
  mapeamento de saídas virtuais↔físicas (`useOutputs`, P2).
- Não substitui a medição final com 2 saídas físicas quando o backend winit
  suportar múltiplos event loops (limitação registrada em
  `docs/spikes/S3/REPORT.md`).
