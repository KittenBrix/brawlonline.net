#!/usr/bin/env bash
# The Tauri app (../app) as libbrawl_online_launcher_lib.so, with the NDK in ANDROID_NDK_HOME or a GitHub runner's:
#   bash build-app.sh [arm64|x86_64|all] [--debug]
#   ->  ../target/<target>/<release or debug>/libbrawl_online_launcher_lib.so
# build.sh beside it is the current app's skins library, which this does not use or change.
set -euo pipefail
cd "$(dirname "$0")/.."
ndk=${ANDROID_NDK_LATEST_HOME:-${ANDROID_NDK_HOME:?}}
bin=$(echo "$ndk"/toolchains/llvm/prebuilt/*/bin)
targets=aarch64-linux-android profile=release flag=--release
for arg in "$@"; do
  case "$arg" in
    arm64) targets=aarch64-linux-android ;;
    x86_64) targets=x86_64-linux-android ;;
    all) targets="aarch64-linux-android x86_64-linux-android" ;;
    --debug) profile=debug flag= ;;
    *) echo "unknown argument: $arg" >&2; exit 2 ;;
  esac
done
# As the iOS build (app/gen/apple/scripts/build-rust.sh): an installed app, of android.lock's release.
export PPO_PACKAGED=1 NODE_ENV=production
PPO_APP_VERSION=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["appVersion"])' ../../android.lock)
export PPO_APP_VERSION TAURI_CONFIG="{\"version\":\"$PPO_APP_VERSION\"}"
for target in $targets; do
  name=${target//-/_}
  upper=$(tr '[:lower:]' '[:upper:]' <<<"$name")
  export "CC_$name=$bin/${target}30-clang" "CXX_$name=$bin/${target}30-clang++"
  export "AR_$name=$bin/llvm-ar" "RANLIB_$name=$bin/llvm-ranlib"
  export "CARGO_TARGET_${upper}_LINKER=$bin/${target}30-clang"
  # (16 KB: the page size of newer phones.)
  export "CARGO_TARGET_${upper}_RUSTFLAGS=-C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,--no-undefined"
  # The crate type is given here, not in app/Cargo.toml: there every system would link a shared library too,
  # and iOS's has functions that only the Xcode project defines.
  cargo rustc --locked -p brawl-online-launcher --lib --crate-type cdylib --target "$target" $flag
  so=${CARGO_TARGET_DIR:-target}/$target/$profile/libbrawl_online_launcher_lib.so
  ls -l "$so"
  # Only what every phone has, or the app does not start.
  needed=$("$bin/llvm-readelf" -d "$so" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p')
  echo "needs:" $needed
  if extra=$(grep -vxE 'lib(c|m|dl|log|android)\.so' <<<"$needed"); then
    echo "not on a phone: $extra" >&2
    exit 1
  fi
  symbols=$("$bin/llvm-readelf" --dyn-syms "$so")
  grep -qE ' Java_[A-Za-z0-9_]+_onFirstActivityCreate$' <<<"$symbols" || { echo "no Java entry point in $so" >&2; exit 1; }
done
