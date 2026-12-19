# Fix: TTY startup bloqueado 51 s por timeout de ativação D-Bus (org.bluez)

## Sintoma

Na sessão TTY (`session` mode), o compositor travava ~51 segundos após
`apps XDG descobertos=91` antes de mostrar `load_status@... HeadParsed`.
Logs físicos (`tty-20261217-151844.log`, `tty-20261217-152041.log`):
```
[p1] apps XDG descobertos=91
... 51 s depois ...
[p1] load_status@51007 HeadParsed
```

O mesmo em runs anteriores (`tty-20261217-020211.log`, `tty-20261217-020449.log`):
`load_status@51364`, `load_status@51099`.

## Causa raiz

`shellkit_services::collect()` chamado **síncrono no thread principal** (linha 4503
de `crates/shellkitd/src/main.rs`) antes de iniciar o loop de eventos.

`collect()` faz `zbus::block_on(async { ... })` que espera:
1. `read_bluetooth()` → `bluetooth_objects()` → `GetManagedObjects` no
   `org.bluez` (system bus).
2. O serviço D-Bus `org.bluez` tem `Exec=/bin/false` (não ativável).
3. zbus tenta ativar o serviço e espera o timeout padrão
   `service_start_timeout=25000ms` (25 s).
4. Como há múltiplos serviços que fazem chamadas D-Bus em sequência, o
   total chega a ~51 s.

Evidência de medição:
```bash
$ python3 -c "
import subprocess,time
for i in range(2):
    t=time.monotonic()
    subprocess.run(['busctl','--system','call','org.bluez','/','org.freedesktop.DBus.ObjectManager','GetManagedObjects'],stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,timeout=30)
    print(f'call {i+1}: elapsed={time.monotonic()-t:.3f}s')
"
call 1: elapsed=25.024s
call 2: elapsed=25.026s
```

## Fix

Remover a chamada síncrona `collect()` do thread principal e usar um
snapshot "loading" (todos os serviços indisponíveis) como estado inicial.
A thread de serviços (já existente, spawnada logo depois) faz a primeira
leitura real assincronamente e envia pelo canal `service_tx`.

### Mudanças

1. **`crates/shellkit-services/src/lib.rs`**: adicionado
   `Snapshot::loading()` → cria snapshot com todos os serviços
   `Service::unavailable("não carregado")`.

2. **`crates/shellkitd/src/main.rs`** (linha 4503-4504):
   - Antes: `let initial_services = shellkit_services::collect();`
   - Depois: `let initial_services = shellkit_services::Snapshot::loading();`
   - Comentário atualizado explicando a motivação.

3. **`docs/API-LEDGER.md`**: removida entrada obsoleta de `dbus-daemon
   --nopidfile` do antigo `test-tty.sh` (removido no ADR-0026).

## Validação

### Startup nested (antes: 51 s → depois: ~0.2 s)
```
[p1] apps XDG descobertos=91
[p1] load_status@203 HeadParsed
[p1] load_status@295 Complete
```

### Testes
- `cargo test -p shellkitd` — 52/52 ok
- `cargo test -p shellkit-services` — 36/36 ok
- `cargo test -p shellkit-state` — 8/8 ok
- `cargo test --workspace` — 158/158 ok
- `bash tools/evidence/sdk-ci.sh` — VERDE
- `cargo fmt --check` — VERDE
- `cargo clippy --workspace --all-targets` — só avisos em examples congelados
- `bash tools/api-check.sh --verify-ledger` — 530 ok, 0 falhas
- `bash tools/evidence/no-readback.sh` — VERDE (estático)
- `git diff --check` — limpo

### Loop de regressão
```bash
$ /tmp/opencode/tty-startup-regression-loop.sh /home/daniel/shellkit/docs/evidence/M4/tty-20261217-152041.log
load_status HeadParsed=51007 ms (limite 5000 ms)
RED: UI/load demora reproduzida (51007 ms)  # log ANTIGO (pré-fix)

$ SHELLKIT_SECONDS=10 ./target/debug/shellkitd nested ...
[p1] load_status@203 HeadParsed  # build PÓS-fix
GREEN: startup dentro do limite
```

## Estado dos serviços no boot

Com o fix, o `shell.hello` inicial traz todos os domínios como `null`
(unavailable). A thread de serviços popula com dados reais nos primeiros
segundos (exceto bluetooth, que continua `unavailable` com razão honesta
enquanto `org.bluez` não estiver rodando). Isso é **comportamento correto
e honesto** — a SPEC 7.3 exige `supported: false` com razão, nunca throw.

## Riscos residuais — CORRIGIDO em 2026-12-19 (Fase 1/M5)

A avaliação anterior ("25 s, aceitável porque a UI carrega") estava **errada
e incompleta**. A medição instrumentada na tty3
(`docs/evidence/M4/tty-20261219-021022.log`, binário
`715c350b…e81772`) mostrou `bluetooth ms=50000.12` — **duas** ativações de
25 s (`RegisterAgent` + `GetManagedObjects`) — e `total ms=50329.85`.

O custo real de ~50 s **governava dados que o usuário vê**, não só o boot:

- o domínio `notifications` (com `owned=true` no mesmo log) só era publicado
  depois dos 50 s, e cada `notify-send` demorava >1 min para aparecer porque
  só entrava no próximo `collect()`;
- o portal Settings ficava com `values(None)` durante os 50 s, então o
  frontend tentava os backends GNOME/GTK ausentes e apps GTK4/Qt esperavam
  pelos timeouts deles.

Portanto **não é aceitável**: startup não bloqueante resolveu só o primeiro
sintoma (`load_status@203`), não a latência dos dados. Correções entregues na
Fase 1 (evidência `docs/evidence/M5/fase1-gates-20261219.md`):

1. guarda `ListNames` antes de qualquer método em nome ausente (bluetooth,
   NetworkManager, UPower/PPD e logind) — `unavailable` imediato e honesto;
2. timeout de 2 s por domínio (justificado: pior domínio sadio medido 311,9 ms);
3. leituras em paralelo em um único `zbus::block_on`;
4. publicação incremental por domínio via `state.set` (boot mantém
   `state.replace`);
5. notificações publicadas no ato do `Notify`/`Close`/DND;
6. tema lido por `gsettings` antes do primeiro `collect()` para o portal
   Settings responder desde o boot.

Medição local pós-correção: `total ms=24,4` (antes 50.069 ms) e nenhum domínio
acima de 24 ms. Permanece pendente a re-validação física na tty3 com o
binário novo (marcadores `[m5] settings portal boot` e
`[m5] service domain published`).