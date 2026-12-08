#!/usr/bin/env bash
# tools/evidence/sdk-import-lint.sh — gates de import do SDK-DX v2 (§5) e
# SPEC 7.4: examples importam APENAS @shellkit/react (e react/react-dom);
# o example from-scratch não importa NENHUM componente pronto.
set -u
cd "$(dirname "$0")/../.." || exit 2
violations=0

echo "== (a) examples importam só @shellkit/react (+ react/react-dom) =="
for dir in examples/minimal examples/from-scratch; do
  if [ ! -d "$dir/src" ]; then
    echo "  [FAIL] $dir/src ausente"
    violations=$((violations+1))
    continue
  fi
  while IFS= read -r line; do
    # imports de pacotes: linhas `import ... from "<pacote>"` / `import "<pacote>"`
    pkg=$(printf '%s' "$line" | sed -nE 's/.*from "([^".][^"]*)".*/\1/p; s/^import "([^".][^"]*)".*/\1/p')
    [ -z "$pkg" ] && continue
    case "$pkg" in
      @shellkit/react|@shellkit/react/testing|react|react-dom|react-dom/client) ;;
      *)
        echo "  [FAIL] $line (pacote fora do catálogo público: $pkg)"
        violations=$((violations+1))
        ;;
    esac
  done < <(grep -rhE '^import .* from "|^import "' "$dir/src" --include='*.jsx' --include='*.js' --include='*.ts' --include='*.tsx' | grep -v 'from "\./' | grep -v 'from "\.\./')
done
[ "$violations" -eq 0 ] && echo "  [OK] nenhum import interno/fora do catálogo"

echo "== (b) from-scratch: zero componentes prontos =="
ready='WindowSurface|WindowFrame|WindowWithFrame|Desktop|Panel|Dock|Launcher|QuickSettings|NotificationCenter|Tray|AltTab|LockScreen|OSD'
if grep -rnE "\b($ready)\b" examples/from-scratch/src --include='*.jsx' --include='*.js'; then
  echo "  [FAIL] from-scratch usa componente pronto (gate §5)"
  violations=$((violations+1))
else
  echo "  [OK] from-scratch só com funções/hooks + componentes próprios"
fi

echo
if [ "$violations" -eq 0 ]; then
  echo "sdk-import-lint: VERDE"
  exit 0
else
  echo "sdk-import-lint: VERMELHO ($violations violação(ões))"
  exit 1
fi