#!/usr/bin/env bash
# libbrawlskins.so for phones (arm64, Android 11 or newer), with the NDK in ANDROID_NDK_HOME or a GitHub runner's:
#   bash build.sh   ->   target/aarch64-linux-android/release/libbrawlskins.so
# android.yml's skins job builds it into the APK.
set -euo pipefail
cd "$(dirname "$0")"
ndk=${ANDROID_NDK_LATEST_HOME:-${ANDROID_NDK_HOME:?}}
bin=$(echo "$ndk"/toolchains/llvm/prebuilt/*/bin)
target=aarch64-linux-android
rustup target add $target
export CC_aarch64_linux_android="$bin/${target}30-clang"
export CXX_aarch64_linux_android="$bin/${target}30-clang++"
export AR_aarch64_linux_android="$bin/llvm-ar"
export RANLIB_aarch64_linux_android="$bin/llvm-ranlib"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CC_aarch64_linux_android"
# (16 KB: the page size of newer phones.)
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,--no-undefined"
cargo build --release --lib --target $target
so=target/$target/release/libbrawlskins.so
ls -l "$so"
# Only what every phone has, or the library loads on none.
needed=$("$bin/llvm-readelf" -d "$so" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p')
echo "needs:" $needed
if extra=$(grep -vxE 'lib(c|m|dl|log)\.so' <<<"$needed"); then
  echo "not on a phone: $extra" >&2
  exit 1
fi
for f in start invoke playCards; do
  "$bin/llvm-readelf" --dyn-syms "$so" | grep -q "Java_net_brawlonline_emissary_SkinsNative_$f" || { echo "no $f in $so" >&2; exit 1; }
done
