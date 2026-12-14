#!/usr/bin/env bash
# Prova A/B e handoff SSD com o mesmo shellkitd e um cliente Wayland real.
set -uo pipefail

mode="${1:?uso: bash tools/evidence/move-proof.sh control|transform|handoff|resize}"
case "$mode" in
  control|transform|handoff|resize|minimal) ;;
  *) printf 'modo inválido: %s\n' "$mode" >&2; exit 2 ;;
esac

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
# Nunca medir um bundle antigo: a prova sempre rebuilda as três UIs primeiro.
for project in \
  "$root/crates/shellkitd/shell-ui" \
  "$root/examples/minimal" \
  "$root/examples/from-scratch"; do
  npm --prefix "$project" run build || exit $?
done
target="$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')" || exit $?
out="$root/docs/evidence/MOVE"
mkdir -p "$out"
kind=move
hold_commit="${SHELLKIT_HOLD_COMMIT:-}"
if [[ "$mode" == resize ]]; then
  kind=resize
  hold_commit=1
fi
socket="shellkit-move-$mode"

cmd=(env -u SHELLKIT_HOLD_COMMIT
  LIBGL_ALWAYS_SOFTWARE=1
  SHELLKIT_SOCKET="$socket"
  SHELLKIT_PROOF=move
  SHELLKIT_MOVE_MODE="$mode"
  SHELLKIT_MOVE_SAMPLES="${SHELLKIT_MOVE_SAMPLES:-40}"
  SHELLKIT_SPAWN="$target/debug/examples/move-client $kind"
  SHELLKIT_SPAWN_LOG=1
  SHELLKIT_IGNORE_HOST_POINTER=1)
if [[ -n "$hold_commit" ]]; then cmd+=(SHELLKIT_HOLD_COMMIT=1); fi

timeout 180s "${cmd[@]}" \
  "$target/debug/shellkitd" nested \
    --desktop "${SHELLKIT_DESKTOP:-$root/crates/shellkitd/shell-ui/dist}" \
    >"$out/$mode.log" 2>&1
status=$?
printf '%s\n' "$status" >"$out/$mode-exit.txt"
cat "$out/$mode.log"
exit "$status"
