#!/usr/bin/env bash
# Entrypoint único para a validação física final do M4 na NVIDIA.
# Uso: ./tools/test-m4-final.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
EXPECTED_SHA='29410a421ab27b33ea66a8205a4edaf19cd765048310d1383697031f46dfd2fa'

TARGET_DIR="$(sed -n 's/^[[:space:]]*target-dir[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' "$ROOT/.cargo/config.toml" 2>/dev/null | head -n 1)"
[[ -n "$TARGET_DIR" ]] || {
  printf ' Não foi possível ler target-dir de %s/.cargo/config.toml\n' "$ROOT" >&2
  exit 1
}

BIN="$TARGET_DIR/release/shellkitd"
if [[ ! -x "$BIN" ]]; then
  printf 'Binário release ausente ou não executável: %s\n' "$BIN" >&2
  printf 'Build: source tools.env.sh && cargo build --release -p shellkitd\n' >&2
  exit 1
fi
ACTUAL_SHA="$(sha256sum "$BIN" | cut -d' ' -f1)"
if [[ "$ACTUAL_SHA" != "$EXPECTED_SHA" ]]; then
  printf 'Hash inesperado do binário release.\n  esperado: %s\n  encontrado: %s\n' "$EXPECTED_SHA" "$ACTUAL_SHA" >&2
  exit 1
fi

# Nenhuma instrumentação de tracing: o gate de latência precisa do caminho normal.
unset RUST_LOG SHELLKIT_TRACE_IOCTL SHELLKIT_CAPTURE
unset SHELLKIT_PROOF SHELLKIT_MOVE_MODE SHELLKIT_DRM_TRANSFORM
export SHELLKITD_BIN="$BIN"
export SHELLKIT_DRM_DEBUG='0x10'
export SHELLKIT_SECONDS='60'

printf 'Validação final M4\n  binário: %s\n  SHA-256: %s\n  drm.debug: 0x10\n  duração: 60 s\n' \
  "$BIN" "$ACTUAL_SHA"
exec bash "$ROOT/tools/test-tty-quick.sh"
