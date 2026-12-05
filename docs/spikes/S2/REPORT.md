# Spike S2: a ponte aguenta?

Veredito: **GO** (critério 2 PARCIAL na metade de memória, com justificativa;
demais critérios GO). Escolha do transporte de eventos: **ADR-0006** (proposto).
Orçamento R10: dentro de 150 chamadas / 4 h.

## Critérios e veredito por critério (SPEC 6.2)

| Critério | Veredito | Evidência |
|---|---|---|
| RPC p99 < 5 ms em 1000 chamadas (lado JS, fetch→promise) | **GO** | `s2-harness-run.log`: p50=0.73 ms, p95=1.32 ms, **p99=1.78 ms**; sonda GET sem corpo p50=0.30 ms; `s2-results.json` |
| 60 eventos/s por 30 s sem perda | **GO** | mecanismo (i) push: 1860/1860, gaps 0; mecanismo (ii) long-poll: 1848/1848, gaps 0 |
| ...sem crescimento de memória | **PARCIAL** | fase (i): +3,5 MB/30 s desacelerando (~500-760 kB/5 s); fase (ii): +18,9 MB/30 s **monotônico sem platô**. Crescimento de (ii) correlaciona com nº de fetches (~3 kB/poll), não com eventos (mesma taxa em (i) custa 6,6× menos) ⇒ lixo de fetch não coletado no debug, não leak por evento. Fecha no soak do M2 (SPEC 6.4); risco registrado abaixo |
| Erro de tipo TS pego em compilação | **GO** | `packages/core`: `npm run typecheck` exit 0; `npm run typecheck:bad` exit 2 com 4 erros TS em `src/__typecheck__/bad.ts` |
| Requisição sem token → 403 | **GO** | `s2-results.json`: `noToken.rpc403=true`, `noToken.events403=true` |
| `session.authenticate` recebe/usa/zera; corpo nunca logado | **GO** | senha correta autenticada, errada rejeitada (`unauthorized`); zeroize no buffer; nenhum log do corpo/token em `s2-harness-run.log` (grep "hunter2" vazio) |
| Navegação fora de `shell://` negada (restrição do shell, SPEC 4.5) | **GO** | `location.assign("http://example.com/")` ⇒ delegate nega (`navegação negada: http://`), `nav_denied=true` |

## O que foi construído (e o que os números medem)

- `crates/shellkit-protocol/`: tipos da ponte (envelope RPC, `ShellEvent`,
  `HelloResult`, códigos de erro) — fonte única de verdade; **ts-rs 11**
  gera `packages/core/src/generated/protocol.ts` em compile time
  (`TS_RS_EXPORT_DIR=... cargo test -p shellkit-protocol`), determinístico e
  offline (crates no registry cache). `seq: u64` com override
  `#[ts(type = "number")]` (JSON viaja como number; o `bigint` padrão de
  ts-rs mentiria em runtime).
- `crates/shellkit-web/src/shell_protocol.rs`: `ShellProtocolHandler`
  (`is_fetchable()=true`): `GET shell://app/...` serve o bundle (sem path
  traversal); `POST shell://rpc/<ns>.<método>` drena o corpo IPC
  (`BodyChunkRequest::Connect/Chunk` em loop — **um chunk por pedido**, sem
  re-pedir trava), valida token de capacidade (header `x-shellkit-token`;
  `shell.hello` isento, é quem o emite), despacha e responde envelope;
  `GET shell://events?since=` long-poll (tick 5 ms, deadline 100 ms);
  403 sem token; `session.authenticate` com zeroize.
- `packages/core/`: cliente TS tipado (`hello`, `rpc`, `installPush`,
  `pollEvents` com detecção de gap) + gate de tipos.
- `spikes/s2-web/`: bundle iife clássico (lição S1) servido por `shell://`.
- `crates/shellkit-web/examples/s2-harness.rs`: orquestra as fases e emite
  os critérios; loop mestre calloop com `dispatch` + deadline (lição S1).

## Lições provadas aqui (viram restrições de design)

1. **`path` da URL não inclui o host**: `shell://rpc/shell.hello` chega com
   `path="/shell.hello"`; rotear por `strip_prefix("/rpc/")` nunca casa.
2. **Dreno do corpo exige re-pedir chunk**: após `BodyChunkResponse::Chunk`,
   enviar `BodyChunkRequest::Chunk` de novo; senão o script espera e a net
   thread trava (deadlock medido: 1000 RPCs a ~20 ms cada).
3. **Em processo único a thread principal É a thread do script**: qualquer
   `sleep` do embedder entre polls atrasa o dreno IPC (~20 ms/call medido;
   com pump contínuo p99 caiu de 21,2 ms para 1,87 ms). O loop mestre do
   shellkit nunca pode dormir sem pump.
4. **`PathBuf::components()` de `/index.html` começa com `RootDir`**:
   recusar `RootDir` fez o handler responder 404 com `Content-Type:
   application/json`, e o Servo exibiu o **json-viewer embutido**
   (`default-resources/resources/json-viewer.html`) no lugar da página —
   sintoma enganoso; o DOM mostrou o viewer, não o bundle.
5. **Resposta de erro com `Content-Type: application/json` vira documento
   visível**: rotas de erro devem usar content-type coerente (texto) ou a
   página vira viewer.
6. **Token nunca em evidência**: o bundle grava `tokenReceived: boolean`,
   não o token (SPEC 4.5); `s2-results.json` conferido sem token.

## Lacunas / riscos abertos

- **Crescimento de RSS do long-poll sem platô em 30 s (debug)**: correlaciona
  com nº de fetches. Hipótese: GC tardio do Servo. Fechar no soak 60 min do
  M2 (SPEC 6.4); se persistir no release, patch local (ADR-0010). Risco na
  tabela do ROADMAP.
- **Streaming verdadeiro não medido**: fonte confirma entrega em partes
  (`ResponseBody::Receiving` + `Arc<Mutex<...>>` + `DoneChannel`, padrão
  blob/filemanager); o spike mediu long-poll (perda zero com menos
  superfície). ADR-0006 deixa streaming documentado como opção futura.
- **SIGSEGV em teardown no caminho de falha** (lição S1) reapareceu nas runs
  de depuração com critério reprovado; a run final (todos critérios) saiu
  limpa (exit 0). Monitorar no S3.

## Comandos de reprodução

```sh
cd /home/daniel/shellkit
# bundle
cd spikes/s2-web && npm install && npm run build && cd -
# tipos TS gerados (opcional; já versionados)
TS_RS_EXPORT_DIR=$PWD/packages/core/src/generated cargo test -p shellkit-protocol
# gate de tipos
cd packages/core && npm install && npm run typecheck && npm run typecheck:bad; cd -
# harness
CARGO_TARGET_DIR=/home/daniel/.cache/shellkit/shellkit-target \
  LIBCLANG_PATH=/home/daniel/.cache/shellkit/lib \
  PATH=/usr/lib/llvm-19/bin:$PATH \
  cargo build -p shellkit-web --example s2-harness
timeout 240 ~/.cache/shellkit/shellkit-target/debug/examples/s2-harness
# gate de ledger
tools/api-check.sh --verify-ledger
```

Saída final (run de evidência): `[s2] SUCESSO (todos os critérios)`, exit 0.

## Índice de evidência bruta (`docs/evidence/S2/`)

- `s2-harness-run.log` — run final completa (fases, amostras de RSS por
  fase, stats, critérios, SUCESSO).
- `s2-results.json` — stats serializados do lado JS (sem token).

## Próximo passo (STATE)

**S3/M2**: `RenderingContext` sobre `EGLContext::new_shared` + `RefreshDriver`
ligado ao frame clock da saída — pré-requisito bloqueante do S4b (patches
locais, ADR-0010). Não iniciar nesta sessão (um spike por sessão).