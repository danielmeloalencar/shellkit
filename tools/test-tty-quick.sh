#!/usr/bin/env bash
# Atalho para a rodada de verificação do M4 em TTY real (60 s por padrão).
#
# Uso:
#   ./tools/test-tty-quick.sh
#   ./tools/test-tty-quick.sh from-scratch
#   SHELLKIT_SECONDS=10 ./tools/test-tty-quick.sh
#
# Equivale a:
#   sudo env SHELLKIT_DEBUG_DRM=1 SHELLKIT_SECONDS=60 \
#     ./tools/test-tty.sh minimal session

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [[ ${EUID:-$(id -u)} -ne 0 ]]; then
    cursor_environment=()
    for name in XCURSOR_THEME XCURSOR_SIZE XCURSOR_PATH XDG_DATA_HOME XDG_DATA_DIRS; do
        [[ ! -v $name ]] || cursor_environment+=("$name=${!name}")
    done
    exec sudo env \
        "HOME=$HOME" \
        "PATH=$PATH" \
        "SHELLKIT_DEBUG_DRM=${SHELLKIT_DEBUG_DRM:-1}" \
        "SHELLKIT_SECONDS=${SHELLKIT_SECONDS:-60}" \
        "SHELLKIT_DRM_TRANSFORM=${SHELLKIT_DRM_TRANSFORM:-0}" \
        "${cursor_environment[@]}" \
        bash "$0" "$@"
fi

export SHELLKIT_DEBUG_DRM="${SHELLKIT_DEBUG_DRM:-1}"
export SHELLKIT_SECONDS="${SHELLKIT_SECONDS:-60}"
export SHELLKIT_DRM_TRANSFORM="${SHELLKIT_DRM_TRANSFORM:-0}"
exec bash "$SCRIPT_DIR/test-tty.sh" "${1:-minimal}" session
