# M5 — Quick settings: senha digitada e esquecer rede

Data: 2026-12-15 (UTC). O dono pediu: "Precisa permitir digitar a senha e
esquecer a senha tamabem".

## Entregue

- Campo `type=password` no quick settings. `joinWifi` captura a senha do estado
  local React, limpa o campo e chama `wifi.connect(ssid, password)`; o Rust só
  repassa a senha na chamada D-Bus ao NetworkManager, sem log nem persistência
  no shellkit.
- `Redes salvas` lista os perfis reais lidos pelo NetworkManager, com botão
  **Esquecer** por SSID. `wifi.forget` chama `Settings.Connection.Delete()`.
- `WifiReading.saved` publica os SSIDs salvos e o bridge marca `known` quando o
  SSID está nessa lista.
- Perfil inexistente em `wifi.forget` ⇒ `not_found`; parâmetro ausente ⇒
  `invalid_params`; senha necessária em rede protegida sem perfil ⇒
  `PasswordRequired`/`invalid_params`.

## Fontes (R9/R1)

- `network-settings-connection-delete-20261215.log`: introspecção real de
  `org.freedesktop.NetworkManager.Settings.Connection`, contendo `.Delete`.
- Context7 `/websites/networkmanager_dev_api`: `Settings.Connection.Delete`
  remove o perfil salvo.
- `network-settings-introspection-20261215.log` e
  `network-settings-getsettings-20261215.log`: `ListConnections`/`GetSettings`.

## Red → green

Os testes foram escritos antes da implementação:

- `wifi-password-red-state.log`: `wifi.networks[0].known` falhou.
- `wifi-password-red-rust.log`: `wifi.forget` retornou `unsupported` em vez de
  `invalid_params`.
- `wifi-password-red-react.log`: `type="password"` não existia no preset.
- `wifi-password-red-core.log`: o contrato JS não cobria senha nem forget.

Depois da implementação:

- `wifi-password-green-state.log`: 1/1, bridge com `known` e `saved`.
- `wifi-password-green-rust.log`: 1/1, `wifi.forget` ausente/inexistente com
  erros tipados, `disconnect` sem rede ativa ⇒ `not_found`.
- `wifi-password-green-core.log`: 20/20; `wifi.connect` inclui
  `{ssid, password}` e `wifi.forget` `{ssid}`.
- `wifi-password-green-react.log`: typecheck + 14/14; campo de senha,
  `Redes salvas` e botão `data-shellkit-wifi-forget`.

## Snapshot real (sem apagar perfil)

`wifi-password-snapshot-20261215.json` (leitura real, não mock):

```json
{
  "present": true,
  "saved": ["sertaonet-fibra-EDMILSON_5G"],
  "known": []
}
```

O perfil salvo existe no NetworkManager. Não foi apagado nem alterado por
automação; esquecer o perfil será testado quando o dono clicar no botão.

## Gates finais

- `cargo test --workspace`: **0 falhas**, incluindo 50 testes do `shellkitd`
  (`wifi-password-workspace-tests-20261215.log`).
- `bash tools/evidence/sdk-ci.sh`: **VERDE**, 20 core + 14 React
  (`wifi-password-sdk-ci-20261215.log`).
- Clippy do escopo: **VERDE** (`wifi-password-clippy-20261215.log`).
- `bash tools/api-check.sh --verify-ledger`: **489 ok / 0 falhas**
  (`wifi-password-ledger-20261215.log`).
- `bash tools/fmt-gate.sh`: **VERDE** (`wifi-password-fmt-20261215.log`).
- No-readback estático: **VERDE** (`wifi-password-no-readback-20261215.log`);
  runtime não executado.
- `git diff --check`: limpo.
