# Evidência — M5 passo 7: backend de portais FileChooser (ADR-0023)

Data: 2026-12-15 (UTC). Domicile consultado antes (regra do dono): modelo
backend (`platform/core/compositor/src/portals/mod.rs:78-82`: possui o nome
do backend, "not the frontend's org.freedesktop.portal.Desktop"), interfaces
em `/org/freedesktop/portal/desktop` (`platform/portals/core/src/lib.rs:18`),
assinaturas `impl.portal.FileChooser`
(`platform/portals/file-chooser/src/lib.rs:39-106`), `Request.Close`
(`platform/portals/core/src/request.rs:14-20`), códigos 0/1/2
(`platform/core/protocol/src/lib.rs:2593-2621`), recusa sem escuta
(`queue.rs:257-260`). Nada copiado literalmente (API/linguagens diferentes);
estratégia reaproveitada e registrada no ADR-0023 e no ledger.

## 1. Testes do gate (`cargo test -p shellkit-services`)

13 passed; 0 failed (8 anteriores + 5 novos do portal):

```
test portals::tests::escolha_do_shell_responde_com_uris_file ... ok
test portals::tests::close_da_aplicacao_cancela_com_resposta_2 ... ok
test portals::tests::sem_escuta_recusa_na_hora_com_resposta_2 ... ok
test portals::tests::caminhos_relativos_sao_recusados ... ok
test portals::tests::nome_do_backend_com_dono_alheio_nao_e_disputado ... ok
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Chamadas reais no bus da sessão com nomes únicos automáticos (nunca
disputam nomes well-known): `OpenFile` bloqueia até a resposta; escolha vira
`response=0` com `uris=["file:///tmp/a.txt"]` (codificação `Url::from_file_path`);
`Request.Close` ⇒ `response=2`; sem escuta ⇒ `response=2` na hora; caminho
relativo ⇒ `response=2`.

## 2. Descoberta: flags de nome do zbus são permissivos (corrigidos no portal)

Diagnóstico empírico durante o teste do dono-alheio (saídas brutas da sessão):

1. `Builder::name()` **enfileira** o pedido — "no indication ... that the
   requested name might not be available right after building"
   (`vendor/zbus/src/connection/builder.rs:74-81`).
2. `RequestNameFlags::default()` = `ALLOW_REPLACEMENT | REPLACE_EXISTING |
   DO_NOT_QUEUE` (`vendor/zbus/src/fdo/dbus.rs:91-94`) — qualquer conexão
   zbus toma o nome de outra.
3. DIAG intermédio: com o holder dono do nome no bus
   (`DIAG2: dono-do-bus=:1.2407 holder=:1.2407`), o serviço ainda assim
   reportou `owned=true` — pedido sem `REPLACE_EXISTING` sobre nome ocupado
   responde `InQueue`/`Exists` (RESPOSTAS DE SUCESSO), não erro; só
   `PrimaryOwner` (0x01) é dono real (`vendor/zbus/src/fdo/dbus.rs:116-133`).
4. Correção aplicada: `start_portal_service` pede com `DO_NOT_QUEUE` e só
   aceita `PrimaryOwner` como `owned` (nunca dispensa ninguém; teste do dono
   alheio verde).

Observação honesta (fora do escopo deste bloco): `notifications.rs` e
`tray.rs` usam `request_name` com os flags default. Comportamento empírico
nesta máquina já verificado em runs nested: GNOME é dono de
`org.freedesktop.Notifications` ⇒ `NameTaken` ⇒ `owned=false` (o default
permissivo não roubou o nome do GNOME porque o dono não marcou
`ALLOW_REPLACEMENT`). Endurecer esses dois para `DO_NOT_QUEUE` +
`PrimaryOwner` fica registrado para o bloco seguinte.

## 3. Gates do bloco

- `bash tools/fmt-gate.sh` → VERDE.
- `cargo test --workspace` → 0 falhas.
- `cargo clippy -p shellkit-services --all-targets` → sem avisos nos
  arquivos do bloco.
- `git diff --check` → ok.
- Ledger: seção "M5 passo 7 (portais — ADR-0023)" (+8 entradas).

## 4. Estado honesto

- Roteamento (desktop file `UseIn=shellkit` + `XDG_CURRENT_DESKTOP`) =
  **OQ-12** (decisão do dono): sem ele, o backend não recebe chamadas em
  máquina de dev (GNOME roteia para os backends dele) — no-op honesto.
- Diálogo web + RPC `portal.answer` + publicação de requisições como evento
  = bloco seguinte (a fila e o seam de resposta já existem).
- Filtros/choices do spec (`accept_formats`, `filters`, `current_filter`)
  não implementados — ficam com o diálogo web.
- Critério "app Flatpak abre o diálogo de arquivo": **NÃO EXECUTADO** (exige
  OQ-12 + diálogo web).