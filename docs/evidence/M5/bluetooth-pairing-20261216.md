# M5 — Pareamento Bluetooth com Agent1 e confirmação explícita

Data: 2026-12-16 (UTC).

## Implementação

- Agente próprio `org.bluez.Agent1` na conexão persistente do Shellkit,
  registrado com `DisplayYesNo`; não chama `RequestDefaultAgent`.
- `RequestConfirmation`, `RequestAuthorization`, `DisplayPinCode` e
  `DisplayPasskey` publicam uma pergunta real em `bluetooth.pairing`.
- `pair(id)` chama `Device1.Pair` somente para um Device1 presente no
  ObjectManager. `pair(id, accepted)` apenas responde ao `oneshot` pendente.
- A UI tem Parear somente em não pareados e Confirmar/Cancelar na pergunta.
  Nenhuma confirmação é automática.

## Layout que bloqueava o aceite

Na primeira tentativa, a central de notificações (`top:250`) cobria os botões
de confirmação. O exemplo minimal passou a colocar QuickSettings e notificações
em uma única coluna vertical rolável, com ambos `position:static`. O dono
confirmou que a sobreposição foi resolvida.

## Aceite físico

Na instância `shellkit-bluetooth-pair-manual-7`, o dono confirmou o código no
telefone e no Shellkit e respondeu **“certom funcionou”**. Antes da
reinicialização do harness, o log da instância mostrou
`confirmação Bluetooth respondida; accepted=true`, `BlueZ Pair concluído;
Paired=true` e snapshot com `paired=true, pairing=null`.

O harness apagou `/tmp/opencode/shellkit-bluetooth-pair-manual-{6,7}.log` antes
que o recorte fosse copiado. Essas linhas NÃO são apresentadas como arquivo de
evidência bruta preservado. A evidência bruta restante é a nova leitura em
`bluetooth-pairing-manual-20261216.log`: `Paired` retorna `b true` para o
Infinix SMART 8 (e `Connected` retorna `b false`, sem inventar conexão ativa).

## Segredo temporário no log — corrigido

A primeira versão serializava `bluetooth.pairing.passkey` no log geral de
serviços. Isso contradizia a regra de não registrar o código. O daemon agora
chama `redact_pairing_secret` antes de logar o snapshot, substituindo o valor
por `<redacted>` sem alterar o snapshot entregue à UI. Há teste com código de
exemplo que verifica redação e preservação dos demais campos.

Os arquivos temporários foram removidos pela reinicialização do harness; nenhum
log com o código real foi adicionado ao repositório. A evidência permanente
contém somente estados, nunca o passkey.

## Verificação local

- `ts-rs`: 49/49, incluindo `BluetoothPairingState`.
- Agente: 2/2 (aceite espera resposta e zeros à esquerda; rejeição/cancel).
- Ponte: teste específico preserva `000042` e `response_required`.
- RPC: parâmetros inválidos rejeitados sem iniciar Pair.
- Core: 21/21; React: 17/17.
- `cargo build -p shellkitd`: verde.

## Gates

- Bluetooth services/state: **2+1 verdes** (`bluetooth-pairing-rust-20261216.log`).
- RPC + redação de segredo: **verde** (`bluetooth-pairing-rpc-20261216.log`).
- SDK: **VERDE**, 21 core + 17 React e examples (`bluetooth-pairing-sdk-ci-20261216.log`).
- Clippy do escopo: **VERDE** (`bluetooth-pairing-clippy-20261216.log`).
- fmt: **VERDE** (`bluetooth-pairing-fmt-20261216.log`).
- Ledger: **505 ok / 0 falhas** (`bluetooth-pairing-ledger-20261216.log`).
- No-readback estático: **VERDE** (`bluetooth-pairing-no-readback-20261216.log`);
  runtime não executado.
- `cargo test --workspace`: **1 falha ambiental conhecida** em
  `wifi_leitura_tolera_pontos_de_acesso_obsoletos`, que exige APs legíveis. O
  NetworkManager estava com `WirelessEnabled b false` (leitura por busctl) e o
  teste falhou com “APs legíveis devem permanecer”; 29 outros testes do crate
  passaram antes da interrupção. Nenhum rádio foi ligado para forçar o gate.
  Saída: `bluetooth-pairing-workspace-20261216.log`.

O teste físico de despareamento é separado e ainda não foi executado.
