#!/usr/bin/env bash
# Gera o site Sphinx com o Rustdoc anexado, a partir do checkout atual.
set -euo pipefail

output=${1:?uso: build-docs.sh DESTINO}
rm -rf target/doc
RUSTDOCFLAGS="-D warnings" cargo doc --locked --all-features --no-deps --jobs 5
sphinx-build -q -b html -W --keep-going docs "$output"
mkdir -p "$output/rustdoc"
cp -a target/doc/. "$output/rustdoc/"
rm -rf "$output/.doctrees"
