# M5 — Quick settings: ações Wi-Fi no NetworkManager

Data: 2026-12-15 (UTC) · **Bloco ENTREGUE; scan físico PARCIAL por ausência de
hardware**. O M5 continua em andamento; `network.connect` e os demais quick
settings não foram fechados aqui.

## 1. Fontes consultadas

- NetworkManager vivo **1.52.1**, barramento do sistema:
  `network-nm-root-introspection-20261215.log` mostra
  `WirelessEnabled property b true emits-change writable`.
- Context7 `/websites/networkmanager_dev_api`:
  `WirelessEnabled readwrite b`; `Device.Wireless.RequestScan(a{sv})` solicita
  uma varredura e sua conclusão é observada por `LastScan`/`PropertiesChanged`.
- Domicile `platform/system/network/src/networkmanager-wifi.ts:62-86`:
  escrita de `WirelessEnabled` e `RequestScan` com dicionário vazio.
- Dispositivos reais: `network-nm-devices-20261215.log` contém Devices/1..3;
  `network-nm-device-types-20261215.log` lê tipos **32, 1 e 13**. Nenhum é
  `DeviceType=2` (Wi-Fi), portanto `wifi.present=false` está correto.

## 2. Red → green com RPC e NetworkManager reais

O teste `rpc_service_tests::network_wifi_acoes_no_networkmanager_real` foi
adicionado antes do handler. Antes da implementação:

```
left: "unsupported"
right: "invalid_params"
test ... FAILED
```

Log: `network-actions-red-20261215.log`.

Depois da implementação:

```
[m5] WirelessEnabled=true aplicado
WirelessEnabled idempotente confirmado: true
RequestScan sem dispositivo: not_found honesto
test rpc_service_tests::network_wifi_acoes_no_networkmanager_real ... ok
```

Log: `network-actions-green-20261215.log`.

A escrita usou **o valor já ativo**, `true → true`: o estado do rádio não foi
alterado. Uma segunda leitura confirmou o valor. Não foi necessária aprovação
para desligar/ligar a rede porque nenhuma transição foi feita.

## 3. Contrato entregue

- `network.setWifiEnabled {enabled: bool}` grava
  `org.freedesktop.NetworkManager.WirelessEnabled` e devolve `{enabled}` após
  aceite. Parâmetro ausente ⇒ `invalid_params`.
- `network.scan` procura um dispositivo `DeviceType=2` e chama
  `RequestScan({})`. Devolve `{requested: true}` somente se o daemon aceitar;
  isto não afirma que a varredura terminou.
- Sem dispositivo Wi-Fi ⇒ `not_found`; NetworkManager indisponível ⇒
  `unsupported`; recusa D-Bus ⇒ `internal` com o erro real.
- `QuickSettings` ganhou “Buscar redes”. O toggle e o botão de scan só são
  renderizados com `wifi.present`, não apenas com o domínio `ready`.

**Scan físico: NÃO EXECUTADO.** Nesta máquina não há objeto Device.Wireless.
O caminho de ausência foi exercido de verdade; o caminho `requested=true`
fica para hardware/VM com Wi-Fi. `network.connect` continua `unsupported`.

O teste React `quick settings só mostra ações Wi-Fi com dispositivo presente`
confirma os dois botões com `present=true` e a ausência de ambos com
`present=false`: **14/14 testes React verdes** (`network-react-tests-20261215.log`).

## 4. Gates

- `cargo test --workspace` (`network-workspace-tests-20261215.log`):
  **0 falhas**, incluindo **49 testes shellkitd** e 27 services.
- `cargo clippy -p shellkit-services -p shellkit-state -p shellkit-compositor
  -p shellkitd --all-targets -- -D warnings` (`network-clippy-20261215.log`):
  **VERDE** no escopo; avisos das fontes congeladas do Servo permanecem fora
  do diff.
- `bash tools/evidence/sdk-ci.sh` (`network-sdk-ci-20261215.log`): **VERDE**,
  19 core + 14 React, typechecks, builds, imports e render gates.
- `bash tools/api-check.sh --verify-ledger` (`network-ledger-20261215.log`):
  **477 ok / 0 falhas**.
- `bash tools/fmt-gate.sh` (`network-fmt-gate-20261215.log`): **VERDE**.
- `bash tools/evidence/no-readback.sh` (`network-no-readback-20261215.log`):
  **VERDE, somente estático**; runtime NÃO EXECUTADO.
- `git diff --check`: limpo.

Nenhum teste nested com uma placa Wi-Fi nem aceite visual é reivindicado. A
prova de escrita é o RPC real contra o NetworkManager; a cobertura visual do
preset é `renderToString` com `MockDesktop`.
