# Spike S0: Ambiente reproduzível

Veredito: **PARCIAL**

GO em: SHAs pinados, codegraph nas duas árvores, toolchain 1.99.1, build do
Servo **sem media**, build e execução aninhada do `smallvil`, build do `anvil`
sem feature `udev`, as três ferramentas (`doctor.sh`, `api-check.sh`,
`no-readback.sh`), ADR-0005 proposto.

PARCIAL em: build **padrão** do Servo (com GStreamer) e build **padrão** do
`anvil` (com `udev`) — ambos bloqueados por pacotes apt que exigem `sudo`,
que nesta máquina é do humano (OQ-3). O bloqueio é exato e reproduzível
(abaixo); nenhum outro item depende dele.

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
| `cargo build --locked -p servoshell` (padrão) | `servo-build.log` | **FALHA**: `gstreamer-1.0.pc` não encontrado |
| `cargo build --locked --no-default-features --features default_base` | `servo-build-dummy-media.log` | **OK** em 9m37s; binário 2,1 GB em `~/.cache/shellkit/servo-target/debug/servoshell` |
| `servoshell --help` | `servoshell-help.txt` | OK (binário executa) |
| `cargo build --locked -p smallvil -p anvil` (dentro de `referecias/`) | `smithay-build.log` | **FALHA**: checkout sem `Cargo.lock`; `--locked` não pode criá-lo em árvore somente leitura |
| clone para `~/.cache/shellkit/build/smithay` + `cargo build -p smallvil -p anvil` | `smithay-build.log` (2ª tentativa) | smallvil OK; **anvil FALHA** em `libdisplay-info-sys v0.3.0` (falta `libdisplay-info` de sistema) |
| `cargo build -p smallvil` (clone) | `smithay-smallvil-build.log` | **OK** em 28,95s |
| `cargo build -p anvil --no-default-features --features egl,winit,x11,xwayland` | `smithay-anvil-build.log` | **OK** em 44,55s |
| `cargo +1.99.1 build -p smallvil` (target separado) | saída do shell; binário em `~/.cache/shellkit/smithay-target-1991/` | **OK** em 1m43s |
| `timeout 12 .../smallvil` (sessão Wayland ativa, `WAYLAND_DISPLAY=wayland-0`) | `smallvil-nested-run.txt` | **abre aninhado** via winit: xkbcommon init, seat "winit" criado; encerrado pelo timeout (esperado) |
| `bash tools/doctor.sh` | `tools-run.txt` | **VERDE** (3 avisos: pacotes apt opcionais ausentes) |
| `bash tools/api-check.sh --verify-ledger` | `tools-run.txt` | **0 falhas** (16+ símbolos ok; deriva de linha é informativa) |
| `bash tools/evidence/no-readback.sh` | `tools-run.txt` | **VERDE** estático (runtime pendente até existir `shellkitd`) |

## Bloqueios exatos (exigem `sudo`, que é do humano)

1. **Servo com media (build padrão):** falta `gstreamer-1.0` e demais
   pacotes de `docs/evidence/S0/servo-apt-packages.txt`. Contorno usado:
   `--no-default-features --features default_base` (sem media; compila e
   roda). Para o build completo:
   `sudo apt install $(grep -v '^#' docs/evidence/S0/servo-apt-packages.txt | tr '\n' ' ')`
2. **anvil com `udev` (feature default):** falta `libdisplay-info`
   (`libdisplay-info-dev` existe no repo do apt). Contorno usado: build sem
   `udev` (`--no-default-features --features egl,winit,x11,xwayland`), que
   cobre o uso de teste aninhado. Correção: `sudo apt install libdisplay-info-dev libudev-dev`
   (e os demais da lista, se quiser o bootstrap completo do Servo junto).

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

- Instalar os pacotes apt e refazer os dois builds padrão: vira **GO** sem
  novo trabalho de spike (comandos acima).

## Impacto no spec

Nenhum. Risco registrado: checkout do Smithay sem `Cargo.lock` ⇒ versões de
dependências resolvidas em build time (código-fonte permanece pinado por
SHA). ADR-0005 (CI) proposto com base na evidência de que winit aninhado
funciona nesta máquina (sessão Wayland ativa + Mesa).