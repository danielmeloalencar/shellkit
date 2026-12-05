# Spike S2: a ponte aguenta? — PLANO

Escopo: SPEC seção 6 (ponte JS↔Rust), ROADMAP M1 (linha S2). Veredito por
critério de 6.2; escolha do transporte de eventos em ADR-0006.

## Critérios de GO (SPEC 6.2)

1. RPC p99 < 5 ms em 1000 chamadas, medido **do lado JS** (fetch → promise
   resolvida; inclui a pilha de rede do Servo).
2. 60 eventos/s por 30 s **sem perda** e **sem crescimento de memória**.
3. Erro de tipo TS em chamada detectado **em compilação** (tsc).
4. Requisisição sem token → **403**.
5. `session.authenticate` recebe/usa/zera o segredo; corpo dessa rota nunca
   logado (verificação por inspeção de código + grep no log da run).

## Arquitetura planejada

### `crates/shellkit-protocol/` (novo crate)

- Tipos da ponte definidos uma vez (SPEC 6.1): envelope de resposta
  `{ok:true,result} | {ok:false,error:{code,message}}`, payload de evento
  `{seq, ...}`, tipos de handshake `shell.hello`, nomes de métodos.
- Geração TS: **ts-rs** (proc-macro, offline, determinístico — as crates
  ts-rs 11/12 e schemars já estão no cache do registry; ts-rs gera em
  compile time, sem depender de npm). Candidatas comparadas por evidência:
  ts-rs (gera no build Rust), schemars+json-schema-to-typescript (precisa
  de npm no build), specta (runtime registry). Decisão registrada no
  REPORT com o motivo.
- `protocolVersion` semântico ("1.0.0"); core JS recusa major diferente.

### `crates/shellkit-web/` — módulo `shell_protocol`

- `ShellProtocolHandler` implementa `ProtocolHandler` (ledger: trait em
  `net/protocols/mod.rs:38`; template do handler `data:` em
  `net/protocols/data.rs`):
  - `is_fetchable() -> true` (permite `fetch()` sem no-cors; SPEC 6).
  - Rotas por URL:
    - `shell://app/...` → serve arquivos de um diretório (dev) com MIME
      correto (`ResponseBody::Done(bytes)`);
    - `POST shell://rpc/<ns>.<método>` → drena o corpo IPC
      (`BodyChunkRequest::Connect/Chunk` + `BodyChunkResponse`, padrão
      `http_loader.rs:763-800` / `methods.rs:1061-1098`), valida token,
      despacha para a tabela de métodos, responde envelope JSON;
    - `GET shell://events?since=<seq>` → mecanismo (ii): resposta com
      `ResponseBody::Receiving(vec![])` + push posterior via
      `Arc<Mutex<ResponseBody>>` (campo `body` é `Arc<Mutex<...>>`,
      `response.rs:109`; padrão filemanager `filemanager_thread.rs:213-235`)
      — **confirma empiricamente** se o corpo é entregue em partes.
  - Token de capacidade por WebView (seção 4.5): gerado no `shell.hello`,
      devolvido no envelope; toda requisição seguinte leva o token (header
      `x-shellkit-token`); token inválido/ausente em rpc/events → 403.
      Token **nunca logado**.
- `RpcRouter`: tabela `ns.método -> fn(&[u8]) -> Result<serde_json::Value, RpcError>`;
  estado compartilhado (`Seq`, snapshot, fila de eventos, tokens).
- `session.authenticate`: recebe senha, compara com a esperada (config),
  zera o buffer (`zeroize`), nunca loga corpo nem segredo.
- `WebViewDelegate::request_navigation` (ledger: `webview_delegate.rs:998`;
  `NavigationRequest::deny()` `:51`): nega todo destino fora de `shell://`.

### Bundle de teste (`spikes/s2-web/`)

- Script clássico (iife, lição S1: módulos ES falham em file://, e o
  `shell://` permite `<script type="module">`? — não confiar: usar iife).
- JS de teste: handshake `shell.hello`; 1000 RPCs medindo fetch→promise
  (percentis p50/p95/p99); receptor de eventos nos dois mecanismos;
  contagem de eventos + lacunas de seq; RSS via `/proc/self/status` no
  harness (lado Rust) + heap JS antes/depois.

### Pacote TS (`packages/core/`) — mínimo do S2

- Cliente RPC tipado (`rpc(ns, method, params): Promise<result>`), cliente
  de eventos, tipos importados do TS gerado por ts-rs.
- Critério 3: arquivo de teste com erro de tipo deliberado; `tsc --noEmit`
  deve FALHAR nele (evidência) e PASSAR no core limpo.

### Harness (`crates/shellkit-web/examples/s2-harness.rs`)

- Modelo do s1-harness (calloop mestre com `dispatch` + deadline — lição
  S1; rustls provider antes de `Servo::build`; `SoftwareRenderingContext`).
- Fases: carregar `shell://app/` → handshake → medir RPC (JS coleta,
  Rust serializa resultado) → mecanismo (i): push por
  `evaluate_javascript` com `window.__shellkit.push(<json>)` coalescido,
  escapando U+2028/2029 → 60 eventos/s × 30 s → medir RSS → mecanismo
  (ii): stream/long-poll → 60 eventos/s × 30 s → medir RSS → teste 403
  (requisição sem token) → teste navegação negada → SUCESSO/FALHA.
- `window.__shellkit.push`: JSON serializado com substituição de
  U+2028/U+2029 (SPEC 6.1); avaliar custo do eval por frame.

## Riscos conhecidos (lições S1, não redescobrir)

- `EventLoop::run` do calloop trava com eventos frequentes → usar
  `dispatch` com deadline próprio.
- Teardown SIGSEGV só no caminho de falha (runs 2–9 do S1); sucesso limpo.
- `backdrop-filter`/`document.fonts` ausentes (irrelevante para S2).

## Ordem de execução (uma tarefa por commit)

1. Reconferência R1: entradas de ledger novas (ProtocolHandler completo,
   Request/RequestBody/BodyChunkRequest, Response/ResponseBody::Receiving,
   NavigationRequest::deny, HttpStatus) → commit.
2. Crate `shellkit-protocol` + geração TS → commit.
3. Módulo `shell_protocol` + router + estado + delegate → commit.
4. `packages/core` (cliente TS) + demo de erro de tipo → commit.
5. Bundle `spikes/s2-web` + harness `s2-harness.rs` → commit.
6. Runs de medição + evidência bruta em `docs/evidence/S2/`.
7. ADR-0006 (escolha com números) + REPORT + STATE/ROADMAP → commit.

Orçamento R10: 150 chamadas de ferramenta / 4 h.