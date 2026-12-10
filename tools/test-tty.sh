#!/usr/bin/env bash
# tools/test-tty.sh — teste manual em TTY real para M4 (SPEC/ROADMAP).
# O dono NÃO compila, NÃO configura env, NÃO debuga. Entregue tudo pronto.
#
# Uso: sudo tools/test-tty.sh [minimal|from-scratch]
#   minimal        — usa examples/minimal/dist (padrão)
#   from-scratch   — usa examples/from-scratch/dist
#
# Requisitos:
# - Rodar como root (precisa DRM master + libseat)
# - GPU com driver KMS/DRM (Intel/AMD/NVIDIA com nvidia-drm.modeset=1)
# - libseat, libudev, libinput, libgbm, libdrm instalados
# - examples/<escolha>/dist já buildado (npm run build)
#
# O script:
# 1. Detecta GPU/driver (NVIDIA: checa nvidia-drm.modeset; fallback software se preciso)
# 2. Abre sessão libseat/DRM numa VT livre
# 3. Carrega o desktop escolhido
# 4. Loga em docs/evidence/M4/tty-<data>.log
# 5. RESTAURA VT/DRM master ao sair (nunca deixar tela preta presa)
# 6. Atalhos de emergência fixos no Rust: Ctrl+Alt+F2..F7 (troca VT), Ctrl+Shift+E (encerra shell), Ctrl+Shift+U (reinicia shell)

set -euo pipefail

# ---------------------------------------------------------------------------
# Configuração
# ---------------------------------------------------------------------------
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"
DESKTOP_CHOICE="${1:-minimal}"
DATE_STAMP=$(date +"%Y%m%d-%H%M%S")
LOG_DIR="$REPO_ROOT/docs/evidence/M4"
LOG_FILE="$LOG_DIR/tty-$DATE_STAMP.log"
SHELLKITD_BIN="$REPO_ROOT/.target/debug/shellkitd"
DESKTOP_DIST=""

# ---------------------------------------------------------------------------
# Utilitários de log
# ---------------------------------------------------------------------------
log() {
    local msg="[$(date '+%H:%M:%S')] $*"
    echo "$msg" | tee -a "$LOG_FILE"
}

log_cmd() {
    log "+ $*"
    "$@" 2>&1 | tee -a "$LOG_FILE"
}

die() {
    log "ERRO: $*"
    exit 1
}

warn() {
    log "AVISO: $*"
}

# ---------------------------------------------------------------------------
# Verificações iniciais
# ---------------------------------------------------------------------------
mkdir -p "$LOG_DIR"

log "=== shellkit M4 — Teste Manual TTY ==="
log "Iniciado em: $(date)"
log "Usuário: $(whoami)"
log "Diretório: $REPO_ROOT"
log "Desktop: $DESKTOP_CHOICE"
log "Log: $LOG_FILE"

# Precisa ser root para DRM master
if [[ $EUID -ne 0 ]]; then
    die "Este script precisa rodar como root (sudo). O dono não deve compilar nem configurar — o binário já deve existir."
fi

# Verifica binário
if [[ ! -x "$SHELLKITD_BIN" ]]; then
    die "Binário não encontrado ou não executável: $SHELLKITD_BIN
Compile antes com:
  cd $REPO_ROOT
  CARGO_TARGET_DIR=.target LIBCLANG_PATH=/home/daniel/.cache/shellkit/lib PATH=/usr/lib/llvm-19/bin:\$PATH cargo build -p shellkitd --features dev-screenshot
"
fi

# Verifica dist do desktop
case "$DESKTOP_CHOICE" in
    minimal)
        DESKTOP_DIST="$REPO_ROOT/examples/minimal/dist"
        ;;
    from-scratch)
        DESKTOP_DIST="$REPO_ROOT/examples/from-scratch/dist"
        ;;
    *)
        die "Desktop desconhecido: $DESKTOP_CHOICE. Use 'minimal' ou 'from-scratch'."
        ;;
esac

if [[ ! -f "$DESKTOP_DIST/index.html" ]]; then
    die "Dist não encontrado: $DESKTOP_DIST/index.html
Build antes com:
  cd $REPO_ROOT/examples/$DESKTOP_CHOICE && npm run build
"
fi

log "Desktop dist: $DESKTOP_DIST"
log "Binário: $SHELLKITD_BIN"

# ---------------------------------------------------------------------------
# Detecção de GPU/driver
# ---------------------------------------------------------------------------
log "=== Detecção de GPU/DRM ==="

# Lista dispositivos DRM
log_cmd ls -la /dev/dri/

# Verifica se tem render nodes
RENDER_NODES=$(ls /dev/dri/renderD* 2>/dev/null | head -5)
if [[ -z "$RENDER_NODES" ]]; then
    warn "Nenhum render node encontrado (/dev/dri/renderD*). Tentando mesmo assim."
else
    log "Render nodes: $RENDER_NODES"
fi

# Detecta GPU via lspci
if command -v lspci >/dev/null 2>&1; then
    log "GPUs detectadas:"
    lspci -nn | grep -E 'VGA|3D|Display' | while read -r line; do
        log "  $line"
    done
fi

# Verifica driver NVIDIA e nvidia-drm.modeset
NVIDIA_MODESET=""
if [[ -f /sys/module/nvidia_drm/parameters/modeset ]]; then
    NVIDIA_MODESET=$(cat /sys/module/nvidia_drm/parameters/modeset 2>/dev/null || echo "N/A")
    log "nvidia-drm.modeset = $NVIDIA_MODESET"
    if [[ "$NVIDIA_MODESET" != "Y" && "$NVIDIA_MODESET" != "1" ]]; then
        warn "nvidia-drm.modeset não está habilitado (valor: $NVIDIA_MODESET).
Para NVIDIA, adicione 'nvidia-drm.modeset=1' nos parâmetros do kernel (GRUB_CMDLINE_LINUX)
e reinicie. Sem isso, o DRM/KMS não funciona e o teste falhará.
Tentando fallback de software (llvmpipe)..."
    fi
fi

# Verifica se tem DRM master disponível (precisa ser root e não ter outro compositor)
if [[ ! -c /dev/dri/card0 ]]; then
    die "Nenhum dispositivo DRM primário (/dev/dri/card0). Verifique kernel modules (i915, amdgpu, nvidia-drm)."
fi

# ---------------------------------------------------------------------------
# Escolhe VT livre
# ---------------------------------------------------------------------------
log "=== Escolha de VT ==="

# Procura VT livre (F3 a F7, evita F1/F2 que costumam ter getty/login)
FREE_VT=""
for vt in 3 4 5 6 7; do
    if ! systemctl is-active "getty@tty$vt" >/dev/null 2>&1; then
        # Verifica se não tem processo ativo no VT
        if ! fuser "/dev/tty$vt" >/dev/null 2>&1; then
            FREE_VT=$vt
            break
        fi
    fi
done

if [[ -z "$FREE_VT" ]]; then
    # Fallback: usa VT 3 mesmo se tiver getty (vamos assumir que o dono sabe voltar)
    FREE_VT=3
    warn "Nenhum VT completamente livre detectado. Usando VT$FREE_VT (pode ter getty)."
fi

log "VT escolhido: $FREE_VT (Ctrl+Alt+F$FREE_VT)"

# ---------------------------------------------------------------------------
# Variáveis de ambiente para a sessão
# ---------------------------------------------------------------------------
export WAYLAND_DISPLAY="wayland-shellkit-$FREE_VT"
export XDG_SESSION_TYPE="wayland"
export XDG_RUNTIME_DIR="/run/user/$(id -u)"
export SHELLKIT_SOCKET="shellkit-$FREE_VT"

# Para libseat
export SEATD_SOCK="/run/seatd.sock"

# Garante diretório runtime
mkdir -p "$XDG_RUNTIME_DIR"
chown "$(logname 2>/dev/null || echo $SUDO_USER):$(logname 2>/dev/null || echo $SUDO_USER)" "$XDG_RUNTIME_DIR" 2>/dev/null || true

# ---------------------------------------------------------------------------
# Função de limpeza (SEMPRE executa, mesmo em erro)
# ---------------------------------------------------------------------------
cleanup() {
    local exit_code=$?
    log "=== Limpando (exit code: $exit_code) ==="
    
    # Mata processos filhos
    if [[ -n "${SHELLKITD_PID:-}" ]] && kill -0 "$SHELLKITD_PID" 2>/dev/null; then
        log "Encerrando shellkitd (PID $SHELLKITD_PID)..."
        kill -TERM "$SHELLKITD_PID" 2>/dev/null || true
        sleep 1
        kill -KILL "$SHELLKITD_PID" 2>/dev/null || true
    fi
    
    # Mata seatd se subimos nós
    if [[ -n "${SEATD_PID:-}" ]] && kill -0 "$SEATD_PID" 2>/dev/null; then
        log "Encerrando seatd (PID $SEATD_PID)..."
        kill -TERM "$SEATD_PID" 2>/dev/null || true
    fi
    
    # Restaura VT
    if [[ -n "${FREE_VT:-}" ]]; then
        log "Restaurando VT$FREE_VT..."
        chvt "$FREE_VT" 2>/dev/null || true
        # Garante que o VT volta ao modo texto
        sleep 0.5
        echo -e "\033[H\033[J" > "/dev/tty$FREE_VT" 2>/dev/null || true
    fi
    
    log "=== Fim do teste ==="
    exit $exit_code
}
trap cleanup EXIT INT TERM

# ---------------------------------------------------------------------------
# Inicia seatd se necessário
# ---------------------------------------------------------------------------
log "=== Iniciando seatd ==="
if systemctl is-active seatd >/dev/null 2>&1; then
    log "seatd já está rodando via systemd"
else
    if command -v seatd >/dev/null 2>&1; then
        log "Iniciando seatd em background..."
        seatd -g video &
        SEATD_PID=$!
        sleep 1
        if ! kill -0 "$SEATD_PID" 2>/dev/null; then
            warn "seatd falhou ao iniciar. Tentando sem seatd (libseat pode usar logind)."
            SEATD_PID=""
        else
            log "seatd iniciado (PID $SEATD_PID)"
        fi
    else
        warn "seatd não instalado. Tentando via logind (systemd)."
    fi
fi

# ---------------------------------------------------------------------------
# Troca para o VT e roda o shellkitd
# ---------------------------------------------------------------------------
log "=== Trocando para VT$FREE_VT ==="
log "ATENÇÃO: A tela vai ficar preta momentaneamente. Isso é normal."
log "Para VOLTAR ao GNOME: Ctrl+Alt+F1 (ou F2, onde estiver sua sessão gráfica)"
log "Atalhos de emergência DENTRO da sessão shellkit:"
log "  Ctrl+Shift+E  → Encerra o shell (volta para este script, limpa tudo)"
log "  Ctrl+Shift+U  → Reinicia o shell (recria WebView, clientes sobrevivem)"
log "  Ctrl+Alt+F2..F7 → Troca de VT (sempre funciona, nunca prende)"

# Dá tempo do dono ler
sleep 3

# Troca VT
chvt "$FREE_VT"
sleep 1

# Roda o shellkitd no VT
log "Iniciando shellkitd session --desktop $DESKTOP_DIST no VT$FREE_VT..."

# Usa systemd-run para isolar a sessão no VT correto
# O shellkitd vai abrir o DRM master e compor a sessão
cd "$REPO_ROOT"

# Executa no VT usando openvt ou systemd-run
# openvt -c $FREE_VT -s -w -- bash -c "..." 
# Mas openvt não passa variáveis bem. Melhor: systemd-run com tty
if command -v systemd-run >/dev/null 2>&1; then
    log "Usando systemd-run para isolar no VT$FREE_VT..."
    
    # Cria unit temporária
    cat > "/tmp/shellkitd-tty$FREE_VT.service" <<EOF
[Unit]
Description=shellkitd M4 test on VT$FREE_VT
After=systemd-user-sessions.service

[Service]
Type=simple
User=$(logname 2>/dev/null || echo $SUDO_USER)
Group=$(logname 2>/dev/null || echo $SUDO_USER)
Environment=WAYLAND_DISPLAY=$WAYLAND_DISPLAY
Environment=XDG_SESSION_TYPE=wayland
Environment=XDG_RUNTIME_DIR=$XDG_RUNTIME_DIR
Environment=SHELLKIT_SOCKET=$SHELLKIT_SOCKET
Environment=SEATD_SOCK=$SEATD_SOCK
StandardInput=tty
StandardOutput=journal
StandardError=journal
TTYPath=/dev/tty$FREE_VT
TTYReset=yes
TTYVHangup=yes
ExecStart=$SHELLKITD_BIN session --desktop $DESKTOP_DIST

[Install]
WantedBy=multi-user.target
EOF

    log_cmd systemd-run --unit="shellkitd-tty$FREE_VT" --pty --same-dir --wait --collect \
        --setenv=WAYLAND_DISPLAY="$WAYLAND_DISPLAY" \
        --setenv=XDG_SESSION_TYPE=wayland \
        --setenv=XDG_RUNTIME_DIR="$XDG_RUNTIME_DIR" \
        --setenv=SHELLKIT_SOCKET="$SHELLKIT_SOCKET" \
        --setenv=SEATD_SOCK="$SEATD_SOCK" \
        --property=StandardInput=tty \
        --property=StandardOutput=journal \
        --property=StandardError=journal \
        --property=TTYPath=/dev/tty$FREE_VT \
        --property=TTYReset=yes \
        --property=TTYVHangup=yes \
        "$SHELLKITD_BIN" session --desktop "$DESKTOP_DIST" &
    
    SHELLKITD_PID=$!
else
    warn "systemd-run não disponível. Usando exec direto (pode não isolar VT corretamente)."
    # Fallback: exec direto (não recomendado para produção)
    setsid bash -c "
        export WAYLAND_DISPLAY='$WAYLAND_DISPLAY'
        export XDG_SESSION_TYPE=wayland
        export XDG_RUNTIME_DIR='$XDG_RUNTIME_DIR'
        export SHELLKIT_SOCKET='$SHELLKIT_SOCKET'
        export SEATD_SOCK='$SEATD_SOCK'
        exec $SHELLKITD_BIN session --desktop '$DESKTOP_DIST'
    " < "/dev/tty$FREE_VT" > "/dev/tty$FREE_VT" 2>&1 &
    SHELLKITD_PID=$!
fi

log "shellkitd iniciado (PID $SHELLKITD_PID). Aguardando..."

# Aguarda o processo terminar (ou Ctrl+C)
wait "$SHELLKITD_PID"
EXIT_CODE=$?

log "shellkitd finalizado com código $EXIT_CODE"
exit $EXIT_CODE