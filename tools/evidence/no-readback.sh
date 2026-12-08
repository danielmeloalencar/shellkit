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
# Parte (b) — runtime (trace de 10 s): o binário de apresentação é compilado
# sem dev-screenshot e substitui o ponteiro de glReadPixels nos loaders gleam e
# glow por um wrapper que registra chamadas. Controle negativo obrigatório
# (NO_READBACK_SELFTEST=1 no próprio binário) faz uma leitura por loader e prova
# que ambos os wrappers detectam leitura. Variáveis opcionais:
# NO_READBACK_TRACE_LOG, NO_READBACK_SELFTEST_LOG. Sem NO_READBACK_TRACE_BIN,
# parte (b) fica NÃO EXECUTADA e o gate não pode ser anunciado como fechado.
#
# Exit 1 se houver qualquer violação estática ou de runtime.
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
    if { [ "$file" = "crates/shellkit-web/examples/g3-harness.rs" ] ||
         [ "$file" = "crates/shellkit-web/examples/s6-harness.rs" ] ||
         [ "$file" = "crates/shellkit-web/src/render.rs" ]; } &&
       printf '%s' "$hit" | grep -qE '\[no-readback-trace\] glReadPixels chamado|symbol == "glReadPixels"'; then
      # Exceção estreita: estas linhas são a sonda de runtime, não uma
      # leitura (P1: a sonda vive em src/render.rs, extraída do harness).
      # cfg(not(dev-screenshot)) NÃO libera readback pelo ramo abaixo.
      echo "  [OK]   $hit (sonda de runtime; chamadas são registradas e reprovam o trace)"
    elif printf '%s' "$ctx" | grep -q '#\[cfg(feature = "dev-screenshot")\]'; then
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
trace_bin=${NO_READBACK_TRACE_BIN:-}
trace_log=${NO_READBACK_TRACE_LOG:-/tmp/opencode/no-readback-runtime-trace.log}
selftest_log=${NO_READBACK_SELFTEST_LOG:-/tmp/opencode/no-readback-runtime-selftest.log}

if [ -z "$trace_bin" ] || [ ! -x "$trace_bin" ]; then
  echo "  [AVISO] NÃO EXECUTADO: defina NO_READBACK_TRACE_BIN com o binário de apresentação."
elif ! mkdir -p "$(dirname "$trace_log")"; then
  echo "  [FAIL] não foi possível criar o diretório do trace: $trace_log"
  violations=$((violations+1))
else
  # Controle negativo: o próprio binário faz uma leitura 1x1. O wrapper é o
  # mesmo ponteiro usado por read_pixels, então a detecção prova que o gate não
  # dá verde falso.
  NO_READBACK_SELFTEST=1 "$trace_bin" trace >"$selftest_log" 2>&1
  selftest_status=$?
  selftest_hits=$(grep -c '\[no-readback-trace\]' "$selftest_log" 2>/dev/null || true)
  selftest_hits=${selftest_hits:-0}
  if [ "$selftest_status" -ne 0 ] || [ "$selftest_hits" -ne 2 ] ||
     ! grep -q 'controle-negativo' "$selftest_log"; then
    echo "  [FAIL] controle negativo não detectado (status=$selftest_status hits=$selftest_hits): $selftest_log"
    violations=$((violations+1))
  else
    echo "  [OK]   controle negativo detectado ($selftest_hits chamada(s)): $selftest_log"
  fi

  # Execução real: 10 s de apresentação contínua, sem leitura explícita.
  "$trace_bin" trace >"$trace_log" 2>&1
  trace_status=$?
  trace_hits=$(grep -c '\[no-readback-trace\]' "$trace_log" 2>/dev/null || true)
  trace_hits=${trace_hits:-0}
  if [ "$trace_status" -ne 0 ] || ! grep -q 'no-readback-runtime-FIM' "$trace_log"; then
    echo "  [FAIL] trace de runtime incompleto (status=$trace_status): $trace_log"
    violations=$((violations+1))
  elif [ "$trace_hits" -ne 0 ]; then
    echo "  [FAIL] $trace_hits leitura(s) de pixels no caminho de apresentação: $trace_log"
    violations=$((violations+1))
  else
    echo "  [OK]   trace de 10 s sem glReadPixels (status=0, hits=0): $trace_log"
    grep -E 'present@|no-readback-runtime-FIM' "$trace_log" | tail -3
  fi
fi

echo
if [ "$violations" -eq 0 ]; then
  if [ -z "$trace_bin" ] || [ ! -x "$trace_bin" ]; then
    echo "no-readback: VERDE (somente estático); runtime NÃO EXECUTADO"
  else
    echo "no-readback: VERDE (estático + runtime gleam/glow)"
  fi
  exit 0
else
  echo "no-readback: VERMELHO ($violations violação(ões))"
  exit 1
fi
