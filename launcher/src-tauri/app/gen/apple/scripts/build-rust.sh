#!/bin/bash
# The Rust app as libapp.a for each architecture Xcode builds. Under `cargo tauri ios dev|build`
# Tauri's own xcode-script does it; a plain xcodebuild (CI, the simulator, a device) builds it here.
set -euo pipefail
if [ -f "$SRCROOT/.tauri/cli-options-server.json" ]; then
  exec cargo tauri ios xcode-script -v --platform "${PLATFORM_DISPLAY_NAME:?}" --sdk-root "${SDKROOT:?}" \
    --framework-search-paths "${FRAMEWORK_SEARCH_PATHS:?}" --header-search-paths "${HEADER_SEARCH_PATHS:?}" \
    --gcc-preprocessor-definitions "${GCC_PREPROCESSOR_DEFINITIONS:-}" --configuration "${CONFIGURATION:?}" ${ARCHS:?}
fi
export PATH="$HOME/.cargo/bin:$PATH"
# An iOS app is always an installed one, as a release launcher is: production services, its own
# "Brawl Online" folder, no test mode. PPO_IOS_DEVELOPMENT=1 builds it as a run from the checkout.
if [ "${PPO_IOS_DEVELOPMENT:-}" != 1 ]; then
  export PPO_PACKAGED=1 NODE_ENV=production
fi
WORKSPACE="$SRCROOT/../../.."
# The release this app is, as CI stamps the desktop's (.github/scripts/stamp-version.sh):
# android.lock's appVersion, the desktop launcher release the phone apps match. Given to the build
# rather than written into release/app/package.json, which every crate reads (a rebuild of all).
APP_VERSION=$(/usr/bin/python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["appVersion"])' "$WORKSPACE/../../android.lock")
export PPO_APP_VERSION="$APP_VERSION" TAURI_CONFIG="{\"version\":\"$APP_VERSION\"}"
# The engine built into the app: its release (tools/ios/build-engine.sh writes libEmissaryRecomp.json
# beside the library), the version of the launcher's record of it (app/src/mobile/ios/emissary.rs).
ENGINE_JSON="$SRCROOT/Externals/emissary/libEmissaryRecomp.json"
if [ -f "$ENGINE_JSON" ]; then
  export PPO_IOS_EMISSARY_VERSION=$(/usr/bin/python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["version"])' "$ENGINE_JSON")
fi
PROFILE=debug; FLAG=
if [ "$CONFIGURATION" = release ]; then PROFILE=release; FLAG=--release; fi
for arch in $ARCHS; do
  case "$PLATFORM_NAME/$arch" in
    iphonesimulator/x86_64) target=x86_64-apple-ios ;;
    iphonesimulator/arm64) target=aarch64-apple-ios-sim ;;
    iphoneos/arm64) target=aarch64-apple-ios ;;
    *) echo "error: no Rust target for $PLATFORM_NAME/$arch"; exit 1 ;;
  esac
  # Xcode's environment is for the app, not for build scripts run on this Mac.
  env -u SDKROOT -u IPHONEOS_DEPLOYMENT_TARGET -u MACOSX_DEPLOYMENT_TARGET \
    cargo build --manifest-path "$WORKSPACE/Cargo.toml" -p brawl-online-launcher --lib --target "$target" $FLAG
  mkdir -p "$SRCROOT/Externals/$arch/$CONFIGURATION"
  cp "$WORKSPACE/target/$target/$PROFILE/libbrawl_online_launcher_lib.a" "$SRCROOT/Externals/$arch/$CONFIGURATION/libapp.a"
done
