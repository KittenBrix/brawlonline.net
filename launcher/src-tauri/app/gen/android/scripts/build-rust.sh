#!/usr/bin/env bash
# The Rust app for the APK, as gen/apple/scripts/build-rust.sh is for Xcode. Gradle runs it (app/build.gradle.kts):
#   scripts/build-rust.sh debug|release <folder for the libraries> <abi>...
# wry, tauri and tauri-build also write this project's generated files, where the variables below tell them to.
set -euo pipefail
profile=$1 out=$2; shift 2
project=$(cd "$(dirname "$0")/.." && pwd)
workspace=$(cd "$project/../../.." && pwd)
export PATH="$HOME/.cargo/bin:$PATH"
if [ -z "${ANDROID_NDK_LATEST_HOME:-}${ANDROID_NDK_HOME:-}" ]; then
  version=$(sed -n 's/.*ndkVersion = "\(.*\)".*/\1/p' "$project/app/build.gradle.kts")
  export ANDROID_NDK_HOME="${ANDROID_HOME:?}/ndk/$version"
fi
# (`tauri android build` sets these.)
package=net.brawlonline.tauri
export TAURI_ANDROID_PROJECT_PATH="$project" TAURI_ANDROID_PACKAGE_UNESCAPED=$package
export WRY_ANDROID_PACKAGE=$package WRY_ANDROID_LIBRARY=brawl_online_launcher_lib
export WRY_ANDROID_KOTLIN_FILES_OUT_DIR="$project/app/src/main/java/${package//.//}/generated"
# A page whose process Android ended is made again (PageRecovery.kt): wry's own client would let the app end with it.
export WRY_RUSTWEBVIEWCLIENT_CLASS_EXTENSION='
    override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean = PageRecovery.gone(view, detail)
'
mkdir -p "$WRY_ANDROID_KOTLIN_FILES_OUT_DIR"
flag=; [ "$profile" = release ] || flag=--debug
for abi in "$@"; do
  case "$abi" in
    arm64-v8a) arch=arm64 target=aarch64-linux-android ;;
    x86_64) arch=x86_64 target=x86_64-linux-android ;;
    *) echo "no Rust target for $abi" >&2; exit 2 ;;
  esac
  bash "$workspace/android/build-app.sh" $arch $flag
  mkdir -p "$out/$abi"
  cp "${CARGO_TARGET_DIR:-$workspace/target}/$target/$profile/lib$WRY_ANDROID_LIBRARY.so" "$out/$abi/"
  # The client for tests, which FakeEngine.kt installs: never in a release.
  if [ "$profile" = debug ]; then
    clang=$(echo "${ANDROID_NDK_LATEST_HOME:-$ANDROID_NDK_HOME}"/toolchains/llvm/prebuilt/*/bin/"$target"30-clang)
    "$clang" -std=c11 -O2 -s -shared -fPIC -fvisibility=hidden -pthread -Wall -Wextra -Werror -Wl,-z,max-page-size=16384 \
      "$workspace/engine-abi/fake_engine.c" -landroid -o "$out/$abi/libfake_engine.so"
  fi
done
