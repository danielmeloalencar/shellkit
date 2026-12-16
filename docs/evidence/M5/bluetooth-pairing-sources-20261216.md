# Fontes consultadas — pareamento BlueZ / Agent1

Data: 2026-12-16 (UTC).

## BlueZ oficial via Context7 `/bluez/bluez`

### `doc/org.bluez.Device.rst`

- `void Pair()` na interface `org.bluez.Device1`, path
  `[prefix]/{hci0,hci1,...}/dev_{BDADDR}`, sem argumentos.
- Inicia o pareamento e usa o agente registrado pela aplicação; sem ele, usa o
  default. Sem nenhum agente, falha.
- Erros documentados incluem `AuthenticationCanceled`, `AuthenticationFailed`,
  `AuthenticationRejected`, `AuthenticationTimeout` e
  `ConnectionAttemptFailed`.

### `doc/org.bluez.AgentManager.rst`

- `RegisterAgent(object agent, string capability)` em
  `org.bluez.AgentManager1`, path `/org/bluez`.
- Capacidades documentadas: `DisplayOnly`, `DisplayYesNo`, `KeyboardOnly`,
  `NoInputNoOutput`, `KeyboardDisplay` e string vazia como fallback.
- Cada aplicação registra um agente; ações disparadas por ela usam esse agente.

### `doc/org.bluez.Agent.rst`

- `RequestConfirmation(object device, uint32 passkey)`: resposta vazia ou
  `org.bluez.Error.Rejected`/`Canceled`; passkey deve ser exibido com seis
  dígitos e zeros à esquerda.
- `DisplayPinCode(object device, string pincode)` e
  `DisplayPasskey(object device, uint32 passkey, uint16 entered)` exibem código.
- `RequestAuthorization(object device)` exige autorização explícita.
- `Cancel()` informa cancelamento da solicitação; `Release()` libera o agente.

Consulta registrada: “Device1.Pair method preconditions errors CancelPairing
Paired property and whether an agent is required” e consulta separada para
Agent1/RegisterAgent/capabilities, ambas em 2026-12-16.

## Fonte viva desta máquina

`bluetooth-agent-manager-introspection-20261216.log`:

```text
.RegisterAgent          method    os
.RequestDefaultAgent    method    o
.UnregisterAgent        method    o
```

O Shellkit chama somente `RegisterAgent(path, "DisplayYesNo")`. Não chama
`RequestDefaultAgent`, portanto não toma o lugar do agente padrão do GNOME.

## zbus 6.6.0 pinado no lock

- `vendor/zbus/src/fdo/error.rs:4-17`: padrão real de `DBusError` com
  `#[zbus(prefix = "...", impl_display = true)]`; o agente usa o mesmo padrão
  para `org.bluez.Error.Rejected` e `Canceled`.
- `futures-channel` já é dependência do crate (fila de portais); `oneshot`
  permite que RequestConfirmation/Authorization esperem sem bloquear o executor.
- A conexão persistente introduzida em `6e4d9a7` hospeda o objeto Agent1 na
  mesma conexão que emite `Pair`.

## Escopo escolhido

`DisplayYesNo`: comparação numérica e autorização com Confirmar/Cancelar. Não se
anuncia `KeyboardDisplay` porque ainda não existe entrada de PIN. Códigos são
strings no snapshot para preservar zeros à esquerda e nunca são escritos em
logs. A resposta usa `bluetooth.pair {id, accepted}`; somente a ausência de
`accepted` inicia `Device1.Pair`.

## Despareamento — `org.bluez.Adapter1.RemoveDevice`

Consulta Context7 `/bluez/bluez`, `doc/org.bluez.Adapter.rst`, em 2026-12-16:

- `void RemoveDevice(object device)` no adaptador `[prefix]/{hci0,hci1,...}`.
- Remove o objeto remoto e as informações em cache, inclusive bonding.
- Erros documentados: `org.bluez.Error.InvalidArguments` e `Failed`.
- `bluetoothctl remove <dev>` usa esse mesmo método.

A fonte viva já preservada em `bluetooth-adapter-introspection-20261215.log:3`
confirma `.RemoveDevice method o`. O Shellkit só usa um path Device1 obtido do
ObjectManager e chama o adaptador prefixo de `/dev_`; não aceita um path
arbitrário da web. O RPC retorna `requested=true`, e a prova de remoção é a
ausência posterior do objeto no ObjectManager, não uma flag otimista.
