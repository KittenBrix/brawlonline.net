#!/usr/bin/env bash
# Fixes what dropping our edits onto a desktop release broke in the Android bundle (check-launcher.sh runs it between
# npm ci and its checks): a merge without a conflict can still leave half of an edit behind, using a name the other half
# declared.
#
#   1. tsconfig.android.json gets the import paths the desktop added (@music/*, @skins/* in 0.2.65): it lists them
#      itself, as TypeScript doesn't merge "paths".
#   2. Type-check. Each of upstream's files with an error that has our edits steps down (drop_in.py lower): our added
#      pieces, then all our conflicting ones, then the desktop's own file. Again until nothing more can step down.
#   3. A file of the phone layout (launcher/src/android/phone/) that still has an error is taken out: phone_layout.ts then
#      swaps nothing in, and that part of the page is the desktop's.
#   4. The edits left out go to .github/android-left-out/<version>/, and all of it is committed.
#
#   DROP_IN_DIR=<update.sh's records> DESKTOP=0.2.65 REPORT=report.md UPSTREAM_SHA=<commit> \
#     .github/auto-update/repair-launcher.sh          (in the merged checkout's root, launcher/node_modules there)
#
# MAIN_REF (default origin/main): our side of the merge. QUEUE_SHA: the queued Android changes, when merged after it.
# Writes dropped=true to GITHUB_OUTPUT when edits were left out. Exits 0; what it can't fix the checks after it report.
set -uo pipefail
: "${DROP_IN_DIR:?}" "${DESKTOP:?}" "${REPORT:?}" "${UPSTREAM_SHA:?}"
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
who=(-c user.name="Android auto-update" -c user.email="android-auto-update@users.noreply.github.com")
record=$DROP_IN_DIR/brawlonline.json
main_ref=${MAIN_REF:-origin/main}
left_out=.github/android-left-out/$DESKTOP
mkdir -p "$DROP_IN_DIR"
if [ ! -f "$record" ]; then
  # The merge had no conflict: every file of it can still go down to the desktop's.
  jq -n --arg b "$(git merge-base "$main_ref" "$UPSTREAM_SHA")" --arg o "$(git rev-parse "$main_ref")" \
    --arg t "$UPSTREAM_SHA" '{base: $b, ours: $o, theirs: $t, files: {}}' >"$record"
fi
before=$(python3 "$here/drop_in.py" list --record "$record")

added=$(node -e '
  const fs = require("fs");
  // TypeScript reads its own configs: they may have comments and trailing commas.
  const ts = require("./launcher/node_modules/typescript");
  const read = (f) => ts.parseConfigFileTextToJson(f, fs.readFileSync(f, "utf8")).config;
  const [desk, file] = ["launcher/tsconfig.typecheck.json", "launcher/tsconfig.android.json"];
  // The desktop check file may leave the paths to the one it extends.
  const paths = (f) => { const c = read(f); return c.compilerOptions?.paths ?? (c.extends ? paths(require("path").join("launcher", c.extends)) : {}); };
  const ours = read(file);
  const missing = Object.entries(paths(desk)).filter(([k]) => !(k in ours.compilerOptions.paths));
  if (missing.length) {
    ours.compilerOptions.paths = { ...Object.fromEntries(missing), ...ours.compilerOptions.paths };
    fs.writeFileSync(file, JSON.stringify(ours, null, 2) + "\n");
    console.log(missing.map(([k]) => k).join(" "));
  }')
[ -z "$added" ] || echo "- launcher: import paths the desktop added, now in tsconfig.android.json too: $added" >>"$REPORT"

for round in 1 2 3 4 5 6 7 8 9; do
  errors=$(cd launcher && npx tsc -p tsconfig.android.json --noEmit --pretty false 2>&1 | grep -E 'error TS' || true)
  # An import or a name nothing uses any more (TS6133, TS6192, TS6196) breaks nothing.
  files=$(grep -vE 'error TS(6133|6192|6196):' <<<"$errors" | grep -oE '^[^(]+' | sort -u | sed 's|^|launcher/|')
  [ -n "$files" ] || break
  # shellcheck disable=SC2086
  if ! lowered=$(python3 "$here/drop_in.py" lower --record "$record" $files); then
    phone=$(grep -E '^launcher/src/android/phone/.*\.tsx?$' <<<"$files" || true)
    [ -n "$phone" ] || break
    # shellcheck disable=SC2086
    git rm -q -f -- $phone
    lowered=$(sed 's/$/: taken out/' <<<"$phone")
  fi
  echo "repair, round $round:"
  echo "$lowered"
done

after=$(python3 "$here/drop_in.py" list --record "$record")
if [ "$after" != "$before" ]; then
  {
    echo "- **launcher: more of our edits left out, so the bundle type-checks:**"
    # The files that changed since update.sh's list, and how each is now.
    comm -13 <(sort <<<"$before") <(sort <<<"$after") | while IFS=$'\t' read -r f how n; do
      if [ "$how" = file ]; then echo "  - $f: the desktop's whole file"; else echo "  - $f: $n of our edits"; fi
    done
    echo "  Each file's edits: $left_out/brawlonline.patch"
  } >>"$REPORT"
  mkdir -p "$left_out"
  python3 "$here/drop_in.py" patch --record "$record" --out "$left_out/brawlonline.patch" ${QUEUE_SHA:+--also "$QUEUE_SHA"}
  git add "$left_out"
  echo "dropped=true" >>"${GITHUB_OUTPUT:-/dev/null}"
fi
phone=$(git diff --cached --name-only --diff-filter=D HEAD -- launcher/src/android/phone)
if [ -n "$phone" ]; then
  mkdir -p "$left_out"
  # What puts them back: git apply.
  git diff --cached -R --binary --diff-filter=A HEAD -- launcher/src/android/phone >"$left_out/phone-layout.patch"
  {
    echo "- **launcher: parts of the phone layout taken out, so the bundle type-checks** (the desktop's own show there):"
    sed 's/^/  - /' <<<"$phone"
    echo "  To put them back: git apply $left_out/phone-layout.patch"
  } >>"$REPORT"
  git add "$left_out"
  echo "dropped=true" >>"${GITHUB_OUTPUT:-/dev/null}"
fi
git add launcher/tsconfig.android.json
git diff --cached --quiet ||
  git "${who[@]}" commit -q -m "Android $DESKTOP: the launcher repaired after the desktop's merge (automatic)"
exit 0
