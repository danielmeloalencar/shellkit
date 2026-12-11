#!/usr/bin/env bash
# tools/doctor.sh — verificação de ambiente do shellkit (S0).
# Itens obrigatórios (FAIL ⇒ exit 1): rustc/cargo do sistema, toolchain 1.99.1
# (pin do Servo), python3, SHAs pinados batendo com docs/PINS.md, codegraph
# disponível e índices presentes. Demais itens são WARN (não falham).
# Validação: bash tools/doctor.sh  (ver docs/TOOLS.md)
set -u
cd "$(dirname "$0")/.." || exit 2

fail=0
warn=0
ok()   { printf '  [OK]   %s\n' "$1"; }
bad()  { printf '  [FAIL] %s\n' "$1"; fail=$((fail+1)); }
warnf(){ printf '  [WARN] %s\n' "$1"; warn=$((warn+1)); }

echo "== Toolchains =="
if command -v rustc >/dev/null 2>&1; then ok "rustc: $(rustc --version)"; else bad "rustc ausente"; fi
if command -v cargo >/dev/null 2>&1; then ok "cargo: $(cargo --version)"; else bad "cargo ausente"; fi
if rustup run 1.99.1 rustc --version >/dev/null 2>&1; then
  ok "toolchain 1.99.1 (pin do Servo): $(rustup run 1.99.1 rustc --version)"
else
  bad "toolchain 1.99.1 indisponível (rustup toolchain install 1.99.1 --profile minimal --component clippy,rustfmt,rust-src,llvm-tools,rustc-dev)"
fi
if command -v python3 >/dev/null 2>&1; then ok "python3: $(python3 --version)"; else bad "python3 ausente"; fi

echo "== SHAs pinados (docs/PINS.md) =="
for proj in servo smithay; do
  expected=$(grep -oE "\`[0-9a-f]{40}\`" docs/PINS.md | sed -n "$([ "$proj" = servo ] && echo 1p || echo 2p)" | tr -d '`')
  actual=$(git -C "referecias/$proj" rev-parse HEAD 2>/dev/null)
  if [ -z "$expected" ]; then warnf "SHA esperado de $proj não encontrado em docs/PINS.md"
  elif [ "$expected" = "$actual" ]; then ok "$proj: $actual"
  else bad "$proj: esperado $expected, atual $actual"; fi
done

echo "== codegraph =="
if command -v codegraph >/dev/null 2>&1; then
  ok "codegraph: $(codegraph --version 2>/dev/null)"
  [ -d .codegraph ] && ok "índice .codegraph presente na raiz" || warnf "índice .codegraph ausente na raiz"
  for proj in servo smithay; do
    [ -d "referecias/$proj/.codegraph" ] && ok "índice .codegraph em referecias/$proj" || warnf "índice .codegraph ausente em referecias/$proj"
  done
else
  bad "codegraph ausente do PATH (R9 exige consulta às referências)"
fi

echo "== Pacotes apt do bootstrap do Servo (docs/evidence/S0/servo-apt-packages.txt) =="
missing=""
if [ -f docs/evidence/S0/servo-apt-packages.txt ]; then
  while IFS= read -r pkg; do
    [ -z "$pkg" ] && continue
    dpkg -s "$pkg" >/dev/null 2>&1 || missing="$missing $pkg"
  done < docs/evidence/S0/servo-apt-packages.txt
  if [ -n "$missing" ]; then
    warnf "ausentes (build usa --media-stack dummy; instalar se necessário):$missing"
  else
    ok "todos os pacotes do bootstrap instalados"
  fi
else
  warnf "lista de pacotes não encontrada"
fi

echo "== pkg-config (dependências de build) =="
for p in gl egl fontconfig freetype2 x11 xkbcommon dbus-1; do
  pkg-config --exists "$p" 2>/dev/null && ok "$p" || warnf "$p ausente"
done
pkg-config --exists gstreamer-1.0 2>/dev/null && ok "gstreamer-1.0" || warnf "gstreamer-1.0 ausente (build sem media)"
pkg-config --exists libudev 2>/dev/null && ok "libudev" || warnf "libudev ausente"

echo "== Configuração Cargo (target único forçado) =="
if [ -f ".cargo/config.toml" ]; then
  target_dir=$(grep 'target-dir' .cargo/config.toml | cut -d'"' -f2)
  ok "target-dir forçado: $target_dir"
  # Verifica se o perfil dev tem debug reduzido
  if grep -q 'debug = "line-tables-only"' .cargo/config.toml; then
    ok "debug = line-tables-only em .cargo/config.toml"
  else
    warnf "debug = line-tables-only NÃO encontrado em .cargo/config.toml (tamanho maior)"
  fi
else
  bad ".cargo/config.toml ausente — target-dir não forçado, target/ pode reaparecer"
fi

echo "== Disco (target atual: ~/.cache/shellkit/shellkit-target/) =="
free_kb=$(df -Pk "$HOME/.cache" 2>/dev/null | awk 'NR==2{print $4}')
if [ -n "${free_kb:-}" ] && [ "$free_kb" -lt 20971520 ]; then
  warnf "menos de 20 GB livres em ~/.cache ($((free_kb/1024/1024)) GB)"
else
  ok "espaço em disco suficiente"
fi

# Verifica se targets antigos ainda existem (limpeza recomendada)
if [ -d "$HOME/.cache/shellkit/servo-target" ] || [ -d "$HOME/.cache/shellkit/smithay-target" ] || [ -d "$HOME/.cache/shellkit/smithay-target-1991" ] || [ -d "$HOME/.cache/shellkit/build" ] || [ -d ".target" ] || [ -d "target" ]; then
  warnf "targets antigos detectados — execute 'tools/clean-old-targets.sh' para limpar"
fi

echo
if [ "$fail" -eq 0 ]; then
  echo "doctor: VERDE ($warn aviso(s))"
  exit 0
else
  echo "doctor: VERMELHO ($fail falha(s), $warn aviso(s))"
  exit 1
fi