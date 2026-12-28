#!/usr/bin/env bash
# The APK from a clean checkout (after `npm ci`, and `npm run stage:plugin` of the built game-code, in launcher/): the page, the Rust app, then Gradle.
#   scripts/build-apk.sh [debug|release] [abi,...]     (debug arm64-v8a; an emulator on a PC: x86_64)
#   ->  app/build/outputs/apk/<debug or release>/
# ANDROID_HOME and JAVA_HOME name the SDK and a JDK 17 or later. A release APK is not signed here.
set -euo pipefail
cd "$(dirname "$0")/.."
profile=${1:-debug} abi=${2:-arm64-v8a}
bash scripts/build-page.sh
# Gradle runs this too, but cannot load the project before it has run once (settings.gradle).
bash scripts/build-rust.sh "$profile" "$PWD/build/rust" ${abi//,/ }
rm -r build/rust
./gradlew --console=plain ":app:assemble$(tr '[:lower:]' '[:upper:]' <<<"${profile:0:1}")${profile:1}" "-Pabi=$abi"
ls -l "app/build/outputs/apk/$profile"
