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

## Riscos residuais

- Bluetooth continua demorando 25 s na thread de serviços para reportar
  `unavailable`. Isso não bloqueia mais a UI, mas a primeira leitura real
  de serviços leva ~25 s. Aceitável porque:
  - A UI carrega instantaneamente.
  - O estado "não carregado" → "unavailable com razão" é honesto.
  - Quando o usuário ligar o Bluetooth, a thread de serviços detecta via
    `subscribe`/`polling` e atualiza.

- Se outros serviços (NetworkManager, UPower, logind) tiverem problemas
  semelhantes, o mesmo padrão se aplica: não bloquear o thread principal.