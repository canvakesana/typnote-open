#!/usr/bin/env bash
# Android 交叉编译脚本（NDK r27）。
# 用法：bash build-android.sh <target> [--fast]
#   target: aarch64-linux-android（arm64 真机）/ i686-linux-android（x86 模拟器）/ x86_64-linux-android
# 前置：
#   rustup target add <target>
#   export ANDROID_NDK_HOME=/path/to/android-ndk-r27
set -e
TARGET="${1:-aarch64-linux-android}"
if [ -z "${ANDROID_NDK_HOME:-}" ] || [ ! -d "$ANDROID_NDK_HOME" ]; then
  echo "请先设置 ANDROID_NDK_HOME 指向 Android NDK r27 目录" >&2
  echo "例如：export ANDROID_NDK_HOME=\$HOME/Android/Sdk/ndk/27.0.12077973" >&2
  exit 1
fi
NDK="$ANDROID_NDK_HOME"
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) HOST_TAG="windows-x86_64" ;;
  Darwin) HOST_TAG="darwin-x86_64" ;;
  *) HOST_TAG="linux-x86_64" ;;
esac
BIN="$NDK/toolchains/llvm/prebuilt/$HOST_TAG/bin"
if [ ! -d "$BIN" ]; then
  echo "找不到 NDK 工具链目录：$BIN（请确认 NDK r27 安装完整）" >&2
  exit 1
fi
CLANG="$BIN/clang"
AR="$BIN/llvm-ar"
[ -x "$CLANG.exe" ] && CLANG="$CLANG.exe"
[ -x "$AR.exe" ] && AR="$AR.exe"
API="${ANDROID_API:-24}"
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"

# NDK 的 clang 包装器（如 i686-linux-android24-clang）在 Windows 下是 .cmd 脚本，cargo 直接 spawn 有问题；
# 统一改用 clang + link-arg --target，并把 cc crate 的 CC/CFLAGS 指向同一工具链。
KEY="$(echo "$TARGET" | tr 'a-z-' 'A-Z_')"
export "CC_i686_linux_android=$CLANG"
export "CFLAGS_i686_linux_android=--target=i686-linux-android${API}"
export "AR_i686_linux_android=$AR"
export "CC_aarch64_linux_android=$CLANG"
export "CFLAGS_aarch64_linux_android=--target=aarch64-linux-android${API}"
export "AR_aarch64_linux_android=$AR"
export "CC_x86_64_linux_android=$CLANG"
export "CFLAGS_x86_64_linux_android=--target=x86_64-linux-android${API}"
export "AR_x86_64_linux_android=$AR"
export "CARGO_TARGET_${KEY}_LINKER=$CLANG"
export RUSTFLAGS="-C link-arg=--target=${TARGET%-*}-${TARGET##*-}${API}"
if [ "$2" = "--fast" ]; then
  export CARGO_PROFILE_RELEASE_LTO=false
  export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
fi
cd "$(dirname "$0")"
cargo build --release --target "$TARGET" -j 4
ls -lh "target/$TARGET/release/typst-sync-helper"
