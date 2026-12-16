# M5 — Descoberta Bluetooth com conexão D-Bus persistente

Data: 2026-12-16 (UTC).

## Problema e correção da evidência anterior

Nas tentativas 3 e 4, `StartDiscovery` era aceito e retornava
`Discovering=true`, mas nenhum `Device1` aparecia sem abrir os settings do
GNOME. O dono esclareceu que as aparições anteriores do telefone tinham sido
causadas pela busca do GNOME; portanto aqueles logs **não** provavam a busca do
Shellkit.

O teste direto com `busctl call ... StartDiscovery` reproduziu o mesmo efeito:
a chamada retornava, o cliente saía e `Discovering` voltava a `false`. A causa
era abrir uma conexão D-Bus nova por ação e derrubá-la ao fim do RPC. O BlueZ
vincula a descoberta ao cliente chamador.

## Correção

`crates/shellkit-services/src/lib.rs` passa a manter
`BLUETOOTH_CONNECTION: OnceLock<Connection>` até o fim do processo. A mesma
conexão atende `StartDiscovery`/`StopDiscovery`, `Powered` e as leituras
periódicas de `GetManagedObjects`. Uma inicialização concorrente usa a primeira
conexão; a perdedora ainda não emitiu ação.

Objetos `Device1` reais sem `Alias`/`Name` deixam de ser descartados: até o nome
ser resolvido, a UI mostra o caminho do objeto. Durante a descoberta, uma lista
vazia continua mostrando “Buscando dispositivos…” em vez de “Nenhum dispositivo
conhecido”.

## Prova física sem GNOME Settings

Instância nested `shellkit-bluetooth-discovery-manual-5`, usando somente o botão
do Shellkit. O dono deixou o telefone visível, clicou em **Buscar dispositivos**
e confirmou: **“agora funciona”**. Nenhum pareamento/conexão foi executado.

Evidência bruta: `bluetooth-discovery-persistent-manual-20261216.log`.

- Linha de ação: `BlueZ StartDiscovery aceito; Discovering=true`.
- Snapshots seguintes continuam com `discovering=true` — a sessão não morre no
  fim do RPC.
- O ObjectManager publica `dev_34_5C_3B_85_75_AA` (`HY300por`) e depois
  `dev_98_B7_1E_58_81_08` (`Infinix SMART 8`), ambos inicialmente
  `paired=false, connected=false`.
- Leitura posterior independente com `busctl get-property ... Discovering`
  retorna `b true`.

## Verificação local

- `cargo test -p shellkit-services`: **28/28**.
- `npm --prefix packages/react run typecheck`: verde.
- `npm --prefix packages/react test`: **16/16**.
- `cargo build -p shellkitd`: verde.
- `npm --prefix examples/minimal run build`: verde.

## Gates finais

- `cargo test --workspace`: **0 falhas**, 51 testes do `shellkitd`
  (`bluetooth-discovery-persistent-workspace-20261216.log`).
- `bash tools/evidence/sdk-ci.sh`: **VERDE**, 21 core + 16 React e builds dos
  examples (`bluetooth-discovery-persistent-sdk-ci-20261216.log`).
- Clippy do escopo: **VERDE** (`bluetooth-discovery-persistent-clippy-20261216.log`).
- Ledger: **497 ok / 0 falhas** (`bluetooth-discovery-persistent-ledger-20261216.log`).
- `bash tools/fmt-gate.sh`: **VERDE** (`bluetooth-discovery-persistent-fmt-20261216.log`).
- No-readback estático: **VERDE** (`bluetooth-discovery-persistent-no-readback-20261216.log`);
  runtime não executado.
- `git diff --check`: limpo.

O pareamento continua separado: nenhum `Device1.Pair` foi chamado nesta prova.
