# M5 — Despareamento Bluetooth explícito

Data: 2026-12-16 (UTC).

## Implementação

- `bluetooth.forget(id)` usa `org.bluez.Adapter1.RemoveDevice(o)`, documentado
  em `bluetooth-pairing-sources-20261216.md`.
- O id precisa ser um Device1 existente no ObjectManager. O adaptador é o
  prefixo do path antes de `/dev_`; a web não escolhe um destino arbitrário.
- O botão **Desparear** só aparece com `paired=true`; em não pareados aparece
  **Parear**. O clique é a única origem da remoção.
- O RPC retorna `requested=true`, sem declarar remoção antes da confirmação.
  O ObjectManager e os snapshots posteriores são a prova autoritativa.

## Prova física

Instância `shellkit-bluetooth-unpair-manual-8`. O telefone Infinix SMART 8
estava pareado. O dono clicou em **Desparear** e relatou **“cliquei e ja
despareou”**.

Evidência bruta:

- `bluetooth-unpair-manual-20261216.log`:
  - snapshot inicial com `paired=true`;
  - `[m5] BlueZ RemoveDevice aceito`;
  - snapshots seguintes com `devices=[]` e `pairing=null`;
  - leitura posterior de `Device1.Paired` falha porque o objeto/interface não
    existe mais.
- `bluetooth-unpair-object-manager-20261216.log`: `GetManagedObjects` posterior
  não contém `dev_98_B7_1E_58_81_08` nem qualquer `org.bluez.Device1`.

Nenhum teste automático chamou RemoveDevice; a alteração física foi feita
somente pelo clique do dono.

## Verificação local

- RPC com id ausente: `invalid_params`, sem tocar no dispositivo.
- Core: 21/21, incluindo payload `bluetooth.forget {id}`.
- React: 17/17, incluindo Desparear em pareado e sua ausência em não pareado.
- Typecheck e builds dos examples: verdes.

## Gates finais

- `cargo test --workspace -- --skip wifi_leitura_tolera_pontos_de_acesso_obsoletos
  --skip network_wifi_acoes_no_networkmanager_real`: **0 falhas**, 50 testes do
  shellkitd, 29 do services e todos os demais
  (`bluetooth-unpair-workspace-20261216.log`). Os dois skips são explícitos:
  com `WirelessEnabled=false`, o primeiro exige APs e o segundo tenta scan,
  recusado pelo NetworkManager como “Scanning not allowed while unavailable”.
  Nenhum rádio foi alterado para forçar o gate.
- `bash tools/evidence/sdk-ci.sh`: **VERDE**, 21 core + 17 React
  (`bluetooth-unpair-sdk-ci-20261216.log`).
- Clippy do escopo: **VERDE** (`bluetooth-unpair-clippy-20261216.log`).
- fmt: **VERDE** (`bluetooth-unpair-fmt-20261216.log`).
- Ledger: **508 ok / 0 falhas** (`bluetooth-unpair-ledger-20261216.log`).
- No-readback estático: **VERDE** (`bluetooth-unpair-no-readback-20261216.log`);
  runtime não executado.
- `git diff --check`: limpo.
