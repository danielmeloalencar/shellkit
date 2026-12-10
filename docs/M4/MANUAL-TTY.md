# Manual de Teste TTY — shellkit M4 (para o dono)

> **Você NÃO compila, NÃO configura ambiente, NÃO debuga.**  
> Tudo já está pronto. Este manual explica como rodar **um único comando** e o que observar.

---

## 1. Preparação (feito uma vez)

O desenvolvedor já fez isso. Confira apenas:

- [ ] Binário existe: `target/debug/shellkitd`
- [ ] Desktop buildado: `examples/minimal/dist/index.html` (ou `from-scratch`)
- [ ] Você está no **Debian 13 (trixie)** com GPU Intel/AMD/NVIDIA
- [ ] Pacotes instalados: `libseat1`, `libudev1`, `libinput10`, `libgbm1`, `libdrm2`, `seatd`

> **NVIDIA:** Precisa de `nvidia-drm.modeset=1` no kernel.  
> Verifique: `cat /sys/module/nvidia_drm/parameters/modeset` → deve mostrar `Y` ou `1`.  
> Se não tiver, adicione na linha do kernel do GRUB e reinicie.  
> Sem isso, o teste **não funciona** (tela preta).

---

## 2. Como rodar (UM COMANDO)

```bash
sudo ./tools/test-tty.sh minimal
```

Ou para testar o "from-scratch":

```bash
sudo ./tools/test-tty.sh from-scratch
```

**O que acontece:**
1. O script detecta sua GPU/driver
2. Escolhe uma VT livre (geralmente F3)
3. Inicia `seatd` (gerenciador de assento) se necessário
4. Troca para a VT e roda o `shellkitd` com o desktop escolhido
5. **Loga tudo em** `docs/evidence/M4/tty-YYYYMMDD-HHMMSS.log`

---

## 3. O que você vai ver (passo a passo)

### Na tela (VT gráfica)
1. **Tela preta por 1–2 segundos** → normal, é a troca de VT + DRM master
2. **Fundo do desktop** (cor sólida ou wallpaper do exemplo)
3. **Painel/barra** no topo ou base (depende do exemplo)
4. **Cursor do mouse** funcionando
5. **Janela de terminal** (se o exemplo abrir `foot` automaticamente) ou área vazia para você abrir apps

### No terminal onde rodou o sudo (VT original)
- Log colorido com timestamps
- Mensagens de "VT escolhido: 3", "seatd iniciado", "shellkitd iniciado (PID XXXX)"
- Ao sair, "Limpando..." e "Restaurando VT3..."

---

## 4. Atalhos de emergência (DECORA ESTES)

| Atalho | Ação | Quando usar |
|--------|------|-------------|
| **Ctrl+Alt+F1** (ou F2) | **Volta para o GNOME/sua sessão gráfica** | SEMPRE funciona. É a saída de emergência #1. |
| **Ctrl+Alt+F3..F7** | Troca entre VTs | Se travou em uma, vai para outra. |
| **Ctrl+Shift+E** | **Encerra o shellkitd** (limpo, restaura VT) | Quer sair do teste sem reiniciar o PC. |
| **Ctrl+Shift+U** | **Reinicia o shell** (WebView recria, apps ficam) | Interface travou mas apps estão bons. |

> **NUNCA PRENDE VOCÊ:** `Ctrl+Alt+F1` **sempre** volta para o GNOME. O kernel controla VTs, não o shellkit.

---

## 5. Checklist do que observar (marque ✓ ou ✗)

Leve este papel (ou abra no celular) durante o teste.

### A. Básico (obrigatório)
- [ ] **Cursor se move suave** — sem travar na letra "F" ou qualquer outra
- [ ] **Clique abre menu/launcher** — botão responde
- [ ] **Teclado digita** — abre terminal (`foot` ou `alacritty` se tiver), digita `ls`, Enter funciona
- [ ] **Fecha janela** — botão X da titlebar fecha o app

### B. Move/Resize (o coração do M4)
- [ ] **Arraste janela pela titlebar** — move **rápido**, sem lag, cursor **não gruda** na borda
- [ ] **Resize pelo canto/aresta** — estica (stretch) em tempo real, **handoff** suave (cursor vira seta de resize)
- [ ] **Botões titlebar** — Minimizar/Maximizar/Fechar funcionam, **sem decoração duplicada** (CSD/SSD)
- [ ] **Arrasta rápido (shake)** — offset cursor vs titlebar **zero** (não abre distância)

### C. Multi-saída (se tiver 2 monitores)
- [ ] **Single** — só um monitor ativo, imagem correta
- [ ] **Extend** — área de trabalho estendida, janelas passam de um pro outro
- [ ] **Mirror** — mesma imagem nos dois, resolução compatível
- [ ] Troca de layout via quick settings ou atalho funciona

### D. Emergência
- [ ] **Ctrl+Shift+E** → shellkitd encerra, volta pro script, VT restaurado, log finalizado
- [ ] **Ctrl+Shift+U** → shell reinicia (tela pisca), apps (foot) **continuam abertos**
- [ ] **Ctrl+Alt+F1** → volta pro GNOME **instantâneo**, sem tela preta presa

### E. Log
- [ ] Arquivo em `docs/evidence/M4/tty-*.log` existe e tem conteúdo
- [ ] Não tem erros "DRM master", "permission denied", "seatd failed"

---

## 6. Como sair com segurança

**Opção 1 (normal):** `Ctrl+Shift+E` → encerra o shell, script limpa tudo, volta pro terminal do sudo.

**Opção 2 (rápida):** `Ctrl+Alt+F1` → volta pro GNOME **agora**. O script detecta e limpa em background.

**Opção 3 (travou tudo):** `Ctrl+Alt+F2` → login texto → `sudo pkill -9 shellkitd` → `chvt 1`.

> **NUNCA** force desligar o PC. Os atalhos acima **sempre** funcionam.

---

## 7. Onde fica o log

```
docs/evidence/M4/tty-20261210-143052.log
           ↑ pasta      ↑ data/hora
```

Envie esse arquivo para o desenvolvedor. Ele contém:
- Timestamps de cada frame
- Jitter vs vblank (p50/p95/p99)
- Frames perdidos em 60s
- Offset cursor-titlebar no arraste rápido
- Eventos de input, handoff, resize
- Qualquer erro de DRM/GPU

---

## 8. Problemas conhecidos (não é bug seu)

| Sintoma | Causa | O que fazer |
|---------|-------|-------------|
| Tela preta + cursor piscando | NVIDIA sem `modeset=1` | Reinicie com parâmetro no GRUB |
| "Permission denied /dev/dri/card0" | Não rodou como root | Use `sudo` |
| "seatd: failed to start" | seatd não instalado | `sudo apt install seatd` |
| Janela não redimensiona | Exemplo minimal não tem resize | Teste `from-scratch` ou relate |
| Cursor some | Bug conhecido no nested | Relate; `Ctrl+Shift+U` costuma trazer de volta |

---

## 9. Após o teste

1. Anote **data/hora** e **qual desktop** (`minimal` ou `from-scratch`)
2. Marque os ✓/✗ no checklist acima
3. Pegue o log: `docs/evidence/M4/tty-*.log`
4. Mande pro desenvolvedor com: *"Rodou, aqui está o log e o checklist"*
5. **O desenvolvedor NÃO declara M4 GO sem seu relato manual.** (Feel é subjetivo.)

---

## 10. Contato

Qualquer dúvida durante o teste: **pare e avise o desenvolvedor**.  
Não tente consertar, não rode outros comandos. O script já tem toda a lógica de limpeza.

---

**Versão do manual:** 2026-12-10  
**Compatível com:** shellkit M4 (STATE sessão 18+)  
**Próximo marco:** M5 (serviços de sistema) — só após seu GO.