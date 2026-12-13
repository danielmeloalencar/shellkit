# M4 — harness da coleta decisiva `drm.debug=0x10`

Data: 2026-12-13 · Commit do harness: `c0f8bfe` · Status: **PREPARADO; TTY NÃO EXECUTADA; M4 NÃO GO**.

## Escopo desta etapa

Somente o launcher mudou. Não houve alteração em Rust, KMS, scheduling, VT,
Servo ou Smithay, e nenhum patch novo de sonda. O binário continua sendo o da
run `065207`, agora confirmado por rebuild:

```text
$ sha256sum /home/daniel/.cache/shellkit/shellkit-target/debug/shellkitd
10ac2388305e68373b99020ba28fcd84c1a01b4a14e689bf77054cedf307422a  /home/daniel/.cache/shellkit/shellkit-target/debug/shellkitd
```

O harness:

1. rebuilda shell-ui, minimal e from-scratch em toda execução;
2. sob sudo, devolve os builds ao uid/gid original com `setpriv`;
3. registra os hashes do binário e do `shell.js` carregado;
4. aceita `SHELLKIT_DRM_DEBUG=0` ou `0x10`, escreve e confirma o valor efetivo;
5. na modalidade `0x10`, exige dmesg inicial e final;
6. restaura `drm.debug=0` no trap e preserva `tty-*.drm-debug.txt`;
7. falha antes da troca de VT se o preflight de debug/dmesg não for possível.

## Verificação executada

```text
$ bash -n tools/test-tty.sh tools/test-tty-quick.sh
(sem saída; exit 0)

$ git diff --check
(sem saída; exit 0)

$ source tools/env.sh && cargo build -p shellkitd > docs/evidence/M4/drm-debug-harness-build-20261213.log 2>&1
...
Compiling shellkitd v0.1.0 (/home/daniel/shellkit/crates/shellkitd)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 41.65s
(exit 0)
```

Smoke nested, sem escrita em sysfs, sem dmesg root e sem troca de VT:

```text
$ SHELLKIT_SECONDS=3 ./tools/test-tty.sh minimal nested > docs/evidence/M4/drm-debug-harness-nested-console-20261213.log 2>&1
...
Rebuild JS: npm --prefix /home/daniel/shellkit/crates/shellkitd/shell-ui run build
✓ built in 964ms
Rebuild JS: npm --prefix /home/daniel/shellkit/examples/minimal run build
✓ built in 684ms
Rebuild JS: npm --prefix /home/daniel/shellkit/examples/from-scratch run build
✓ built in 568ms
SHA256 do binário: 10ac2388305e68373b99020ba28fcd84c1a01b4a14e689bf77054cedf307422a
SHA256 do desktop shell.js: 4175fca286b4e7c06ffac86c2af644f7294e3ead119618cda8dcc2eba6ba39c8
[p1] fim scriptado frames=167 janelas=0 restarts=0
[p1] metrics_json={...,"duration_s":3.007346931,...}
[13:29:48] === Fim do teste (exit code: 0) ===
```

Bundles após o rebuild:

```text
4b319ccf912772785872a0e4b95076ded779dd54c9f1e9a301d3ef4c3a76858e  crates/shellkitd/shell-ui/dist/shell.js
4175fca286b4e7c06ffac86c2af644f7294e3ead119618cda8dcc2eba6ba39c8  examples/minimal/dist/shell.js
fa225691b6b1be285eba20e0c5fb2a8adb5fad7e781ee814050a11e3f57a21e6  examples/from-scratch/dist/shell.js
```

Artefatos brutos: `drm-debug-harness-build-20261213.log`,
`drm-debug-harness-nested-console-20261213.log`, `tty-20261213-132941.log` e
`tty-20261213-132941.metrics.json`.

## ÚNICA coleta física — comando para o dono

No console físico, executar uma vez e parar:

```bash
SHELLKIT_SECONDS=5 SHELLKIT_DRM_DEBUG=0x10 SHELLKIT_TRACE_IOCTL=1 \
RUST_LOG=smithay::backend::drm::device=debug,smithay::backend::drm::device::atomic=trace \
./tools/test-tty-quick.sh
```

O `sudo` será solicitado pelo wrapper. Não executar por SSH. Em falha visual,
usar os atalhos fixos no Rust (`Ctrl+Alt+F<VT de origem>` para sair da VT;
`Ctrl+Shift+Q` para encerrar; `Ctrl+Shift+U` para a UI de emergência). Não
repetir a run e não alterar variáveis para tentar outra hipótese.

Devolver o novo conjunto `tty-*`:

- `.log`;
- `.metrics.json`;
- `.ioctl.strace`;
- `.dmesg.before.log`;
- `.dmesg.log`;
- `.drm-debug.txt`.

Confirmar visualmente se o GNOME/console retorna responsivo e se há colunas
duplicadas. O aceite visual é separado do resultado dos ioctls. Esta coleta com
`strace` e debug do kernel **não é gate de latência**.

## O que não foi provado

- Escrita efetiva em `/sys/module/drm/parameters/debug`: **NÃO EXECUTADA pelo agente**.
- Captura root do dmesg e restauração física da VT: **NÃO EXECUTADAS pelo agente**.
- Rejeição interna do kernel, causa do `EINVAL`, perda de master e exit 8:
  continuam abertos até a análise dos artefatos.
- Nenhuma correção de teardown, latência, sequência/perdas ou estratégia de VT
  foi aplicada nesta etapa.

Próxima ação do agente: analisar a rejeição real no dmesg e escolher uma única
correção cirúrgica ou a mudança de estratégia já autorizada. Sem novo probe e
sem loop de runs NVIDIA.
