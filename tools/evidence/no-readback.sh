#!/usr/bin/env bash
# tools/evidence/no-readback.sh — gate da restrição 3 (SPEC 2): sem leitura de
# pixels no caminho de apresentação.
#
# Parte (a) — estática (implementada): procure proibi os símbolos
#   read_to_image, read_framebuffer_to_image, glReadPixels, ExportMem, take_screenshot
# no código do shellkit (crates/, packages/, tools/, examples/), exceto em
# testes (*/tests/*, *.rs com #[test] no arquivo) ou sob
# #[cfg(feature = "dev-screenshot")] (checado no contexto de 10 linhas acima).
#
# Parte (b) — runtime (trace de 10 s mostrando zero chamadas): NÃO
# IMPLEMENTADA ainda — exige o binário shellkitd (M1+). imprime aviso.
#
# Exit 1 se houver violação estática.
set -u
cd "$(dirname "$0")/../.." || exit 2

PATTERN='read_to_image|read_framebuffer_to_image|glReadPixels|ExportMem|take_screenshot'
violations=0

echo "== (a) gate estático: $PATTERN =="
# Varre apenas código de primeira parte (referências de fora: somente leitura,
# não são o shellkit). node_modules é dependência de terceiros (falso positivo
# conhecido: typescript.js contém "ExportMember..."). Linhas de comentário
# (//, //!, *) são prosa, não chamada: ignoradas.
mapfile -t hits < <(grep -rnE "$PATTERN" crates packages examples tools \
  --include='*.rs' --include='*.ts' --include='*.tsx' --include='*.js' --include='*.sh' \
  2>/dev/null | grep -vE '/tests?/|_test\.|\.test\.|/node_modules/' | grep -v '^tools/evidence/no-readback\.sh:' \
  | grep -vE ':[0-9]+:\s*(//|//!|\*)')

if [ ${#hits[@]} -eq 0 ]; then
  echo "  [OK] nenhuma ocorrência fora de testes"
else
  for hit in "${hits[@]}"; do
    file=${hit%%:*}; lineno=${hit#*:}; lineno=${lineno%%:*}
    # contexto: 10 linhas acima do match
    ctx=$(sed -n "$((lineno>10 ? lineno-10 : 1)),${lineno}p" "$file" 2>/dev/null)
    if printf '%s' "$ctx" | grep -q 'dev-screenshot'; then
      echo "  [OK]   $hit (sob cfg(dev-screenshot))"
    elif grep -q '#\[cfg(test)\]\|#\[test\]' "$file" 2>/dev/null; then
      echo "  [OK]   $hit (arquivo de teste)"
    else
      echo "  [FAIL] $hit"
      violations=$((violations+1))
    fi
  done
fi

echo "== (b) gate runtime: trace de 10 s =="
echo "  [AVISO] NÃO EXECUTADO: exige o binário shellkitd (ainda não existe; M1+)."

echo
if [ "$violations" -eq 0 ]; then
  echo "no-readback: VERDE (estático; runtime pendente até existir shellkitd)"
  exit 0
else
  echo "no-readback: VERMELHO ($violations violação(ões) estática(s))"
  exit 1
fi