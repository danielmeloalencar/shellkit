# M4 — no-readback estático + runtime no shellkitd

Data: 2026-12-13 · Status: **VERDE**.

Binário normal, sem `dev-screenshot`:

```text
b4d14d89d20a3344091bf482ada476f352a9ded83a497fb924e93d0cb073367c  /home/daniel/.cache/shellkit/shellkit-target/debug/shellkitd
```

Comando executado:

```bash
NO_READBACK_TRACE_BIN=/home/daniel/.cache/shellkit/shellkit-target/debug/shellkitd \
NO_READBACK_TRACE_LOG=docs/evidence/M4/no-readback-shellkitd-runtime-20261213.log \
NO_READBACK_SELFTEST_LOG=docs/evidence/M4/no-readback-shellkitd-selftest-20261213.log \
bash tools/evidence/no-readback.sh \
  > docs/evidence/M4/no-readback-shellkitd-gate-20261213.log 2>&1
```

Saída bruta do veredito:

```text
== (b) gate runtime: trace de 10 s ==
  [OK]   controle negativo detectado (2 chamada(s)): docs/evidence/M4/no-readback-shellkitd-selftest-20261213.log
  [OK]   trace de 10 s sem glReadPixels (status=0, hits=0): docs/evidence/M4/no-readback-shellkitd-runtime-20261213.log
[p1] no-readback-runtime-FIM submits=520 commits=0

no-readback: VERDE (estático + runtime gleam/glow)
```

O controle negativo executou uma leitura 1x1 por loader e produziu exatamente
duas linhas `[no-readback-trace]`. O caminho normal executou 10 s com 520
submits, `no-readback-runtime-FIM`, status 0 e zero leituras. A parte estática
passou no mesmo comando. Não houve uso de `/tmp/opencode`.

## Reexecução no binário release final (2026-12-14)

Mesmo gate com `NO_READBACK_TRACE_BIN` apontando para
`29410a421ab27b33ea66a8205a4edaf19cd765048310d1383697031f46dfd2fa`:

```text
  [OK]   controle negativo detectado (2 chamada(s))
  [OK]   trace de 10 s sem glReadPixels (status=0, hits=0)
[p1] no-readback-runtime-FIM submits=481 commits=0
no-readback: VERDE (estático + runtime gleam/glow)
```

Logs: `no-readback-shellkitd-release-gate-20261214.log`,
`no-readback-shellkitd-release-runtime-20261214.log` e
`no-readback-shellkitd-release-selftest-20261214.log`.
