#!/usr/bin/env bash
# How much of the Android app lives inside upstream's files (docs/android-hooks-updater.md): the files this fork
# changed since the upstream commit it last merged, split into Android-only paths (never conflict) and upstream's
# own files (the seams: every line here can conflict with an upstream release), with line-ending changes flagged
# (a whole file differing from upstream only by CRLF/LF conflicts with any upstream edit to it).
#
#   .github/scripts/android-layer-report.sh [UPSTREAM_REF]     (default upstream/main; needs that remote fetched)
set -euo pipefail
up=${1:-upstream/main}
base=$(git merge-base HEAD "$up")
# Android-only: paths upstream does not have or never edits for the desktop. Files the fork added elsewhere are
# counted apart: a new file can't conflict (unless upstream adds one of the same name), but an edit can.
android_only='^(launcher/src/android/|launcher/ANDROID\.md|launcher/\.erb/configs/(webpack\.config\.(android|renderer\.ios)|phone_layout)\.ts|dolphin/Source/Android/|android\.lock|docs/android|\.github/(workflows/android|scripts/android|auto-update/))'
echo "Upstream base: $(git log -1 --format='%h %cs' "$base")"
echo
total=0; seams=0; eol=0
added=$(git diff --name-only --diff-filter=A "$base" HEAD | grep -Ev "$android_only" || true)
echo "Edited upstream files (lines changed, line endings aside):"
while IFS=$'\t' read -r add del file; do
  [ "$add" = "-" ] && continue   # binary
  n=$((add + del)); total=$((total + n))
  if [[ "$file" =~ $android_only ]]; then continue; fi
  real=$(git diff --ignore-cr-at-eol --numstat "$base" HEAD -- "$file" | awk '{print $1 + $2}')
  seams=$((seams + ${real:-0}))
  flag=""
  if [ "${real:-0}" != "$n" ]; then flag="  <- line endings differ from upstream ($n lines vs $real real)"; eol=$((eol + 1)); fi
  printf '%5s  %s%s\n' "${real:-0}" "$file" "$flag"
done < <(git diff --numstat --diff-filter=M "$base" HEAD)
echo
echo "Files the fork added among upstream's (no conflict unless upstream adds the same name):"
echo "$added" | sed 's/^/       /'
echo
echo "Upstream files this fork edits (each can conflict): $(git diff --name-only --diff-filter=M "$base" HEAD | grep -Evc "$android_only")"
echo "Changed lines in them (line endings aside): $seams"
echo "Files whose line endings differ from upstream: $eol"
