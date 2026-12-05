# Spike S0: Ambiente reproduzível

Veredito: **GO** (2026-12-05, sessão 2)

GO em: SHAs pinados, codegraph nas duas árvores, toolchain 1.99.1, build
**padrão** do Servo (com GStreamer), build e execução aninhada do `smallvil`,
build **padrão** do `anvil` (com `udev`, feature default), as três ferramentas
(`doctor.sh` VERDE com 0 avisos, `api-check.sh`, `no-readback.sh`), ADR-0005.

Histórico: no fechamento da sessão 1 o veredito foi PARCIAL porque os builds
padrão (Servo com media; anvil com `udev`) exigiam pacotes apt que dependiam
de `sudo` (OQ-3). O humano instalou os pacotes; a lista foi corrigida
(`libfreetype-dev` em vez de `libfreetype6-dev`; removido
`libgstreamer-plugins-good1.0-dev`, que não existe no Debian) e `doctor.sh`
passou a checar o módulo pkg-config correto (`libudev`, não `udev`). Com isso,
os dois builds padrão foram refeitos e passaram — OQ-3 fechado, S0 vira GO.

## Pergunta

O ambiente compila as duas referências pinadas, roda o `smallvil` aninhado,
tem codegraph respondendo nas duas árvores e as ferramentas de gate do
repositório funcionando? (SPEC seção 11, linha S0.)

## Fontes consultadas

- `referecias/servo/rust-toolchain.toml` (pin `1.99.1`)
- `referecias/servo/ports/servoshell/Cargo.toml:37` (`default = ["default_base", "media-gstreamer"]`)
- `referecias/servo/python/servo/platform/linux_packages/apt/` (lista de pacotes)
- `referecias/smithay/Cargo.toml:21-25` (membros do workspace), `anvil/Cargo.toml:35-46` (features)
- Consulta via codegraph MCP/CLI conforme `docs/TOOLS.md` (R9)

## Método e comandos executados

Todos com saída bruta em `docs/evidence/S0/`:

| Comando | Evidência | Resultado |
|---|---|---|
| `git -C referecias/{servo,smithay} rev-parse HEAD` | `env.txt` | SHAs batem com `docs/PINS.md` |
| `codegraph status` (raiz, servo, smithay) | `docs/TOOLS.md` | "Index is up to date" nas três |
| `rustup run 1.99.1 rustc --version` | `env.txt` | `rustc 1.99.1 (58cf8f9c3 2026-10-13)` |
| `cargo build --locked -p servoshell` (padrão) | `servo-build.log` | **FALHA (sessão 1)**: `gstreamer-1.0.pc` não encontrado |
| `cargo build --locked -p servoshell` (padrão, **refeito na sessão 2 pós-apt**) | `servo-build-default.log` | **OK** em 9m25s; `servoshell --version` → `Servo 0.9.0-b58f3fe6cd1` |
| `cargo build -p anvil` (default, com `udev`; **refeito na sessão 2 pós-apt**) | `smithay-anvil-udev-build.log` | **OK** em 1m59s; binário `~/.cache/shellkit/smithay-target/debug/anvil` |
| `cargo build --locked --no-default-features --features default_base` | `servo-build-dummy-media.log` | **OK** em 9m37s; binário 2,1 GB em `~/.cache/shellkit/servo-target/debug/servoshell` |
| `servoshell --help` | `servoshell-help.txt` | OK (binário executa) |
| `cargo build --locked -p smallvil -p anvil` (dentro de `referecias/`) | `smithay-build.log` | **FALHA**: checkout sem `Cargo.lock`; `--locked` não pode criá-lo em árvore somente leitura |
| clone para `~/.cache/shellkit/build/smithay` + `cargo build -p smallvil -p anvil` | `smithay-build.log` (2ª tentativa) | smallvil OK; **anvil FALHA** em `libdisplay-info-sys v0.3.0` (falta `libdisplay-info` de sistema) |
| `cargo build -p smallvil` (clone) | `smithay-smallvil-build.log` | **OK** em 28,95s |
| `cargo build -p anvil --no-default-features --features egl,winit,x11,xwayland` | `smithay-anvil-build.log` | **OK** em 44,55s |
| `cargo +1.99.1 build -p smallvil` (target separado) | saída do shell; binário em `~/.cache/shellkit/smithay-target-1991/` | **OK** em 1m43s |
| `timeout 12 .../smallvil` (sessão Wayland ativa, `WAYLAND_DISPLAY=wayland-0`) | `smallvil-nested-run.txt` | **abre aninhado** via winit: xkbcommon init, seat "winit" criado; encerrado pelo timeout (esperado) |
| `bash tools/doctor.sh` | `tools-run.txt` | **VERDE** — sessão 1: 3 avisos; sessão 2 (pós-apt + correções): **0 avisos** |
| `bash tools/api-check.sh --verify-ledger` | `tools-run.txt` | **0 falhas** (41 símbolos ok; deriva de linha é informativa) |
| `bash tools/evidence/no-readback.sh` | `tools-run.txt` | **VERDE** estático (runtime pendente até existir `shellkitd`) |

## Bloqueios exatos da sessão 1 — RESOLVIDOS na sessão 2

1. **Servo com media (build padrão):** o humano instalou os pacotes de
   `docs/evidence/S0/servo-apt-packages.txt` (lista corrigida nesta sessão:
   `libfreetype-dev` no lugar de `libfreetype6-dev`; removido
   `libgstreamer-plugins-good1.0-dev`, pacote inexistente no Debian — o
   runtime `gstreamer1.0-plugins-good` não é necessário para cabeçalhos).
   Build padrão refeito: **OK** (`servo-build-default.log`, 9m25s).
2. **anvil com `udev` (feature default):** `libudev-dev`/`libdisplay-info`
   instalados; `doctor.sh` corrigido para checar `libudev` via pkg-config.
   Build padrão refeito: **OK** (`smithay-anvil-udev-build.log`, 1m59s).

## Decisão de toolchain do workspace (SPEC 3.3)

**Proposta: rustc 1.99.1** (o pin do Servo), com evidência:

- Servo compila **apenas** com 1.99.1 (`rust-toolchain.toml`; o build de
  sucesso acima rodou sob ele via rustup).
- Smithay compila com 1.99.1 (`cargo +1.99.1 build -p smallvil`, OK em 1m43s)
  e com 1.100.1 (stable do sistema, OK em 28,95s) — ou seja, 1.99.1 atende
  os dois.
- Um único toolchain para o workspace evita surpresas de edition/MSRV.

Decisão formal fica no STATE (agente propõe; spec 3.3 não exige humano, mas
registro é obrigatório).

## O que mudaria o veredito

Nada: os dois builds padrão passaram na sessão 2; o veredito é GO.

## Impacto no spec

Nenhum. Risco registrado: checkout do Smithay sem `Cargo.lock` ⇒ versões de
dependências resolvidas em build time (código-fonte permanece pinado por
SHA). ADR-0005 (CI) proposto com base na evidência de que winit aninhado
funciona nesta máquina (sessão Wayland ativa + Mesa).