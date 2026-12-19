# M5 Fase 1 — aceite de notificações na tty3 (2026-12-19, 02:49)

Log bruto: `docs/evidence/M4/tty-20261219-024906.log` (+ `.metrics.json`).
Binário testado: `8094df318f5a79019ed3dee9c1440a2bb38323213e2022f35938bdd32e16db9b`.
Pré-condição satisfeita: GNOME deslogado; `org.freedesktop.Notifications` foi
tomado pelo shellkit.

## Evidência bruta

```
46:[02:49:11] SHA256 do binário: 8094df318f5a79019ed3dee9c1440a2bb38323213e2022f35938bdd32e16db9b
80:[m5] notifications server: owned=true
81:[m5] tray watcher: owned=true
82:[shellkit-services] portal backend: owned=true
83:[m5] settings portal boot: scheme=Some("dark")
102:[m5] service domain published: notifications value={"list":[],"dnd":false}
3099:[m5] notifications latency ms=1
3100:[m5] service domain published: notifications value={"list":[{"id":1,"app_name":"notify-send","title":"oi","body":"","icon":null,"actions":[],"time":1797659375271}],"dnd":false}
7641:[m5] service domain published: notifications value={"list":[],"dnd":false}
```

Latência real do `Notify` (epoch ms no registro) até a publicação via
`state.set`: **1 ms**. Limite: 300 ms. O domínio `notifications` publicou com
o conteúdo real do `notify-send` ("oi") e depois limpou a lista.

`grep '\[m5-svc\] dominio=total'` nesta run: 20 ciclos, 11,58–23,30 ms (o
primeiro inclui a abertura da conexão de sessão); zero publicações com
`value=null`. Nenhum bloco de 50 s.

## Correção de diagnóstico depois da run (commit `a2bbc177`)

As linhas seguintes do mesmo log (`latency ms=2031`, `5043`, …, `32153`)
**não são latências**: o log estava antes do dedupe e imprimia a idade da
notificação a cada ciclo de 3 s, mesmo sem publicação nova. Agora o log fica
depois do `if current.get(domain) == value { continue; }`; teste
`service_update_publica_state_set_por_dominio` reforçado para exigir exatamente
um `state.set` quando a mesma leitura chega duas vezes. Nenhuma mudança de
comportamento de publicação — apenas diagnóstico e teste.

Binário resultante: `a2bbc177102d6fe5f445270bf477158558dd0535aa6e2b0f0741a4504b60565b`.
O aceite de 1 ms foi medido com o binário imediatamente anterior; a diferença
é somente a posição do `log!`.

## Aceite

- `notify-send` → `state.set` em **1 ms** (evidência de log).
- **Aceite visual do dono: "Sim, apareceu"** — notificação visível no Quick
  Settings nesta run.
- Critérios de latência do M5: primeiro domínio < 1 s, todos < 5 s, zero
  domínios `null` por timeout — fechados em
  `docs/evidence/M5/fase1-final-tty-validation-20261219.md`.
- Portais/áudio sem regressão observada; Fase 2 (apps GTK4/Qt) segue com a
  investigação estática e o A/B físico **NÃO EXECUTADO** — fora deste aceite.
