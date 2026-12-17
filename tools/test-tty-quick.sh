#!/usr/bin/env bash
# Sessão TTY como usuário + logind (ADR-0026).
#
# O shellkitd da sessão roda como o usuário que logou na VT (getty); o
# libseat/logind concede DRM master, o VT e o input. Não há mais sudo/openvt
# (o ADR-0025, que contornava o root com bus privado + setpriv, foi
# superseded pelo ADR-0026).
#
# Fluxo: deslogue do GNOME, Ctrl+Alt+F<n> para a VT do getty, login, e rode:
#   ./tools/test-tty-quick.sh                 # desktop minimal
#   ./tools/test-tty-quick.sh from-scratch
#   SHELLKIT_SECONDS=120 ./tools/test-tty-quick.sh   # encerra após 120 s
#
# Ctrl+Shift+Q encerra o shell; ao sair, o logind devolve a VT ao prompt de
# login do getty. RUST_LOG e SHELLKITD_BIN são repassados se já estiverem no
# ambiente.
#
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

forwarded_environment=()
for name in XCURSOR_THEME XCURSOR_SIZE XCURSOR_PATH XDG_DATA_HOME XDG_DATA_DIRS RUST_LOG SHELLKITD_BIN; do
    [[ ! -v $name ]] || forwarded_environment+=("$name=${!name}")
done

exec env "${forwarded_environment[@]}" \
    bash "$SCRIPT_DIR/test-tty.sh" "${1:-minimal}" session
