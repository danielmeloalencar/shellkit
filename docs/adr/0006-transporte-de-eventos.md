# ADR-0006: Transporte de eventos da ponte — push por `evaluate_javascript` como primário, long-poll como fallback

Status: **ACEITO** (decisão do agente, 2026-12-05, conforme tabela de
decisões do ROADMAP — decisor de 0006 é o Agente; humano pode vetar até o
fechamento de M1)

## Contexto

A SPEC 6.1 define dois mecanismos candidatos para eventos Rust→JS e manda
medir os dois no S2 antes de escolher (ROADMAP: "escolha em ADR-0006"):

- **(i) push** por `WebView::evaluate_javascript` chamando
  `window.__shellkit.push(<json>)`, coalescido por frame (U+2028/2029
  escapados);
- **(ii) streaming/long-poll** `GET shell://events?since=<seq>`.

## Evidência (spike S2, `docs/spikes/S2/REPORT.md`)

Ambos os mecanismos entregaram **100% dos eventos sem perda** em 30 s a
60 eventos/s (mecanismo i: 1860/1860, gaps 0; mecanismo ii: 1862/1862,
gaps 0). O que diferencia é o custo e a dinâmica de memória (build debug,
run `docs/evidence/S2/s2-harness-run.log`):

| | (i) push por eval | (ii) long-poll |
|---|---|---|
| Perda / gaps | 0 / 0 | 0 / 0 |
| RSS fase de 30 s | +3,5 MB (amostras desacelerando: ~0,5-0,8 MB/5 s) | +18,9 MB **monotônico, sem platô em 30 s** (~3,3 MB/5 s) |
| Correlação do crescimento | eventos (1 eval/frame) | **nº de fetches** (~3 kB/poll; mesmo rate de eventos em (i) custa 5,4× menos) |
| Latência de entrega | imediata (push na próxima frame) | limitada pelo ciclo de poll (tick 5 ms; deadline 100 ms por resposta) |
| Custo por evento | 1 eval/frame (coalescido) | ~1 fetch/poll (storm de ~200 fetch/s com 60 ev/s) |
| Dependências | `evaluate_javascript` (ledger S1) | pipeline de fetch completo por poll |

Leitura: o crescimento de RSS de (ii) acompanha o **número de fetches**, não
o número de eventos — lixo de fetch ainda não coletado (GC do Servo não roda
dentro da janela). Não é prova de leak por evento, mas é crescimento real e
sem platô na janela medida; o gate de memória de produto (SPEC 6.4, soak
60 min no M2) é onde isso fecha.

## Decisão

1. **Mecanismo primário: (i) push por `evaluate_javascript`**, coalescido
   por frame, com U+2028/U+2029 escapados (`escape_js_line_separators`).
   Motivos: sem perda e sem storm de fetches; crescimento de RSS 5,4× menor
   na mesma taxa de eventos; latência de entrega imediata (importa para
   input→pixel no M3+).
2. **Mecanismo secundário: (ii) long-poll `shell://events?since=`** como
   **caminho de re-sincronização**: o core JS chama `pollEvents` após
   qualquer lacuna de seq (ou re-conexão/reidratação) para recuperar o que
   o push perdeu; a fila no Rust retém eventos por seq (`events_since`).
3. Streaming verdadeiro via `ResponseBody::Receiving` + push posterior
   (`Arc<Mutex<ResponseBody>>`, padrão blob/filemanager — ledger S2) fica
   **documentado mas não adotado**: fonte confirma que o corpo é entregue em
   partes; o long-poll já provou perda zero com menos superfície, e o
   streaming só volta à mesa se o M2 medir necessidade (ex.: throughput
   acima do push).

## Alternativas rejeitadas

- **Só (ii)**: storm de fetches e crescimento de memória sem platô na
  janela medida; latência de entrega acoplada ao poll.
- **Só (i)**: push não se recupera sozinho de lacuna (avião sem retransmissão
  é ok; shell precisa de re-sincronização barata) — por isso (ii) fica como
  fallback, não como primário.
- **Streaming (`Receiving`) como primário**: superfície maior (canal IPC de
  done, thread de push) sem ganho medido no spike.

## Consequências

- O core JS (`packages/core`) implementa os dois caminhos; o harness S2 já
  mede os dois, então a troca de primário não exige novo spike.
- Risco registrado: crescimento de RSS de fetches no long-poll sem platô em
  30 s (debug) — investigar no soak do M2 (SPEC 6.4); se for GC tardio,
  some no release/soak; se for leak, patch local (ADR-0010).
- `session.authenticate` e tokens seguem valendo para ambos os caminhos
  (header `x-shellkit-token`; 403 sem token — medido no S2).