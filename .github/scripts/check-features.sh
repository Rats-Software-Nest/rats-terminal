#!/usr/bin/env bash
# Valida cada combinação de features e a independência entre host e emulator.
# Compilar cada módulo sozinho impede que um use o outro.
set -euo pipefail

combinations=("" "host")
if [[ "$(uname -s)" == Linux ]]; then
  combinations+=("emulator" "host,emulator")
fi

for features in "${combinations[@]}"; do
  echo "== features: ${features:-nenhuma}"
  args=(--locked --no-default-features --features "$features")
  cargo clippy "${args[@]}" --all-targets --jobs 5 -- -D warnings
  cargo test "${args[@]}" --jobs 5
  RUSTDOCFLAGS="-D warnings" cargo doc "${args[@]}" --no-deps --jobs 5
done

for features in "" "emulator"; do
  tree=$(cargo tree --locked --target all --edges normal,build --prefix none --format '{p}' \
    --no-default-features --features "$features")
  if grep -E '^(ratatui|crossterm|rats-runtime|rats-wgpu|rats-config|rats-logging|alacritty_terminal|termwiz|wezterm-term|vte|vt100|portable-pty)' <<<"$tree"; then
    echo "features '${features:-nenhuma}' trazem dependências proibidas" >&2
    exit 1
  fi
done
