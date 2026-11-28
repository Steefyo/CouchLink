#!/usr/bin/env bash
# Builds every game crate to wasm and writes the JS bindings to pkg/<id>/.
# Needs: Rust with the wasm32-unknown-unknown target, and wasm-bindgen-cli
# at the same version as the wasm-bindgen crate (see rust/Cargo.toml).
#
#   scripts/build.sh            build all games
#   scripts/build.sh chess go   build only these
set -euo pipefail
cd "$(dirname "$0")/.."

ids=("$@")
if [ ${#ids[@]} -eq 0 ]; then
  for d in rust/games/*/; do ids+=("$(basename "$d")"); done
fi

pkgs=()
for id in "${ids[@]}"; do pkgs+=(-p "couchlink-$id"); done
cargo build --manifest-path rust/Cargo.toml --release --target wasm32-unknown-unknown "${pkgs[@]}"

target="${CARGO_TARGET_DIR:-rust/target}/wasm32-unknown-unknown/release"
for id in "${ids[@]}"; do
  lib="couchlink_${id//-/_}"
  rm -rf "pkg/$id"
  wasm-bindgen "$target/$lib.wasm" --target web --no-typescript --out-dir "pkg/$id" --out-name logic
  echo "built pkg/$id"
done
