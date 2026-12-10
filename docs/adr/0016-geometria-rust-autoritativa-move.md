# ADR-0016 — Manter geometria autoritativa no Rust após o spike de fluidez

Data: 2026-12-10 (UTC) · Decisor: agente, executando a decisão humana do ADR-0015 (escolher por evidência de fluidez) · Status: **ACEITO**.

## Contexto

O dono pediu o feel do domicile: cursor travado 1:1 à titlebar, visual no ritmo do ponteiro, sem esperar redraw do cliente; custo de patch não é restrição. O ADR-0015 abriu orçamento e exigiu um spike comparativo:

- A: Rust-autoritativo + push same-frame + `translate3d` + sem configure no move;
- B: CSS/layout-autoritativo no Servo, com `left/top` e configure paced.

`docs/MOVE/FEASIBILITY.md` mostrou que o Servo pinado não tem binding de transform por elemento: WebRender 0.70.1 suporta propriedades dinâmicas, mas o Servo só as usa para pinch-zoom da WebView inteira (T2: uma WebView para o desktop). A ponte caixa→configure disponível é o RPC explícito do JS. Não foi usado Chromium.

`docs/MOVE/REPORT.md` contém a medição com cliente Wayland real, 40 amostras, input do host isolado:

| Modelo | p50 | p95 | offset p95 | escritas de layout | configures |
|---|---:|---:|---:|---:|---:|
| B (CSS `left/top` + configure) | 15,85 ms | 17,45 ms | 0 px | 82 | 41 |
| A (titlebar `translate3d`) | 4,94 ms | 5,35 ms | 0 px | 0 | 0 |
| A (handoff SSD) | 4,87 ms | 5,72 ms | 0 px | 0 | 0 |

Gate: p95 ≤ 16,67 ms. B reprova; A aprova com folga. B também executou 41 configures e 82 escritas de geometria CSS no mesmo intervalo; A executou zero de ambos.

## Decisão

**Manter a SPEC 5.2 e o ADR-0001:** posição e tamanho pertencem ao `WindowModel` no Rust. A titlebar React continua propondo geometria por RPC; o push entra antes do pump; durante o grab o visual acompanha por `translate3d`; mudança só de `x/y` não configura o cliente.

Não há ADR de geometria CSS-autoritativa. O ADR-0015 não foi consumido: nenhum patch novo no Servo; a série permanece `590 insertions(+), 36 deletions(-)` sobre 11 arquivos, com `third_party/servo` limpo (integridade em `docs/evidence/MOVE/integrity-final.txt`).

O resize com stretch **foi medido** no caminho existente de imagem externa: com o cliente retendo commits, a caixa passou a 480×340 e o canvas acompanhou sem nenhum commit novo. Isso não altera a autoridade da geometria.

## Alternativas rejeitadas

- **Adotar B apesar de p95=17,45 ms:** rejeitado; não entrega o gate e perturba o cliente com configures a cada movimento.
- **Adotar B por "ser como o domicile":** rejeitado; o mecanismo do domicile depende de cc/viz do Chromium, que o dono excluiu. O análogo do Servo exigiria binding por elemento em `layout`/`script`, sem evidência de que superaria A.
- **Abrir mão do gate para favorecer uma arquitetura:** rejeitado; a decisão do dono foi fluidez medida, não pureza.

## Consequências

- Implementação mantida em `crates/shellkitd`, `crates/shellkit-compositor`, `crates/shellkit-web` e no bundle React; titlebar medida pela web e registrada no roteador por `windows.setTitlebarHeight`.
- `xdg_toplevel.move/resize` usa o mesmo controlador do shell; resize não muda tamanho por pedido do cliente.
- Pacing de configure (3 seriais, coalescência, 500 ms) fica como preparação para resize; não é casamento commit↔configure.
- Se no futuro aparecer evidência de que um binding por elemento no Servo supera A sem regressions, novo ADR com números poderá revisar esta decisão.
- O ADR-0013 volta a valer para o trabalho corrente: sem novos patches no Servo até decisão humana explícita.
