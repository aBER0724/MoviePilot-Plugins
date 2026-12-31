#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

# 需要 nsh 0.6.1、nightly 和 wasm32-unknown-unknown 目标。
# 平台 CLI 内嵌 JS，随源码增量编译，避免误用 PATH 上缺少微信登录桥接的旧版本。
NSH_BIN="${NSH_BIN:-$HOME/.local/bin/nsh061}"
OUT="dist"
if [[ $# -gt 0 && "$1" != -* ]]; then
  OUT="$1"
  shift
fi

export NSH="$NSH_BIN" NSH_MINIPROGRAM_SOURCE="$PWD/platform"
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-nightly}"
cargo run --quiet --release --locked --manifest-path platform/Cargo.toml \
  --bin nsh-platform-miniprogram -- package --out "$OUT" "$@"
cmp platform/runtime/nsh/nsh-mp.js "$OUT/nsh/nsh-mp.js"
if command -v wasm-validate >/dev/null 2>&1; then
  MVP_WASM=".nsh/miniprogram/runner/target/wasm32-unknown-unknown/release/nsh_miniprogram_runner.mvp.wasm"
  if [[ -f "$MVP_WASM" ]]; then
    wasm-validate       --disable-reference-types       --disable-bulk-memory       --disable-saturating-float-to-int       --disable-sign-extension       --disable-multi-value       --disable-simd       --disable-relaxed-simd       --disable-tail-call       --disable-exceptions       --disable-extended-const       --disable-memory64       --disable-multi-memory       "$MVP_WASM"
  fi
fi
