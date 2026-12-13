# Run `tty-20261213-051519` — inválida para a sonda

## Motivo

A run foi iniciada com `RUST_LOG` de DEBUG, mas usou o binário antigo:

```text
[05:15:21] SHA256 do binário: 048683f883379ddca07c85a7ea7b1824b5541d91893be232bb7a146ba83123cb
```

A sonda 0003 só existe no checkout/patch; o binário debug não tinha sido gerado
antes dessa execução. O log não contém nenhuma linha `restore-probe`.

Artefatos brutos preservados:

- `tty-20261213-051519.log`;
- `tty-20261213-051519.metrics.json`;
- `tty-20261213-051519.ioctl.strace`.

Essa run **não pode** ser usada para decidir entre ID não-resolvido, ID
reciclado ou outra causa do `EINVAL`. Mantém o resultado já conhecido de `194900`:
restore e `DROP_MASTER` com `EINVAL`, openvt exit 8.

## Binário correto

Após `cargo build -j 2 -p shellkitd`, o binário em
`/home/daniel/.cache/shellkit/shellkit-target/debug/shellkitd` tem:

```text
SHA256 = 20e728f3b30613ed9acd147a35b2fbb86880797d814ac97885f8426c4bfb65d7
```

`strings` confirma os marcadores:

```text
restore-probe:
restore-probe: master antes do commit =
restore-probe: master antes de DROP_MASTER =
```

## Próxima execução

Somente executar nova run curta com o binário SHA-256 acima e conferir o hash no
cabeçalho do log antes de interpretar.
