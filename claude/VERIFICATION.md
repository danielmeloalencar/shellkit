# Verificação do pacote

Comandos executados sem rodar o compositor nem acessar uma TTY física.

## Decoder independente do cwd

```console
$ cd /tmp/opencode
$ python3 -B /home/daniel/shellkit/claude/tools/decode_restore.py --output /tmp/opencode/restore-decoded-final.txt
decoded objects=20 properties=320 immutable=0 dpms=0 non_atomic=172
$ cmp /home/daniel/shellkit/claude/evidence/restore-decoded.txt /tmp/opencode/restore-decoded-final.txt
[sem saída; exit 0]
```

## Sintaxe dos launchers copiados

```console
$ bash -n claude/reproducer/test-tty.sh claude/reproducer/test-tty-quick.sh
[sem saída; exit 0]
```

## Invariantes conferidos na decodificação

```text
objects=20 properties=320 sum_counts=320
immutable_occurrences=0
dpms_occurrences=0
unknown_property_ids=0
non_atomic_bit_occurrences=172
atomic_bit_occurrences=148
object=61 property=17 name='FB_ID' flags=0x80000040 value=160
object=61 property=20 name='CRTC_ID' flags=0x80000040 value=72
object=80 property=17 name='FB_ID' flags=0x80000040 value=160
object=80 property=20 name='CRTC_ID' flags=0x80000040 value=91
```

Os arquivos completos `source/smithay/device/{atomic.rs,mod.rs,fd.rs}` e os dois launchers foram comparados byte a byte com as fontes atuais. Os demais códigos identificados como `excerpt` são recortes deliberados, com origem e intervalos de linhas no cabeçalho.

## Verificação da instrumentação pós-revisão

```console
$ git apply --check /home/daniel/Downloads/restore-probe.diff   # em third_party/smithay
[exit 0]

$ cargo check -j 2 --lib --manifest-path third_party/smithay/Cargo.toml
Finished `dev` profile ... in 33.06s

$ cargo test -j 2 --lib --manifest-path third_party/smithay/Cargo.toml
test result: ok. 83 passed; 0 failed

$ cargo clippy -j 2 --lib --manifest-path third_party/smithay/Cargo.toml -- -D warnings
Finished `dev` profile ... in 13.93s

$ LIBCLANG_PATH=/home/daniel/.cache/shellkit/lib PATH=/usr/lib/llvm-19/bin:$PATH cargo check -j 2
Finished `dev` profile ... in 8.26s

$ cargo test -j 2 -p shellkitd
test result: ok. 36 passed; 0 failed

$ bash tools/api-check.sh --verify-ledger
api-check: 330 ok, 162 aviso(s), 0 falha(s)

$ sha256sum -c claude/SHA256SUMS   # executado dentro de claude/
[todos SUCESSO]
```

Nenhuma dessas verificações envolve TTY, GPU ou apresentação. A sonda está atrás de
`tracing::log::log_enabled!(tracing::log::Level::Debug)` e não altera request, commit, master, scheduling ou
ordem de teardown.
