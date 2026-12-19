# M5 Fase 0 — tempo por domínio em `collect()` (instrumentação)

Data: 2026-12-18 · Repositório `a7f5b5e` + instrumentação local de medição.

## Instrumentação

`crates/shellkit-services/src/lib.rs::collect()` agora mede cada domínio com
`TimingGuard` (`Instant::now()` no início, `eprintln!` no `Drop`) e emite
`[m5-svc] dominio=<nome> ms=<f64>` somente quando `SHELLKIT_SVC_TIMING` está
definido no ambiente. Nenhuma outra saída muda; o tipo de retorno é o mesmo.

## Comando executado (neste ambiente do agente — NÃO é tty3)

```bash
cd /home/daniel/shellkit
cargo build -p shellkit-services --example s5-snapshot
SHELLKIT_SVC_TIMING=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus \
  timeout 120 /home/daniel/.cache/shellkit/shellkit-target/debug/examples/s5-snapshot \
  > /tmp/opencode/m5-phase0-snapshot.json 2> /tmp/opencode/m5-phase0-timing.txt
echo "EXIT=$?"
grep '\[m5-svc\]' /tmp/opencode/m5-phase0-timing.txt
```

EXIT real: `0`. Saída bruta:

```
[m5-svc] dominio=network ms=3.6183199999999998
[m5-svc] dominio=bluetooth ms=50009.791149000004
[m5-svc] dominio=power ms=3.1125100000000003
[m5-svc] dominio=brightness ms=0.022010000000000002
[m5-svc] dominio=night_light ms=0.80901
[m5-svc] dominio=theme ms=5.4983189999999995
[m5-svc] dominio=session ms=0.51167
[m5-svc] dominio=notifications ms=0.16473000000000002
[m5-svc] dominio=tray ms=0.25284
[m5-svc] dominio=audio ms=40.957097999999995
[m5-svc] dominio=apps ms=3.11774
[m5-svc] dominio=total ms=50069.059946
```

## Tabela (medida, não estimativa)

| Domínio | ms |
|---|---:|
| network | 3,6 |
| **bluetooth** | **50.009,8** |
| power | 3,1 |
| brightness | 0,02 |
| night_light | 0,8 |
| theme | 5,5 |
| session | 0,5 |
| notifications | 0,16 |
| tray | 0,25 |
| audio | 41,0 |
| apps | 3,1 |
| **total (sequencial)** | **50.069,1** |

## Confirmação da causa raiz (leitura + medição)

- `lib.rs:918 read_bluetooth()` chama `bluetooth_objects()`; `lib.rs:886`
  `bluetooth_objects()` chama `bluetooth_connection()` que registra o Agent1
  (`RegisterAgent` em `org.bluez`) e depois faz `GetManagedObjects`. Nenhum dos
  dois checa `ListNames` antes.
- `/usr/share/dbus-1/system-services/org.bluez.service` (saída bruta):
  ```
  [D-BUS Service]
  Name=org.bluez
  Exec=/bin/false
  User=root
  SystemdService=dbus-org.bluez.service
  ```
  `systemctl is-active bluetooth` → `inactive`. Cada chamada ao nome ausente
  custa `service_start_timeout=25000ms` (padrão do system bus;
  `/usr/share/dbus-1/system.conf:119` mantém o limite comentado). Duas chamadas
  = ~50 s, batendo com a medição de 50.009,8 ms.
- `read_night_light` (`lib.rs:1320`) e `read_tray` (`lib.rs:1427`) JÁ usam
  `list_names` (`lib.rs:352`) e por isso terminam em <1 ms.
- Correção de comando do briefing: `busctl --system cat ...` **não existe**
  (`Unknown command verb 'cat'`); a leitura foi feita com `cat` direto.

## Medição na tty3 — EXECUTADA pelo dono (2026-12-19)

Log: `docs/evidence/M4/tty-20261219-021022.log`. O launcher registrou
`SHA256 do binário: 715c350b5dc7cffba3c7195b42da20697d68d46de1ccde767c6875b5a6e81772`
— exatamente o binário instrumentado preparado. `owned=true` nos três nomes
(`[m5] notifications server: owned=true`, `[m5] tray watcher: owned=true`,
`[shellkit-services] portal backend: owned=true`) e
`[m5] audio watcher: pactl subscribe ativo` no boot.

Saída bruta (`grep '\[m5-svc\]'` no log):

```
[m5-svc] dominio=network ms=3.8146999999999998
[m5-svc] dominio=bluetooth ms=50000.12046
[m5-svc] dominio=power ms=3.09306
[m5-svc] dominio=brightness ms=0.0261
[m5-svc] dominio=night_light ms=0.19714
[m5-svc] dominio=theme ms=5.711219
[m5-svc] dominio=session ms=0.5205299999999999
[m5-svc] dominio=notifications ms=0.15018
[m5-svc] dominio=tray ms=0.14621
[m5-svc] dominio=audio ms=311.86135199999995
[m5-svc] dominio=apps ms=3.4034899999999997
[m5-svc] dominio=total ms=50329.85489
```

| Domínio | tty3 ms | agente ms |
|---|---:|---:|
| network | 3,8 | 3,6 |
| **bluetooth** | **50.000,1** | **50.009,8** |
| power | 3,1 | 3,1 |
| brightness | 0,03 | 0,02 |
| night_light | 0,20 | 0,8 |
| theme | 5,7 | 5,5 |
| session | 0,52 | 0,51 |
| notifications | 0,15 | 0,16 |
| tray | 0,15 | 0,25 |
| audio | 311,9 | 41,0 |
| apps | 3,4 | 3,1 |
| **total** | **50.329,9** | **50.069,1** |

O domínio que publicou primeiro teve <1 s (todos exceto bluetooth terminaram
em ≤ 311,9 ms); `[m5] settings portal: scheme=Some("dark")` e
`[m5] services changed` aparecem só depois dos 50 s do ciclo sequencial.
Nenhum outro domínio mostrou timeout de ativação — a hipótese do briefing
confirma-se sem contradição. Justificativa do timeout de 2 s da Fase 1: o
domínio sadio mais lento medido foi 311,9 ms (≈6× de margem), contra
25.000 ms de ativação do `org.bluez` — 2 s é ~40× o pior sadio e metade do
timeout do D-Bus, sem mascarar leituras reais.

## Preparação para a medição na tty3 (executada; registro histórico)

`tools/test-tty.sh` **não compila Rust**: usa
`~/.cache/shellkit/shellkit-target/debug/shellkitd`. O binário foi recompilado
com a instrumentação e contém o marcador `[m5-svc] dominio=` (`strings | grep -c`
→ 1). SHA-256:

```
715c350b5dc7cffba3c7195b42da20697d68d46de1ccde767c6875b5a6e81772
```

Comando (tty3, sem sudo, após login do getty):

```bash
SHELLKIT_SVC_TIMING=1 SHELLKIT_SECONDS=120 ./tools/test-tty-quick.sh
```

`tools/test-tty-quick.sh` chama `env` **sem `-i`**, então a variável chega ao
`shellkitd`. O log sai em `docs/evidence/M4/tty-<timestamp>.log` e o launcher
registra o SHA do binário — conferir que bate com o hash acima.

## Limite honesto da evidência

Esta execução ocorreu no ambiente do agente (sem tty, sem sessão gráfica),
usando o system bus e `DBUS_SESSION_BUS_ADDRESS=/run/user/1000/bus`. Ela **NÃO**
substitui a medição pedida na tty3 sem sudo: `tty` aqui responde
`não é um tty`, e o agente não pode deslogar o GNOME/trocar de VT. O run tty3
foi **EXECUTADO pelo dono na tty3** (seção acima); a medição do agente é
apenas o pré-run que preparou o binário e a instrumentação.
