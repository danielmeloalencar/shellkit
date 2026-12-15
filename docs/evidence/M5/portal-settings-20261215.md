# T2 — Backend Settings (bloco portais 2)

Data: 2026-12-15 (UTC). Plano: `docs/M5/PLAN.md`. Fonte consultada antes
(R9): domicile @ `ec602506` `platform/portals/settings/src/lib.rs`
(Read/ReadOne/ReadAll/SettingChanged/version; `color_scheme` 0/1/2;
`wants` prefixo pontilhado; chave não servida ⇒ erro para o próximo
backend). APIs zbus no ledger (`ObjectServer::interface`:537,
`InterfaceRef::get_mut`:78/`signal_emitter`:88,
`fdo::Error::UnknownProperty`:84).

## Entregue

- `crates/shellkit-services/src/settings_portal.rs`:
  `org.freedesktop.impl.portal.Settings` v2 servido na MESMA conexão/nome
  do backend FileChooser (`start_portal_service` agora registra os dois
  em `/org/freedesktop/portal/desktop`; `PortalService.settings` é o
  `InterfaceRef`).
  - Chaves servidas da **leitura real de tema** (`ThemeSnapshot.scheme`):
    `org.freedesktop.appearance.color-scheme` u32 (dark=1, light=2,
    auto=0 sem preferência) e `org.gnome.desktop.interface.color-scheme`
    string (`prefer-dark`/`prefer-light`/`default`, GTK 3).
  - `Read`/`ReadOne`/`ReadAll` (prefixo pontilhado inteiro; lista vazia
    casa tudo); chave não servida ⇒ `UnknownProperty` (frontend tenta o
    próximo backend — nada inventado).
  - `apply` guarda o esquema e devolve só as chaves movidas;
    `update_settings` (bloqueante, thread de serviços) /
    `update_settings_async` (núcleo) emitem `SettingChanged`.
- `crates/shellkitd/src/main.rs`: a thread de serviços compara o esquema
  do snapshot a cada ciclo e aplica no portal quando muda (log
  `[m5] settings portal: scheme=...`). Tema indisponível ⇒ `None`
  (nenhuma chave servida).

## Honesto

- **`accent-color` NÃO servido**: a leitura do gsettings é um nome
  (`blue`…), o portal espera `(ddd)` RGB; o mapeamento nome→RGB do GNOME
  não foi verificado em fonte ⇒ a chave fica para o próximo backend.
  Registrado no código e no ledger. (O plano previa servir o accent;
  a verificação mostrou que não há fonte para o RGB — não inventado.)
- Contrast/reduced-motion/ícones/cursor/fontes: não lidos ⇒ erro/next
  backend.
- Prova física via frontend (`org.freedesktop.portal.Settings Read`)
  fica para T5 (roteamento ADR-0024). O roundtrip desta tarefa é no bus
  real com nome único por processo (padrão do repositório).

## Bugs achados e corrigidos nos gates (não no produto)

1. `Variant<'_>` desserializado do sinal emprestava de mensagem
   temporária (E0716) ⇒ teste usa `OwnedVariant`.
2. Property exposta como `Version` (default PascalCase do zbus,
   `zbus_macros/src/iface.rs:262`); o spec é `version` ⇒
   `#[zbus(property(...), name = "version")]` — `name` é atributo de
   método, FORA de `property(...)` (que só aceita
   `emits_changed_signal`; erro empírico "attribute `name` is not
   allowed on property").
3. `block_on` aninhado no teste (update_settings bloqueante dentro do
   runtime do teste) ⇒ núcleo async separado.

## Verificação (saída bruta em `portal-settings-tests-20261215.log`)

- `cargo test -p shellkit-services` ⇒ **24/24** (5 novos Settings,
  incluindo listener REAL de `SettingChanged` no bus da sessão).
- `cargo test -p shellkitd` ⇒ **47/47**.
- `bash tools/fmt-gate.sh` ⇒ VERDE; clippy do escopo `-D warnings` ⇒
  limpo nos crates próprios.
- `bash tools/api-check.sh --verify-ledger` ⇒ **457 ok / 0 falhas**.
- `bash tools/evidence/no-readback.sh` ⇒ VERDE (estático; runtime NÃO
  EXECUTADO). `git diff --check` ⇒ limpo.