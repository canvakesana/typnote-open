#!/usr/bin/env bash
# Windows 桌面版（x86_64-pc-windows-gnu 或 MSVC）构建脚本。
# 用法：bash build-windows.sh [--fast]
# 说明：
#   - 使用 GNU 目标（x86_64-pc-windows-gnu）时，确保 MinGW64 的 gcc/dlltool 在 PATH 中
#     （老的 32 位 mingw32 不支持 x86_64，会报 Invalid bfd target）
#   - 使用 MSVC 目标（默认 host）时直接可用
set -e
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
cd "$(dirname "$0")"
# 快速迭代：加 --fast 跳过 LTO
if [ "$1" = "--fast" ]; then
  export CARGO_PROFILE_RELEASE_LTO=false
  export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
fi
cargo build --release
ls -lh target/release/typst-sync-helper.exe
