#!/usr/bin/env bash
# tools/test-tty.sh — launcher manual M4 para nested e TTY/DRM real.
#
# Nested (sem sudo, dentro da sessão gráfica):
#   ./tools/test-tty.sh minimal nested
# TTY real (uma VT livre; o binário usa libseat/DRM/KMS):
#   sudo ./tools/test-tty.sh minimal session
#
# O launcher não compila, não instala pacotes e não inicia outro compositor.
# Em session, openvt isola o processo na VT escolhida e o trap restaura a VT
# de origem inclusive em erro, Ctrl+C ou término do shellkitd.

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"
DESKTOP_CHOICE="${1:-minimal}"
MODE_CHOICE="${2:-nested}"
DATE_STAMP="$(date +%Y%m%d-%H%M%S)"
LOG_DIR="$REPO_ROOT/docs/evidence/M4"
LOG_FILE="$LOG_DIR/tty-$DATE_STAMP.log"
METRICS_FILE="$LOG_DIR/tty-$DATE_STAMP.metrics.json"
DESKTOP_DIST=""
ORIGINAL_VT=""
FREE_VT=""
VT_LAUNCH_PID=""
CHILD_PID=""
TRACE_PID=""
TRACE_IOCTL_FILE=""
PID_FILE=""

# Descobre o target sem invocar Cargo em runtime. O caminho vem do config
# versionado; SHELLKITD_BIN continua disponível para um binário explicitamente
# entregue em outro local.
TARGET_DIR="$(sed -n 's/^[[:space:]]*target-dir[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' "$REPO_ROOT/.cargo/config.toml" 2>/dev/null | head -n 1)"
if [[ -z "$TARGET_DIR" ]]; then
    TARGET_DIR="$REPO_ROOT/.target"
fi
SHELLKITD_BIN="${SHELLKITD_BIN:-$TARGET_DIR/debug/shellkitd}"

log() {
    printf '[%s] %s\n' "$(date '+%H:%M:%S')" "$*" | tee -a "$LOG_FILE"
}

warn() {
    log "AVISO: $*"
}

die() {
    log "ERRO: $*"
    exit 1
}

restore_ownership() {
    if [[ ${EUID:-$(id -u)} -eq 0 && -n "${SUDO_UID:-}" && -n "${SUDO_GID:-}" ]]; then
        chown "$SUDO_UID:$SUDO_GID" "$LOG_FILE" "$METRICS_FILE" "$PID_FILE" 2>/dev/null || true
        if [[ -n "$TRACE_IOCTL_FILE" ]]; then
            chown "$SUDO_UID:$SUDO_GID" "$TRACE_IOCTL_FILE" 2>/dev/null || true
        fi
    fi
}

cleanup() {
    local exit_code=$?
    trap - EXIT INT TERM

    if [[ -n "$TRACE_PID" ]] && kill -0 "$TRACE_PID" 2>/dev/null; then
        kill -INT "$TRACE_PID" 2>/dev/null || true
        wait "$TRACE_PID" 2>/dev/null || true
    fi
    TRACE_PID=""

    if [[ -n "$CHILD_PID" ]] && kill -0 "$CHILD_PID" 2>/dev/null; then
        log "Encerrando shellkitd (PID $CHILD_PID)..."
        kill -TERM "$CHILD_PID" 2>/dev/null || true
        for _ in 1 2 3 4 5 6 7 8 9 10; do
            kill -0 "$CHILD_PID" 2>/dev/null || break
            sleep 0.2
        done
        if kill -0 "$CHILD_PID" 2>/dev/null; then
            warn "shellkitd não respondeu ao TERM; enviando KILL."
            kill -KILL "$CHILD_PID" 2>/dev/null || true
        fi
    fi
    if [[ -n "$VT_LAUNCH_PID" ]]; then
        wait "$VT_LAUNCH_PID" 2>/dev/null || true
    fi
    if [[ -n "$ORIGINAL_VT" ]]; then
        log "Restaurando VT$ORIGINAL_VT..."
        chvt "$ORIGINAL_VT" 2>/dev/null || warn "Não foi possível restaurar VT$ORIGINAL_VT automaticamente; use Ctrl+Alt+F$ORIGINAL_VT."
    fi
    if [[ -n "$PID_FILE" ]]; then
        rm -f "$PID_FILE"
    fi
    restore_ownership
    log "=== Fim do teste (exit code: $exit_code) ==="
    exit "$exit_code"
}

mkdir -p "$LOG_DIR"
: > "$LOG_FILE"
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

log "=== shellkit M4 — teste manual ==="
log "Data: $(date --iso-8601=seconds)"
log "Usuário: $(id -un) (uid=$(id -u))"
log "Terminal: $(tty 2>/dev/null || printf 'sem tty')"
log "Repositório: $REPO_ROOT"
log "Git: $(git -C "$REPO_ROOT" rev-parse HEAD 2>/dev/null || printf 'desconhecido')"
log "Desktop: $DESKTOP_CHOICE; modo: $MODE_CHOICE"
log "Log: $LOG_FILE"

case "$DESKTOP_CHOICE" in
    minimal) DESKTOP_DIST="$REPO_ROOT/examples/minimal/dist" ;;
    from-scratch) DESKTOP_DIST="$REPO_ROOT/examples/from-scratch/dist" ;;
    *) die "Desktop desconhecido: $DESKTOP_CHOICE. Use minimal ou from-scratch." ;;
esac

[[ -x "$SHELLKITD_BIN" ]] || die "Binário não encontrado/executável: $SHELLKITD_BIN. Peça uma nova entrega ao desenvolvedor; não compile durante o teste."
if command -v file >/dev/null 2>&1 && ! file -b "$SHELLKITD_BIN" | grep -q '^ELF '; then
    die "Binário corrompido (não é ELF): $SHELLKITD_BIN. Peça uma nova entrega; não tente contornar."
fi
[[ -f "$DESKTOP_DIST/index.html" ]] || die "Desktop não buildado: $DESKTOP_DIST/index.html. Peça uma nova entrega ao desenvolvedor."
[[ -f "$DESKTOP_DIST/shell.js" ]] || die "Bundle do desktop não encontrado: $DESKTOP_DIST/shell.js. Peça uma nova entrega ao desenvolvedor."
log "Binário: $SHELLKITD_BIN"
log "SHA256 do binário: $(sha256sum "$SHELLKITD_BIN" | cut -d' ' -f1)"
log "RUST_LOG: ${RUST_LOG:-desdefinido}"
log "SHELLKIT_TRACE_IOCTL: ${SHELLKIT_TRACE_IOCTL:-desdefinido}"
log "Desktop dist: $DESKTOP_DIST"
log "SHA256 do desktop shell.js: $(sha256sum "$DESKTOP_DIST/shell.js" | cut -d' ' -f1)"

extract_metrics() {
    sed -n 's/^.*metrics_json=//p' "$LOG_FILE" | tail -n 1 > "$METRICS_FILE"
    if [[ ! -s "$METRICS_FILE" ]]; then
        warn "Nenhum metrics_json foi emitido; o teste não produziu métricas válidas."
        rm -f "$METRICS_FILE"
        return 1
    fi
    if command -v python3 >/dev/null 2>&1; then
        if ! python3 -m json.tool "$METRICS_FILE" > "$METRICS_FILE.tmp" 2>>"$LOG_FILE"; then
            warn "metrics_json inválido; preservando conteúdo bruto em $METRICS_FILE."
            rm -f "$METRICS_FILE.tmp"
            return 1
        fi
        mv "$METRICS_FILE.tmp" "$METRICS_FILE"
    fi
    log "Métricas JSON: $METRICS_FILE"
}

graphical_session_available() {
    if [[ -n "${WAYLAND_DISPLAY:-}" && -n "${XDG_RUNTIME_DIR:-}" && -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY" ]]; then
        return 0
    fi
    [[ -n "${DISPLAY:-}" ]]
}

run_nested() {
    log "=== NESTED: janela na sessão gráfica atual; não é DRM/KMS ==="
    if ! graphical_session_available; then
        die "Nenhum display gráfico válido detectado. Rode nested num terminal do GNOME/KDE, ou use session numa TTY com sudo."
    fi
    export SHELLKIT_SOCKET="${SHELLKIT_SOCKET:-shellkit-nested-0}"
    log "Atalhos: Ctrl+Shift+Q encerra; Ctrl+Shift+E reinicia a UI; Ctrl+Shift+U alterna a emergência."
    cd "$REPO_ROOT" || return 1
    "$SHELLKITD_BIN" nested --desktop "$DESKTOP_DIST" 2>&1 | tee -a "$LOG_FILE"
    local exit_code=${PIPESTATUS[0]}
    extract_metrics || true
    return "$exit_code"
}

run_session() {
    log "=== SESSION: TTY real + libseat/libinput + DRM/KMS ==="
    [[ $EUID -eq 0 ]] || die "session precisa de sudo apenas para openvt/chvt. Rode: sudo ./tools/test-tty.sh $DESKTOP_CHOICE session"
    for command_name in openvt chvt fgconsole; do
        command -v "$command_name" >/dev/null 2>&1 || die "Comando necessário ausente: $command_name. Não tente contornar; informe ao desenvolvedor."
    done

    log "=== GPU e driver ==="
    ls -l /dev/dri 2>&1 | tee -a "$LOG_FILE"
    if command -v lspci >/dev/null 2>&1; then
        lspci -nn | grep -E 'VGA|3D|Display' | tee -a "$LOG_FILE" || true
    fi
    local found_card=0
    local card driver
    for card in /sys/class/drm/card[0-9]; do
        [[ -e "$card" ]] || continue
        found_card=1
        driver="$(basename "$(readlink -f "$card/device/driver" 2>/dev/null)" 2>/dev/null || printf 'desconhecido')"
        log "GPU $(basename "$card"): driver=$driver"
    done
    [[ $found_card -eq 1 ]] || die "Nenhuma GPU DRM/KMS encontrada em /sys/class/drm."

    if [[ -f /sys/module/nvidia_drm/parameters/modeset ]]; then
        local modeset
        modeset="$(cat /sys/module/nvidia_drm/parameters/modeset 2>/dev/null || printf 'N')"
        log "nvidia-drm.modeset=$modeset"
        if [[ "$modeset" != "Y" && "$modeset" != "1" ]]; then
            die "NVIDIA sem nvidia-drm.modeset=1. O launcher NÃO usará fallback falso nem software; habilite KMS e reinicie antes de repetir."
        fi
    fi

    ORIGINAL_VT="$(fgconsole 2>/dev/null)" || die "Não foi possível identificar a VT atual. Rode no console local, não por SSH."
    FREE_VT="$(fgconsole -n 2>/dev/null)" || die "Não foi possível encontrar uma VT livre."
    [[ "$ORIGINAL_VT" =~ ^[0-9]+$ && "$FREE_VT" =~ ^[0-9]+$ ]] || die "Detecção de VT inválida: origem=$ORIGINAL_VT livre=$FREE_VT."
    [[ "$FREE_VT" -ne "$ORIGINAL_VT" ]] || die "Nenhuma VT livre distinta da atual foi encontrada."
    log "VT de origem: $ORIGINAL_VT; VT livre escolhida: $FREE_VT"
    log "Retorno manual: Ctrl+Alt+F$ORIGINAL_VT. Saída normal: Ctrl+Shift+Q."
    log "Emergência: Ctrl+Shift+E reinicia a UI; Ctrl+Shift+U alterna a UI de emergência."

    # Não herda display do compositor hospedeiro. O socket dos clientes do teste
    # é privado à VT e passado por SHELLKIT_SOCKET.
    unset WAYLAND_DISPLAY DISPLAY
    export XDG_SESSION_TYPE=wayland
    export SHELLKIT_SOCKET="shellkit-$FREE_VT"
    if [[ -z "${XDG_RUNTIME_DIR:-}" && -n "${SUDO_UID:-}" && -d "/run/user/$SUDO_UID" ]]; then
        export XDG_RUNTIME_DIR="/run/user/$SUDO_UID"
    fi

    PID_FILE="/tmp/opencode/shellkitd-tty-$DATE_STAMP-$$.pid"
    mkdir -p "$(dirname "$PID_FILE")"
    if [[ "${SHELLKIT_TRACE_IOCTL:-0}" == "1" ]]; then
        command -v strace >/dev/null 2>&1 || die "SHELLKIT_TRACE_IOCTL=1 exige strace instalado."
        TRACE_IOCTL_FILE="$LOG_DIR/tty-$DATE_STAMP.ioctl.strace"
        log "Diagnóstico de ioctl da thread principal: $TRACE_IOCTL_FILE"
    fi
    local -a environment=(
        "XDG_SESSION_TYPE=$XDG_SESSION_TYPE"
        "SHELLKIT_SOCKET=$SHELLKIT_SOCKET"
    )
    [[ -z "${HOME:-}" ]] || environment+=("HOME=$HOME")
    for name in XCURSOR_THEME XCURSOR_SIZE XCURSOR_PATH XDG_DATA_HOME XDG_DATA_DIRS; do
        [[ ! -v $name ]] || environment+=("$name=${!name}")
    done
    [[ -z "${XDG_RUNTIME_DIR:-}" ]] || environment+=("XDG_RUNTIME_DIR=$XDG_RUNTIME_DIR")
    [[ -z "${SHELLKIT_SECONDS:-}" ]] || environment+=("SHELLKIT_SECONDS=$SHELLKIT_SECONDS")
    [[ -z "${SHELLKIT_DEBUG_DRM:-}" ]] || environment+=("SHELLKIT_DEBUG_DRM=$SHELLKIT_DEBUG_DRM")
    [[ -z "${SHELLKIT_DRM_TRANSFORM:-}" ]] || environment+=("SHELLKIT_DRM_TRANSFORM=$SHELLKIT_DRM_TRANSFORM")
    [[ -z "${RUST_LOG:-}" ]] || environment+=("RUST_LOG=$RUST_LOG")

    cd "$REPO_ROOT" || return 1
    log "Iniciando na VT$FREE_VT; toda a saída continuará em $LOG_FILE"
    openvt -c "$FREE_VT" -s -w -- env -u WAYLAND_DISPLAY -u DISPLAY "${environment[@]}" \
        bash -c 'echo "$$" > "$4"; exec > >(tee -a "$3") 2>&1; exec "$1" session --desktop "$2"' \
        shellkit-tty "$SHELLKITD_BIN" "$DESKTOP_DIST" "$LOG_FILE" "$PID_FILE" &
    VT_LAUNCH_PID=$!

    for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do
        [[ ! -s "$PID_FILE" ]] || break
        kill -0 "$VT_LAUNCH_PID" 2>/dev/null || break
        sleep 0.1
    done
    if [[ -s "$PID_FILE" ]]; then
        CHILD_PID="$(cat "$PID_FILE")"
        log "shellkitd PID=$CHILD_PID na VT$FREE_VT"
        if [[ -n "$TRACE_IOCTL_FILE" ]]; then
            strace -tt -yy -v -s 256 -e trace=ioctl -o "$TRACE_IOCTL_FILE" -p "$CHILD_PID" >>"$LOG_FILE" 2>&1 &
            TRACE_PID=$!
            log "strace PID=$TRACE_PID acoplado somente à thread principal do shellkitd"
        fi
    else
        warn "PID do shellkitd não foi publicado; openvt ainda será aguardado e a VT será restaurada."
    fi

    wait "$VT_LAUNCH_PID"
    local exit_code=$?
    VT_LAUNCH_PID=""
    CHILD_PID=""
    if [[ -n "$TRACE_PID" ]]; then
        wait "$TRACE_PID"
        local trace_exit_code=$?
        TRACE_PID=""
        if [[ $trace_exit_code -ne 0 ]]; then
            warn "strace finalizou com código $trace_exit_code; o trace pode estar incompleto."
        fi
    fi
    log "shellkitd/openvt finalizado com código $exit_code"
    extract_metrics || true
    return "$exit_code"
}

case "$MODE_CHOICE" in
    nested) run_nested ;;
    session) run_session ;;
    *) die "Modo desconhecido: $MODE_CHOICE. Use nested ou session." ;;
esac
