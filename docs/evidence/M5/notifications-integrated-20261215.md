# M5 — Prova integrada de notificações com nome próprio

Data: 2026-12-15 (UTC) · **Veredito do bloco: GO**. Isto não fecha o M5:
quick settings e ações de serviço restantes continuam pendentes.

## 1. Fontes e contrato encontrado

Antes do cliente, o servidor GNOME vivo foi introspectado:

```
$ busctl --user introspect org.freedesktop.Notifications /org/freedesktop/Notifications
.Notify                             method    susssasa{sv}i u
.ActionInvoked                      signal    us
.NotificationClosed                 signal    uu
```

Saída completa: `notifications-introspection-20261215.log`. O Domicile confirma
`notification_closed(id, reason)` em
`platform/core/compositor/src/notifications.rs:949-954` e as razões em `:77-85`:
2 = usuário dispensou/limpou; 3 = aplicativo chamou `CloseNotification`.

O servidor do shellkit emitia somente `(id,)`. O teste foi alterado primeiro
para exigir `(id, reason)` e reprovou antes da correção:

```
$ cargo test -p shellkit-services notifications::tests::emissoes_chegam_a_um_listener_na_sessao_real -- --exact --nocapture
body closed: SignatureMismatch(U32, "`(uu)`")
test ... FAILED
```

Log: `notifications-closed-red-20261215.log`. Depois da correção:

```
test notifications::tests::acoes_do_shell_operam_o_mesmo_estado ... ok
test notifications::tests::emissoes_chegam_a_um_listener_na_sessao_real ... ok
test notifications::tests::servidor_atende_contrato_na_sessao_real ... ok
test result: ok. 3 passed; 0 failed
```

Logs: `notifications-closed-green-20261215.log` e, com reason 3 incluído,
`notifications-final-tests-20261215.log`. O bloco também anuncia `actions` em
`GetCapabilities`, pois a central agora consome os botões.

## 2. Arquitetura da prova

Comando final, após rebuild dos dois binários:

```
$ bash tools/evidence/notification-proof.sh
```

O wrapper executa outra instância de si mesmo sob `dbus-run-session`, que cria
um barramento de sessão privado e define `DBUS_SESSION_BUS_ADDRESS`. O GNOME
não é reiniciado nem tem seu nome disputado. A documentação do mecanismo foi
consultada no Context7 `/git_gitlab_freedesktop_org/dbus_dbus`
(`tools/dbus-run-session.c`); a consulta sobre reason codes não trouxe o
contrato, que foi confirmado pela introspecção viva e pelo Domicile acima.

Dentro desse bus:

1. `shellkitd nested --desktop examples/minimal/dist` obtém
   `org.freedesktop.Notifications` (`owned=true`) e publica `notifications` no
   snapshot.
2. `notification_frontend_proof listen closed|action` cria dois processos /
   conexões de escuta. O harness espera os dois `READY` antes de continuar.
3. Outro processo chama `GetServerInformation`, `GetCapabilities` e `Notify`
   com ações `default` e `ok`.
4. A `NotificationCenter` real, montada no `examples/minimal`, recebe o item.
   O modo `SHELLKIT_PROOF=notifications` clica nos botões do DOM: esse é o
   caminho React → hook → RPC → servidor → snapshot, sem injetar ponteiro no
   GNOME e sem chamar diretamente o estado interno do servidor.
5. Os logs dos processos externos são o gate independente dos sinais.

## 3. Resultado bruto ponta a ponta

`notification-proof-nested.log` contém:

```
[m5] notifications server: owned=true
[m5] state.replace service domains: {... "notifications":true ...}
[notification-proof] server=shellkit vendor=shellkit project version=0.1.0 spec=1.2 capabilities=["body", "actions"]
[notification-proof] Notify externo id=1 apareceu na UI
[notification-proof] setDnd(true) publicado na UI
[notification-proof] invoke emitiu sinal e preservou o item
[notification-proof] dismiss removeu da UI e emitiu reason=2
[m5] dnd=false (servidor próprio)
[notification-proof] CONCLUÍDA notify/dismiss/invoke/clear/setDnd; ids=1,2
notification-proof: VERDE (bus isolado; GNOME não alterado)
```

`notification-proof-action.log`:

```
READY signal=ActionInvoked
ActionInvoked id=1 action=ok
```

`notification-proof-closed.log`:

```
READY signal=NotificationClosed
NotificationClosed id=1 reason=2
NotificationClosed id=2 reason=2
```

`notification-proof-exit.txt`: `0`. O invoke não removeu o item; dismiss
removeu o primeiro, clear removeu o segundo e DND voltou a `false`.

Hashes da execução final (`notification-proof-hashes.log`):

```
2a8c6ca91ac2c07414869083fc9b1983f2287747a2ff4fa1b189f021688ff124  shellkitd
2150b2c136c24d6db73f6fcdc967f84a9fb9efea78a9148ed5da773462bdfa28  notification_frontend_proof
a49915e2d910ca83fe5e3038bac8649a961d22119f5b9c698254c6f76a9e78a1  examples/minimal/dist/shell.js
```

## 4. Isolamento e encerramento

Depois da prova, `GetNameOwner` no barramento do GNOME continuou devolvendo
`s ":1.38"`, o mesmo gjs que era dono antes (`notification-host-owner-after.log`).
Não restou `shellkitd` nem listener da prova. O primeiro comando de conferência
usou incorretamente `NameOwner` e falhou; o método `GetNameOwner` foi então
confirmado por introspecção e usado. A falha e a correção estão no mesmo log.

O daemon privado ativa portais do sistema durante o startup e, ao fechar, eles
emitem avisos de conexão encerrada. Esses processos e avisos pertencem ao bus
temporário; o roteamento de portais da sessão hospedeira não foi habilitado.

A prova usa cliques DOM integrados, **não aceite visual humano**. A captura
ficou explicitamente `NÃO EXECUTADO (build sem feature dev-screenshot)`; nenhum
PNG é reivindicado.

## 5. Gates finais

Saídas brutas nos arquivos indicados:

- `cargo test --workspace` (`notification-workspace-tests-20261215.log`):
  **0 falhas** — 27 services, 48 shellkitd, 7 state, 48 protocol, 15 web e os
  testes Wayland do compositor.
- `cargo clippy -p shellkit-services -p shellkit-state -p shellkit-compositor
  -p shellkitd --all-targets -- -D warnings`
  (`notification-clippy-20261215.log`): **VERDE** no escopo; avisos das fontes
  congeladas do Servo permanecem fora do diff.
- `bash tools/evidence/sdk-ci.sh` (`notification-sdk-ci-20261215.log`):
  **VERDE** — 19 core + 13 React, typechecks positivos/negativos, builds,
  imports e render gates.
- `bash tools/api-check.sh --verify-ledger`
  (`notification-ledger-20261215.log`): **472 ok / 0 falhas**.
- `bash tools/fmt-gate.sh` (`notification-fmt-gate-20261215.log`): **VERDE**.
- `rustfmt --check --edition 2024` no cliente novo
  (`notification-rustfmt-client-20261215.log`): **VERDE**.
- `bash tools/evidence/no-readback.sh`
  (`notification-no-readback-20261215.log`): **VERDE, somente estático**;
  runtime NÃO EXECUTADO neste bloco.
- `bash -n tools/evidence/notification-proof.sh` e `git diff --check`
  (`notification-diff-check-20261215.log`): **VERDES**.

Diagnóstico separado: `notification-rustfmt-scope-20261215.log` registra drift
de formatação em código já existente de `notifications.rs` com o rustfmt atual;
o gate oficial continua verde e nenhum arquivo alheio foi reformatado.

## 6. Aceite manual posterior com notify-send no foot — APROVADO

Depois dos gates, uma instância nested foi aberta com `SHELLKIT_SPAWN=foot`
sob o mesmo modelo de bus privado. O dono executou `notify-send` dentro do
`foot` e aprovou literalmente: **"aprovado, prossiga com a prossiga task"**.
`notification-manual-20261215.log` registra `owned=true`, o toplevel real
`appId=foot`, duas notificações `app_name=notify-send` publicadas e depois
removidas da lista. A instância terminou exit 0 e o GNOME manteve `:1.38`.
Aceite e recorte: `notification-manual-approval-20261215.txt` e
`notification-manual-20261215.log`.
