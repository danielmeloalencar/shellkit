# T3 — Roteamento de portais em dev (ADR-0024, OQ-12 aprovado)

Data: 2026-12-15 (UTC). Decisão do dono em dois passos: (1) "aprovar
roteamento em dev" (escopo do bloco); (2) aprovação explícita do ciclo
enable/disable após o revisor automático bloquear a mudança de sistema
("Aprovar ciclo + disable no fim").

## Entregue

- `tools/portal-routing.sh enable|disable|status`:
  - `shellkit.portal` em `~/.local/share/xdg-desktop-portal/portals/`
    (DBusName do backend; Interfaces=FileChooser;Settings — Screenshot
    entra no T4; UseIn=shellkit para a sessão shellkit real futura).
  - `portals.conf` em `~/.config/xdg-desktop-portal/` com
    `default=gnome;gtk` e listas `shellkit;gnome;gtk` por interface.
  - Reinício do frontend: SIGTERM no pid exato de
    `/usr/libexec/xdg-desktop-portal` (pgrep ancorado); D-Bus reativa na
    próxima chamada. Backends `-gnome`/`-gtk` nunca tocados.
- `crates/shellkitd/src/apps.rs`: `XDG_CURRENT_DESKTOP=shellkit` nos apps
  lançados (modelo domicile; teste de ambiente estendido).

## Verificação

- `bash -n` ⇒ SYNTAX-OK; `status` antes ⇒ arquivos ausentes, frontend
  pid=2671, backend sem dono.
- **Ciclo enable→disable executado com aprovação explícita** (saída bruta
  em `portal-routing-cycle-20261215.log`):
  - enable: arquivos instalados; pid 2671 terminado; reativado via
    `busctl --user introspect org.freedesktop.portal.Desktop ...` ⇒
    pid=1056078 (config nova lida no startup — semântica verificada na
    fonte 1.20.3, `portal-routing-sources-20261215.md`).
  - disable: conf removido; pid 1056078 terminado ⇒ reativado pid=1056120;
    `shellkit.portal` permanece (inócuo: UseIn=shellkit não casa GNOME).
  - Sessão GNOME restaurada ao estado original (roteamento desligado).
- `cargo test -p shellkitd` ⇒ **47/47** (asserção do env novo).
- `bash tools/fmt-gate.sh` ⇒ VERDE; `git diff --check` ⇒ limpo.
- Ledger: semântica do roteamento + env registrados; TOOLS.md com os
  comandos validados.

## Honesto

- A prova de que uma chamada real ao frontend cai no NOSSO backend
  (diálogo web) fica para T5, com o shellkitd no ar e o roteamento
  religado. O ciclo desta tarefa prova instalação/reinício/restauração,
  não o roteamento de uma chamada.
- O enable foi executado uma vez e desligado em seguida para não deixar a
  sessão sem FileChooser via portal durante o T4 (sem fallback quando o
  backend preferido não responde — verificado na fonte).
- Flatpak não instalado: a prova do critério de saída do M5 com app
  Flatpak exige decisão do dono sobre instalação (T5).