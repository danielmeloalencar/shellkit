# M5 áudio — correção da UI após aceite manual (2026-12-17)

## Relato e reprodução

O dono testou o nested com:

```text
shellkitd nested --desktop examples/minimal/dist
```

e relatou: “funcionou perfeitamente, mas o select de dispositivos não abre e ao
alterar o volume o painel do quicksettings fica tremendo”.

Evidência bruta do comportamento antigo em
`audio-manual-desktop-20261217.log`:

- linhas 514–566: 53 chamadas `audio.setVolume aplicado e relido` durante um
  único arraste do slider, com valores saltando entre 0,41 e 1,0. Cada
  `onChange` disparava um RPC e a releitura do snapshot reposicionava o
  controle controlado, produzindo o tremor.
- O `<select>` nativo aparecia no HTML, mas o popup não abria no Servo (limitação
  já conhecida de formulários nativos; a UI do shellkit usa botões/elementos
  próprios no restante do preset).

## Correção

Em `packages/react/src/presets.ts`:

1. Seletor de saída próprio: botão `data-shellkit-audio-output-toggle` abre uma
   lista `data-shellkit-audio-output-list` com botões
   `data-shellkit-audio-output-option`. Cada opção chama
   `audio.setDefaultOutput(id)` e fecha a lista. Nenhum `<select>` nativo é
   renderizado.
2. Slider desacoplado da releitura: `onChange` atualiza apenas estado local e
   refs (`audioVolume`, `audioVolumeRef`, `audioPendingRef`,
   `audioDraggingRef`). O RPC `audio.setVolume` é enviado uma vez em
   `pointerup`, `keyup` ou `blur` (`commitAudioVolume`). Um `useEffect` só
   sincroniza o valor local com o snapshot quando não há arraste em curso.
3. Rótulo “Volume N%” com `font-variant-numeric: tabular-nums` e `minWidth: 52`
   para não mudar a largura do flex enquanto o número muda.

## Gates

- `npm --prefix packages/react test` → `audio-ui-react-20261217.log`:
  **21/21**, com testes novos:
  - “QuickSettings usa seletor próprio e slider com commit explícito”;
  - “QuickSettings mostra saída default, volume e mudo do snapshot”.
- `bash tools/evidence/sdk-ci.sh` → `audio-ui-sdk-ci-20261217.log`: **VERDE**
  (typecheck positivo/negativo dos dois pacotes, builds dos três bundles,
  import/render gates).
- `api-check.sh --verify-ledger` e `git diff --check` foram reexecutados após a
  documentação (0 falhas / sem saída).

## Estado honesto

A correção foi validada por SSR dos testes React e pelo build real do bundle.
O reteste manual no nested com o bundle reconstruído ainda está pendente; o
aceite anterior era da funcionalidade, não desta UI corrigida.
