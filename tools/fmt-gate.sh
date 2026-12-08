#!/usr/bin/env bash
# Gate de formatação ESCOPADO (S4b/G3, 2026-12-06):
#  (a) crates próprios do workspace shellkit: `cargo fmt --check -p` explícito;
#  (b) arquivos PATCHED do clone de trabalho third_party/servo: `rustfmt --check`
#      por arquivo, aceitando apenas diffs dentro da própria lista de patched.
#     上游 não é reformatado: rustfmt segue declarações `mod` e reporta diffs de
#      irmãos preexistentes (display_list.rs, rendering_context.rs etc.); esses
#      saem como INFO e não reprovam o gate. Documentado em docs/TOOLS.md.
set -u
cd "$(dirname "$0")/.."

PIN=b58f3fe6cd17713d80fa1d04bc96c9d4e8072039
fail=0

echo "== (a) cargo fmt --check (somente crates próprios) =="
# `cargo fmt --all` segue dependências de caminho do Servo e tenta reformatar
# terceiros; isso recriaria as 433 alterações de drift já provadas em
# docs/evidence/S4b-g3/integrity-third-party-run11.txt. Escopo explícito.
if cargo fmt --check -p shellkit-protocol -p shellkit-web; then
  echo "  [OK] crates próprios formatados"
else
  echo "  [FAIL] crates próprios fora do padrão rustfmt"
  fail=1
fi

echo "== (b) rustfmt --check nos arquivos patched de third_party/servo =="
if [ ! -d third_party/servo ]; then
  echo "  [AVISO] third_party/servo ausente; pulando (clone recriável ver docs/PINS.md)"
else
  mapfile -t patched < <(git -C third_party/servo diff --name-only "$PIN" HEAD -- '*.rs')
  if [ "${#patched[@]}" -eq 0 ]; then
    echo "  [AVISO] sem arquivos patched; nada a conferir"
  fi
  for f in "${patched[@]}"; do
    out=$(rustfmt --check --edition 2024 "third_party/servo/$f" 2>&1)
    # só reprova se o diff alvo for um arquivo da própria lista patched
    bad=$(printf '%s\n' "$out" | grep '^Diff in ' | sed 's/^Diff in //; s/:[0-9]*:$//' \
          | grep -Fxf <(printf '%s\n' "${patched[@]}" | sed 's|^|third_party/servo/|') || true)
    own=$(printf '%s\n' "$out" | grep '^Diff in ' | sed 's/^Diff in //; s/:[0-9]*:$//' \
          | grep -c "^third_party/servo/$f$" || true)
    if [ "$own" -gt 0 ]; then
      echo "  [FAIL] $f"
      printf '%s\n' "$out" | grep -A6 "^Diff in third_party/servo/$f:" | head -20
      fail=1
    else
      info=$(printf '%s\n' "$out" | grep '^Diff in ' | wc -l)
      echo "  [OK]   $f (diffs de irmãos upstream ignorados: $info)"
    fi
  done
fi

if [ "$fail" -eq 0 ]; then
  echo "fmt-gate: VERDE"
else
  echo "fmt-gate: FAIL"
fi
exit "$fail"