#!/usr/bin/env bash
# Prova integrada M5: servidor próprio + UI React + cliente D-Bus externo.
# O barramento é temporário e isolado; o GNOME da sessão hospedeira não é
# disputado, reiniciado ou usado como backend das notificações.
set -uo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
out="$root/docs/evidence/M5"

if [[ "${SHELLKIT_NOTIFICATION_BUS:-0}" != "1" ]]; then
    mkdir -p "$out"
    exec env SHELLKIT_NOTIFICATION_BUS=1 \
        dbus-run-session -- bash "$0" "$@"
fi

npm --prefix "$root/examples/minimal" run build || exit $?
target="$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')" || exit $?
client="$target/debug/examples/notification_frontend_proof"
daemon="$target/debug/shellkitd"
[[ -x "$client" ]] || { printf 'cliente ausente: %s\n' "$client" >&2; exit 1; }
[[ -x "$daemon" ]] || { printf 'shellkitd ausente: %s\n' "$daemon" >&2; exit 1; }

mkdir -p "$out"
log="$out/notification-proof-nested.log"
: > "$log"
env \
    LIBGL_ALWAYS_SOFTWARE=1 \
    SHELLKIT_SOCKET="shellkit-notifications-$$" \
    SHELLKIT_PROOF=notifications \
    SHELLKIT_NOTIFICATION_CLIENT="$client" \
    SHELLKIT_NOTIFICATION_EVIDENCE="$out" \
    "$daemon" nested --desktop "$root/examples/minimal/dist" \
    2>&1 | tee "$log"
status=${PIPESTATUS[0]}
printf '%s\n' "$status" > "$out/notification-proof-exit.txt"
[[ "$status" -eq 0 ]] || exit "$status"

# O modo de prova já valida estes marcadores; o script fecha o gate com uma
# verificação independente dos logs brutos dos processos listeners.
grep -F 'ActionInvoked id=1 action=ok' "$out/notification-proof-action.log" || exit 1
grep -F 'NotificationClosed id=1 reason=2' "$out/notification-proof-closed.log" || exit 1
grep -F 'NotificationClosed id=2 reason=2' "$out/notification-proof-closed.log" || exit 1
grep -F '[notification-proof] CONCLUÍDA' "$log" || exit 1
printf 'notification-proof: VERDE (bus isolado; GNOME não alterado)\n'
