# ADR-0017 — Reescopo do gate commit→present para ≤ 2 intervalos (p95)

Data: 2026-12-11 (UTC) · Decisor: humano (escolha "a" sobre o relatório da sessão 23e) · Status: **ACEITO**.

## Contexto

O gate original (SPEC 6.3) exigia **p95 de commit do cliente → present ≤ 1 intervalo** (16,67 ms a 60 Hz). A medição com dado sólido (run `tty-20261211-213914`, SuperTuxKart renderizando por GPU, **2.390 amostras de commit**, binário `b2ee07e1…33d8`) fechou em:

| saída | p50 | p95 | p99 |
|---|---:|---:|---:|
| DP-3 | 23,0 ms | 34,2 ms | 35,4 ms |
| HDMI-A-1 | 23,5 ms | 34,9 ms | 36,6 ms |

A análise física, confirmada por três candidatos sucessivos de engenharia:

1. **Alinhamento ao vblank** (`9345f5f`): o loop DRM passou a esperar o flip completar (ping no `DrmEvent::VBlank`) em vez de um sleep livre. Resultado: 59,9 fps, jitter p95 0,05 ms — a cadência está perfeita, e o gate continuou em ~2 intervalos.
2. **Composição reativa a commit** (`aba44cc`), decisão humana sobre o relatório: o commit do cliente é drenado e composto **no meio do intervalo** (fonte calloop sobre o fd do event loop Wayland — padrão anvil; referência domicile `surface_commit.rs`). O p95 não caiu.
3. **Guarda de flip pendente** por CRTC (evita EBUSY do `queue_buffer`), que adia presents reativos quando o frame alinhado acabou de fila r.

A causa é física e não é do compositor:

- **φ (fase do commit) é do cliente.** O cliente só pode commitar depois de receber nosso frame callback (enviado pós-present, invariante 5.3) e renderizar o próprio quadro (≈ 8-15 ms no SuperTuxKart). Portanto φ ≈ 8-15 ms após o vblank *n*.
- **A cadeia do compositor tem piso no Servo (rota A, ADR-0001).** A janela do cliente é textura dentro da display list do Servo: cada commit de cliente exige repaint do Servo (≈ 3-6 ms) + composição das 2 saídas + fila (≈ 3-5 ms) ⇒ cadeia ≈ 8-12 ms.
- O flip sai antes do próximo vblank somente se **φ + cadeia ≤ 16,67 ms**. Com φ ≈ 8-15 ms e cadeia ≈ 8-12 ms, isso falha para a maior parte dos commits ⇒ fila após o vblank *n+1* ⇒ present no vblank *n+2*: **δ ≈ 2T − φ** (p50 ≈ 1,4T, p95 ≈ 2T — exatamente o medido).

O gate original exige φ + cadeia ≤ T no p95: metade dessa conta é a fase de commit do cliente (fora do controle do compositor) e a outra metade está abaixo do piso do Servo paint na rota A. O mesmo limite vale para compositores nativos (a latência de frame de cliente em compositores de produção é tipicamente 1-2 intervalos; commits tardios pagam 2).

## Decisão

**O gate de produto passa a ser: p95 de commit do cliente → present ≤ 2 intervalos (33,4 ms a 60 Hz).** O valor de 1 intervalo permanece registrado como referência de excelência, não como gate. Continuam válidos, sem alteração: input→present ≤ 50 ms, drag offset alvo 0 px, proibição de maquiar métrica (readback, `glFinish` escondido, reduzir carga sem declarar).

A métrica continua sendo medida do **commit observado pelo compositor** (`last_commit_ns` no import) até o vblank físico do flip que o apresenta — sem alteração de instrumentação.

## Alternativas

- **(b) M5+ — apresentação do cliente fora da rota A:** o buffer do cliente entraria direto na composição final (sem repaint do Servo por commit). Reduz a cadeia para ~3-5 ms e torna 1 intervalo alcançável para φ ≤ ~12 ms, mas exige ADR próprio sobre a fronteira rota A (ADR-0001) e não cabe no M4.
- **(c) Manter o gate e marcar NO-GO de produto:** honesto, mas eterniza um alvo que a física da arquitetura aprovada não alcança, bloqueando o GO do M4 por um critério mais estrito que o mercado entrega.
- **(d) Afrouxar a instrumentação** (medir do paint do Servo, ou do frame alinhado): **rejeitado** — é maquiar a métrica, proibido pelo §6.3.

## Consequências

- O M4 volta a poder fechar GO quando os gates restantes caírem: `seq=0` confiável, encerramento limpo (exit 8 / drop-master), no-readback runtime, drag offset amostrado (app GTK com titlebar — foot não tem).
- O alinhamento ao vblank e a composição reativa a commit **permanecem**: entregam 59,9 fps, jitter p95 0,05 ms e input→present de 1 intervalo — e são o caminho para o gate de 1 intervalo quando a arquitetura permitir.
- A SPEC 6.3 e o checklist do M4 recebem a emenda com ponteiro para este ADR (precedente ADR-0011).
- Se a rota A for substituída no futuro (M5+), o gate de 1 intervalo volta a ser o alvo natural.
