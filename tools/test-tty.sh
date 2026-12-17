#!/usr/bin/env bash
# tools/test-tty.sh — launcher manual M4 para nested e TTY/DRM real.
#
# Nested (sem sudo, dentro da sessão gráfica):
#   ./tools/test-tty.sh minimal nested
# TTY real (uma VT livre; o binário usa libseat/DRM/KMS):
#   sudo ./tools/test-tty.sh minimal session
#
# O launcher não compila Rust, não instala pacotes e não inicia outro
# compositor. Ele rebuilda os bundles JS em toda execução para impedir aceite
# com assets antigos. Em session, openvt apenas aloca/seleciona a VT inicial;
# o daemon devolve a VT por libseat e o trap usa chvt só como emergência.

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
STATUS_FILE=""
GRACEFUL_SESSION_EXIT=0
DMESG_BEFORE_FILE=""
DMESG_FILE=""
DRM_DEBUG_FILE=""
DRM_DEBUG_ACTIVE=0
PRIVATE_BUS_ADDRESS=""
PRIVATE_BUS_PID=""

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

build_js_bundles() {
    command -v npm >/dev/null 2>&1 || die "npm não encontrado; o harness exige bundles rebuildados em toda execução."
    local build_home="${HOME:-}"
    local build_as_user=0
    if [[ ${EUID:-$(id -u)} -eq 0 && -n "${SUDO_UID:-}" && -n "${SUDO_GID:-}" ]]; then
        command -v setpriv >/dev/null 2>&1 || die "setpriv não encontrado para rebuildar os bundles como o usuário atual."
        build_home="$(getent passwd "$SUDO_UID" | cut -d: -f6)"
        [[ -n "$build_home" ]] || die "Não foi possível determinar o HOME do uid $SUDO_UID."
        build_as_user=1
    fi

    local project status
    local -a projects=(
        "$REPO_ROOT/crates/shellkitd/shell-ui"
        "$REPO_ROOT/examples/minimal"
        "$REPO_ROOT/examples/from-scratch"
    )
    for project in "${projects[@]}"; do
        log "Rebuild JS: npm --prefix $project run build"
        if [[ "$build_as_user" -eq 1 ]]; then
            setpriv --reuid "$SUDO_UID" --regid "$SUDO_GID" --init-groups \
                env "HOME=$build_home" "PATH=$PATH" \
                npm --prefix "$project" run build 2>&1 | tee -a "$LOG_FILE"
            status=${PIPESTATUS[0]}
        else
            npm --prefix "$project" run build 2>&1 | tee -a "$LOG_FILE"
            status=${PIPESTATUS[0]}
        fi
        [[ "$status" -eq 0 ]] || die "Build JS falhou em $project (exit $status); teste não executado."
    done
}

restore_ownership() {
    if [[ ${EUID:-$(id -u)} -eq 0 && -n "${SUDO_UID:-}" && -n "${SUDO_GID:-}" ]]; then
        chown "$SUDO_UID:$SUDO_GID" "$LOG_FILE" "$METRICS_FILE" "$PID_FILE" 2>/dev/null || true
        if [[ -n "$TRACE_IOCTL_FILE" ]]; then
            chown "$SUDO_UID:$SUDO_GID" "$TRACE_IOCTL_FILE" 2>/dev/null || true
        fi
        local evidence_file
        for evidence_file in "$DMESG_BEFORE_FILE" "$DMESG_FILE" "$DRM_DEBUG_FILE" "$STATUS_FILE"; do
            if [[ -n "$evidence_file" ]]; then
                chown "$SUDO_UID:$SUDO_GID" "$evidence_file" 2>/dev/null || true
            fi
        done
    fi
}

capture_dmesg() {
    local destination=$1
    local temporary="$destination.tmp"
    if dmesg --nopager --color=never --time-format=raw > "$temporary"; then
        mv "$temporary" "$destination"
        return 0
    fi
    rm -f "$temporary"
    return 1
}

restore_drm_debug() {
    [[ "$DRM_DEBUG_ACTIVE" -eq 1 ]] || return 0
    if printf '0\n' > /sys/module/drm/parameters/debug; then
        DRM_DEBUG_ACTIVE=0
        printf 'restored=%s\n' "$(cat /sys/module/drm/parameters/debug 2>/dev/null || printf 'ilegivel')" >> "$DRM_DEBUG_FILE"
        log "drm.debug restaurado para 0"
        return 0
    fi
    warn "Não foi possível restaurar drm.debug=0."
    return 1
}

configure_drm_debug() {
    local requested="${SHELLKIT_DRM_DEBUG:-0}"
    [[ "$requested" == "0" || "$requested" == "0x10" ]] || \
        die "SHELLKIT_DRM_DEBUG aceita somente 0 ou 0x10 (atomic), recebeu: $requested"
    [[ -w /sys/module/drm/parameters/debug ]] || \
        die "Sem acesso de escrita a /sys/module/drm/parameters/debug; coleta não executada."

    DRM_DEBUG_FILE="$LOG_DIR/tty-$DATE_STAMP.drm-debug.txt"
    : > "$DRM_DEBUG_FILE" || die "Não foi possível criar $DRM_DEBUG_FILE"
    local before active
    before="$(cat /sys/module/drm/parameters/debug)" || die "Não foi possível ler drm.debug antes da run."
    printf 'before=%s\nrequested=%s\n' "$before" "$requested" >> "$DRM_DEBUG_FILE"
    log "drm.debug antes=$before; solicitado=$requested"

    if [[ "$requested" == "0x10" ]]; then
        command -v dmesg >/dev/null 2>&1 || die "dmesg não encontrado; coleta com drm.debug=0x10 recusada."
        DMESG_BEFORE_FILE="$LOG_DIR/tty-$DATE_STAMP.dmesg.before.log"
        DMESG_FILE="$LOG_DIR/tty-$DATE_STAMP.dmesg.log"
        capture_dmesg "$DMESG_BEFORE_FILE" || die "Não foi possível preservar o dmesg inicial; coleta não executada."
        log "dmesg inicial preservado em $DMESG_BEFORE_FILE"
    fi

    if ! printf '%s\n' "$requested" > /sys/module/drm/parameters/debug; then
        die "Não foi possível definir drm.debug=$requested."
    fi
    DRM_DEBUG_ACTIVE=1
    active="$(cat /sys/module/drm/parameters/debug)" || die "Não foi possível conferir drm.debug ativo."
    printf 'active=%s\n' "$active" >> "$DRM_DEBUG_FILE"
    [[ "$active" =~ ^(0[xX][0-9a-fA-F]+|[0-9]+)$ ]] || die "drm.debug efetivo não é numérico: $active"
    (( active == requested )) || die "drm.debug efetivo=$active, esperado=$requested; coleta recusada."
    log "drm.debug efetivo=$active (solicitado=$requested)"
}

# ADR-0025: bus de sessão privado, DONO do usuário que invocou a sessão
# (SUDO_UID/SUDO_GID), para que os apps lançados pelo shell o alcancem; o
# shellkitd root também conecta (root ignora permissões de socket). O zbus do
# shellkitd lê DBUS_SESSION_BUS_ADDRESS a cada Connection::session(), então
# basta exportar no ambiente do shellkitd — nenhum código Rust muda. Sem
# SUDO_UID (não houve elevação), não há bus privado e seguimos com o bus da
# sessão do dono. Falha na criação é degradada com aviso, nunca derruba a run.
start_private_bus() {
    if [[ -z "${SUDO_UID:-}" || -z "${SUDO_GID:-}" ]]; then
        warn "SUDO_UID/SUDO_GID ausentes; sem bus privado (ADR-0025 inativo)."
        return 0
    fi
    command -v setpriv >/dev/null 2>&1 || { warn "setpriv ausente; sem bus privado."; return 0; }
    [[ -x /usr/bin/dbus-daemon ]] || { warn "/usr/bin/dbus-daemon ausente; sem bus privado."; return 0; }
    local addr_file waited
    addr_file="$(mktemp)"
    # --nofork mantém o daemon em primeiro plano; --print-address=1 grava o
    # endereço em fd1 e --print-pid=2 em fd2. setpriv faz exec, então $! já é o
    # pid do dbus-daemon. O socket fica em caminho temporário próprio (não
    # colide com o /run/user/<uid>/bus do GNOME).
    setpriv --reuid "$SUDO_UID" --regid "$SUDO_GID" --init-groups \
        /usr/bin/dbus-daemon --session --print-address=1 --print-pid=2 --nofork --nopidfile \
        >"$addr_file" 2>/dev/null &
    PRIVATE_BUS_PID=$!
    for waited in $(seq 1 50); do
        [[ -s "$addr_file" ]] && break
        kill -0 "$PRIVATE_BUS_PID" 2>/dev/null || break
        sleep 0.1
    done
    PRIVATE_BUS_ADDRESS="$(tr -d '\n' < "$addr_file")"
    rm -f "$addr_file"
    if [[ -z "$PRIVATE_BUS_ADDRESS" ]] || ! kill -0 "$PRIVATE_BUS_PID" 2>/dev/null; then
        warn "Falha ao subir o bus privado D-Bus; seguindo com o bus da sessão."
        kill "$PRIVATE_BUS_PID" 2>/dev/null || true
        PRIVATE_BUS_PID=""
        PRIVATE_BUS_ADDRESS=""
        return 0
    fi
    log "Bus privado D-Bus (ADR-0025): $PRIVATE_BUS_ADDRESS (pid $PRIVATE_BUS_PID, uid $SUDO_UID)"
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
    if [[ -n "$PRIVATE_BUS_PID" ]] && kill -0 "$PRIVATE_BUS_PID" 2>/dev/null; then
        log "Encerrando bus privado D-Bus (pid $PRIVATE_BUS_PID)..."
        kill -TERM "$PRIVATE_BUS_PID" 2>/dev/null || true
        for _ in 1 2 3 4 5; do
            kill -0 "$PRIVATE_BUS_PID" 2>/dev/null || break
            sleep 0.2
        done
        kill -KILL "$PRIVATE_BUS_PID" 2>/dev/null || true
        # Remove o socket do bus (endereço unix:path=<caminho>,guid=...).
        if [[ "$PRIVATE_BUS_ADDRESS" == unix:path=* ]]; then
            local bus_socket="${PRIVATE_BUS_ADDRESS#unix:path=}"
            bus_socket="${bus_socket%%,*}"
            rm -f "$bus_socket" 2>/dev/null || true
        fi
    fi
    PRIVATE_BUS_PID=""
    if [[ -n "$VT_LAUNCH_PID" ]]; then
        wait "$VT_LAUNCH_PID" 2>/dev/null || true
    fi
    if [[ -n "$ORIGINAL_VT" && "$GRACEFUL_SESSION_EXIT" -eq 0 ]]; then
        log "Restauração de emergência da VT$ORIGINAL_VT (sem teardown libseat)..."
        chvt "$ORIGINAL_VT" 2>/dev/null || warn "Não foi possível restaurar VT$ORIGINAL_VT automaticamente; use Ctrl+Alt+F$ORIGINAL_VT."
    elif [[ -n "$ORIGINAL_VT" ]]; then
        log "Retorno da VT$ORIGINAL_VT delegado ao shellkitd/libseat; sem chvt duplicado."
    fi
    if [[ -n "$DMESG_FILE" ]]; then
        if capture_dmesg "$DMESG_FILE"; then
            log "dmesg da coleta preservado em $DMESG_FILE"
        else
            warn "Falha ao preservar o dmesg da coleta; a run não fecha a causa do teardown."
            [[ "$exit_code" -ne 0 ]] || exit_code=1
        fi
    fi
    if ! restore_drm_debug; then
        [[ "$exit_code" -ne 0 ]] || exit_code=1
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

[[ -x "$SHELLKITD_BIN" ]] || die "Binário não encontrado/executável: $SHELLKITD_BIN. Peça uma nova entrega ao desenvolvedor; o harness não compila Rust."
if command -v file >/dev/null 2>&1 && ! file -b "$SHELLKITD_BIN" | grep -q '^ELF '; then
    die "Binário corrompido (não é ELF): $SHELLKITD_BIN. Peça uma nova entrega; não tente contornar."
fi
build_js_bundles
[[ -f "$DESKTOP_DIST/index.html" ]] || die "Desktop não buildado: $DESKTOP_DIST/index.html."
[[ -f "$DESKTOP_DIST/shell.js" ]] || die "Bundle do desktop não encontrado após o rebuild: $DESKTOP_DIST/shell.js."
log "Binário: $SHELLKITD_BIN"
log "SHA256 do binário: $(sha256sum "$SHELLKITD_BIN" | cut -d' ' -f1)"
log "RUST_LOG: ${RUST_LOG:-desdefinido}"
log "SHELLKIT_DRM_DEBUG: ${SHELLKIT_DRM_DEBUG:-0}"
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
    configure_drm_debug

    # Não herda display do compositor hospedeiro. O socket dos clientes do teste
    # é privado à VT e passado por SHELLKIT_SOCKET.
    unset WAYLAND_DISPLAY DISPLAY
    export XDG_SESSION_TYPE=wayland
    export SHELLKIT_SOCKET="shellkit-$FREE_VT"
    if [[ -z "${XDG_RUNTIME_DIR:-}" && -n "${SUDO_UID:-}" && -d "/run/user/$SUDO_UID" ]]; then
        export XDG_RUNTIME_DIR="/run/user/$SUDO_UID"
    fi

    # ADR-0025: sobe o bus de sessão privado antes do shellkitd (degrada com
    # aviso se não houver SUDO_UID ou se a criação falhar).
    start_private_bus

    PID_FILE="$LOG_DIR/tty-$DATE_STAMP.shellkitd.pid"
    STATUS_FILE="$LOG_DIR/tty-$DATE_STAMP.shellkitd.exit"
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
    # ADR-0025: shellkitd e os apps que ele lança usam o bus privado.
    [[ -z "${PRIVATE_BUS_ADDRESS:-}" ]] || environment+=("DBUS_SESSION_BUS_ADDRESS=$PRIVATE_BUS_ADDRESS")
    [[ -z "${SHELLKIT_SECONDS:-}" ]] || environment+=("SHELLKIT_SECONDS=$SHELLKIT_SECONDS")
    [[ -z "${SHELLKIT_DEBUG_DRM:-}" ]] || environment+=("SHELLKIT_DEBUG_DRM=$SHELLKIT_DEBUG_DRM")
    [[ -z "${SHELLKIT_DRM_TRANSFORM:-}" ]] || environment+=("SHELLKIT_DRM_TRANSFORM=$SHELLKIT_DRM_TRANSFORM")
    environment+=("SHELLKIT_RETURN_VT=$ORIGINAL_VT")
    [[ -z "${RUST_LOG:-}" ]] || environment+=("RUST_LOG=$RUST_LOG")

    cd "$REPO_ROOT" || return 1
    log "Iniciando na VT$FREE_VT; openvt apenas aloca a VT, sem -w nem retorno próprio"
    openvt -c "$FREE_VT" -s -- env -u WAYLAND_DISPLAY -u DISPLAY "${environment[@]}" \
        bash -c 'exec > >(tee -a "$3") 2>&1; "$1" session --desktop "$2" & child=$!; echo "$child" > "$4"; wait "$child"; status=$?; printf "%s\n" "$status" > "$5"; exit "$status"' \
        shellkit-tty "$SHELLKITD_BIN" "$DESKTOP_DIST" "$LOG_FILE" "$PID_FILE" "$STATUS_FILE" &
    VT_LAUNCH_PID=$!

    for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do
        [[ ! -s "$PID_FILE" ]] || break
        sleep 0.1
    done
    local openvt_exit=0
    wait "$VT_LAUNCH_PID" || openvt_exit=$?
    VT_LAUNCH_PID=""
    [[ "$openvt_exit" -eq 0 ]] || warn "openvt de inicialização terminou com código $openvt_exit."

    local exit_code=1
    if [[ -s "$PID_FILE" ]]; then
        CHILD_PID="$(cat "$PID_FILE")"
        log "shellkitd PID=$CHILD_PID na VT$FREE_VT"
        if [[ -n "$TRACE_IOCTL_FILE" ]]; then
            strace -tt -yy -v -s 256 -e trace=ioctl -o "$TRACE_IOCTL_FILE" -p "$CHILD_PID" >>"$LOG_FILE" 2>&1 &
            TRACE_PID=$!
            log "strace PID=$TRACE_PID acoplado somente à thread principal do shellkitd"
        fi
        while kill -0 "$CHILD_PID" 2>/dev/null; do
            sleep 0.1
        done
        CHILD_PID=""
        for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do
            [[ ! -s "$STATUS_FILE" ]] || break
            sleep 0.1
        done
        if [[ -s "$STATUS_FILE" ]]; then
            exit_code="$(cat "$STATUS_FILE")"
            [[ "$exit_code" =~ ^[0-9]+$ ]] || die "Status do shellkitd inválido em $STATUS_FILE: $exit_code"
            GRACEFUL_SESSION_EXIT=1
        else
            warn "shellkitd terminou sem publicar status; a VT será restaurada por emergência."
        fi
    else
        warn "PID do shellkitd não foi publicado; a VT será restaurada por emergência."
    fi

    if [[ -n "$TRACE_PID" ]]; then
        wait "$TRACE_PID"
        local trace_exit_code=$?
        TRACE_PID=""
        if [[ $trace_exit_code -ne 0 ]]; then
            warn "strace finalizou com código $trace_exit_code; o trace pode estar incompleto."
        fi
    fi
    log "shellkitd finalizado com código $exit_code; openvt não executa change_vt no retorno"
    extract_metrics || true
    return "$exit_code"
}

case "$MODE_CHOICE" in
    nested) run_nested ;;
    session) run_session ;;
    *) die "Modo desconhecido: $MODE_CHOICE. Use nested ou session." ;;
esac
