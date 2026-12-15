# M5 — Quick settings: ações Wi-Fi no NetworkManager

Data: 2026-12-15 (UTC) · **Bloco ENTREGUE; scan físico PROVADO no follow-up
com placa Wi-Fi**. O M5 continua em andamento; `wifi.connect` e os demais
quick settings não foram fechados aqui.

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

- `wifi.setEnabled {enabled: bool}` grava
  `org.freedesktop.NetworkManager.WirelessEnabled` e devolve `{enabled}` após
  aceite. Parâmetro ausente ⇒ `invalid_params`.
- `wifi.scan` procura um dispositivo `DeviceType=2` e chama
  `RequestScan({})`. Devolve `{requested: true}` somente se o daemon aceitar;
  isto não afirma que a varredura terminou.
- Sem dispositivo Wi-Fi ⇒ `not_found`; NetworkManager indisponível ⇒
  `unsupported`; recusa D-Bus ⇒ `internal` com o erro real.
- `QuickSettings` ganhou “Buscar redes”. O toggle e o botão de scan só são
  renderizados com `wifi.present`, não apenas com o domínio `ready`.

**Scan físico na entrega inicial: NÃO EXECUTADO** (sem Device.Wireless).
O follow-up da seção 5, já com placa, comprovou `requested=true` pelo RPC.
`wifi.connect` continua `unsupported`.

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

## 5. Follow-up com Wi-Fi e Bluetooth instalados

Depois da instalação dos dispositivos, `Devices/4` passou a ser `DeviceType=2`
e Bluetooth passou a `present=true`. A leitura inicial caiu com `wifi=null`
por duas causas reais:

1. `/AccessPoint/11` e `/12` desapareceram entre a lista e a leitura. Um AP
   obsoleto derrubava todo o domínio; agora ele é ignorado individualmente.
2. `AccessPoint.Strength` é `y` (`u8`), não `u32`
   (`network-ap-types-20261215.log`). O tipo foi corrigido.

O teste `wifi_leitura_tolera_pontos_de_acesso_obsoletos` reprovou primeiro com
`domínio Wi-Fi caiu por ponto de acesso obsoleto`
(`network-stale-ap-red-20261215.log`). Depois das duas correções:

```
Wi-Fi presente; 3 APs legíveis
test result: ok. 1 passed; 0 failed
```

Log: `network-stale-ap-green-20261215.log`.

A primeira validação nested também revelou que o SDK chamava
`wifi.setEnabled`/`wifi.scan`, mas o Rust registrava métodos `network.*` e o
console mostrava `método RPC desconhecido`. O contrato foi alinhado aos nomes
públicos `wifi.*`; o teste `ações Wi-Fi usam os métodos RPC registrados pelo
shellkitd` fixa o mapa JS (20 testes core, `network-core-tests-20261215.log`).

Com placa e contrato corrigidos, o RPC real foi além do `not_found` inicial:

```
[m5] WirelessEnabled=true aplicado
WirelessEnabled idempotente confirmado: true
[m5] RequestScan aceito pelo NetworkManager
RequestScan aceito pelo NetworkManager
test ... ok
```

Log: `network-wifi-rpc-contract-green-20261215.log`. **Scan físico PROVADO**
pelo aceite real de `RequestScan`; a conclusão da varredura continua sendo
representada apenas pela atualização posterior do snapshot, nunca por
`requested=true` sozinho.

## 6. Feedback visual da UI — APROVADO

O dono relatou duas falhas de UX: ao desligar e ligar o rádio, a interface
demorava a deixar de mostrar “desligado”; e “Buscar redes” não abria lista.
Correções:

- `wifi.setEnabled` relê `WirelessEnabled` após a escrita e publica
  `state.set` imediato com o valor real (`op:"set"`, path `wifi/enabled`), sem
  estado otimista;
- o preset mostra “Desligando Wi-Fi…” / “Ligando Wi-Fi…” até o snapshot
  autoritativo confirmar, com timeout de 8 s e erro visível se não confirmar;
- “Buscar redes” abre uma lista com SSID, sinal e proteção, mostra
  “Buscando…”, desativa o scan com o rádio desligado e exibe falhas no painel.

Testes: `network-ui-feedback-rust-20261215.log` (state.set imediato) e
`network-ui-feedback-react-20261215.log` (14/14, typecheck verde).
Sessão manual: exit 0, `WirelessEnabled=false aplicado e relido` e
`RequestScan aceito`; sem `console Error` de RPC na sessão final.
Aceite literal: **“aprovado. Siga para a proxima etapa”**, em
`wifi-ui-approval-20261215.txt`.

## 7. Etapa seguinte — connect/disconnect (mecanismo pronto, prova física pendente)

`Settings.ListConnections` contém apenas perfis cabeado, loopback e docker
(`network-settings-introspection-20261215.log`); **não há perfil Wi-Fi salvo**.
O `wifi.connect` então procura um AP visível com o SSID pedido:

- perfil salvo encontrado ⇒ `ActivateConnection(profile, device, /)`;
- sem perfil, AP aberto ⇒ `AddAndActivateConnection({}, device, ap)`;
- sem perfil, AP protegido ⇒ exige `password` (`invalid_params` se ausente) e
  envia `802-11-wireless-security.psk` apenas na chamada D-Bus, sem log.

`wifi.disconnect` usa `Device.Disconnect()` e exige `ActiveAccessPoint != /`.
O teste `wifi_connect_disconnect_contrato_sem_mudar_rede` cobre parâmetros
inválidos, SSID inexistente com senha sem criar perfil e desconexão sem rede
ativa — todos `invalid_params`/`not_found` honestos
(`wifi-connect-contract-20261215.log`). Os testes do SDK confirmam
`wifi.connect`/`wifi.disconnect` (20 core) e os botões do preset (14 React).

**Conexão/desconexão física: PROVADA.** O dono escolheu
`sertaonet-fibra-EDMILSON_5G` e forneceu a senha; o modo
`SHELLKIT_PROOF=wifi-connect` a passou direto ao RPC por variável de ambiente.
Marcadores:

```
[wifi-proof] connect aceito pelo NetworkManager (credencial não logada)
[wifi-proof] rede ativa confirmada no snapshot
[wifi-proof] disconnect aceito pelo NetworkManager
[wifi-proof] CONCLUÍDA: connect→snapshot ativo→disconnect→snapshot nulo
```

A primeira tentativa falhou no disconnect porque `Disconnect` estava sendo
chamado na interface `Device.Wireless`; foi corrigido para `Device`. Depois do
aceite, `ActiveAccessPoint=/` e `PrimaryConnectionType=802-3-ethernet`
(`wifi-connect-after-state-20261215.log`). O NetworkManager criou o perfil
salvo 4; o shellkit não escreveu a senha em arquivo nem log — a busca literal
nos logs não encontrou ocorrências. Evidência:
`wifi-connect-physical-20261215.log`.
