#!/usr/bin/env bash
# ./gradlew for an app with Dolphin in it (dolphin.gradle.kts), arm64 only, as Dolphin's client is:
#   scripts/gradle-dolphin.sh :app:assembleRelease [more of Gradle's arguments]
# Needs, besides what build-apk.sh does: Dolphin's submodules (dolphin/Externals), and of the SDK platforms;android-37.0,
# build-tools;37.0.0, ndk;30.0.15729638 and cmake;3.31.6. DOLPHIN_CCACHE: a ccache for its native code.
set -euo pipefail
cd "$(dirname "$0")/.."
bash scripts/stage-dolphin.sh
version=$(python3 -c 'import json; print(json.load(open("../../../../../android.lock"))["appVersion"])')
# - builtInKotlin, newDsl: the `tauri` crate's library is written for the Android plugin before 9.
# - nonTransitiveRClass, enableJetifier: as in Dolphin's own gradle.properties. Jetifier can't read jackson's newest classes
#   (the `tauri` crate's), which have nothing for it.
# - dolphinTool: DolphinTool too, as libdolphintool.so, which the launcher reads the disc image with.
# - no configuration cache: Dolphin's build file asks git for its version.
exec ./gradlew --console=plain --no-configuration-cache "-Dorg.gradle.jvmargs=-Xmx4g -XX:MaxMetaspaceSize=1g -Dfile.encoding=UTF-8" \
  -Pdolphin -Pabi=arm64-v8a -Pabis=arm64-v8a "-PbrawlOnlineVersion=$version" -PdolphinTool \
  -Pandroid.builtInKotlin=false -Pandroid.newDsl=false \
  -Pandroid.nonTransitiveRClass=false -Pandroid.enableJetifier=true -Pandroid.jetifier.ignorelist=jackson "$@"
