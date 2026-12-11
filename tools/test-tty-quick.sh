#!/usr/bin/env bash
# Atalho para a rodada curta de verificação do M4 em TTY real.
#
# Uso:
#   ./tools/test-tty-quick.sh
#   ./tools/test-tty-quick.sh from-scratch
#   SHELLKIT_SECONDS=60 ./tools/test-tty-quick.sh
#
# Equivale a:
#   sudo env SHELLKIT_DEBUG_DRM=1 SHELLKIT_SECONDS=10 \
#     ./tools/test-tty.sh minimal session

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [[ ${EUID:-$(id -u)} -ne 0 ]]; then
    exec sudo env \
        "SHELLKIT_DEBUG_DRM=${SHELLKIT_DEBUG_DRM:-1}" \
        "SHELLKIT_SECONDS=${SHELLKIT_SECONDS:-10}" \
        "SHELLKIT_DRM_TRANSFORM=${SHELLKIT_DRM_TRANSFORM:-270}" \
        bash "$0" "$@"
fi

export SHELLKIT_DEBUG_DRM="${SHELLKIT_DEBUG_DRM:-1}"
export SHELLKIT_SECONDS="${SHELLKIT_SECONDS:-10}"
export SHELLKIT_DRM_TRANSFORM="${SHELLKIT_DRM_TRANSFORM:-270}"
exec bash "$SCRIPT_DIR/test-tty.sh" "${1:-minimal}" session
