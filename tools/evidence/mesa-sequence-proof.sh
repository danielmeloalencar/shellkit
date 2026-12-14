#!/usr/bin/env bash
# Prova seq-based pendente em Intel/AMD físico. Virtio-gpu já reprovou esta
# rota com EOPNOTSUPP; não execute este harness como substituto da validação NVIDIA.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
for project in \
  "$ROOT/crates/shellkitd/shell-ui" \
  "$ROOT/examples/minimal" \
  "$ROOT/examples/from-scratch"; do
  npm --prefix "$project" run build || exit $?
done

if [[ ${EUID:-$(id -u)} -ne 0 ]]; then
  exec sudo env \
    "HOME=$HOME" \
    "PATH=$PATH" \
    "SHELLKITD_BIN=${SHELLKITD_BIN:-}" \
    "SHELLKIT_DESKTOP=${SHELLKIT_DESKTOP:-}" \
    "SHELLKIT_SECONDS=${SHELLKIT_SECONDS:-8}" \
    "SHELLKIT_DRM_DEBUG=${SHELLKIT_DRM_DEBUG:-0}" \
    bash "$0" "$@"
fi

cd "$ROOT" || exit 1
TARGET_DIR="$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')" || exit $?
BIN="${SHELLKITD_BIN:-$TARGET_DIR/debug/shellkitd}"
DESKTOP="${SHELLKIT_DESKTOP:-$ROOT/examples/minimal/dist}"
SECONDS_TO_RUN="${SHELLKIT_SECONDS:-8}"
[[ -x "$BIN" ]] || { echo "Binário não executável: $BIN" >&2; exit 1; }
[[ -f "$DESKTOP/shell.js" ]] || { echo "Bundle ausente: $DESKTOP/shell.js" >&2; exit 1; }
STAMP="$(date +%Y%m%d-%H%M%S)"
LOG="$ROOT/docs/evidence/M4/mesa-physical-$STAMP.log"
PROOF="$ROOT/docs/evidence/M4/mesa-physical-$STAMP.proof.json"
STATUS="$ROOT/docs/evidence/M4/mesa-physical-$STAMP.shellkitd.exit"
PID=''
cleanup() {
  local status=$?
  if [[ -n "$PID" ]]; then kill -CONT "$PID" 2>/dev/null || true; fi
  if [[ -n "${SUDO_UID:-}" && -n "${SUDO_GID:-}" ]]; then
    chown "$SUDO_UID:$SUDO_GID" "$LOG" "$PROOF" "$STATUS" 2>/dev/null || true
  fi
  exit "$status"
}
trap cleanup EXIT

export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/${SUDO_UID:-0}}"
[[ -d "$XDG_RUNTIME_DIR" ]] || mkdir -p "$XDG_RUNTIME_DIR"
chmod 700 "$XDG_RUNTIME_DIR"
rm -f "$LOG" "$PROOF" "$STATUS"

env -u SHELLKIT_RETURN_VT \
  SHELLKIT_SECONDS="$SECONDS_TO_RUN" \
  SHELLKIT_DEBUG_DRM=1 \
  SHELLKIT_DRM_DEBUG="${SHELLKIT_DRM_DEBUG:-0}" \
  SHELLKIT_DRM_TRANSFORM=0 \
  SHELLKIT_SOCKET="shellkit-seq-$STAMP" \
  "$BIN" session --desktop "$DESKTOP" >"$LOG" 2>&1 &
PID=$!
echo "shellkitd PID=$PID; log=$LOG"
sleep 2
if ! kill -0 "$PID" 2>/dev/null; then
  wait "$PID"
  status=$?
  echo "shellkitd terminou antes do SIGSTOP: $status" >&2
  cat "$LOG" >&2
  exit "${status:-1}"
fi
kill -STOP "$PID" || exit 1
sleep 0.12
kill -CONT "$PID" || exit 1
wait "$PID"
status=$?
printf '%s\n' "$status" >"$STATUS"
PID=''

python3 - "$LOG" "$PROOF" "$status" <<'PY'
import json
import re
import sys

log_path, proof_path, status = sys.argv[1], sys.argv[2], int(sys.argv[3])
with open(log_path, encoding='utf-8') as stream:
    text = stream.read()
lines = [line.split('metrics_json=', 1)[1] for line in text.splitlines() if 'metrics_json=' in line]
if not lines:
    raise SystemExit('metrics_json ausente')
metrics = json.loads(lines[-1])
sequences = [int(value) for value in re.findall(r'page-flip .*?seq=(\d+)', text)]
proof = {
    'shellkitd_exit': status,
    'nonzero_sequence_events': sum(value > 0 for value in sequences),
    'max_sequence': max(sequences, default=0),
    'stop_seconds': 0.12,
    'outputs': metrics['outputs'],
}
with open(proof_path, 'w', encoding='utf-8') as stream:
    json.dump(proof, stream, indent=2)
    stream.write('\n')
print(json.dumps(proof, indent=2))
if status != 0:
    raise SystemExit(f'shellkitd exit={status}')
if not sequences or max(sequences, default=0) == 0:
    raise SystemExit('Nenhuma sequência DRM não zero: seq-based NÃO PROVADO')
for output in metrics['outputs']:
    if output.get('drm_sequence_valid') is not True:
        raise SystemExit('drm_sequence_valid não é true')
    if output.get('frames_lost_source') != 'drm_sequence':
        raise SystemExit('frames_lost_source não é drm_sequence')
if not any(output.get('frames_lost', 0) > 0 for output in metrics['outputs']):
    raise SystemExit('SIGSTOP/SIGCONT não produziu perda seq-based')
PY
