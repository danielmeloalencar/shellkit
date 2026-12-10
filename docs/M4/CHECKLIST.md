# Checklist Manual M4 — O que você deve ver (detalhado)

> Use durante o teste. Marque ✓ (ok), ✗ (falha), ~ (parcial), N/A (não testou).

---

## 1. Inicialização e Básico

| Item | O que você deve ver | ✓/✗/~ |
|------|---------------------|-------|
| **Troca de VT** | Tela preta 1–2s, depois desktop aparece | |
| **Cursor aparece** | Ponteiro visível, move suave em toda a tela | |
| **Cursor NÃO trava** | Movendo rápido em círculos, **não gruda** em nenhuma letra/ponto | |
| **Fundo/Wallpaper** | Cor sólida ou imagem do exemplo (não preto puro) | |
| **Painel/Barra visível** | Topo ou base: relógio, launcher, área de notificação | |
| **Teclado digita** | Abre terminal (`Super+Enter` ou launcher), `ls` + Enter funciona | |
| **IME (se testar)** | `Super+Espaço` troca layout, acentos funcionam (`áéíóú`) | |

---

## 2. Janelas — Move (Arraste)

| Item | O que você deve ver | ✓/✗/~ |
|------|---------------------|-------|
| **Arraste titlebar** | Clique+segure titlebar, mova — janela **segue o cursor** 1:1 | |
| **Velocidade alta** | "Shake" rápido (20×13 px, ~60 Hz) — **offset 0 px** cursor vs titlebar | |
| **Sem lag visual** | Janela não "estica" nem deixa rastro; 60 fps percebido | |
| **Borda da tela** | Arrastar até a borda **não trava** o cursor | |
| **Solta fora da tela** | Janela para na borda, não some | |

---

## 3. Janelas — Resize (Redimensione)

| Item | O que você deve ver | ✓/✗/~ |
|------|---------------------|-------|
| **Hover canto/aresta** | Cursor vira **seta de resize** (↔ ↕ ↖↘) ao passar na borda | |
| **Handoff suave** | Clique+arraste borda — transição titlebar→resize **sem salto** | |
| **Stretch tempo real** | Conteúdo da janela (terminal, texto) **estica junto** com o resize | |
| **Commit só no release** | Durante o arraste: stretch visual. Ao soltar: cliente recebe novo tamanho | |
| **Aspecto livre** | Resize horizontal, vertical, diagonal — todos funcionam | |
| **Mínimo respeitado** | Janela não fica menor que tamanho mínimo do app | |

---

## 4. Decoração — CSD/SSD Sem Duplicação

| Item | O que você deve ver | ✓/✗/~ |
|------|---------------------|-------|
| **Uma titlebar só** | Não vê **duas** barras (uma do app, uma do shell) | |
| **Botões funcionam** | ◉ Minimiza → some do painel<br>□ Maximiza → tela cheia / volta<br>✕ Fecha → app encerra | |
| **App sem CSD** (ex: `foot`) | Shell desenha titlebar + botões — **visual consistente** | |
| **App com CSD** (ex: GTK4) | Shell **não desenha** titlebar extra — app cuida da dela | |
| **Tema consistente** | Cores/bordas da titlebar combinam com painel/tema | |

---

## 5. Multi-Saída (se tiver 2 monitores físicos)

| Item | O que você deve ver | ✓/✗/~ |
|------|---------------------|-------|
| **Single (1 monitor)** | Só monitor primário ativo; secundário desligado/preto | |
| **Extend** | Área de trabalho **estendida**; janela passa de um pro outro arrastando | |
| **Mirror** | **Mesma imagem** nos dois; resolução = menor comum | |
| **Troca layout** | Quick settings ou atalho: Single → Extend → Mirror → Single | |
| **Cursor transição** | Move cursor de um monitor pro outro **sem salto** | |
| **Janela maximiza** | No Extend: maximiza **só no monitor onde está** | |
| **Wallpaper** | Cada monitor pode ter wallpaper diferente (Extend) ou mesmo (Mirror) | |

---

## 6. Emergência e Saída

| Item | O que você deve ver | ✓/✗/~ |
|------|---------------------|-------|
| **Ctrl+Shift+E** | Shell encerra **limpo**; script mostra "Limpando..."; VT restaurado; log finalizado | |
| **Ctrl+Shift+U** | Tela pisca **1x** (WebView recria); apps (foot) **continuam abertos** e responsivos | |
| **Ctrl+Alt+F1** | **Imediato** volta pro GNOME; **sem tela preta presa**; mouse/teclado normais | |
| **Ctrl+Alt+F2..F7** | Troca VT textual; consegue logar; `chvt 1` volta pro GNOME | |
| **Após sair** | `docs/evidence/M4/tty-*.log` existe, > 1 KB, sem erros críticos | |

---

## 7. Métricas (o log captura automaticamente)

| Métrica | Alvo (produção) | Onde ver no log |
|---------|-----------------|-----------------|
| **Jitter vs vblank p50** | ≤ 1 ms | `jitter_p50_ms` |
| **Jitter vs vblank p95** | ≤ 5 ms | `jitter_p95_ms` |
| **Jitter vs vblank p99** | ≤ 10 ms | `jitter_p99_ms` |
| **Frames perdidos / 60s** | 0 | `frames_lost_60s` |
| **Cursor-titlebar offset (arraste rápido)** | 0 px | `drag_offset_px` |
| **Input→present p95** | ≤ 50 ms | `latency_input_present_p95_ms` |
| **Commit→present p95** | ≤ 16.67 ms | `latency_commit_present_p95_ms` |

> **Você não precisa medir.** O script + `shellkitd` com `--features dev-screenshot` já gravam JSON no log.  
> Só confira se o arquivo de log tem essas chaves no final.

---

## 8. Observações Livres (anote aqui)

```
Data/Hora: _______________
Desktop testado: [ ] minimal  [ ] from-scratch
Monitores: [ ] 1  [ ] 2 (modelos: _______________)
GPU: _______________  Driver: _______________

O que funcionou bem:
________________________________________________________________________
________________________________________________________________________

O que falhou / sentiu estranho:
________________________________________________________________________
________________________________________________________________________

Nota geral (1-10): _____
```

---

## 9. Entrega ao Desenvolvedor

Envie:
1. Este checklist preenchido (foto ou texto)
2. O log: `docs/evidence/M4/tty-YYYYMMDD-HHMMSS.log`
3. Qualquer screenshot/captura de celular (opcional)

**O desenvolvedor NÃO declara M4 GO sem seu relato.**  
Feel é subjetivo — seu teste manual é o gate final.

---

*Checklist versão 2026-12-10 — shellkit M4*