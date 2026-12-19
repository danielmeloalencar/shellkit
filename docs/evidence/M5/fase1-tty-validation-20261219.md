# M5 Fase 1 — revalidação na tty3 (2026-12-19, 02:33)

Log bruto: `docs/evidence/M4/tty-20261219-023355.log` (+ `.metrics.json`).
Binário: `51929a7145b2212af974a37e53910029847d9a88a428bd3241db69338c99bfb1`
(confere com o `SHA256 do binário` do launcher na linha 46). Sem sudo.

## O que PASSOU

- `[m5] notifications server: owned=true`, `tray watcher: owned=true`,
  `portal backend: owned=true`, `audio watcher: pactl subscribe ativo` (77-81).
- `[m5] settings portal boot: scheme=Some("dark")` na linha **82**, antes da
  primeira publicação de domínio (101-107) — Fase 1f confirmada no boot.
- Primeiro `collect()`: `total ms=81.854415`; todos os domínios < 81 ms
  (linhas 83-100). Não há mais bloco de 50 s: `bluetooth ms=76.66`.
- `state.set` por domínio aparece na sequência (`connectivity`, `wifi`,
  `power`, `theme`, `notifications`, `tray`, `audio`) — Fase 1d confirmada.

## O que FALHOU (evidência contradiz a hipótese de que a Fase 1 bastava)

| Ciclo | `total ms` | domínio culpado | efeito |
|---|---:|---|---|
| 1 | 81,9 | — | ok |
| 2 | 1.268,3 | `audio ms=1.253,3` | dentro de 5 s, mas 15× o sadio |
| 3 | **23.044,0** | `audio ms=23.032,1` | `connectivity`/`wifi`/`power` publicados **`null`** (4087-4089) |

Causa: `read_audio()` é **síncrono** (`pactl`) e rodava dentro do único
`zbus::block_on`. Enquanto ele bloqueava, o executor não polia os `oneshot`
dos timers de 2 s — quando voltou, todos os outros domínios estouraram juntos
e viraram `unavailable`/`null`. O timeout por domínio, sozinho, não resolve
leitura bloqueante.

As notificações do dono (`notify-send` "oi" em `1797658469468` = 05:34:29 UTC,
"oi2" em 05:34:34, "oi2dead" em 05:35:18) só aparecem publicadas nas linhas
4091/4807/6147/11056. Sem timestamp por linha no log do launcher não dá para
afirmar o atraso exato, mas a publicação coincide com o fim do ciclo de 23 s —
portanto **< 300 ms NÃO ficou provado**.

## Correção aplicada depois desta run (commit `3500fb6`)

- `blocking()` em `crates/shellkit-services/src/lib.rs`: `pactl`, `gsettings`,
  sysfs e XDG passam a rodar em **thread comum** (não runtime novo) e entram
  no `join!` por `oneshot`. Agora o timer de 2 s é polido mesmo com `pactl`
  travado; teste `leitura_bloqueante_nao_trava_os_outros_dominios` verde.
- `[m5] notifications latency ms=<delta>` em `publish_service_update`: delta
  real entre o `time` do `Notify` e a publicação na web, para medir o critério
  de < 300 ms na próxima run.
- Medição local pós-correção: `total ms=13,15` (nenhum domínio acima de 12 ms).
- Novo binário: `8094df318f5a79019ed3dee9c1440a2bb38323213e2022f35938bdd32e16db9b`.

## Veredito desta run

**PARCIAL**: boot, guarda de nome, paralelismo e portal desde o boot provados;
**regressão de latência encontrada e corrigida**, mas a revalidação da correção
(estabilidade do áudio, nenhum domínio caindo a `null`, `notifications latency
ms` < 300) está **NÃO EXECUTADA**. Não marcar M5 como fechado.
