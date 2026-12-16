# M5 — Quick settings Bluetooth

Data: 2026-12-15 (UTC).

## Entregue

- Leitura real do BlueZ por ObjectManager: `present`, `powered` e
  `discovering` do primeiro Adapter1, além de dispositivos com nome,
  pareamento, conexão e bateria quando exposta.
- RPCs do SDK `bluetooth.setPowered`, `startDiscovery` e `stopDiscovery`.
  Ausência de adaptador ⇒ `not_found`; `powered` ausente ⇒ `invalid_params`.
- Preset com toggle, descoberta, lista de dispositivos e mensagens de erro.
  Nenhuma chamada `pair`/`connect`/`forget` foi iniciada automaticamente.

## Fontes (R9/R1)

- `bluetooth-object-manager-20261215.log`: ObjectManager vivo com
  `org.bluez.Adapter1`, `Powered=true`, `Discovering=false`.
- `bluetooth-adapter-introspection-20261215.log`: `StartDiscovery`,
  `StopDiscovery`, `Powered` e `Discovering` no Adapter1.
- Context7 `/bluez/bluez` (`org.bluez.Adapter.rst`): descoberta compartilhada;
  `StopDiscovery` libera a sessão do cliente.
- Domicile `platform/system/bluetooth/src/bluetooth.ts:81-110,264-295`:
  Properties.Set para Powered, Start/StopDiscovery e leitura de dispositivos.

## Red → green

- `bluetooth-red-state.log`: `bluetooth bridged` falhou porque o domínio não
  era preenchido.
- `bluetooth-red-rust.log`: `bluetooth.setPowered` retornou `not_found` em vez
  de `invalid_params`.
- `bluetooth-red-react.log`: não havia descoberta nem dispositivo no preset.
- `bluetooth-red-core.log`: o contrato JS não cobria os métodos Bluetooth.

Depois:

- `bluetooth-green-state.log`: bridge com adaptador e dispositivos.
- `bluetooth-green-rust.log`: parâmetros validados.
- `bluetooth-green-react.log`: typecheck + 15/15, descoberta e dispositivo.
- `bluetooth-green-core.log`: 21/21, RPCs `setPowered/startDiscovery/stopDiscovery`.

## Snapshot real

`bluetooth-snapshot-20261215.json`:

```json
{
  "present": true,
  "powered": true,
  "discovering": false,
  "devices": []
}
```

Nenhum dispositivo é fabricado. Descoberta física, toggle físico e qualquer
pareamento ficam para validação manual com aprovação do dono.

## Gates finais

- `cargo test --workspace`: **0 falhas**, 51 testes do `shellkitd`
  (`bluetooth-workspace-tests-20261215.log`).
- `bash tools/evidence/sdk-ci.sh`: **VERDE**, 21 core + 15 React
  (`bluetooth-sdk-ci-20261215.log`).
- Clippy do escopo: **VERDE** (`bluetooth-clippy-20261215.log`).
- Ledger: **494 ok / 0 falhas** (`bluetooth-ledger-20261215.log`).
- `bash tools/fmt-gate.sh`: **VERDE** (`bluetooth-fmt-20261215.log`).
- No-readback estático: **VERDE** (`bluetooth-no-readback-20261215.log`);
  runtime não executado.
- `git diff --check`: limpo.
