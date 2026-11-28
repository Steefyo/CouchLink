#!/usr/bin/env bash
# Runs scripts/build.sh inside a Rust container, for machines without a
# native wasm-bindgen (e.g. Windows without the C++ build tools).
# The first run installs the wasm target and wasm-bindgen-cli into Docker
# volumes, so later runs are quick. Arguments pass through to build.sh.
set -euo pipefail
cd "$(dirname "$0")/.."
WB=0.2.130
# One build cache per checkout, so parallel worktrees don't block each other.
TARGET_VOL="couchlink-target-$(pwd | cksum | cut -d' ' -f1)"
MSYS_NO_PATHCONV=1 docker run --rm \
  -v couchlink-cargo:/usr/local/cargo \
  -v couchlink-rustup:/usr/local/rustup \
  -v "$TARGET_VOL":/target \
  -e CARGO_TARGET_DIR=/target \
  -v "$(pwd -W 2>/dev/null || pwd)":/src -w /src \
  rust:1-slim bash -c "
    rustup target add wasm32-unknown-unknown >/dev/null 2>&1
    wasm-bindgen --version 2>/dev/null | grep -q $WB || cargo install wasm-bindgen-cli --version $WB --locked
    bash scripts/build.sh $*"
