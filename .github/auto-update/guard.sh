#!/usr/bin/env bash
# The desktop's merge must leave the Android app's own files alone (android-auto-release.yml, android-preflight.yml):
# the build and release workflows and scripts (they run with the release key and the game's code), the app's bridge to
# the page and the lock. A change there from upstream is a person's to look at, not the robot's to build and release.
#
#   REPORT=report.md UPSTREAM_SHA=<the upstream commit> .github/auto-update/guard.sh
#
# MAIN_REF (default origin/main): what upstream's changes are counted from (their merge base with it). Appends to
# REPORT; writes ok=true|false to GITHUB_OUTPUT; exits 1 when upstream touched one of them.
set -euo pipefail
: "${REPORT:?}" "${UPSTREAM_SHA:?}"
out=${GITHUB_OUTPUT:-/dev/null}
base=$(git merge-base "${MAIN_REF:-origin/main}" "$UPSTREAM_SHA")
touched=$(git diff --name-only "$base" "$UPSTREAM_SHA" -- \
  '.github/workflows/android*' '.github/auto-update/' '.github/scripts/android*' '.github/android-changelog/' \
  android.lock 'launcher/src/android/' 'launcher/.erb/configs/webpack.config.android.ts' \
  'launcher/tsconfig.android.json' | head -40)
if [ -n "$touched" ]; then
  {
    echo "- **stopped: the desktop's release changes the Android app's own files** (a person checks them):"
    echo '```'
    echo "$touched"
    echo '```'
  } >>"$REPORT"
  echo "ok=false" >>"$out"
  exit 1
fi
echo "- the desktop's merge leaves the Android app's own files alone" >>"$REPORT"
echo "ok=true" >>"$out"
