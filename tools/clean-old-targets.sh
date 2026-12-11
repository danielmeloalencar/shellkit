#!/usr/bin/env bash
# tools/clean-old-targets.sh — remove targets antigos que não são mais usados
# Target atual (forçado por .cargo/config.toml): ~/.cache/shellkit/shellkit-target/
#
# ATENÇÃO: Isto apaga builds históricos. O próximo build vai recompilar
# (incremental do target atual será usado se já existir).
#
# Uso: bash tools/clean-old-targets.sh [--dry-run]

set -euo pipefail

DRY_RUN=false
if [[ "${1:-}" == "--dry-run" ]]; then
    DRY_RUN=true
    echo "=== DRY RUN - nada será apagado ==="
fi

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# Diretórios antigos a remover (não são mais usados)
OLD_TARGETS=(
    "$HOME/.cache/shellkit/servo-target"
    "$HOME/.cache/shellkit/smithay-target"
    "$HOME/.cache/shellkit/smithay-target-1991"
    "$HOME/.cache/shellkit/build"
    "$REPO_ROOT/.target"      # target antigo na raiz do repo (substituído pelo config.toml)
    "$REPO_ROOT/target"       # target default do Cargo (nunca deve reaparecer com config.toml)
)

TOTAL_FREED=0

for dir in "${OLD_TARGETS[@]}"; do
    if [[ -d "$dir" ]]; then
        size_kb=$(du -sk "$dir" 2>/dev/null | awk '{print $1}')
        size_gb=$((size_kb / 1024 / 1024))
        echo "Encontrado: $dir (${size_gb} GB)"
        if [[ "$DRY_RUN" == "false" ]]; then
            echo "  Removendo..."
            rm -rf "$dir"
            echo "  ✓ Removido"
        fi
        TOTAL_FREED=$((TOTAL_FREED + size_kb))
    else
        echo "Já limpo: $dir"
    fi
done

# Target atual (preservado)
CURRENT_TARGET="$HOME/.cache/shellkit/shellkit-target"
if [[ -d "$CURRENT_TARGET" ]]; then
    size_kb=$(du -sk "$CURRENT_TARGET" 2>/dev/null | awk '{print $1}')
    size_gb=$((size_kb / 1024 / 1024))
    echo "Target atual (preservado): $CURRENT_TARGET (${size_gb} GB)"
fi

if [[ "$DRY_RUN" == "false" ]]; then
    echo ""
    echo "=== Limpeza concluída ==="
    echo "Espaço liberado: $((TOTAL_FREED / 1024 / 1024)) GB"
    echo ""
    echo "Target atual preservado: $CURRENT_TARGET"
    echo "Próximo build usará o cache incremental de lá."
else
    echo ""
    echo "=== DRY RUN concluído ==="
    echo "Espaço que seria liberado: $((TOTAL_FREED / 1024 / 1024)) GB"
    echo "Execute sem --dry-run para limpar de verdade."
fi