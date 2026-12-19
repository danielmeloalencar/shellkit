# M5 Fase 1 — validação final na tty3 (2026-12-19, 02:42)

Log bruto: `docs/evidence/M4/tty-20261219-024204.log` (+ `.metrics.json`).
Binário conferido pelo launcher:
`8094df318f5a79019ed3dee9c1440a2bb38323213e2022f35938bdd32e16db9b`
(contém `blocking()` e `[m5] notifications latency ms`).

## O que PASSOU (critérios de latência)

- 20 ciclos de `collect()` medidos: `total` entre **11,70 ms e 13,33 ms**
  (contra 50.329,9 ms antes da Fase 1). Nenhum > 5 s.
- `grep -c 'service domain published: .*value=null'` → **0**: nenhum domínio
  caiu a `unavailable` por timeout (regressão do ciclo de 23 s corrigida).
- Primeiro ciclo: `total ms=12.567159`, `load_status@1332 HeadParsed`,
  `[m5] settings portal boot: scheme=Some("dark")` (linha 83) antes das
  primeiras publicações (a partir da linha ~104).
- `[m5] state.replace service domains` mostra todos os domínios exceto
  `brightness`/`notifications` com valor real (`night_light`, `theme`,
  `connectivity`, `wifi`, `power`, `audio`, `tray`).
- `owned=true` para tray e portal; `pactl subscribe ativo`.

## Por que as notificações NÃO apareceram

Linhas brutas:

```
79:[m5] notifications server: owned=false
80:[m5] notifications listener desligado: nome não é nosso
```

`busctl --user call org.freedesktop.DBus ... GetNameOwner s
org.freedesktop.Notifications` nesta máquina devolve `s ":1.37"` e
`pgrep -a gnome-shell` mostra `/usr/bin/gnome-shell` (pid 2243) vivo. Ou seja,
o gnome-shell da sessão GNOME ainda é o dono do nome — exatamente o cenário
que o fluxo do ADR-0026 pede para evitar: **deslogar do GNOME** antes da run
TTY para que o `gnome-shell` solte `org.freedesktop.Notifications`.

Comportamento observado é o correto e honesto (SPEC 7.3): nunca publicamos a
lista de outra sessão, o listener fica desligado e o domínio `notifications`
fica `null`. Por isso não há linha `[m5] notifications latency ms` nesta run e
o `notify-send` foi entregue ao GNOME, não ao shellkit. **Não é falha do
código de notificação**; é pré-condição de sessão não satisfeita.

## Observação sobre KWrite no fim do log (não é falha durante a sessão)

```
16542:[p1] apps.launch retido id=org.kde.kwrite pid=34155
...
[m4] teardown concluído step=RemoveDrmSource
Failed to create wl_display (No such file or directory)
qt.qpa.plugin: Could not load the Qt platform plugin "wayland" ...
```

O erro Qt aparece **depois** do teardown e do `RemoveSessionSource`: o socket
`shellkit-session-0` já não existia quando o processo tentou conectar. Não
prova que o app falhou dentro da sessão; o A/B da Fase 2 (`WAYLAND_DEBUG=1`,
`GTK_A11Y=none NO_AT_BRIDGE=1`, `--new-instance`) continua **NÃO EXECUTADO**.

## Veredito

**PARCIAL**: latência de snapshot (<1 s primeiro domínio, <5 s todos),
paralelismo, portal desde o boot e estabilidade do `pactl` provados na tty3.
O critério `notify-send → toast < 300 ms` segue **NÃO EXECUTADO** porque o
nome não era nosso. Falta uma run com GNOME deslogado (GDM na tty2) e o mesmo
binário, com `notify-send` disparado após o boot.
