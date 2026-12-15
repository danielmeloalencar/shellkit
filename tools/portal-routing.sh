#!/usr/bin/env bash
# ADR-0024 (OQ-12 aprovado pelo dono em 2026-12-15): roteamento dos portais
# do shellkit em dev, sem sequestrar a sessão GNOME.
#
#   enable  — instala shellkit.portal + portals.conf e reinicia o frontend
#   disable — remove o portals.conf e reinicia o frontend
#   status  — arquivos, pid do frontend e posse do nome do backend
#
# Semântica verificada na fonte do xdg-desktop-portal 1.20.3 (a instalada):
# portals.conf por interface VENCE o UseIn (deprecated); a config é lida no
# startup do frontend (reiniciar relê); NÃO há fallback quando o backend
# preferido falha na chamada (response 2) — por isso o roteamento é
# enable/disable explícito: DESLIGUE ao parar de testar com o shellkitd.
# Settings é exceção (o frontend tenta a lista por chave).
#
# Segurança: só o pid exato de /usr/libexec/xdg-desktop-portal recebe
# SIGTERM; os backends -gnome/-gtk são outros processos e nunca são
# tocados. O D-Bus reativa o frontend na próxima chamada.
set -euo pipefail

PORTAL_FILE="${XDG_DATA_HOME:-$HOME/.local/share}/xdg-desktop-portal/portals/shellkit.portal"
CONF_FILE="${XDG_CONFIG_HOME:-$HOME/.config}/xdg-desktop-portal/portals.conf"
FRONTEND_BIN="/usr/libexec/xdg-desktop-portal"
BACKEND_NAME="org.freedesktop.impl.portal.desktop.shellkit"

frontend_pid() {
  # Âncoras: casa só o frontend, nunca os backends -gnome/-gtk.
  pgrep -f "^${FRONTEND_BIN}\$" || true
}

restart_frontend() {
  local pid
  pid="$(frontend_pid)"
  if [ -n "$pid" ]; then
    kill -TERM "$pid"
    echo "frontend pid=$pid terminado (D-Bus reativa na próxima chamada)"
  else
    echo "frontend não está rodando (será ativado na próxima chamada)"
  fi
}

write_portal_file() {
  mkdir -p "$(dirname "$PORTAL_FILE")"
  cat > "$PORTAL_FILE" <<'EOF'
[portal]
DBusName=org.freedesktop.impl.portal.desktop.shellkit
Interfaces=org.freedesktop.impl.portal.FileChooser;org.freedesktop.impl.portal.Settings;org.freedesktop.impl.portal.Screenshot
UseIn=shellkit
EOF
  echo "instalado: $PORTAL_FILE"
}

write_conf() {
  mkdir -p "$(dirname "$CONF_FILE")"
  cat > "$CONF_FILE" <<'EOF'
[preferred]
default=gnome;gtk
org.freedesktop.impl.portal.FileChooser=shellkit;gnome;gtk
org.freedesktop.impl.portal.Settings=shellkit;gnome;gtk
org.freedesktop.impl.portal.Screenshot=shellkit;gnome;gtk
EOF
  echo "instalado: $CONF_FILE"
}

case "${1:-}" in
  enable)
    write_portal_file
    write_conf
    restart_frontend
    echo "ATENÇÃO: com o roteamento ligado e o shellkitd FORA do ar, chamadas"
    echo "de FileChooser via frontend falham (sem fallback — ADR-0024)."
    echo "Rode 'disable' ao encerrar os testes."
    ;;
  disable)
    rm -f "$CONF_FILE"
    echo "removido: $CONF_FILE (shellkit.portal fica; UseIn=shellkit não casa GNOME)"
    restart_frontend
    ;;
  status)
    echo "== arquivos =="
    if [ -f "$PORTAL_FILE" ]; then cat "$PORTAL_FILE"; else echo "$PORTAL_FILE: ausente"; fi
    if [ -f "$CONF_FILE" ]; then cat "$CONF_FILE"; else echo "$CONF_FILE: ausente (roteamento desligado)"; fi
    echo "== frontend =="
    pid="$(frontend_pid)"
    if [ -n "$pid" ]; then echo "pid=$pid ($FRONTEND_BIN)"; else echo "não rodando"; fi
    echo "== nome do backend =="
    if busctl --user list --no-pager 2>/dev/null | grep -F "$BACKEND_NAME" >/dev/null; then
      echo "$BACKEND_NAME: COM dono (shellkitd rodando?)"
    else
      echo "$BACKEND_NAME: sem dono"
    fi
    ;;
  *)
    echo "uso: $0 enable|disable|status" >&2
    exit 2
    ;;
esac