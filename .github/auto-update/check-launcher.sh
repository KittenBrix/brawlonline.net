#!/usr/bin/env bash
# The launcher's checks on a merge of upstream (android-auto-release.yml before the build, android-preflight.yml before
# the release): the Android bundle's type check, the phone layout's classes, then the launcher's tests. An upstream API
# the Android code implements changed (an endpoint's type, a setting) shows here in a minute, not in the 50-minute build.
#
#   REPORT=report.md UPSTREAM_SHA=<the upstream commit merged> .github/auto-update/check-launcher.sh
#
# DROP_IN_DIR (update.sh's records) and DESKTOP set: repair-launcher.sh first fixes what the merge broke.
# With type errors left the bundle is built: they don't always stop it, and then the release still goes to a person's
# phone as a prerelease. In the merged checkout's root. MAIN_REF (default origin/main): main without the merge, type-checked too when there are
# errors, so the report keeps main's own apart (explain-types.sh, beside this script, explains the rest). Appends to
# REPORT; writes ok, bundle_ok=false when the bundle can't be built, and types_ok=false / tests_ok=false /
# layout_ok=false / skins_ok=false, to GITHUB_OUTPUT (layout_ok, the phone layout's check, and skins_ok, the Skins page's
# library, do not make ok false). Exits 0 either way: the caller reads ok.
set -uo pipefail
: "${REPORT:?}" "${UPSTREAM_SHA:?}"
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
out=${GITHUB_OUTPUT:-/dev/null}
main_ref=${MAIN_REF:-origin/main}
tmp=${RUNNER_TEMP:-$(mktemp -d)}
root=$(pwd)
ok=true
cd launcher || exit 1
export ELECTRON_SKIP_BINARY_DOWNLOAD=1
if ! npm ci --no-audit --no-fund --ignore-scripts >"$tmp/npm-ci.txt" 2>&1; then
  tail -30 "$tmp/npm-ci.txt"
  echo "- **launcher: npm ci failed** (see the step's log)" >>"$REPORT"
  { echo "ok=false"; echo "bundle_ok=false"; } >>"$out"
  exit 0
fi

if [ -n "${DROP_IN_DIR:-}" ]; then (cd "$root" && bash "$here/repair-launcher.sh"); fi

# The page and the phone's backend as webpack.config.android.ts bundles them (ANDROID.md).
errors=$(npx tsc -p tsconfig.android.json --noEmit --pretty false 2>&1 | grep -E "error TS" |
  grep -vE 'error TS(6133|6192|6196):' || true) # an unused name breaks nothing
if [ -n "$errors" ]; then
  echo "$errors"
  printf '%s\n' "$errors" >"$tmp/tsc-merged.txt"
  # main as it was, without this merge (its own worktree, these node_modules): the errors that were there already
  # are main's to fix, not this release's.
  : >"$tmp/tsc-main.txt"
  rm -rf "$tmp/main-tree"
  if git worktree add -q --detach "$tmp/main-tree" "$main_ref"; then
    ln -s "$PWD/node_modules" "$tmp/main-tree/launcher/node_modules"
    (cd "$tmp/main-tree/launcher" && npx tsc -p tsconfig.android.json --noEmit --pretty false 2>&1 |
      grep -E "error TS" >"$tmp/tsc-main.txt" || true)
    git worktree remove --force "$tmp/main-tree" || true
  fi
  {
    echo "- **launcher: type errors in the Android bundle** (an upstream API it uses changed)."
    # Each error with the upstream commits that likely caused it.
    (cd "$root" && ERRORS="$tmp/tsc-merged.txt" BASE_ERRORS="$tmp/tsc-main.txt" \
      FROM="$(git merge-base "$main_ref" "$UPSTREAM_SHA")" TO="$UPSTREAM_SHA" \
      bash "$here/explain-types.sh" | sed 's/^/  /') ||
      { echo '  ```'; echo "$errors" | head -40 | sed 's/^/  /'; echo '  ```'; }
  } >>"$REPORT"
  ok=false
  echo "types_ok=false" >>"$out"
else
  echo "- launcher: type-checked (tsconfig.android.json)" >>"$REPORT"
fi

# The phone layout (src/android/phone/) names upstream's CSS classes; a class upstream renamed makes no error, its
# phone rule just stops applying. It has its own version of some parts too, which a change upstream doesn't reach. Reported, not failed: the release still works, a page only looks as on the desktop.
if [ -f src/android/phone/check_phone_layout.mjs ]; then
  if layout=$(node src/android/phone/check_phone_layout.mjs 2>&1); then
    echo "- launcher: $(echo "$layout" | tail -1)" >>"$REPORT"
  else
    echo "$layout"
    {
      echo "- **launcher: the desktop changed parts the phone layout is made from** (a page can look as on the desktop, or"
      echo "  a phone's own version of a part misses the change, until src/android/phone/ is updated):"
      echo "$layout" | sed '$d' | sed 's/^/  - /'
    } >>"$REPORT"
    echo "layout_ok=false" >>"$out"
  fi
fi

# The tests read what the desktop's page build leaves (.erb/scripts/check-build-exists.ts): its translation files and
# renderer.js. The desktop page itself can't be built here (its rank badges need a secret), so the translations are
# made, renderer.js is a marker, and the badges are fetch_badges.sh's blank placeholders (CI unset: in CI it refuses
# to make them, so a release never ships them; this checkout is never released).
(cd "$root" && env -u CI bash tools/rank-badges/fetch_badges.sh >/dev/null)
npm run i18n:convert >/dev/null
mkdir -p release/app/dist/renderer && touch release/app/dist/renderer/renderer.js
if [ "$ok" = false ]; then
  # webpack doesn't check types: only a missing module or export stops the bundle.
  if npm run build:android >"$tmp/bundle.txt" 2>&1; then
    echo "- launcher: the Android bundle still builds with them" >>"$REPORT"
  else
    { echo "- **launcher: the Android bundle doesn't build:**"; echo '```'; grep -E 'ERROR|rror:' "$tmp/bundle.txt" | head -20; echo '```'; } >>"$REPORT"
    tail -60 "$tmp/bundle.txt"
    echo "bundle_ok=false" >>"$out"
  fi
fi
# (A test that fails is run once more by itself: on a busy runner one that waits for something can run out of time.)
tests_failed=false
again=""
if ! NO_COLOR=1 FORCE_COLOR=0 npx vitest run --reporter=dot >"$tmp/vitest.raw" 2>&1; then
  tests_failed=true
  mapfile -t failed < <(sed -E 's/\x1b\[[0-9;]*m//g' "$tmp/vitest.raw" | sed -nE 's/^ *FAIL +([^ ]+).*/\1/p' | sort -u)
  if [ "${#failed[@]}" -gt 0 ] && [ "${#failed[@]}" -le 10 ] &&
    NO_COLOR=1 FORCE_COLOR=0 npx vitest run --reporter=dot "${failed[@]}" >"$tmp/vitest-again.txt" 2>&1; then
    tests_failed=false
    again=" (${#failed[@]} file(s) failed at first and passed when run again: ${failed[*]})"
  fi
fi
sed -E 's/\x1b\[[0-9;]*m//g' "$tmp/vitest.raw" >"$tmp/vitest.txt"
if [ "$tests_failed" = true ]; then
  {
    echo "- **launcher: tests failed:**"
    echo '```'
    grep -E "FAIL|Tests " "$tmp/vitest.txt" | head -30
    echo '```'
  } >>"$REPORT"
  tail -60 "$tmp/vitest.txt"
  ok=false
  echo "tests_ok=false" >>"$out"
else
  echo "- launcher: $(grep -E "^ +Tests " "$tmp/vitest.txt" | tr -s ' ' | head -1)$again" >>"$REPORT"
fi
# The Skins page's backend for the app (src-tauri/android) over the desktop's crates as they are now. It holds nothing
# back: the APK is built without it when this fails (android.yml's skins job), its Skins page is off and games start
# with none of the player's files, and a person puts it right for the next build (skins_ok).
if [ -f src-tauri/android/Cargo.toml ]; then
  if (cd src-tauri/android && cargo test) >"$tmp/skins.txt" 2>&1; then
    echo "- launcher: the app's skins library builds and passes its test" >>"$REPORT"
  else
    {
      echo "- **launcher: the app's skins library (src-tauri/android) doesn't build or fails its test, so the Skins page is off in this build:**"
      echo '```'
      grep -E "^error|panicked|FAILED" -A4 "$tmp/skins.txt" | head -30
      echo '```'
    } >>"$REPORT"
    tail -40 "$tmp/skins.txt"
    echo "skins_ok=false" >>"$out"
  fi
fi
echo "ok=$ok" >>"$out"
exit 0
