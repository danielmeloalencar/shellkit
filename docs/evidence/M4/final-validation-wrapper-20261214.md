# M4 — entrypoint único da validação final

Data: 2026-12-14 · Status: **SCRIPT PRONTO; TTY NÃO EXECUTADA**.

## Uso

```bash
./tools/test-m4-final.sh
```

Não precisa de argumentos nem de `sudo` na linha: `tools/test-tty-quick.sh`
eleva quando necessário. O script:

1. resolve `target-dir` do `.cargo/config.toml` sem definir `CARGO_TARGET_DIR`;
2. exige `$TARGET_DIR/release/shellkitd` executável;
3. confere SHA-256 `29410a421ab27b33ea66a8205a4edaf19cd765048310d1383697031f46dfd2fa`;
4. desativa `RUST_LOG`, `SHELLKIT_TRACE_IOCTL`, captura e provas scriptadas;
5. exporta `SHELLKITD_BIN`, `SHELLKIT_DRM_DEBUG=0x10` e `SHELLKIT_SECONDS=60`;
6. chama o launcher padrão, que faz rebuild dos bundles, dmesg antes/depois,
   restaura debug=0 e grava os artefatos em `docs/evidence/M4/`.

## Verificação executada

```text
$ bash -n tools/test-m4-final.sh tools/test-tty-quick.sh tools/test-tty.sh
(sem saída; exit 0)

$ git diff --check
(sem saída; exit 0)

$ ls -l tools/test-m4-final.sh
-rwxrwxr-x 1 daniel daniel 1467 dez 14 01:25 tools/test-m4-final.sh

$ sha256sum tools/test-m4-final.sh
f27d3bb594f67a53c3ec80f1a4e781959015af32acaf6e12a0659d96877c9e53  tools/test-m4-final.sh
```

O hash do wrapper é informativo: o gate é o binário release verificado.
Nenhuma TTY foi executada com este entrypoint; a validação física permanece a
próxima ação única do dono.
