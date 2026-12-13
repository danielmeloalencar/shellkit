#!/usr/bin/env bash
# Atalho para a rodada de verificação do M4 em TTY real (60 s por padrão).
#
# Uso:
#   ./tools/test-tty-quick.sh
#   ./tools/test-tty-quick.sh from-scratch
#   SHELLKIT_SECONDS=10 ./tools/test-tty-quick.sh
#   SHELLKIT_SECONDS=10 SHELLKIT_TRACE_IOCTL=1 ./tools/test-tty-quick.sh
#   SHELLKIT_SECONDS=3 RUST_LOG=smithay::backend::drm::device::atomic=trace ./tools/test-tty-quick.sh
#   SHELLKIT_SECONDS=5 SHELLKIT_DRM_DEBUG=0x10 SHELLKIT_TRACE_IOCTL=1 ./tools/test-tty-quick.sh
#
# RUST_LOG, quando definido, também atravessa o sudo e chega ao shellkitd.
# O modo opcional SHELLKIT_TRACE_IOCTL=1 grava os ioctls da thread principal
# em docs/evidence/M4/tty-*.ioctl.strace, sem alterar o binário do compositor.
# SHELLKIT_DRM_DEBUG=0x10 ativa o trace atomic do kernel, preserva dmesg e
# restaura drm.debug=0 no trap. O launcher rebuilda os três bundles JS e
# registra os hashes antes de qualquer troca de VT.
#
# Equivale a:
#   sudo env SHELLKIT_DEBUG_DRM=1 SHELLKIT_SECONDS=60 \
#     ./tools/test-tty.sh minimal session

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [[ ${EUID:-$(id -u)} -ne 0 ]]; then
    forwarded_environment=()
    for name in XCURSOR_THEME XCURSOR_SIZE XCURSOR_PATH XDG_DATA_HOME XDG_DATA_DIRS; do
        [[ ! -v $name ]] || forwarded_environment+=("$name=${!name}")
    done
    [[ ! -v RUST_LOG ]] || forwarded_environment+=("RUST_LOG=$RUST_LOG")
    [[ ! -v SHELLKITD_BIN ]] || forwarded_environment+=("SHELLKITD_BIN=$SHELLKITD_BIN")
    exec sudo env \
        "HOME=$HOME" \
        "PATH=$PATH" \
        "SHELLKIT_DEBUG_DRM=${SHELLKIT_DEBUG_DRM:-1}" \
        "SHELLKIT_SECONDS=${SHELLKIT_SECONDS:-60}" \
        "SHELLKIT_DRM_TRANSFORM=${SHELLKIT_DRM_TRANSFORM:-0}" \
        "SHELLKIT_DRM_DEBUG=${SHELLKIT_DRM_DEBUG:-0}" \
        "SHELLKIT_TRACE_IOCTL=${SHELLKIT_TRACE_IOCTL:-0}" \
        "${forwarded_environment[@]}" \
        bash "$0" "$@"
fi

export SHELLKIT_DEBUG_DRM="${SHELLKIT_DEBUG_DRM:-1}"
export SHELLKIT_SECONDS="${SHELLKIT_SECONDS:-60}"
export SHELLKIT_DRM_TRANSFORM="${SHELLKIT_DRM_TRANSFORM:-0}"
export SHELLKIT_DRM_DEBUG="${SHELLKIT_DRM_DEBUG:-0}"
export SHELLKIT_TRACE_IOCTL="${SHELLKIT_TRACE_IOCTL:-0}"
exec bash "$SCRIPT_DIR/test-tty.sh" "${1:-minimal}" session
