#!/usr/bin/env bash
# Garante o artefato que o shellkitd realmente carrega: IIFE clássico e sem mock.
set -euo pipefail
cd "$(dirname "$0")/../.."

for example in minimal from-scratch; do
  dist="examples/$example/dist"
  test -f "$dist/index.html"
  test -s "$dist/shell.js"
  grep -q '<script defer src="/shell.js"></script>' "$dist/index.html"
  if grep -q 'type="module"' "$dist/index.html"; then
    echo "[FAIL] $example: módulo ES no index de produção" >&2
    exit 1
  fi
  if grep -qE 'mock-token|mock-state\.js|src/mock-main' "$dist/index.html" "$dist/shell.js"; then
    echo "[FAIL] $example: MockDesktop/fixture vazou no bundle de produção" >&2
    exit 1
  fi
  # Sem exports o Rollup simplifica o IIFE para (function(){...})(); com
  # exports, emite uma variável global. Ambos são scripts clássicos válidos.
  grep -qE '^(\(function\(\)|!\s*function|\s*(var|let|const) Shellkit)' "$dist/shell.js"
  echo "[OK] $example: index clássico + shell.js IIFE, sem mock"
done

echo "sdk-bundle-gate: VERDE"
