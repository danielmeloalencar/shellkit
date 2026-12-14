# Manual de teste TTY — shellkit M4

> Objetivo: testar **DRM/KMS em uma VT real**, não uma janela nested.
> Você não precisa compilar, instalar pacotes nem depurar. O launcher faz as
> verificações e para com uma mensagem se a entrega estiver incompleta.
>
> **Estado da entrega:** orientação, mouse, teclado, clique, cursor, áudio e
> retorno responsivo ao GNOME foram aprovados no TTY das 03:43. A medição anterior
> reprovou o arraste e `commit→present`. Esta nova candidata aguarda a nova
> display list antes de apresentar o movimento e **ainda não foi validada em
> hardware**. Faça primeiro somente o teste curto; não há GO antecipado.

## 1. Comando principal

No console local da máquina de teste, na raiz do repositório, execute:

```bash
./tools/test-tty-quick.sh
```

Esse atalho já aplica `sudo`, modo `session`, desktop `minimal`, 10 segundos e
logs de diagnóstico. Para o outro desktop:

```bash
./tools/test-tty-quick.sh from-scratch
```

**Não execute a medição de 60 s ainda.** Ela só é válida depois que o teste
curto for aceito e o GNOME retornar responsivo, sem lentidão ou necessidade de
reinício. Nesse caso, o comando posterior será:

```bash
SHELLKIT_SECONDS=60 ./tools/test-tty-quick.sh
```

O comando completo equivalente continua disponível:

```bash
sudo ./tools/test-tty.sh minimal session
```

A orientação padrão é `0` (`Transform::Normal`), sem espelhamento nem rotação.
Use outro valor somente em um painel fisicamente girado; não tente vários
valores para contornar uma falha:

```bash
SHELLKIT_DRM_TRANSFORM=270 ./tools/test-tty-quick.sh
```

Valores aceitos: `0` (padrão), `90`, `180`, `270` e `flipped`. Isso controla a
rotação da saída DRM, não a geometria lógica das janelas. O cursor XCursor é
pré-rotacionado com o hotspot para permanecer upright em saídas giradas.

O `sudo` é usado pelo launcher para `openvt` e, só em emergência, `chvt`. O
`shellkitd` adquire a sessão e devolve a VT por **libseat** (logind ou seatd);
o `openvt` não supervisiona nem retorna a VT (`-w` removido pelo ADR-0018). O
script não inventa display, não usa o compositor hospedeiro e não troca para
software rendering como “fallback”.

O launcher:

1. confirma o binário e rebuilda os três bundles JS como o usuário original;
2. registra os SHA-256 do binário e do `shell.js` escolhido;
3. registra GPU, driver e, quando aplicável, `nvidia-drm.modeset`;
4. encontra uma VT livre com `fgconsole -n`;
5. abre o `shellkitd session` nessa VT com `openvt`, sem `-w`;
6. grava `docs/evidence/M4/tty-<data>.log` e o status real em `.shellkitd.exit`;
7. o daemon libera master e retorna a VT por libseat; `chvt` só cobre erro/Ctrl+C
   sem teardown libseat.

### Validação física única do M4 (NVIDIA)

Execute **uma única vez**, no console físico:

```bash
./tools/test-m4-final.sh
```

O wrapper verifica o binário release e seu SHA-256, usa 60 s, força
`drm.debug=0x10` e remove tracing/RUST_LOG para não contaminar a latência; não
precisa de argumentos nem de `sudo` na linha de comando. O launcher rebuilda os
bundles, confirma `drm.debug=0x10`, preserva
`tty-*.dmesg.before.log` e `tty-*.dmesg.log`, registra `tty-*.drm-debug.txt` e
restaura `drm.debug=0` no encerramento. Sem `SHELLKIT_TRACE_IOCTL`, a medição de
latência não paga o custo do strace. Se a confirmação do debug ou o dmesg falhar,
ele para antes de trocar de VT.

Durante os 60 s: abra SuperTuxKart, mova/maximize nas duas saídas, confirme GPU
do cliente por `dmabuf-imported` (não `shm-imported`/llvmpipe), troque para a VT
de origem e volte à VT do teste, e confirme que o GNOME responde ao terminar.
O `.log` informa as duas VT. Entregue `.log`, `.metrics.json`,
`.shellkitd.exit`, ambos `.dmesg*.log` e `.drm-debug.txt`. **Não repita a run**;
se falhar, o próprio dmesg deve conter o motivo do kernel e o caminho segue o
ADR-0018 sem nova sonda.

Se houver NVIDIA e `nvidia-drm.modeset` não estiver `Y`/`1`, ele **para antes de
trocar de VT**. Não tente contornar essa verificação.

## 2. Atalhos — leia antes de iniciar

| Atalho | Resultado |
|---|---|
| **Ctrl+Shift+Q** | Encerra o shellkitd; o launcher restaura a VT de origem |
| **Ctrl+Shift+E** | Reinicia a UI/WebView; clientes Wayland devem sobreviver |
| **Ctrl+Shift+U** | Alterna a UI de emergência |
| **Ctrl+Alt+F1…F7** | Troca de VT; libseat/libinput e DRM são pausados/liberados |
| **Ctrl+Alt+F&lt;VT de origem&gt;** | Retorna à sessão de onde o launcher foi chamado |

A VT de origem e a VT escolhida aparecem no terminal e no log antes do início.
Se a UI travar, tente primeiro **Ctrl+Alt+F1** ou a VT de origem. Depois, num
terminal de texto, encerre o teste com `sudo pkill shellkitd`; o launcher também
possui limpeza por sinal. Não desligue a máquina como primeiro recurso.

## 3. O que observar

### Inicialização e input

- O desktop escolhido aparece, sem janela do GNOME/KDE por cima.
- Texto e painel ficam upright, sem espelhamento, com a barra na posição usual.
- Fundo, painel e o cursor XCursor do tema do sistema são visíveis; se o tema
  não existir, o fallback explícito é `default` com 24 px.
- O cursor percorre toda a área sem grudar em letras ou bordas, muda de forma
  sobre texto/botões e mantém o hotspot correto.
- Clique, digitação e foco funcionam num cliente real (`foot`, quando aberto).
- Ao sair, o GNOME volta responsivo e a ordem dos monitores permanece correta.

### Move, resize e decorações

Use o `docs/M4/CHECKLIST.md` durante o teste. Em particular:

- arraste uma janela pela titlebar, inclusive em movimentos rápidos e entre
  monitores; esta é a prioridade desta candidata;
- compare a titlebar com o cursor: não deve haver pequeno atraso, rastro,
  “elástico” ou descolamento entre titlebar e conteúdo;
- redimensione por cantos e arestas;
- verifique que não há salto no handoff nem distância crescente entre o ponto
  de grab e a titlebar;
- teste minimizar, maximizar, restaurar e fechar;
- observe clientes com e sem decoração própria: não deve haver titlebar dupla.

### Uma ou duas saídas

A implementação atual configura **todas as saídas conectadas na inicialização**,
em extend horizontal, recortando o mesmo WebView para cada CRTC.

- Com uma saída: confirma imagem, input e page flips.
- Com duas: mova cursor e janela entre elas e observe sincronização, recorte e
  maximize.

**Ainda não implementados:** hotplug após o startup, mirror, seleção de single
output e troca de layout pela UI. Marque esses itens como `N/A`, não como OK.
Se desconectar/reconectar um monitor, o log registra o evento udev como pendente.

### Emergência

1. `Ctrl+Shift+E`: a UI reinicia e o cliente continua aberto.
2. `Ctrl+Shift+U`: o overlay de emergência alterna.
3. Troque para outra VT e retorne: a sessão deve retomar sem tela preta presa.
4. `Ctrl+Shift+Q`: encerra e retorna à VT original.

## 4. Medição de 60 segundos

Para uma execução que termina sozinha após 60 s de apresentação:

```bash
sudo env SHELLKIT_SECONDS=60 ./tools/test-tty.sh minimal session
```

Faça os arrastes e commits de cliente durante essa janela. O coletor começa a
medir **depois do load da UI**. Ao final, o launcher extrai e valida:

```text
docs/evidence/M4/tty-<data>.log
docs/evidence/M4/tty-<data>.metrics.json
```

No modo `session`:

- jitter é a diferença entre page flips e a grade de vblank derivada do refresh
  real do modo KMS;
- frames perdidos vêm das lacunas de sequência DRM, sem dupla contagem por tempo;
- input→present fecha no page flip, usando o instante em que o loop observou o
  input;
- commit→present fecha no page flip, usando o instante em que o loop importou o
  commit sujo;
- drag offset compara a posição real da titlebar com a posição esperada pelo
  anchor inicial do grab.

A primeira apresentação estabelece a fase e não produz uma amostra artificial de
jitter zero. Se não houver metadata DRM ou amostras suficientes, os campos ficam
vazios/nulos: **isso não é evidência de desempenho bom**. Se o driver mostrar
`seq=0`, o JSON deve marcar `drm_sequence_valid: false` e `frames_lost: null`;
perdas ficam **indisponíveis**, nunca zero por implementação. Nesse caso o jitter
usa somente os timestamps e traz `jitter_source: "vblank_timestamps"`; com
sequência válida, a origem é `"drm_sequence"`. O drag offset mede o modelo Rust
e deve ser interpretado junto com o lag visual relatado.

## 5. Modo nested — apenas diagnóstico separado

Dentro de um terminal da sessão gráfica, sem `sudo`:

```bash
./tools/test-tty.sh minimal nested
```

Esse modo abre uma janela winit. Ele **não testa DRM/KMS, VT, libseat nem vblank
físico**. O nested conta submits, mas não produz jitter/frames perdidos fingindo
que o frame clock seja vblank de hardware.

## 6. Problemas e conduta

| Sintoma | O que fazer |
|---|---|
| Binário/dist ausente | Pare e peça uma nova entrega; não compile durante o roteiro |
| NVIDIA modeset desabilitado | Habilite `nvidia-drm.modeset=1` fora do teste e reinicie |
| Nenhuma VT livre/origem desconhecida | Use o console local; não rode por SSH |
| Erro libseat/DRM/EGL/GBM | Envie o log completo; não tente outro compositor ou fallback |
| Tela preta | Use `Ctrl+Alt+F1` ou a VT de origem; preserve o log |
| Falha ao restaurar VT | Use `Ctrl+Alt+F<VT de origem>` e informe o horário |

## 7. O que devolver

1. O checklist preenchido (`✓`, `✗`, `~`, `N/A`).
2. O log `tty-*.log` e o JSON `tty-*.metrics.json` correspondentes.
3. GPU, driver, desktop e número de monitores.
4. Qualquer falha visual ou sensação de lag, mesmo sem erro no log.

**O M4 não será declarado GO sem esse relato manual.** Nested, compilação e
testes unitários não substituem o teste TTY/DRM real.
