#!/usr/bin/env bash
# tools/evidence/no-readback.sh — gate da restrição 3 (SPEC 2): sem leitura de
# pixels no caminho de apresentação.
#
# Parte (a) — estática (implementada): procure proibi os símbolos
#   read_to_image, read_framebuffer_to_image, glReadPixels, ExportMem, take_screenshot
# no código do shellkit (crates/, packages/, tools/, examples/) e na série de
# patches (patches/), exceto em testes (*/tests/*, *.rs com #[test] no arquivo), sob
# #[cfg(feature = "dev-screenshot")] (checado no contexto de 10 linhas acima)
# ou stubs do trait RenderingContext do Servo cujo corpo retorna `None`
# (exigência do trait; nenhum readback — adicionado no S3, ver abaixo).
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
# Varre código de primeira parte e a série versionada de patches (referências
# de fora: somente leitura, não são o shellkit). node_modules é dependência de
# terceiros (falso positivo conhecido: typescript.js contém "ExportMember...").
# Linhas de comentário (//, //!, *) são prosa, não chamada: ignoradas.
mapfile -t hits < <(grep -rnE "$PATTERN" crates packages examples tools patches \
  --include='*.rs' --include='*.ts' --include='*.tsx' --include='*.js' --include='*.sh' --include='*.patch' \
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
    elif printf '%s' "$hit" | grep -qE 'fn read_to_image' && \
         sed -n "$((lineno+1)),$((lineno+2))p" "$file" 2>/dev/null | grep -qE '^\s*None\s*$|^\s*None\s*[},]'; then
      # Exceção (S3): o trait RenderingContext do Servo EXIGE o método
      # read_to_image; stubs cujo corpo retorna `None` não fazem nenhum
      # readback de pixels — são a conformidade com a restrição 3, não uma
      # violação. Qualquer outro uso continua [FAIL]. Exceção estreita e
      # auditável: só `fn read_to_image` com corpo `None` imediatas.
      echo "  [OK]   $hit (stub de trait: corpo None, sem readback)"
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