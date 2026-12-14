# S5 — Serviços de sistema legíveis (plano)

Marco: M5 · Spike: S5 · Spec: seções 8 e 11 · Iniciado: 2026-12-14 (UTC)
Orçamento R10: 150 chamadas de ferramenta ou 4 h, o que vier primeiro.

## Pergunta e veredito

**Pergunta (SPEC 11):** serviços de sistema são legíveis em snapshot JSON na
máquina real, com ausência tratada?

- **GO:** JSON válido com dados reais por serviço disponível; serviço ausente
  vira `supported: false` com `status: 'unavailable'`, nunca erro; `zbus`
  funciona contra o barramento real.
- **NO-GO:** só se `zbus` não funcionar. Falta de um serviço específico não é
  NO-GO — é `supported: false`.

## Escopo desta entrega

Dentro: criar `crates/shellkit-services`, ler somente propriedades/objetos já
existentes e produzir um snapshot agregado em JSON via um exemplo/binário de
evidência. Domínios: rede (NetworkManager), Bluetooth (BlueZ), energia (UPower
+ power-profiles), brilho (`sysfs`), sessão (logind), notificações (dono atual
do nome), tray/portal (presença no barramento) e desktop entries (arquivos
XDG). Áudio fica limitado à detecção de PipeWire/WirePlumber; a escolha da
biblioteca de áudio (`pipewire` crate vs protocolo pulse) é decisão separada e
será registrada em `docs/OPEN-QUESTIONS.md` com provisão reversível.

Fora: ações de escrita (`connect`, `pair`, `setVolume`, `lock`), servidor de
notificações próprio, StatusNotifierWatcher/DBusMenu, portais, tema/night
light, PAM/greetd (M6) e latência/pacing (M4 permanently fora — ADR-0021).

## Convenções (SPEC 7.3)

Todo provedor devolve um valor imutável com `status:
'loading' | 'ready' | 'unavailable'`, `supported: bool` e, quando pronto, os
dados. Ausência de hardware/serviço nunca lança para o chamador: vira
`supported: false` e `status: 'unavailable'`, com a razão registrada no
snapshot. Nenhuma ação de escrita neste spike.

## Fatos do ambiente (coletados 2026-12-14, brutos em `docs/evidence/S5/`)

- `zbus` **não existe** em `Cargo.lock`: precisa ser adicionado, resolvido e ter
  a fonte consulted na versão exata antes de qualquer chamada (R1/R9.5).
- Barramento do sistema: `org.freedesktop.NetworkManager`,
  `org.freedesktop.UPower`, `org.freedesktop.UPower.PowerProfiles`,
  `net.hadess.PowerProfiles`, `org.freedesktop.login1`, `org.bluez`
  (ativável, não rodando), `org.freedesktop.portal.*` no barramento do usuário.
- Barramento do usuário: `org.freedesktop.Notifications` já pertence ao
  GNOME (`gjs`); `org.pulseaudio.Server` (pipewire-pulse), `org.pipewire.*`,
  `org.gnome.SettingsDaemon.Power`, `org.freedesktop.impl.portal.*`.
- Sem `/sys/class/backlight` nesta máquina: brilho é caso real de
  `supported: false`.
- Ferramentas presentes: `busctl`, `gdbus`, `nmcli`, `bluetoothctl`, `upower`,
  `loginctl`, `pw-cli`, `getfacl`/`setfacl` (M4). `libdbus-1` disponível no
  `pkg-config` (zbus é puro Rust, não depende dele).

## Ordem de execução (uma tarefa por vez, R4)

1. [x] Levantar fatos do ambiente e versões (esta seção).
2. [x] Adicionar `zbus` ao workspace, resolver `Cargo.lock`, materializar a
   fonte com `cargo vendor --locked vendor` e consultar a API na versão
   resolvida (R9.5). Registrar cada assinatura usada no `docs/API-LEDGER.md`
   com `arquivo:linha` da fonte vendorizada. Consultar Context7 para zbus.
3. [x] Implementar `crates/shellkit-services` com tipos de snapshot e
   provedores somente leitura; erro tipado sem vazamento de segredos.
4. [x] Exemplo `s5-snapshot` que imprime o JSON agregado; capturar saída bruta,
   exit code e hashes em `docs/evidence/S5/`.
5. [x] Gates: `cargo fmt --check`, `cargo clippy ... -D warnings`,
   `cargo test`, `tools/api-check.sh --verify-ledger`,
   `tools/evidence/no-readback.sh` (estático), `git diff --check`.
6. [x] Atualizar `docs/STATE.md`, `docs/ROADMAP.md`, relatório com veredito
   GO/NO-GO e evidência bruta; commit pequeno.

## Decisões já tomadas no domicile (reusadas; não re-decidir)

Fonte: `referecias/domicile` (somente leitura, R9). **Diferença crítica:** o
domicile embute Chromium; o shellkit embute Servo e jamais usará Chromium.
Portanto só aproveitamos as decisões de mecanismo de sistema, nunca nada de
motor, `<webview>`, extensões ou DOM.

- **zbus 6.6.0** pinado no lock do domicile
  (`referecias/domicile/Cargo.lock:3737-3740`): usar a mesma versão para
  reaproveitar as assinaturas já conhecidas, desde que compatível com a
  toolchain 1.99.1 do workspace (verificar no resolve).
- **Proxies sem cache:** `zbus::proxy::Builder::new(connection)` com
  `.cache_properties(CacheProperties::No)` para leituras pontuais
  (`referecias/domicile/platform/portals/account/src/lib.rs:158-170`); padrão
  `Proxy::new(&connection, destino, caminho, interface)` em
  `platform/media/miracast/src/p2p.rs:87-94`; chamadas com `zbus::block_on`
  em `platform/core/compositor/src/logind.rs:79-108`.
- **Rede:** ler `org.freedesktop.NetworkManager` no caminho raiz, propriedades
  `Connectivity` e `PrimaryConnection`, e varificar dispositivo/conn ativa/IP
  por `Properties.GetAll` (`platform/system/network/src/networkmanager.ts:17-66`
  e `networkmanager-wifi.ts:30-35`).
- **Brilho:** `/sys/class/backlight`, preferência `firmware > platform > raw`,
  desempate por nome estável, ignorar dispositivo com arquivos ausentes ou
  `max_brightness=0`; diretório ausente ⇒ nenhum backlight
  (`platform/system/backlight/src/read-backlight.ts:11-67`).
- **Áudio:** `pactl -f json info`/`list` via processo, não crate `pipewire`
  (`shells/manganese/shell/docs/HOST-READOUTS.md:43-54`). Adotar como provisão
  reversível; a escolha final vai para `docs/OPEN-QUESTIONS.md`.
- **Notificações/tray:** o compositor é dono de
  `org.freedesktop.Notifications` e host de StatusNotifierItem/DBusMenu
  (`docs/architecture/NOTIFICATIONS.md`, `SYSTEM-TRAY.md`). No S5 somente
  observar quem possui o nome; servidor/próprio host fica para M5 posterior.

## Decisões e riscos

- **Risco:** `zbus` sem versão pinada no lock. Mitigação: resolver, vendorizar,
  consultar e registrar antes de codar; nunca chutar assinatura (R1).
- **Risco:** nome `org.freedesktop.Notifications` já ocupado pelo GNOME nesta
  máquina. Mitigação: S5 apenas observa o dono atual; servidor próprio é M5
  posterior e exige parar o GNOME ou rodar em sessão própria.
- **Risco:** BlueZ ativável mas parado. Mitigação: não ativar serviços em
  spike somente leitura; reportar `supported: false` com razão explícita.
- **Risco:** áudio sem API DBus estável para volume. Mitigação: detectar
  presença de PipeWire/WirePlumber e abrir OQ para escolha de biblioteca;
  provisão reversível = usar `pw-cli` somente como evidência, sem acoplar
  código a ele.

## Critérios de saída

Relatório `docs/spikes/S5/REPORT.md` com veredito, comandos e saídas brutas;
JSON de snapshot real em `docs/evidence/S5/`; gates verdes; ledger com as
APIs de `zbus` efetivamente usadas; nenhuma ação de escrita executada.
