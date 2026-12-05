#!/usr/bin/env bash
# tools/api-check.sh — gate da restrição 5 (SPEC 2 e 3.2).
#
# Uso:
#   tools/api-check.sh --verify-ledger      confere todas as linhas de docs/API-LEDGER.md
#   tools/api-check.sh <projeto> <símbolo>  confere um símbolo específico
#   tools/api-check.sh --help
#
# Chave do ledger: arquivo + símbolo (+ assinatura normalizada quando exata).
# A coluna "linha" é informativa: --verify-ledger imprime as correções
# (símbolo: linha-antiga -> linha-nova); o agente aplica no ledger via edit.
# Exit 1 se algum símbolo sumiu do arquivo (FAIL). Assinatura multilinha não
# comparada literalmente vira WARN (limitação documentada em docs/TOOLS.md).
set -u
cd "$(dirname "$0")/.." || exit 2

LEDGER=docs/API-LEDGER.md
[ -f "$LEDGER" ] || { echo "ledger ausente: $LEDGER" >&2; exit 2; }

fails=0; warns=0; oks=0; fixes=""

resolve_file() {
  case "$1" in
    '~'/*) printf '%s' "${1/#\~/$HOME}" ;;
    /*)    printf '%s' "$1" ;;
    *)     printf '/home/daniel/shellkit/%s' "$1" ;;
  esac
}

base_symbol() {
  # Último identificador: "trait RenderingContext" -> RenderingContext;
  # "PaintAPI::add_image" -> add_image
  printf '%s' "$1" | grep -oE '[A-Za-z_][A-Za-z0-9_]*[[:space:]]*$' | tr -d ' '
}

check_row() { # sym file sig line
  local sym="$1" file="$2" sig="$3" line="$4" abs base new_line frag kind
  abs=$(resolve_file "$file")
  base=$(base_symbol "$sym")
  # prefixo conhecido (trait/struct/enum/fn/impl/mod/union/type/const/static):
  # procura a linha de definição primeiro; senão, primeira ocorrência.
  kind=$(printf '%s' "$sym" | grep -oE '^(trait|struct|enum|fn|impl|mod|union|type|const|static)\b' | head -1)
  if [ -z "$base" ]; then warns=$((warns+1)); echo "[WARN] símbolo sem identificador: $sym"; return; fi
  if [ ! -f "$abs" ]; then
    echo "[FAIL] arquivo não existe: $file (símbolo: $sym)"; fails=$((fails+1)); return
  fi
  new_line=""
  if [ -n "$kind" ]; then
    new_line=$(grep -nE "^[[:space:]]*(pub[[:space:]]+)?(unsafe[[:space:]]+)?${kind}[[:space:]]+.*\b${base}\b" "$abs" | head -1 | cut -d: -f1)
  else
    # sem prefixo de tipo: tenta linha de definição de função antes da 1a ocorrência
    new_line=$(grep -nE "^[[:space:]]*(pub[[:space:]]+)?(unsafe[[:space:]]+)?(async[[:space:]]+)?fn[[:space:]]+.*\b${base}\b" "$abs" | head -1 | cut -d: -f1)
  fi
  [ -n "$new_line" ] || new_line=$(grep -nF "$base" "$abs" | head -1 | cut -d: -f1)
  if [ -z "$new_line" ]; then
    echo "[FAIL] símbolo '$base' não encontrado em $file"; fails=$((fails+1)); return
  fi
  if printf '%s' "$sig" | grep -q '`'; then
    frag=$(printf '%s' "$sig" | grep -oE '`[^`]+`' | head -1 | tr -d '`')
    if [ -n "$frag" ] && ! tr -s ' \t' ' ' < "$abs" | grep -qF "$(printf '%s' "$frag" | tr -s ' \t' ' ')"; then
      echo "[WARN] assinatura literal não encontrada (multilinha ou mudou?): $sym em $file"; warns=$((warns+1))
    fi
  fi
  oks=$((oks+1))
  if [ "$new_line" != "$line" ]; then
    fixes="${fixes}${sym}: ${line:-?} -> ${new_line}"$'\n'
    echo "[OK]   $sym ($file:$new_line) — linha desatualizada no ledger"
  else
    echo "[OK]   $sym ($file:$new_line)"
  fi
}

verify_ledger() {
  local sym proj file sig line
  while IFS='|' read -r _ sym proj file sig line _rest; do
    sym=$(printf '%s' "$sym" | sed 's/`//g; s/^[[:space:]]*//; s/[[:space:]]*$//')
    file=$(printf '%s' "$file" | sed 's/^[[:space:]]*//; s/[[:space:]]*$//')
    sig=$(printf '%s' "$sig" | sed 's/^[[:space:]]*//; s/[[:space:]]*$//')
    line=$(printf '%s' "$line" | grep -oE '[0-9]+' | head -1)
    # pula cabeçalho e separadores
    case "$sym" in
      ""|símbolo|*---*) continue ;;
    esac
    check_row "$sym" "$file" "$sig" "$line"
  done < <(grep '^|' "$LEDGER")
}

case "${1:-}" in
  --verify-ledger)
    verify_ledger
    echo
    if [ -n "$fixes" ]; then
      echo "-- correções de linha (aplicar no ledger; coluna é informativa) --"
      printf '%s' "$fixes"
    fi
    echo "api-check: $oks ok, $warns aviso(s), $fails falha(s)"
    [ "$fails" -eq 0 ] || exit 1
    ;;
  --help)
    sed -n '2,14p' "$0"
    ;;
  *)
    if [ $# -lt 2 ]; then echo "uso: api-check.sh --verify-ledger | <projeto> <símbolo>" >&2; exit 2; fi
    proj="$1"; sym="$2"
    row=$(grep -F "\`$sym\`" "$LEDGER" | head -1)
    [ -n "$row" ] || { echo "símbolo '$sym' não achei no ledger (projeto $proj)" >&2; exit 2; }
    file=$(printf '%s' "$row" | awk -F'|' '{gsub(/^[ \t]+|[ \t]+$/,"",$4); print $4}')
    sig=$(printf '%s' "$row" | awk -F'|' '{gsub(/^[ \t]+|[ \t]+$/,"",$5); print $5}')
    line=$(printf '%s' "$row" | awk -F'|' '{gsub(/[^0-9]/,"",$6); print $6}')
    check_row "$sym" "$file" "$sig" "$line"
    [ "$fails" -eq 0 ] || exit 1
    ;;
esac