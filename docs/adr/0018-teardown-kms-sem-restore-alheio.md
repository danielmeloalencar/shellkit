# ADR-0018 — Teardown KMS sem restaurar estado de outro processo

Data: 2026-12-13 (UTC) · Decisor: humano (resposta "Opção 1 + refinamento" após a run `154509`) · Status: **ACEITO**.

## Contexto

As runs anteriores reproduziam atomic restore `EINVAL`, perda de master antes do
`DROP_MASTER` e exit 8 do `openvt`. A coleta `154509` voltou ao GNOME normal e
responsivo, mas foi executada com `requested=0`, não `0x10`: não preservou dmesg
e não acrescentou a rejeição interna do kernel. Ela não é evidência da causa do
`EINVAL`; apenas reproduziu os mesmos erros e confirmou o aceite visual.

Para não repetir sondas, o humano decidiu abandonar a restauração de estado KMS
de outro processo no encerramento, em vez de continuar filtrando propriedades.

## Decisão

1. **Nunca restaurar FB/estado KMS alheio no exit.** O display manager ou o
   compositor da VT de destino faz seu próprio modeset.
2. **Liberar DRM master enquanto ainda somos master**, antes da libseat pausar
   ou trocar de VT. A flag de posse de master deve tornar pause/drop idempotentes
   e continuar permitindo `pause → activate → pause → Drop`.
3. **Retorno de VT por libseat/logind.** O `openvt` só aloca/seleciona a VT de
   início, sem `-w` e sem `change_vt` de retorno; o launcher usa `chvt` somente
   como recuperação de emergência quando não houve teardown libseat.
4. **Rearmar nossas saídas somente no resume** com `DrmDevice::activate(true)`;
   isso não é restauração do FB de outro processo.
5. A validação NVIDIA será **uma única run**, também com `drm.debug=0x10` e
   dmesg preservado. Se falhar, essa mesma run fornece o motivo do kernel:
   **PARAR + ADR de limitação e caminho Mesa**, sem nova sonda ou loop.
6. A validação deve incluir pause/resume de VT, retorno ao nosso VT e retorno ao
   GNOME sem tela preta, além dos demais gates do M4.

## Implementação registrada

- Patch Smithay único `f4478cd7`: remove snapshot/restore anterior nos `Drop`
  atômico e legacy e separa capacidade (`privileged`) de posse
  (`master_owned`), com aquisição/liberação idempotentes.
- `DrmBackend::drop`: `RemoveDrmSource → PauseDrmDevice → ClearOutputs →
  DropDrmDevice → ReturnVt → RemoveSessionSource`.
- `SHELLKIT_RETURN_VT` carrega a VT de origem; a libseat solicita o retorno após
  master e dispositivo serem destruídos, antes de remover o notifier da sessão.
- O status real do daemon fica em `tty-*.shellkitd.exit`; o launcher não atribui
  ao daemon o exit 8 que antes pertencia ao `openvt -w`.

## Alternativas

- **Continuar filtrando o request de restore:** rejeitado sem dado decisivo e
  porque mantém a dependência inválida de objetos KMS de outro processo.
- **Pausar e destruir sem corrigir a posse de master:** rejeitado; o Smithay
  anterior tentaria `DROP_MASTER` novamente no `InternalDrmDeviceFd::drop`.
- **Manter `openvt -s -w` e `chvt` no trap:** rejeitado por criar dois donos do
  retorno e preservar o exit 8 do wrapper.

## Consequências

- O último frame do Shellkit pode permanecer até o display manager reassumir;
  tela preta persistente ou ausência de modeset do destino reprova a validação.
- O comportamento upstream do Smithay muda localmente: os `Drop` não restauram
  mais o estado anterior. O patch permanece pequeno, upstreamável em forma e sem
  submissão (ADR-0010); sondas/filtros antigos saem da série.
- Não há claim de teardown resolvido antes da run física única. Se a NVIDIA
  falhar, o caminho segue a limitação registrada e a validação Mesa autorizada.
