# T1 — FileChooser: filtros do spec + withdraw (bloco portais 2)

Data: 2026-12-15 (UTC). Plano: `docs/M5/PLAN.md` (Bloco portais 2).
Fontes antes do código (R9/R1): assinaturas `filters` `a(sa(us))` e
`current_filter` `(sa(us))` validadas no frontend **1.20.3**
(`file-chooser.c:328-365`; results repassam `current_filter`,
`file-chooser.c:100-107`) — evidência
`portal-routing-sources-20261215.md`. APIs zbus de parse/construção de
tuplas no ledger (structure.rs:322/366/381, from_variant.rs:132,
owned_variant.rs:104, into_variant.rs:86).

## Entregue

- `crates/shellkit-services/src/portals.rs`:
  - `FileFilter { name, patterns: Vec<(u32, String)> }` (kind 0=glob,
    1=MIME), `Serialize`/`Deserialize` para a ponte.
  - `parse_filters` lê `filters`/`current_filter` das options; entrada
    malformada ⇒ vazio/`None` (tolerante, nada inventado).
  - `FileChooserRequest` publica `filters`/`current_filter` ao diálogo.
  - `FileAnswer::Chosen(paths, Option<FileFilter>)`; o filtro escolhido
    volta nos results como `current_filter` `(sa(us))`.
  - `PortalQueue::set_withdraw_listener` + `withdraw` publica o id à web
    **uma única vez** por requisição pendente (segundo `Close` não
    duplica evento).
- `crates/shellkitd/src/main.rs`: evento `portal.request` agora carrega
  `filters`/`currentFilter`; evento novo `portal.withdraw {id}`;
  `portal.answer` aceita `filter` opcional (objeto ecoado do diálogo;
  malformado ⇒ `invalid_params`).
- `examples/minimal/src/App.jsx`: `<select data-shellkit-portal-filter>`
  com o filtro inicial vindo de `currentFilter`; `portal.withdraw` fecha
  o diálogo da requisição correspondente.

## Bug achado e corrigido no gate (não no produto)

O helper de teste construía `current_filter` com literais `0`/`1` sem
anotação ⇒ Rust inferiu **i32** e o zbus serializou `(sa(is))` — o parse
(estrito, correto) recusou com `IncorrectType`. Diagnóstico bruto:
`DIAG variant: Structure(... I32(0) ...)` / `DIAG parse: Err(IncorrectType)`.
Fix: anotação `u32` explícita no helper (o spec é `(us)`). Código de
produção não mudou por causa disso.

## Verificação (saída bruta em `portal-filters-tests-20261215.log`)

- `cargo test -p shellkit-services portals` ⇒ **10/10** (4 novos:
  roundtrip de filtros no bus real com `current_filter` nos results,
  withdraw único, parse direto, malformados). Suite do crate: **19/19**.
- `cargo test -p shellkitd` ⇒ **47/47** (teste RPC estendido: filtro
  ecoado vira `Chosen(paths, Some(filter))`; malformado ⇒
  `invalid_params`).
- `bash tools/fmt-gate.sh` ⇒ VERDE.
- `cargo clippy -p shellkit-services -p shellkit-compositor -p
  shellkit-web --lib -p shellkitd --bin shellkitd -- -D warnings` ⇒
  limpo nos crates próprios (4 erros do código novo corrigidos: import
  não usado, `type_complexity` ⇒ aliases `RequestListener`/
  `WithdrawListener`, `collapsible_if` ⇒ early-return).
- `bash tools/api-check.sh --verify-ledger` ⇒ **454 ok / 0 falhas**.
- `bash tools/evidence/no-readback.sh` ⇒ VERDE (somente estático;
  runtime NÃO EXECUTADO — sem binário de apresentação nesta tarefa).
- `bash tools/evidence/sdk-ci.sh` ⇒ VERDE (builds dos examples com o
  diálogo novo; render gate minimal/from-scratch OK).
- `git diff --check` ⇒ limpo.

## Honesto

- O roundtrip de filtros é provado no **bus real** (chamada `OpenFile`
  com options ⇒ listener ⇒ resposta com `current_filter`), mas o diálogo
  web com seletor e o fechamento por withdraw **ainda não foram operados
  fisicamente** — prova nested fica para T5 (com roteamento ADR-0024).
- `choices` (combos de opções do app) segue fora deste bloco (registrado
  no plano).