#!/usr/bin/env bash
# shellkit — variáveis de build centralizadas
# Source este arquivo:  source tools/env.sh
# Ou use:  eval "$(tools/env.sh --export)"
#
# NOTA: CARGO_TARGET_DIR agora é forçado por .cargo/config.toml para
# ~/.cache/shellkit/shellkit-target/ — não sobrescreva aqui.

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# Target único (definido em .cargo/config.toml)
# export CARGO_TARGET_DIR="${HOME}/.cache/shellkit/shellkit-target"  # já no config.toml

# libclang user-space (contorna ausência de libclang-dev sem sudo)
export LIBCLANG_PATH="${HOME}/.cache/shellkit/lib"

# LLVM/Clang 19 no PATH (necessário para bindgen do Servo/Smithay)
export PATH="/usr/lib/llvm-19/bin:${PATH}"

# Toolchain Rust do workspace (1.99.1, fixado pelo Servo)
export RUSTUP_TOOLCHAIN="1.99.1"

# Referências (somente leitura) — builds das referências vão para subdirs do target único
export SERVO_TARGET_DIR="${HOME}/.cache/shellkit/shellkit-target/referecias/servo"
export SMITHAY_TARGET_DIR="${HOME}/.cache/shellkit/shellkit-target/referecias/smithay"
export SMITHAY_BUILD_DIR="${HOME}/.cache/shellkit/shellkit-target/referecias/smithay/build"

# Flags de build padrão
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"  # evita OOM em máquinas com LLM local

# Função para exportar (uso: eval "$(tools/env.sh --export)")
if [[ "${1:-}" == "--export" ]]; then
    printf 'export LIBCLANG_PATH="%s"\n' "${LIBCLANG_PATH}"
    printf 'export PATH="%s"\n' "${PATH}"
    printf 'export RUSTUP_TOOLCHAIN="%s"\n' "${RUSTUP_TOOLCHAIN}"
    printf 'export SERVO_TARGET_DIR="%s"\n' "${SERVO_TARGET_DIR}"
    printf 'export SMITHAY_TARGET_DIR="%s"\n' "${SMITHAY_TARGET_DIR}"
    printf 'export SMITHAY_BUILD_DIR="%s"\n' "${SMITHAY_BUILD_DIR}"
    printf 'export CARGO_BUILD_JOBS="%s"\n' "${CARGO_BUILD_JOBS}"
    exit 0
fi

# Se chamado direto, apenas mostra as variáveis
cat <<EOF
CARGO_TARGET_DIR=$(grep 'target-dir' "${REPO_ROOT}/.cargo/config.toml" | cut -d'"' -f2)
LIBCLANG_PATH=${LIBCLANG_PATH}
PATH=${PATH}
RUSTUP_TOOLCHAIN=${RUSTUP_TOOLCHAIN}
SERVO_TARGET_DIR=${SERVO_TARGET_DIR}
SMITHAY_TARGET_DIR=${SMITHAY_TARGET_DIR}
SMITHAY_BUILD_DIR=${SMITHAY_BUILD_DIR}
CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS}
EOF