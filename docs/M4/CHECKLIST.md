# Checklist manual M4 — TTY/DRM real

Marque `✓` (OK), `✗` (falha), `~` (parcial) ou `N/A` (não testado/não
implementado). Não marque itens pela compilação ou pelo modo nested.

## Identificação

```text
Data/hora: ______________________
Desktop: [ ] minimal  [ ] from-scratch
Duração: [ ] interativa  [ ] 60 s
GPU/driver: __________________________________________
Monitores conectados no startup: [ ] 1  [ ] 2  [ ] outro: ____
Log: docs/evidence/M4/tty-____________________.log
JSON: docs/evidence/M4/tty-____________________.metrics.json
SHA-256 do binário: __________________________________________
Candidata de arraste esperada: 11c0ee312424e37cefe6754dfca3555e2f6f4b7b9cef510676f36b199f23a790
```

## 1. Inicialização e básico

| Item | Resultado visível esperado | Marca |
|---|---|---|
| VT e DRM reais | Desktop aparece na VT escolhida, fora do GNOME/KDE | |
| Fundo e painel | Não fica em tela preta; desktop escolhido é reconhecível | |
| Orientação | Texto/painel upright e não espelhados; barra na posição usual | |
| Cursor XCursor | Tema real visível, sem retângulo; hotspot e formas por contexto corretos | |
| Mouse e foco | Clique seleciona UI/cliente corretamente | |
| Teclado | Texto e Enter chegam ao cliente real | |
| Cliente real | `foot` ou outro cliente abre e responde | |

## 2. Move

| Item | Resultado visível esperado | Marca |
|---|---|---|
| Arraste pela titlebar | Janela segue o cursor sem salto inicial | |
| Arraste rápido/shake | Não abre distância progressiva entre grab e titlebar | |
| Movimento contínuo | Sem rastro, “elástico” ou congelamento perceptível | |
| Bordas | Cursor e janela não prendem o shell nas bordas | |
| Release | Solta o grab; input seguinte vai ao alvo correto | |

## 3. Resize

| Item | Resultado visível esperado | Marca |
|---|---|---|
| Hover | Cursor de resize aparece no canto/aresta | |
| Handoff | Começa sem salto de posição ou foco | |
| Stretch | A geometria visual acompanha o arraste | |
| Commit/configure | Cliente acompanha o tamanho sem ficar preso no antigo | |
| Horizontal/vertical/diagonal | Todos os eixos testáveis respondem | |
| Release | Termina o resize e restaura cursor/input | |

## 4. CSD/SSD e titlebar

| Item | Resultado visível esperado | Marca |
|---|---|---|
| Sem duplicação | Não aparecem duas titlebars | |
| App sem CSD | Decoração do shell permanece consistente | |
| App com CSD | App não recebe decoração extra indevida | |
| Minimizar | Some/permanece no estado indicado pela UI | |
| Maximizar/restaurar | Geometria muda e retorna corretamente | |
| Fechar | Cliente encerra sem derrubar o shell | |

## 5. Saídas físicas

| Item | Resultado esperado nesta implementação | Marca |
|---|---|---|
| Uma saída | Modo preferido KMS e imagem correta | |
| Duas no startup | Extend horizontal; cada saída mostra seu recorte | |
| Cursor entre saídas | Atravessa a fronteira sem salto indevido | |
| Janela entre saídas | Recorte/composição continuam coerentes | |
| Page flips por saída | JSON contém métricas dos dois `output_id` | |
| Hotplug depois do startup | **Não implementado**; udev só registra pendência | N/A |
| Mirror | **Não implementado** | N/A |
| Single/layout pela UI | **Não implementado** | N/A |
| Maximizar por monitor | Observar e relatar; não presumir implementação completa | |

## 6. Emergência e restauração

| Item | Resultado visível esperado | Marca |
|---|---|---|
| Ctrl+Shift+E | UI reinicia; cliente continua aberto/responsivo | |
| Ctrl+Shift+U | Overlay de emergência alterna | |
| Ctrl+Alt+F1…F7 | Troca de VT sem prender o usuário | |
| Retorno à VT do shell | libinput/DRM retomam; apresentação continua | |
| Ctrl+Shift+Q | Processo encerra e VT original é restaurada | |
| Retorno ao GNOME | Sessão continua responsiva, sem lentidão/travamento ou reinício | |
| Ordem dos monitores | GNOME/GDM preservam a disposição anterior | |
| Ctrl+C no launcher | Limpeza encerra filho e restaura VT original | |
| Logs ao sair | Log e JSON legíveis, sem permissão root residual para o usuário | |

## 7. Métricas no modo `session`

Não preencha valores antes de rodar. Copie do JSON e anote a contagem de amostras.

| Métrica | Referência | Resultado |
|---|---|---|
| Jitter p50/p95/p99 | `outputs[].jitter_ms` | |
| Frames perdidos | `outputs[].frames_lost`: número com sequência válida; `null` se indisponível | |
| Submits/apresentados | `frames_submitted` / `frames_presented` | |
| Input→page flip p50/p95/p99 | `input_to_present_ms`; alvo p95 ≤ 50 ms | |
| Commit→page flip p50/p95/p99 | `commit_to_present_ms`; alvo p95 ≤ 2 intervalos (33,4 ms a 60 Hz) — ADR-0017 | |
| Drag offset p50/p95/p99 | `drag_offset_px`; alvo visual 0 px | |
| Duração/amostras | `duration_s`, `sample_counts` | |

Se `sample_counts.jitter` for zero ou o JSON estiver ausente, a métrica está
**não executada**, não aprovada. Se o log mostrar `seq=0`, exija
`drm_sequence_valid: false`, `frames_lost: null` e
`jitter_source: "vblank_timestamps"`: perdas ficam indisponíveis e o jitter é
derivado somente dos timestamps. `frames_lost: 0` nessa situação é inválido.
Nested não vale para jitter/vblank físico.

## 8. Relato livre

```text
O que funcionou bem:


O que falhou ou pareceu estranho (inclua horário aproximado):


Sensação de lag / fluidez:


Nota geral (0–10):
```

Entregue este checklist, log e JSON. **O desenvolvedor não declara M4 GO sem o
relato do teste manual em TTY real.**
