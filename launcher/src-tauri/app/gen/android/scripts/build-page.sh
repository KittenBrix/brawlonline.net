#!/usr/bin/env bash
set -euo pipefail
# The launcher's page and bridge: one bundle for both mobile apps, so iOS's script.
bash "$(cd "$(dirname "$0")" && pwd)/../../apple/scripts/build-page.sh"
# A page that imports an endpoint has a second copy of the bridge, and stays black (renderer/lib/games_table.ts).
if grep -q ppoIpc "$(dirname "$0")/../../../../../release/app/dist/renderer/renderer.js"; then
  echo "build-page.sh: the page imports tauri/bridge/host.ts; it must go through window.launcher" >&2
  exit 1
fi
