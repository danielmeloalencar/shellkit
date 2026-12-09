#!/usr/bin/env bash
# Gate único da trilha JS SDK-DX v2. As dependências devem ter sido instaladas
# com `npm ci --prefix <dir>` (o workflow faz isso antes de chamar este script).
set -euo pipefail
cd "$(dirname "$0")/../.."

expect_bad_types() {
  local package_dir="$1"
  if npm --prefix "$package_dir" run typecheck:bad; then
    echo "[FAIL] gate negativo passou indevidamente: $package_dir" >&2
    return 1
  fi
  echo "[OK] gate negativo rejeitou tipos inválidos: $package_dir"
}

echo "== @shellkit/core: typecheck, testes e gate negativo =="
npm --prefix packages/core run typecheck
npm --prefix packages/core test
expect_bad_types packages/core

echo "== @shellkit/react: typecheck, paridade, testes e gate negativo =="
npm --prefix packages/react run typecheck
npm --prefix packages/react test
expect_bad_types packages/react

echo "== Examples: builds de produção =="
npm --prefix examples/minimal run build
npm --prefix examples/from-scratch run build
npm --prefix crates/shellkitd/shell-ui run build
bash tools/evidence/sdk-bundle-gate.sh

echo "== Imports públicos e renderização real dos examples =="
bash tools/evidence/sdk-import-lint.sh
node tools/evidence/sdk-render-gate.mjs

echo "== Higiene do diff =="
git diff --check

echo "sdk-ci: VERDE"
