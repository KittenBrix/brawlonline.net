#!/usr/bin/env bash
# The changelog of an Android release made for a version of EmissaryRecomp alone (android-auto-release.yml): its commits'
# titles since the EmissaryRecomp phones have, on top of what .github/android-changelog/DESKTOP.md already says.
#
#   DESKTOP=0.2.77 EMISSARY=v0.7.41 .github/auto-update/emissary-notes.sh
#
# In the branch update.sh left, with ./emissary; origin/main's android.lock names the EmissaryRecomp phones have. Commits.
set -euo pipefail
: "${DESKTOP:?}" "${EMISSARY:?}"
notes=.github/android-changelog/$DESKTOP.md
have=$(git show "${MAIN_REF:-origin/main}:android.lock" | jq -er .emissary.commit)
titles=$(git -C emissary log --no-merges --format=%s "$have..HEAD" |
  sed -E -e '/^(docs|Docs|CI|ci|Merge|Release)\b/d' -e '/^EmissaryRecomp v[0-9.]+$/d' -e 's/^(.{157}).+/\1.../' \
    -e '/^$/d' -e 's/^/- /' | awk 'NR <= 20')
old=$(if [ -f "$notes" ]; then sed '1{/^# /d}' "$notes"; fi)
mkdir -p "$(dirname "$notes")"
{
  echo "# Brawl Online $DESKTOP for Android"
  echo
  echo "## EmissaryRecomp $EMISSARY"
  echo
  [ -z "$titles" ] || { echo "$titles"; echo; }
  sed '/./,$!d' <<<"$old"
} >"$notes"
git add "$notes"
git -c user.name="Android auto-update" -c user.email="android-auto-update@users.noreply.github.com" \
  commit -q -m "Android $DESKTOP: what is new in EmissaryRecomp $EMISSARY (automatic)"
