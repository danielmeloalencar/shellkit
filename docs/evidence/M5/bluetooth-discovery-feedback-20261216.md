# M5 — Feedback de descoberta Bluetooth

Data: 2026-12-16 (UTC).

## Diagnóstico

O dono relatou que "buscar dispositivos" não funcionava e não indicava a busca.
O log `bluetooth-discovery-manual-20261216.log` mostra que o mecanismo já
aceita: `BlueZ StartDiscovery aceito` aparece várias vezes e, em outro ciclo,
`discovering=true` com `Infinix SMART 8`. **Correção posterior:** o dono
esclareceu que essa aparição foi causada pela busca dos settings do GNOME; este
log não prova a descoberta do Shellkit. A falha de descoberta foi reproduzida
sem GNOME e corrigida pela conexão persistente documentada em
`bluetooth-discovery-persistent-20261216.md`.

A chamada D-Bus termina imediatamente, então `bluetoothBusy` desaparecia antes
do snapshot de 3 s. Além disso, não havia `state.set` imediato como no toggle
Wi-Fi.

## Correção

- `startDiscovery`/`stopDiscovery` agora releem `Discovering` e retornam o
  valor real, publicado via `state.set` com `op:"set"`.
- `setPowered` relê `Powered` e publica o valor real.
- `discoveryTarget` mantém “Buscando dispositivos…” até o snapshot confirmar
  o valor desejado. O botão fica desabilitado durante a transição e um timeout
  de 12 s mostra erro se a confirmação não chegar.
- A seção também mostra “Buscando dispositivos…” no título enquanto a
  descoberta está ativa.

## Verificação

- `bluetooth-discovery-green-rust-20261216.log`: 1/1, `state.set` imediato com
  `op:"set"` e path `bluetooth/discovering`.
- `bluetooth-discovery-green-react-20261216.log`: typecheck + 16/16; descoberta
  confirmada mostra `data-shellkit-bluetooth-discovering="true"` e o texto de
  busca.

## Gates finais

- `cargo test --workspace`: **0 falhas**, 51 testes do `shellkitd`
  (`bluetooth-discovery-workspace-20261216.log`).
- `bash tools/evidence/sdk-ci.sh`: **VERDE**, 21 core + 16 React
  (`bluetooth-discovery-sdk-ci-20261216.log`).
- Clippy do escopo: **VERDE** (`bluetooth-discovery-clippy-20261216.log`).
- Ledger: **496 ok / 0 falhas** (`bluetooth-discovery-ledger-20261216.log`).
- `bash tools/fmt-gate.sh`: **VERDE** (`bluetooth-discovery-fmt-20261216.log`).
- No-readback estático: **VERDE** (`bluetooth-discovery-no-readback-20261216.log`);
  runtime não executado.
- `git diff --check`: limpo.
