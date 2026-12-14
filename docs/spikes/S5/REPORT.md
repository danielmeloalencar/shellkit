# S5 — Serviços de sistema legíveis (relatório)

Data: 2026-12-14 (UTC) · Marco: M5 · Critério: SPEC 11 (`GO se JSON válido com
dados reais por serviço`; falta de serviço é `supported: false`, só `zbus`
quebrado é NO-GO) · **VEREDITO: GO**.

## O que foi feito

- Criado `crates/shellkit-services`: snapshot agregado, imutável e serializável,
  com `status: 'loading' | 'ready' | 'unavailable'` e `supported: bool` por
  serviço (SPEC 7.3). Nenhuma ação de escrita, nenhuma ativação de serviço.
- `zbus 6.6.0` adicionado ao lock e **vendorizado**; as 12 assinaturas usadas
  (`block_on`, `Connection::system/session`, `proxy::Builder::*`,
  `CacheProperties::No`, `Proxy::get_property/call`) foram lidas na fonte da
  versão exata e registradas em `docs/API-LEDGER.md` (seção S5). Context7
  `/z-galaxy/zbus` 6.6.0 confirmou que a API blocking foi removida na 6.x e que
  `cache_properties(No)` evita propriedades congeladas sem `PropertiesChanged`.
- Decisões reaproveitadas de `referecias/domicile` (somente a parte de
  mecanismo de sistema): backlight por sysfs com preferência
  `firmware > platform > raw` e desempate por nome
  (`platform/system/backlight/src/read-backlight.ts:11-67`), leitura do
  NetworkManager por `Properties.GetAll` (`platform/system/network/src/`),
  proxies sem cache (`platform/portals/account/src/lib.rs:158-170`) e logind
  por `zbus::block_on` (`platform/core/compositor/src/logind.rs:79-108`).
  **Diferença preservada:** o domicile usa Chromium; o shellkit usa Servo e
  jamais usará Chromium. Nada do motor/`<webview>`/extensões foi importado.
- Exemplo `crates/shellkit-services/examples/s5-snapshot.rs` imprime o JSON.

## Evidência bruta

- `docs/evidence/S5/snapshot-20261214.json` — saída real, exit 0; SHA-256
  `ea1b770e2bd356f98fec667cfd1c6dcc54419580ca4387d7a6f418d4d04569d3`.
- `docs/evidence/S5/snapshot-20261214.stderr` — vazio (sem erro).
- `docs/evidence/S5/api-check-20261214.log` — `345 ok, 160 aviso(s), 0 falha(s)`, exit 0.
- `docs/evidence/S5/no-readback-static-20261214.log` — VERDE estático; runtime
  NÃO EXECUTADO (sem binário de apresentação neste spike; coerente com a
  restrição 3, não é gate do S5).
- `docs/evidence/S5/workspace-tests-20261214.log` — `cargo test --workspace`,
  exit 0; 39 testes `shellkitd`, 3 testes `shellkit-services`, 0 falhas.
- Comandos de confirmação de tipos (saídas coladas em `docs/TOOLS.md`, seção S5):
  `busctl --system get-property ...` para NetworkManager (`u 4`, `b true`,
  `b true`, `u 70`), UPower (`b false`, `b false`, `s "1.90.9"`),
  `net.hadess.PowerProfiles` (`s "performance"`) e logind (`s "suspend"`,
  `s "handle-power-key:..."`).

## Resultados por serviço (máquina real)

| Serviço | status | supported | dado real |
|---|---|---|---|
| rede | ready | true | `connectivity=full`, `state=70`, `networking=true`, `wireless=true` |
| Bluetooth | ready | true | `present=false` (`org.bluez` ativável, sem owner) |
| energia | ready | true | `on_battery=false`, `lid=false`, UPower `1.90.9`, perfil `performance` |
| brilho | unavailable | false | sem `/sys/class/backlight` utilizável |
| sessão | ready | true | `HandleLidSwitch=suspend`, `BlockInhibited=handle-power-key:...` |
| notificações | ready | true | owner `:1.38` (GNOME), `owned_by_shellkit=false` |
| tray | unavailable | false | sem `org.freedesktop.StatusNotifierWatcher` |
| áudio | ready | true | PipeWire `1.4.2`, usuário `daniel` (via `pw-cli info 0`) |
| apps | ready | true | 162 entradas XDG, amostra `About`, `Accessibility`, ... |

Sete serviços com dados reais; dois ausentes com razão explícita e sem erro.
Isso satisfaz o critério de GO da SPEC 11.

## Ressalvas e pendências (não reivindicadas como feitas)

- O `org.freedesktop.Notifications` pertence ao GNOME nesta máquina. O
  shellkit não é o dono do nome; servidor próprio é trabalho do M5 posterior.
- `pactl`, escolha do domicile, não está instalado aqui; `pw-cli` foi usado
  como provisão reversível. Registrado em OQ-10. Nenhum crate de áudio foi
  adicionado e nenhum volume foi lido ou escrito.
- BlueZ está ativável mas parado; o spike não ativou o serviço (somente
  leitura). `pair`/`connect` ficam para a tarefa de ações do M5.
- A action de escrita de cada serviço e os hooks do catálogo (SPEC 7.3/7.4)
  continuam fora do S5; o gate de cobertura do catálogo é do M7.
- `no-readback` runtime não foi executado neste spike (sem apresentação).

## Gates

`bash tools/fmt-gate.sh` VERDE ·
`cargo clippy -p shellkit-services --all-targets -- -D warnings` VERDE ·
`cargo test --workspace` exit 0 (0 falhas) ·
`bash tools/api-check.sh --verify-ledger` 0 falhas ·
`bash tools/evidence/no-readback.sh` VERDE estático ·
`git diff --check` limpo.

Orçamento R10: bem abaixo de 150 chamadas e de 4 h. Sem ADR novo: o S5 segue
as decisões do spec e do domicile; a única divergência (áudio) está em OQ-10
com provisão reversível.
