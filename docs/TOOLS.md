# TOOLS

Comandos validados neste ambiente — cada um foi executado de verdade em
2026-12-05 (R1/R9: não usar comando ou flag não listado aqui).

## codegraph

Como é exposto neste ambiente: (a) ferramenta MCP do agente
`codegraph_codegraph_explore` (aceita `projectPath`); (b) CLI `codegraph`
(v1.6.4, em `~/.local/bin/codegraph`).

Comandos validados:

- `codegraph --version` → `1.6.4`
- `codegraph --help` · lista subcomandos: `init`, `uninit`, `index`, `sync`,
  `status`, `query`, `explore`, `context`, `node`, `files`, `daemon(s)`,
  `unlock`, `callers`, `callees`
- `codegraph status <caminho>` · estado e estatísticas do índice · executado
  na raiz do repo, em `referecias/servo` e em `referecias/smithay` — os três
  respondem "Index is up to date"
- `codegraph explore --help` · `Usage: codegraph explore [options] <query...>`;
  opções `-p, --path <path>` e `--max-files <number>`
- MCP `codegraph_codegraph_explore` com `projectPath=/home/daniel/shellkit` ·
  ex.: consulta "WebRenderExternalImageApi add_image ExternalImageId
  WebRenderExternalImageIdManager next_id implementation Painter" → fonte
  verbatim com `arquivo:linha` + caminhos de chamada (usado no S4a)

Limitações observadas:

- 748 arquivos de `referecias/servo` não são parseáveis (tests WPT em JS) →
  para esses, usar `rg`/`grep`.
- A saída de `explore` é limitada (maxFiles/characters); para texto exato de
  assinatura, confirmar com `grep -n` ou leitura direta (R9.2) — foi o que se
  fez para todas as linhas do ledger verificadas hoje.

## Ferramentas de apoio

- `rg` (ripgrep 16.0.0) · busca textual/macros · validado com `rg --version`
- `grep -n` / `grep -rnE` · conferência exata de linha para o ledger (R1)
- `git rev-parse HEAD`, `git status`, `git log`, `git check-ignore -v`,
  `git clone <local> <destino>`, `git ls-files` · validados
- `git format-patch <base>..HEAD -o <dir>` · exporta a série de patches
  (S4b, 2026-12-06; saída em `docs/evidence/S4b/series-export.txt`).
  **Armadilha:** com `git -C <clone>`, o `-o` **relativo** é resolvido contra
  o clone (a série cai dentro de `third_party/servo/patches/`); use `-o`
  absoluto. `git -C third_party/servo status` confirma o clone limpo depois.
- `git -C <alvo> apply --check --verbose <patch>` · verificação **somente
  leitura** de que a série aplica na árvore alvo (usada contra
  `referecias/servo` na base pinada — a referência nunca é escrita); exit 0 =
  aplica (S4b, 2026-12-06). Para série com **mais de um patch**, `apply --check`
  contra a árvore limpa falha no 2º (ele espera o 1º aplicado): clonar a base
  para `/tmp/opencode/` e rodar `git apply p1 p2` **de verdade** no clone
  (validado em `docs/evidence/S4b/series-apply-verify.txt`).
- `rustfmt --edition 2024 <arquivos>` e `rustfmt --check --edition 2024
  <arquivos>` · formatação/verificação dos arquivos patchados do Servo (usa
  `rustfmt.toml` da árvore: `style_edition = 2024`); `rustfmt` sem `--edition`
  falha em `let chains` do próprio Servo. Cuidado: passar `components/servo/lib.rs`
  faz o rustfmt seguir e reformatar **submódulos** (`geoclue.rs`, `webview.rs`,
  `display_list.rs`, ...) — restaurar os não intencionais com `git checkout --`.
- `cargo run -p shellkit-web --example s4b-harness -- <url>` · harness do
  gancho canvas-reuse; prova `registered`/resize/`unregistered`/re-register
  num `<canvas data-shellkit-external-image>` real, sem cliente Wayland
  (`docs/evidence/S4b/s4b-harness.log`)
- `cargo --version` (1.100.1), `rustup toolchain list`, `rustup run 1.99.1 rustc --version`,
  `cargo +1.99.1 build` · validados
- `cargo metadata --format-version 1 --locked` · resolve versões e manifestos dos
  crates no lock; usado em 2026-12-12 para localizar `drm 0.14.1` no registry.
- `python3 --version` (3.13.5) · validado
- `pkg-config --exists <modulo>` · validado (gl, egl, fontconfig, freetype2,
  x11, xkbcommon, dbus-1 OK; gstreamer-1.0, udev, libdisplay-info ausentes)
- `dpkg -s <pacote>` · validado (checagem de instalação; **não** usar
  `dpkg-query -W -f=''` — formato vazio é erro no dpkg atual)
- `timeout <s> <binário>` · validado (smallvil aninhado, `servoshell --help`)
- `ls`/`du`/`df`/`free`/`nproc`/`apt-cache search` · inspeção de ambiente
- `cargo vendor --locked vendor` (raiz do workspace) · materializa fontes de crates externos para consulta R9.5; executado em 2026-12-05 (S3), saída em `docs/evidence/S3/cargo-vendor.log`; diretório `vendor/` é gerado (ignorado no git)

## Trilha JS — SDK-DX v2 (validados em 2026-12-08)

- `node --version` → `v26.14.0`; `npm --version` → `11.21.3`. O Node executa a
  fonte TypeScript por type stripping; os typechecks usam o TypeScript do lock.
- `npm ci --prefix packages/core`, `npm ci --prefix packages/react`,
  `npm ci --prefix examples/minimal` e `npm ci --prefix examples/from-scratch` ·
  instalação reproduzível executada nos quatro diretórios, 0 vulnerabilidades;
  aviso de `allowScripts` do esbuild registrado, sem impedir os builds.
- `bash tools/evidence/sdk-ci.sh` · gate único VERDE, saída e exit 0 em
  `docs/evidence/JS/c6-sdk-ci.log`/`c6-sdk-ci-exit.txt`: typecheck limpo e
  negativo dos dois pacotes, 15 testes do core, 9 do React (117 capacidades
  imperativas, 23 hooks, 10 presets e dois providers isolados), builds dos
  examples, lint de imports e render gate.
- `bash tools/api-check.sh --verify-ledger` · 241 ok/0 falhas, saída e exit 0 em
  `docs/evidence/JS/c6-api-check.log`/`c6-api-check-exit.txt`.
- `gh api repos/actions/checkout/git/ref/tags/v6 --jq '.ref'` → `refs/tags/v6` e
  `gh api repos/actions/setup-node/git/ref/tags/v7 --jq '.ref'` → `refs/tags/v7`;
  majors do workflow verificadas antes do push (`c6-actions-tags.txt`).
- `gh run list --workflow js-sdk.yml --branch main`;
  `gh run view 48145279492 --json ...`; `gh run view 48145279492 --log` · run
  remoto `completed`/`success` no SHA
  `06f68fd7fd9538fc0082c064475c62f264f04ac3`; JSON e log em
  `docs/evidence/JS/c6-github-run.json`/`c6-github-run.log`.
- `bash tools/evidence/sdk-import-lint.sh` e
  `node tools/evidence/sdk-render-gate.mjs` · também podem rodar isoladamente;
  ambos executados diretamente e dentro do `sdk-ci.sh`.
- Context7 MCP: `resolve-library-id` + `query-docs` para React
  (`/reactjs/react.dev`, `cloneElement`/`isValidElement`) e GitHub Actions
  (`/websites/github_en_actions`, triggers/checkout/setup-node). As assinaturas
  React foram reconferidas no `@types/react@19.3.3` instalado e registradas no
  API-LEDGER.
- Context7 MCP (2026-12-09, P1/shell-ui): `resolve-library-id` para "Vite" →
  `/vitejs/vite`; `query-docs` sobre library mode/IIFE e `process.env.NODE_ENV`.
  A documentação `guide/build.md` confirma que library mode **não** substitui
  `process.env.*` e recomenda `define`; `config/shared-options.md` define
  `Record<string, any>` com valores JSON-serializáveis. Aplicado nos três
  `vite.config.js` e registrado no API-LEDGER; o vazamento virou falha explícita
  em `tools/evidence/sdk-bundle-gate.sh`.

## Ferramentas do repositório (criadas no S0, validadas em `docs/evidence/S0/tools-run.txt`)

- `bash tools/doctor.sh` · VERDE com 3 avisos · exit 0. Falha (exit 1) só
  em item obrigatório (toolchains, SHAs, codegraph, python3).
- `bash tools/evidence/no-readback.sh` (2026-12-07, S4b/G3): parte (a)
  estática como antes; parte (b) runtime com
  `NO_READBACK_TRACE_BIN=<binário de apresentação>`,
  `NO_READBACK_TRACE_LOG=<arquivo>` e `NO_READBACK_SELFTEST_LOG=<arquivo>`.
  O binário é compilado sem `dev-screenshot` e substitui o ponteiro de
  `glReadPixels` por wrappers nos loaders gleam e glow do `g3-harness`; o gate
  roda 10 s e exige zero chamadas registradas. Controle negativo obrigatório:
  o mesmo binário com `NO_READBACK_SELFTEST=1` faz uma leitura 1x1 por loader
  e as duas precisam ser detectadas; se não forem, o gate falha. Sem
  `NO_READBACK_TRACE_BIN`, o runtime fica **NÃO EXECUTADO**, a saída diz
  explicitamente "somente estático" e o gate não pode ser anunciado como
  estático + runtime. Em 2026-12-13 foi executado no `shellkitd` atual:
  controle 2, caminho normal 0, 520 submits/10 s
  (`docs/evidence/M4/no-readback-shellkitd-20261213.md`). A exceção estática aceita somente o cfg positivo exato
  `#[cfg(feature = "dev-screenshot")]`; controle temporário sob `cfg(not(...))`
  foi rejeitado com exit 1 em
  `docs/evidence/S4b-g3/no-readback-static-negative-run14.log`.
- `bash tools/api-check.sh --verify-ledger` · gate = **0 falhas**
  (símbolo ausente do arquivo). A coluna "linha" do ledger é
  informativa: o script imprime deriva (`símbolo: antiga -> nova`) como
  correção sugerida; aplicar via edit. Limitações: assinatura multilinha
  não compara literalmente (vira WARN); a escolha da linha segue
  definição-known-kind → `fn <símbolo>` → primeira ocorrência.
- `bash tools/api-check.sh <projeto> <símbolo>` · confere uma linha.
- Registro histórico: `bash tools/evidence/no-readback.sh` era somente estático
  antes do gate runtime do G3. Desde 2026-12-06 varre também `patches/**/*.patch`,
  cobrindo a série local; teste negativo temporário com `glReadPixels` em um
  patch falha como esperado (`docs/evidence/S4b/no-readback.txt`).
  Melhorias de 2026-12-05 (S2): exclui
  `node_modules/` (falso positivo: `typescript.js` contém `ExportMember...`)
  e ignora linhas de comentário (`//`, `//!`, `*`) — prosa não é chamada.
  O `take_screenshot` dos harnesses de spike agora vive sob a feature
  `dev-screenshot` de `shellkit-web` (restrição 3): builds de evidência
  usam `--features dev-screenshot`.
- `bash tools/fmt-gate.sh` · gate de formatação **escopado** (2026-12-06,
  chore S4b/G3): (a) `cargo fmt --all --check` nos crates próprios do
  workspace; (b) `rustfmt --check --edition 2024` arquivo-a-arquivo nos
  `.rs` patchados em `third_party/servo` (lista via
  `git -C third_party/servo diff --name-only <pin> HEAD -- '*.rs'`).
  Só reprova se o diff apontado for um arquivo da própria lista patchada:
  rustfmt segue `mod` e reporta diffs de irmãos upstream preexistentes
  (ex.: `display_list.rs`, `rendering_context.rs`), que saem como INFO e
  **não** reprovam — upstream não é reformatado. Validado 2026-12-06:
  VERDE com os 9 arquivos patchados (diffs de irmãos: 0).
  Em 2026-12-07 (G3) o gate ficou VERDE com 11 arquivos:
  `fmt-gate-run10b.log`. Para formatar só os exemplos do `shellkit-web`
  use `cargo fmt -p shellkit-web` (o cargo fmt desta toolchain **não** aceita
  `--example`; `rustfmt --edition 2024 <arquivo>` sozinho não aplica o
  `rustfmt.toml` do workspace e pode divergir do gate).
- `git format-patch -1 HEAD --stdout > patches/servo/000N-....patch` · exporta
  um commit do clone `third_party/servo` com cabeçalho `From`/autoria, exigido
  por `git am` no preflight (`preflight-run9.log`). Um `git diff` direto não
  serve para `git am`.

## M5 áudio — `pactl` (validados em 2026-12-17)

- `pactl --version` → `pactl 17.0`, libpulse 17.0.0; pacote
  `pulseaudio-utils 17.0+dfsg1-2+b1` confirmado com `dpkg -s`.
- `pactl -f json info` e `pactl -f json list` · JSON real de
  `pipewire-pulse 1.4.2`; saídas e hashes em
  `docs/evidence/M5/audio-{info,list}-20261217.*`. `list` pode imprimir
  avisos de character set no stderr e ainda produzir JSON válido/exit 0.
- `pactl -- set-{sink,source}-volume/mute`,
  `set-default-{sink,source}`, `move-{sink-input,source-output}`,
  `set-{sink-input,source-output}-volume/mute` · argumentos de dispositivo/índice
  vêm depois do verbo; o código antepõe `--` e relê `info/list` após cada escrita.
- `pactl -f json list cards` · `cards[].profiles` e `cards[].ports` explicam
  por que `list sinks` mostra só os dispositivos ativos; saída real em
  `docs/evidence/M5/audio-cards-20261217.json`.
- `pactl -- set-card-profile <card> <profile>` · troca o perfil ativo da placa
  (ex.: `output:hdmi-stereo-extra1`); o código relê `info/list` e exige o novo
  perfil ativo antes de responder.
- `pactl -- -f json subscribe` · usado pelo watcher único; eventos
  `sink/source/sink-input/source-output/card/server` acordam a thread, `client`
  é ignorado. Sem prova manual separada de queda/reconexão.
- `sha256sum` · hashes das duas saídas JSON em
  `docs/evidence/M5/audio-sources-20261217.txt`.
- Context7 `/pulseaudio/pulseaudio` + Domicile
  `0acdbada6a2d76916dd06fa93cd1546a4c943ed0` · IDs, maior canal, comandos e
  assinatura; registradas em `docs/API-LEDGER.md`.

## M5 TTY — bus de sessão privado e `pactl` como usuário (ADR-0025, validados em 2026-12-17)

- `/usr/bin/dbus-daemon --session --print-address=1 --print-pid=2 --nofork
  --nopidfile` · sobe um bus de sessão privado; imprime o endereço em fd1 e o pid
  em fd2. O launcher `session` o executa via
  `setpriv --reuid <uid> --regid <gid> --init-groups` para o bus ser dono do
  usuário que invocou a sessão. Validado com `/tmp/opencode/bus-sanity2.sh`: o
  bus sobe com endereço `unix:path=/tmp/dbus-…,guid=…`, o socket fica com o dono
  do uid e um cliente conecta. `dbus-daemon --help` (D-Bus 1.16.6) confirma as
  flags. O `zbus` lê `DBUS_SESSION_BUS_ADDRESS` a cada `Connection::session()`
  (`vendor/zbus/src/address/mod.rs:71-100`), então basta exportar no ambiente do
  `shellkitd`.
- `setpriv --reuid --regid --init-groups -- pactl …` · o `pactl` da camada de
  serviços roda como o usuário quando `SUDO_UID` está definido (no launcher
  `session` o processo é root e o cliente PulseAudio é recusado pelo
  `XDG_RUNTIME_DIR` de outro uid). Mesma identidade do `spawn_app`. Teste:
  `cargo test -p shellkit-services --lib pactl` (4/4, including
  `pactl_rebaixa_para_o_usuario_com_setpriv_quando_ha_sudo_uid`).
- Limite observado (ambiental, não é do launcher): com `bluetoothd` `inactive`,
  `org.bluez` não responde (`busctl --system tree org.bluez` dá timeout) e o
  `collect()` inicial do `shellkitd` fica no timeout D-Bus antes da thread de
  serviços subir. Restaurar o bluetooth antes de julgar uma run TTY.

## Move/resize (validados em 2026-12-10; gate de primeiro frame em 2026-12-11)

- `npm --prefix crates/shellkitd/shell-ui run build` · gera o IIFE usado pela prova.
- `SHELLKIT_DESKTOP=<dist> bash tools/evidence/move-proof.sh minimal` · prova
  o drag no componente compartilhado (`WindowFrame`/`useMoveDrag`) usando o
  bundle informado; funciona para `examples/minimal/dist` e
  `examples/from-scratch/dist`.
- `bash tools/evidence/move-proof.sh control|transform|handoff|resize` · executa
  `shellkitd` com `SHELLKIT_PROOF=move`, cliente Wayland real, 40 amostras e
  grava log + exit code em `docs/evidence/MOVE/`; `SHELLKIT_MOVE_SAMPLES`
  altera a contagem; `SHELLKIT_MOVE_FRAMES=N` captura PNGs sob
  `--features dev-screenshot`. Desde 2026-12-11 o script resolve os binários por
  `cargo metadata --no-deps --format-version 1` + `target_directory`, sem usar o
  antigo `.target/debug`. Handoff/transform exigem nova display list no primeiro
  frame, antes do `eval_json`; não há polling de cinco frames. A prova define
  `SHELLKIT_IGNORE_HOST_POINTER=1`, ignorando motion/button reais do host para
  que o operador não contamine as amostras. Validada com os quatro modos e
  `SHELLKIT_DESKTOP=/home/daniel/shellkit/examples/minimal/dist` para `minimal`;
  logs `docs/evidence/M4/drag-first-frame-*-20261211.log`. Desde a correção 3
  do handoff, o modo `handoff` também exige `last.mode=handoff` e zero
  transforms/RPCs, além de conferir o DOM no primeiro frame apresentado.
  Desde 2026-12-13, `test-tty.sh` rebuilda os três bundles em **toda** execução:
  `npm --prefix crates/shellkitd/shell-ui run build`,
  `npm --prefix examples/minimal run build` e
  `npm --prefix examples/from-scratch run build`. Sob `sudo`, os builds voltam
  ao uid/gid original com `setpriv --reuid --regid --init-groups`, sem criar
  dist root-owned. O launcher registra o SHA-256 do `shell.js` escolhido.
  `tools/evidence/move-proof.sh` aplica o mesmo rebuild antes de cada modo.
  Validação nested executada: `SHELLKIT_SECONDS=3 ./tools/test-tty.sh minimal
  nested` — três builds e 167 submits em 3,007 s (`tty-20261213-132941`).
- `SHELLKIT_HOLD_COMMIT=1` no cliente de prova · ack de configure sem novo
  buffer; usado pelo modo `resize` para provar stretch antes do commit.
- `source tools/env.sh && cargo build -p shellkitd --features dev-screenshot`
  · necessário para as capturas; o gate `no-readback.sh` usa o binário sem a
  feature.
- `cargo clippy -p shellkit-compositor -p shellkit-web --lib -p shellkitd --bin shellkitd -- -D warnings`
  · escopo verde; `--all-targets` inclui harnesses congelados com warnings
  pré-existentes e não é o gate desta tarefa.
- `tools/evidence/mesa-sequence-proof.sh` · harness da OQ-8 para Intel/AMD
  físico; `bash -n` verde. Rebuilda os três bundles, usa `SIGSTOP` 120 ms/
  `SIGCONT` e exige seq não zero, `drm_sequence_valid=true`,
  `frames_lost_source=drm_sequence` e perdas reais. A variante executada na VM
  virtio reprovou corretamente com `EOPNOTSUPP`; o hardware físico continua
  **NÃO EXECUTADO**. Context7 consultado: `/qemu/qemu` (virtio-gpu, headless,
  hostfwd) e `/canonical/cloud-init` (NoCloud por SMBIOS/HTTP).

## Diagnóstico do launcher TTY (validado em 2026-12-12)

- `./tools/test-m4-final.sh` · entrypoint único da validação final NVIDIA: verifica
  o SHA-256 do release `29410a42…2fa`, usa 60 s, força `drm.debug=0x10`, limpa
  RUST_LOG/tracing e chama `test-tty-quick.sh`. `bash -n` verde; a TTY final
  continua **NÃO EXECUTADA**. Não repita a run.
- `SHELLKIT_SECONDS=10 SHELLKIT_TRACE_IOCTL=1 ./tools/test-tty-quick.sh` · modo
  físico opcional que acopla `strace -tt -yy -v -s 256 -e trace=ioctl -p <pid>`
  somente à thread principal do `shellkitd` e grava `tty-*.ioctl.strace`. Validado
  fisicamente na run `125543`; é diagnóstico, não gate de latência. Evidências:
  `docs/evidence/M4/drm-ioctl-trace-instrumentation-20261212.md` e
  `drm-ioctl-trace-analysis-20261212.md`.
- `SHELLKIT_SECONDS=5 RUST_LOG=smithay::backend::drm=trace SHELLKIT_TRACE_IOCTL=1 ./tools/test-tty-quick.sh`
  · combina o trace do Smithay (`Previous state`, `Dropping device`, erros) com o
  trace de ioctls da thread principal. O launcher registra o `RUST_LOG` recebido.
  Coletas validadas nas runs `150434`/`151607`; decodificação e a próxima run com
  o patch estão em `docs/evidence/M4/drm-immutable-restore-fix-20261212.md`.
- Diagnóstico histórico: `SHELLKIT_SECONDS=5 SHELLKIT_DRM_DEBUG=0x10
  SHELLKIT_TRACE_IOCTL=1 RUST_LOG=smithay::backend::drm::device=debug,smithay::backend::drm::device::atomic=trace
  ./tools/test-tty-quick.sh` foi preparado com dmesg e restauração de debug. A run
  real `154509` terminou com `requested=0` e não produziu dmesg; não foi repetida.
  A validação final usa `tools/test-m4-final.sh`, sem tracing, por ser também gate
  de latência.
- `CARGO_TARGET_DIR="$SMITHAY_TARGET_DIR" cargo test --manifest-path third_party/smithay/Cargo.toml -p smithay --lib --no-default-features --features backend_drm`
  · escopo DRM sem os erros preexistentes de XWayland; 49 testes verdes, incluindo
  master idempotente (2026-12-13). `cargo check ... -p smithay --lib` também passou.
  O teste com todas as features falhou em XWayland, fora do diff, e não é listado
  como verde. Para reexportar a série: `git -C third_party/smithay format-patch 57e69728632a5bff49a1f278d5fc1559e847e57e..HEAD -o /home/daniel/shellkit/patches/smithay/`.
- `curl -fsSL https://raw.githubusercontent.com/legionus/kbd/v2.7.1/src/openvt.c | nl -ba | tail -n 65`
  · confirma na tag correspondente ao `openvt` 2.7.1 instalado que exit 8 ocorre no
  retorno à VT original ou em `VT_DISALLOCATE` (`src/openvt.c:459-475`). Evidência:
  `docs/evidence/M4/openvt-exit-8-v2.7.1.txt`.

## S5 — serviços de sistema (validados em 2026-12-14)

- `cargo run -p shellkit-services --example s5-snapshot` · imprime o snapshot
  agregado em JSON; exit 0 na máquina real, saída em
  `docs/evidence/S5/snapshot-20261214.json`. Nenhum serviço é ativado e nenhum
  método de escrita é chamado. `cargo test -p shellkit-services`: 3 testes.
- `busctl --system get-property org.freedesktop.NetworkManager /org/freedesktop/NetworkManager org.freedesktop.NetworkManager Connectivity WirelessEnabled NetworkingEnabled State` · confirmou os tipos `u/b/b/u` antes de registrar as leituras no ledger; análogo para UPower (`b/b/s`), `net.hadess.PowerProfiles` (`s`) e logind (`s/s`).
- `pw-cli info 0` · fonte real de áudio no S5 (`type: PipeWire:Interface:Core`,
  `version:`, `user-name:`). `pactl` **não está instalado** nesta máquina
  (`command -v pactl` não o lista; `ls /usr/bin/pactl` → inexistente), ao
  contrário do domicile; ver OQ-10.
- `cargo vendor --locked vendor` (raiz) materializa `zbus 6.6.0` da versão do
  lock para consulta R9.5; as assinaturas usadas estão no `docs/API-LEDGER.md`,
  seção S5. Context7: `/z-galaxy/zbus` 6.6.0 (`upgrading-to-6.md`, `faq.md`) —
  a API blocking foi removida na 6.x; usar `zbus::block_on` e
  `cache_properties(CacheProperties::No)`.

Nota: o `mach` do Servo **não** foi usado nos builds: ele provisiona `.venv`
dentro da árvore de referência (que é somente leitura). O build direto é
`cargo build --locked` com `CARGO_TARGET_DIR` externo (ver `docs/PINS.md`,
seção "Comandos de build" — inclui as variantes que funcionaram:
`--no-default-features --features default_base` para o Servo e clone
externo para o Smithay, que não versiona `Cargo.lock`).
## M5 passo 7 — ações de serviço (validados em 2026-12-15)

- `busctl --user introspect net.hadess.PowerProfiles /net/hadess/PowerProfiles` ·
  confirmou `ActiveProfile` (`s`, `emits-change writable`) e `Profiles`
  (`aa{sv}`) antes de registrar a escrita no ledger; `busctl call ...
  org.freedesktop.UPower GetProfiles` falhou com "Método inexistente" —
  UPower 1.90.9 não expõe perfis; a escrita é no power-profiles-daemon.
- `busctl --system introspect net.hadess.PowerProfiles /net/hadess/PowerProfiles` ·
  em 2026-12-16 confirmou PPD 0.30 vivo no **system bus**, ActiveProfile
  `performance` e os três perfis reais; o `--user` atual falha porque o nome não
  pertence à sessão (`power-profiles-introspection-20261216.log`).
- `cargo test -p shellkitd --bin shellkitd
  power_set_profile_aplica_no_daemon_quando_presente -- --nocapture` · grava só
  o perfil já ativo, relê e verifica `state.set`; verde com
  `profile=performance`, sem mudança efetiva de energia.
- `cargo test --workspace` · em 2026-12-16 passou sem flags de skip após os
  testes Wi-Fi ganharem pré-condições reais: dispositivo/rádio/AP ausente gera
  SKIP apenas na etapa dependente; nenhum teste liga hardware para se ativar
  (`power-profiles-workspace-20261216.log`).
  Saída bruta e o estado posterior (daemon perdeu o nome do bus) em
  `docs/evidence/M5/service-actions-20261215.md`.
- `cargo test -p shellkit-services notifications` · listener real no bus da
  sessão para `NotificationClosed`/`ActionInvoked` (`StreamExt` de
  `futures-util`, dev-dependency já no lock).

## M5 passo 7 — roteamento de portais (ADR-0024, validado em 2026-12-15)

- `bash tools/portal-routing.sh enable|disable|status` · instala/remove o
  `portals.conf` do usuário e o `shellkit.portal` em `$XDG_DATA_HOME`,
  reinicia o frontend (`SIGTERM` no pid exato de
  `/usr/libexec/xdg-desktop-portal`; D-Bus reativa na próxima chamada;
  backends `-gnome`/`-gtk` nunca tocados). **Mudança de sistema fora do
  repo: exige aprovação explícita do dono** (o revisor automático bloqueia
  sem ela). Ciclo validado com aprovação: enable → frontend pid
  2671→1056078 (reativado via `busctl --user introspect
  org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop`) →
  disable → pid 1056120, conf ausente, sessão restaurada. Saída bruta:
  `docs/evidence/M5/portal-routing-cycle-20261215.log`. Semântica do
  roteamento verificada na fonte 1.20.3:
  `docs/evidence/M5/portal-routing-sources-20261215.md`.
- `pgrep -f '^/usr/libexec/xdg-desktop-portal$'` · casa só o frontend
  (âncoras; o comm truncado `xdg-desktop-por` não serve para `pgrep -x`).

## M5 passo 7 — prova via frontend real (T5, validado em 2026-12-15)

- `cargo run -p shellkit-services --example portal_frontend_proof --
  open [--filters] [--self-close] | screenshot | settings | close <path>`
  chama `org.freedesktop.portal.Desktop` da sessão (não o backend direto).
  `open`/`screenshot` assinam o sinal `Response` do Request ANTES da
  chamada e esperam o operador; `--self-close` fecha o Request após 1.5 s
  pelo próprio chamador (o frontend exige "matched caller"; terceiros
  recebem `AccessDenied`) e o diálogo web fecha sozinho (withdraw).
  Binário direto (sem overhead do cargo):
  `$CARGO_TARGET_DIR/debug/examples/portal_frontend_proof` — o target
  único do repo é `/home/daniel/.cache/shellkit/shellkit-target`.
  Assinaturas vivas: `OpenFile ssa{sv}→o`, `Screenshot sa{sv}→o`,
  `ReadOne ss→v` (introspecção `busctl --user introspect
  org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop`).
- `flatpak install --user -y flathub org.kde.kwrite` · app Flatpak Qt usado
  para fechar o critério de saída do M5: Ctrl+O ⇒ nosso diálogo via portal;
  o arquivo escolhido abriu no KWrite (`portal-t5-nested4.log`). O aviso de
  `XDG_DATA_DIRS` do pós-install só afeta a visibilidade em menus, não
  `flatpak run` nem o portal. `org.gnome.TextEditor` (GTK4) foi instalado
  para a mesma prova, mas congela antes da chamada ao portal — dívida de
  integração registrada em `portal-t5-flatpak-findings.md`, não um caminho
  de prova do portal.

## M5 passo 7 — portais: prova física via busctl (validado em 2026-12-15)

- `busctl --user --timeout=180 call org.freedesktop.impl.portal.desktop.shellkit /org/freedesktop/portal/desktop org.freedesktop.impl.portal.FileChooser OpenFile osssa{sv} /org/freedesktop/portal/desktop/request/manual/N org.example.Test "" "Abrir arquivo de teste" 0` ·
  chama `impl.portal.FileChooser.OpenFile` no backend do shellkit (nested)
  e bloqueia até a resposta do diálogo web. Assinatura é UM argumento
  (`osssa{sv}` = handle/app_id/parent_window/title/options; `0` = dict
  vazio). Escolha ⇒ `ua{sv} 0 1 "uris" as 1 "file:///tmp/a.txt"`;
  caminho vazio ⇒ `ua{sv} 2 0`; Cancelar ⇒ `ua{sv} 1 0`. Evidência:
  `docs/evidence/M5/portal-e2e-20261215.md`.

## M5 — prova integrada de notificações (validados em 2026-12-15)

- `bash tools/evidence/notification-proof.sh` · gate integrado VERDE/exit 0:
  rebuilda o minimal e executa `SHELLKIT_PROOF=notifications` num nested sob
  `dbus-run-session`. O Shellkit obtém `org.freedesktop.Notifications` no bus
  PRIVADO, sem disputar o GNOME; clientes externos provam Notify, ActionInvoked,
  NotificationClosed(reason=2), dismiss/invoke/clear/setDnd pela UI React.
  Exige antes `cargo build -p shellkitd` e `cargo build -p shellkit-services
  --example notification_frontend_proof`. Logs em `docs/evidence/M5/
  notification-proof-*.log`.
- `$CARGO_TARGET_DIR/debug/examples/notification_frontend_proof info` · lê
  `GetServerInformation`/`GetCapabilities`; `notify [resumo [corpo]]` envia um
  `Notify` real com ações `default` e `ok`; `listen closed|action` inscreve e
  imprime os sinais com flush. Executar no mesmo `dbus-run-session` do daemon.
- `dbus-run-session -- bash tools/evidence/notification-proof.sh` é o mecanismo
  usado internamente pelo wrapper (reexecução com marcador de ambiente).
  `dbus-run-session --help` validou `dbus-run-session [OPTIONS] [--] PROGRAM
  [ARGUMENTS]`; Context7 `/git_gitlab_freedesktop_org/dbus_dbus`, fonte
  `tools/dbus-run-session.c`, confirma que o comando cria um daemon privado,
  define `DBUS_SESSION_BUS_ADDRESS` e limpa as variáveis herdadas do bus.
- `busctl --user call org.freedesktop.DBus /org/freedesktop/DBus
  org.freedesktop.DBus GetNameOwner s org.freedesktop.Notifications` · depois
  da prova devolveu `s ":1.38"` (o mesmo gjs/GNOME de antes). O método foi
  confirmado antes por `busctl --user introspect ... GetNameOwner`; uma chamada
  inicial incorreta a `NameOwner` falhou e está preservada no log, seguida da
  correção.

## M5 — quick settings / NetworkManager (validados em 2026-12-15)

- `busctl --system introspect org.freedesktop.NetworkManager
  /org/freedesktop/NetworkManager org.freedesktop.NetworkManager` · confirmou
  `WirelessEnabled` como `b` gravável no daemon 1.52.1. Saída:
  `docs/evidence/M5/network-nm-root-introspection-20261215.log`.
- `busctl --system call org.freedesktop.NetworkManager
  /org/freedesktop/NetworkManager org.freedesktop.NetworkManager GetDevices` ·
  devolveu Devices/1..3; `get-property ... Device DeviceType` leu 32, 1 e 13,
  nenhum Wi-Fi (`DeviceType=2`). Não executar RequestScan sem esse dispositivo.
- `cargo test -p shellkitd --bin shellkitd
  rpc_service_tests::network_wifi_acoes_no_networkmanager_real -- --exact
  --nocapture` · prova real do RPC: reescreve o valor atual (idempotente) e
  exige `not_found` no scan sem placa. RED antes do handler e GREEN depois,
  logs `network-actions-{red,green}-20261215.log`.
- Context7 `/websites/networkmanager_dev_api` · documentação D-Bus de
  `WirelessEnabled` e `Device.Wireless.RequestScan`; o retorno do RPC scan é
  `requested`, não conclusão (essa depende de `LastScan`).
- `busctl --system introspect org.freedesktop.NetworkManager
  /org/freedesktop/NetworkManager/Settings org.freedesktop.NetworkManager.Settings`
  · lista `ListConnections`; `GetSettings` em cada
  `/.../Settings/<id>` mostrou apenas cabeado, loopback e bridge — nenhum perfil
  Wi-Fi salvo (`network-settings-introspection-20261215.log`).
- `cargo test -p shellkitd --bin shellkitd wifi_ -- --nocapture` · contrato de
  `wifi.connect`/`wifi.disconnect` sem mudar a rede: SSID inválido,
  senha em SSID inexistente e disconnect sem rede ativa retornam erros tipados
  (`wifi-connect-contract-20261215.log`). Nenhum segredo é logado.
- `SHELLKIT_PROOF=wifi-connect` com `SHELLKIT_WIFI_SSID` e
  `SHELLKIT_WIFI_PASSWORD` no ambiente executa a prova física em modo nested:
  dispara o RPC, espera `wifi.active` no snapshot, desconecta e espera `null`.
  Só os marcadores `[wifi-proof]` são logados; a senha não é escrita em
  arquivo (`wifi-connect-physical-20261215.log`). Aprovação do dono
  registrada na conversa e no relatório, não no log.
- `busctl --system introspect org.freedesktop.NetworkManager
  /org/freedesktop/NetworkManager/Settings/4 org.freedesktop.NetworkManager.Settings.Connection`
  · confirmou `Settings.Connection.Delete` no perfil real
  (`network-settings-connection-delete-20261215.log`). `ListConnections` +
  `GetSettings` lê apenas `ssid`, nunca `psk`.
- `cargo test -p shellkitd --bin shellkitd
  wifi_connect_disconnect_contrato_sem_mudar_rede -- --nocapture` ·
  `wifi.forget` ausente/inexistente com erros tipados; não apaga perfil.
- `cargo run -p shellkit-services --example s5-snapshot` · confirma
  `saved=["sertaonet-fibra-EDMILSON_5G"]` no snapshot real
  (`wifi-password-snapshot-20261215.json`).
- `busctl --system introspect org.bluez /org/bluez/hci0 org.bluez.Adapter1` ·
  confirma `StartDiscovery`, `StopDiscovery`, `Powered`, `Discovering` e
  `RemoveDevice o` no adaptador real
  (`bluetooth-adapter-introspection-20261215.log`).
- `busctl --system introspect org.bluez /org/bluez org.bluez.AgentManager1` ·
  confirma `RegisterAgent os`, `RequestDefaultAgent o` e `UnregisterAgent o`
  (`bluetooth-agent-manager-introspection-20261216.log`). O Shellkit registra
  `DisplayYesNo` e não pede para ser o agente default.
- `busctl --system call org.bluez / org.freedesktop.DBus.ObjectManager
  GetManagedObjects` · fonte de `present/powered/discovering` e dispositivos
  (`bluetooth-object-manager-20261215.log`).
- `cargo run -p shellkit-services --example s5-snapshot` · confirma o
  snapshot real Bluetooth `present=true`, `powered=true`,
  `discovering=false`, sem dispositivos fabricados
  (`bluetooth-snapshot-20261215.json`).
- `cargo test -p shellkitd --bin shellkitd
  bluetooth_acoes_exigem_parametros_sem_mudar_estado -- --nocapture` ·
  `bluetooth_acoes_exigem_parametros_sem_mudar_estado` verifica parâmetros e
  `state.set` imediato de `bluetooth/discovering`, sem iniciar descoberta.
- `sed -n '71p;78p;98p;104p;141p;143p;148p;150p;154p'
  /tmp/opencode/shellkit-bluetooth-ui-manual-2.log` · preserva marcadores
  reais de StartDiscovery aceito e dispositivo encontrado
  (`bluetooth-discovery-manual-20261216.log`). Não é prova de descoberta
  própria: o GNOME tinha buscado; veja a linha seguinte.
- `sed -n '244p;250p;256p;264p'
  /tmp/opencode/shellkit-bluetooth-discovery-manual-5.log` +
  `busctl --system get-property org.bluez /org/bluez/hci0 org.bluez.Adapter1
  Discovering` · prova sem GNOME Settings: `Discovering=true` persiste entre
  snapshots e o Shellkit encontra `Infinix SMART 8`
  (`bluetooth-discovery-persistent-manual-20261216.log`).
