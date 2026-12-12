# Instrumentação opcional de ioctls DRM — 2026-12-12

## Objetivo e escopo

As runs `110352`/`110503` reprovaram a ordem de teardown com EINVAL, mas o log do
Smithay não identifica o ioctl rejeitado. Foi adicionado ao launcher TTY um modo
opcional `SHELLKIT_TRACE_IOCTL=1`. Ele acopla `strace` somente à thread principal
do `shellkitd`, depois da publicação do PID, e grava
`docs/evidence/M4/tty-<timestamp>.ioctl.strace`.

O compositor, seu binário, o scheduling, a apresentação e a coleta de métricas
não foram alterados. O `openvt` continua aguardando o `shellkitd`, não o tracer;
o código de saída e a restauração da VT continuam no launcher. O tracer é
encerrado/desacoplado pelo cleanup em interrupção. O trace não acompanha outras
threads nem clientes.

## Verificação local executada

```text
$ bash -n tools/test-tty.sh tools/test-tty-quick.sh
$ git diff --check
# ambos: exit 0, sem saída

$ strace -tt -yy -v -s 256 -e trace=ioctl \
    -o docs/evidence/M4/strace-options-check-20261212.strace /bin/true
$ wc -l docs/evidence/M4/strace-options-check-20261212.strace
1 docs/evidence/M4/strace-options-check-20261212.strace
$ cat docs/evidence/M4/strace-options-check-20261212.strace
12:08:11.858900 +++ exited with 0 +++
```

O `strace` instalado é 6.13; sua ajuda local lista `-p`, `-o`, `-tt`, `-yy`, `-v`,
`-s` e `-e trace=...`. Não há `shellcheck` instalado (`command -v shellcheck` sem
saída), portanto isso não é apresentado como verificação por ShellCheck.

```text
$ sha256sum /home/daniel/.cache/shellkit/shellkit-target/debug/shellkitd
0dd945b20e89a06d25d7be0a0610ce7283ea422bdb2d2c6f79d6d66067755bef  /home/daniel/.cache/shellkit/shellkit-target/debug/shellkitd
```

É o mesmo binário das runs físicas anteriores; nenhum rebuild foi necessário.

## Próxima coleta física — NÃO EXECUTADA

```bash
SHELLKIT_SECONDS=10 SHELLKIT_TRACE_IOCTL=1 ./tools/test-tty-quick.sh
```

Uma run curta é suficiente para diagnóstico, não para aceite. Ela pode repetir o
EINVAL e exit 8 já conhecidos. É necessário preservar o `.log`, o `.metrics.json`
e principalmente o `.ioctl.strace` do mesmo timestamp. Como o tracing adiciona
interferência, essa run não será usada como nova validação de latência.

M4 permanece **NÃO GO**. Nenhuma correção KMS foi feita nesta etapa e nenhum
resultado físico é presumido.
