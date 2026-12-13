# PINS

Autoridade sobre os SHAs pinados (SPEC 3.1). Conferido em 2026-12-05 com
`git -C <caminho> rev-parse HEAD`; evidência bruta em `docs/evidence/S0/env.txt`.

| Projeto | Caminho | Branch | SHA pinado | Conferido em |
|---|---|---|---|---|
| servo/servo | `referecias/servo` | main | `b58f3fe6cd17713d80fa1d04bc96c9d4e8072039` | 2026-12-05 |
| smithay/smithay | `referecias/smithay` | master | `57e69728632a5bff49a1f278d5fc1559e847e57e` | 2026-12-05 |

As árvores `referecias/` são somente leitura (não rastreadas pelo git do
shellkit; o `.gitignore` ignora `referecias/`). Se um SHA mudar, o ledger
inteiro é reconfiro: `tools/api-check.sh --verify-ledger`.

## Clone de trabalho (`third_party/`) — S4b/G3

| Projeto | Caminho | Branch | Base (= pin) | Commit do patch |
|---|---|---|---|---|
| servo/servo | `third_party/servo` | `shellkit/patches` | `b58f3fe6cd17713d80fa1d04bc96c9d4e8072039` | `6dbc35c717385135a91c72ba4a5d889565484018` (G3 época enforced; `996b2481c24` = a–d; `f02d8868fb0` = c) |
| smithay/smithay | `third_party/smithay` | `shellkit/patches` | `57e69728632a5bff49a1f278d5fc1559e847e57e` | `815e330e` (sonda DEBUG-only de IDs/master com logger efetivo; inclui `cfa1bed02e7f00797aff27aa24d47f5caee59f3b` e `1271a70068510f7e8bc8097649a287745e0592bb`: restauração sem imutáveis nem `DPMS` legado) |

- Série versionada do Servo (em ordem):
  `patches/servo/0001-paint-add-embedder-external-image-handler-for-client.patch`
  `patches/servo/0002-script-hook-canvas-image-key-to-embedder-external.patch`
  `patches/servo/0003-paint-defer-external-canvas-frames-to-image-epoch.patch`,
  `patches/servo/0004-paint-use-top-left-uvs-for-embedder-textures.patch` e
  `patches/servo/0005-paint-enforce-external-image-epochs.patch`
  (SHA-256 e aplicação histórica em `series-sha256-run9.txt`/`preflight-run9.log`;
  revalidação final em `docs/evidence/S4b-g3/integrity-final-run14.txt`: cinco
  patches aplicados em clone limpo do pin produziram a árvore
  `31b71a81c65fc045c52434fd7980b4d77066481b`, idêntica à de `third_party/servo`,
  com 590/600 linhas). O que **sempre** entra no git é `patches/`.
- `third_party/` fica **fora** do git do shellkit (`.gitignore`; decisão
  ADR-0004 no primeiro patch real, 2026-12-06 — ver `docs/adr/0004-local-dos-patches.md`).
  Clone recriável:
  ```sh
  git clone referecias/servo third_party/servo
  git -C third_party/servo checkout -b shellkit/patches b58f3fe6cd17713d80fa1d04bc96c9d4e8072039
  git -C third_party/servo am /home/daniel/shellkit/patches/servo/0001-paint-add-embedder-external-image-handler-for-client.patch
   git -C third_party/servo am /home/daniel/shellkit/patches/servo/0002-script-hook-canvas-image-key-to-embedder-external.patch
   git -C third_party/servo am /home/daniel/shellkit/patches/servo/0003-paint-defer-external-canvas-frames-to-image-epoch.patch
   git -C third_party/servo am /home/daniel/shellkit/patches/servo/0004-paint-use-top-left-uvs-for-embedder-textures.patch
   git -C third_party/servo am /home/daniel/shellkit/patches/servo/0005-paint-enforce-external-image-epochs.patch
  ```
- Exportar a série (use `-o` **absoluto**: com `git -C`, um `-o` relativo cai
  dentro do clone — armadilha ocorrida no S4b):
  `git -C third_party/servo format-patch <base>..HEAD -o /home/daniel/shellkit/patches/servo/`
- Build patchado (`shellkit-web` depende de `third_party/servo` — `servo` e
  `net_traits` da **mesma** árvore, senão colisão no lockfile):
  ```sh
  cd /home/daniel/shellkit
  CARGO_TARGET_DIR=/home/daniel/shellkit/.target \
  LIBCLANG_PATH=/home/daniel/.cache/shellkit/lib \
  PATH=/usr/lib/llvm-19/bin:$PATH \
  cargo check -j 2
  ```
  (`-j 2`: PC sobrecarregado por LLM local; evitar compilações pesadas em paralelo.)
- Atualização de pin: rebasear a série sobre o novo SHA, reaplicar, reconfirmar
  o ledger (`tools/api-check.sh --verify-ledger`) e refazer o `cargo check`
  (ADR-0004 item 4; ADR-0010: rebase 100% local, sem upstream).

### Série Smithay — restauração KMS no M4

- Série versionada, nesta ordem:
  1. `patches/smithay/0001-drm-skip-immutable-properties-when-restoring-state.patch`
     (SHA-256 `2af1f13550d95cec9aa8cba0a6a28fcf203e6fc8668658d3559897d418a0f651`);
  2. `patches/smithay/0002-drm-skip-legacy-dpms-when-restoring-state.patch`
     (SHA-256 `d5388b41bff995a924e77db4bd943d9d7a77c8c7117f2080fd0d1aed3a74507b`);
  3. `patches/smithay/0003-drm-probe-restore-ids-and-master-state.patch`
     (SHA-256 `bdd378a589ba92b97c3a9313815bd4ccf6e215cd40259fd39789afa23db57bdd`).

  A restauração atômica exclui propriedades imutáveis e `DPMS` legado; o patch 0003
  acrescenta somente sonda DEBUG-only de IDs/blobs/FBs e do estado de master.
  Nenhum dos três altera snapshot, demais valores, `ALLOW_MODESET`, apresentação,
  scheduling, ordem de teardown ou liberação de master. Medição combinada:
  `2 files changed, 182 insertions(+), 12 deletions(-)` em Rust.
- Clone recriável:
  ```sh
  git clone --no-hardlinks referecias/smithay third_party/smithay
  git -C third_party/smithay checkout -b shellkit/patches 57e69728632a5bff49a1f278d5fc1559e847e57e
  git -C third_party/smithay am /home/daniel/shellkit/patches/smithay/0001-drm-skip-immutable-properties-when-restoring-state.patch
  git -C third_party/smithay am /home/daniel/shellkit/patches/smithay/0002-drm-skip-legacy-dpms-when-restoring-state.patch
  git -C third_party/smithay am /home/daniel/shellkit/patches/smithay/0003-drm-probe-restore-ids-and-master-state.patch
  ```
- Exportar a série (diretório de saída absoluto):
  `git -C third_party/smithay format-patch 57e69728632a5bff49a1f278d5fc1559e847e57e..HEAD -o /home/daniel/shellkit/patches/smithay/`
- Integridade: aplicação dos três patches em clone limpo do pin produziu diff
  binário idêntico ao da árvore de trabalho, SHA-256
  `dd2aa1558aa5d498a6563467a097f855f0ed5ce19c525ffea41beb7afe801ee7`;
  evidência em `docs/evidence/M4/drm-dpms-restore-series-integrity-20261212.txt`
  (dois patches), `docs/evidence/M4/claude-review-20261213.md` (série completa)
  e `docs/evidence/M4/tty-20261213-055100-invalid-guard.md` (correção do guard).

## Toolchain

- Servo pina rustc **1.99.1** (`referecias/servo/rust-toolchain.toml`,
  `channel = "1.99.1"`). Instalado e verificado: `rustup run 1.99.1 rustc --version`
  → `rustc 1.99.1 (58cf8f9c3 2026-10-13)` (evidência: `docs/evidence/S0/env.txt`).
- Toolchain do sistema: rustc/cargo 1.100.1 (stable). Smithay exige
  `rust-version = 1.88`, edition 2024 → compatível com 1.99.1 e 1.100.1.
- Decisão da toolchain do workspace `shellkit`: no fechamento do S0, com
  evidência de build (SPEC 3.3). Ver `docs/spikes/S0/REPORT.md`.

## Fontes de crates externos (R9.5)

Crates fora de `referecias/` só saem de NÃO VERIFICADO quando a fonte na
versão do `Cargo.lock` for obtida. Em 2026-12-05 o cache do cargo
(`~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/`) continha:
`webrender-0.70.1`, `webrender_api-0.70.0`, `surfman-0.14.0`,
`calloop-0.14.5`, `gleam-0.15.0/0.15.1`, `glow-0.13.1…0.18.0`,
`mozjs_sys-153.6.0-1`. Versões exigidas pelos locks (conferidas hoje):
servo `Cargo.lock`: `mozjs =0.28.0` (:5387), `mozjs_sys =153.8.0-0` (:5523),
`webrender =0.70.1` (:12098), `webrender_api =0.70.0` (:12134). Ao citar um
crate externo, conferir a versão no lock do projeto que o usa e registrar a
consulta no ledger.

## Comandos de build

Registrados no S0 (todos executados em 2026-12-05; evidência em
`docs/evidence/S0/`). **Target único forçado por `.cargo/config.toml`**:
`target-dir = "/home/daniel/.cache/shellkit/shellkit-target/"`.
Debuginfo reduzido: `debug = "line-tables-only"` em `[profile.dev]` e `[profile.release]`
(corta ~70-80% do tamanho; mantém stack traces com função+linha).

**Variáveis centralizadas** (carregar com `source tools/env.sh` ou `eval "$(tools/env.sh --export)"`):

```sh
# Define: LIBCLANG_PATH, PATH, RUSTUP_TOOLCHAIN,
# SERVO_TARGET_DIR, SMITHAY_TARGET_DIR, SMITHAY_BUILD_DIR, CARGO_BUILD_JOBS
# CARGO_TARGET_DIR já está em .cargo/config.toml — NÃO sobrescreva.
source tools/env.sh
```

**Servo (servoshell) — build padrão (com media; funciona desde a sessão 2):**

```sh
cd referecias/servo   # rust-toolchain.toml fixa 1.99.1 (rustup usa sozinho)
CARGO_TARGET_DIR="$SERVO_TARGET_DIR" \
LIBCLANG_PATH="$LIBCLANG_PATH" \
PATH="$PATH" \
cargo build --locked -p servoshell
```

- `Finished dev profile ... in 9m 25s` (sessão 2, pós-apt), binário em
  `$SERVO_TARGET_DIR/debug/servoshell`; `servoshell --version`
  → `Servo 0.9.0-b58f3fe6cd1` (evidência: `servo-build-default.log`).
- Requer os pacotes apt de `docs/evidence/S0/servo-apt-packages.txt`
  (instalados pelo humano em 2026-12-05; OQ-3 resolvido).
- Variante **sem media** (histórico da sessão 1, ainda válida):
  `cargo build --locked --no-default-features --features default_base`
  — `ports/servoshell/Cargo.toml:37` define
  `default = ["default_base", "media-gstreamer"]`; sem GStreamer só
  `default_base` compila (`servo-build-dummy-media.log`, 9m37s).
- Notas: `LIBCLANG_PATH` aponta para symlink em user-space
  (`~/.cache/shellkit/lib/libclang.so -> /usr/lib/x86_64-linux-gnu/libclang-19.so.1`),
  contornando a ausência do `libclang-dev` sem sudo. `mach` não foi usado:
  cria `.venv` dentro da árvore de referência.

**Smithay (smallvil, anvil):**

```sh
# o checkout NÃO versiona Cargo.lock (git ls-files | grep -ci cargo.lock = 0)
# e --locked não pode criá-lo dentro de referecias/ ⇒ compilar a partir de clone:
git clone referecias/smithay "$SMITHAY_BUILD_DIR"
cd "$SMITHAY_BUILD_DIR"
CARGO_TARGET_DIR="$SMITHAY_TARGET_DIR" cargo build -p smallvil
CARGO_TARGET_DIR="$SMITHAY_TARGET_DIR" cargo build -p anvil
```

- smallvil: `Finished ... in 28.95s` (stable 1.100.1) e também com
  `cargo +1.99.1` (`Finished ... in 1m 43s`, `smithay-target-1991/`) —
  evidência: `smithay-smallvil-build.log`.
- anvil **com `udev` (default)**: `Finished ... in 1m 59s` (sessão 2,
  pós-apt) — evidência: `smithay-anvil-udev-build.log`. Na sessão 1 falhava
  em `libdisplay-info-sys v0.3.0` por falta de `libdisplay-info` de sistema;
  resolvido com `apt install libdisplay-info-dev libudev-dev` (+ demais da
  lista). Evidência do erro antigo: `smithay-build.log`,
  `smithay-anvil-build.log` (1ª tentativa).
- Variante sem `udev` (histórico, ainda válida):
  `cargo build -p anvil --no-default-features --features egl,winit,x11,xwayland`
  (`Finished ... in 44.55s`, `smithay-anvil-build.log`).
- Sem `Cargo.lock` versionado, as versões de dependências do Smithay são
  resolvidas em build time (o SHA do código-fonte permanece pinado em
  `docs/PINS.md`). Risco registrado no STATE.
- Execução aninhada de smallvil: ver `docs/evidence/S0/smallvil-nested-run.txt`
  e `docs/spikes/S0/REPORT.md`.
