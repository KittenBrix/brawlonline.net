#!/bin/bash
# The launcher's page and bridge for the iOS app (release/app/dist, which the Xcode build copies into
# the bundle), named as the release the app is: android.lock's appVersion, as scripts/build-rust.sh
# gives the program. With the phone layout (webpack.config.renderer.ios.ts); otherwise the same build as packaging/linux/package.mjs's: webpack.versioned.ts sets the
# page's __VERSION__ without changing release/app/package.json. Run before xcodebuild:
#   launcher/src-tauri/app/gen/apple/scripts/build-page.sh
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
launcher="$(cd "$here/../../../../.." && pwd)"
version=$(/usr/bin/python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["appVersion"])' "$launcher/../android.lock")
cd "$launcher"
webpack="$launcher/node_modules/webpack/bin/webpack.js"
dist="$launcher/release/app/dist"
for pair in "webpack.config.tauri.bridge.ts:tauri" "webpack.config.renderer.ios.ts:renderer"; do
  config="${pair%%:*}"; out="${pair##*:}"
  NODE_ENV=production TS_NODE_TRANSPILE_ONLY=true PPO_WEBPACK_CONFIG="$launcher/.erb/configs/$config" \
    PPO_PACKAGE_VERSION="$version" node "$webpack" --config "$launcher/src-tauri/packaging/linux/webpack.versioned.ts" \
    --output-path "$dist/$out"
done
npm run -s i18n:convert
echo "build-page.sh: release/app/dist built as $version"
