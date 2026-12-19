#!/usr/bin/env bash
# The automatic Android update's second step (android-auto-release.yml), after update.sh has merged the desktop
# release DESKTOP:
#
#   1. Merges the queued Android changes: QUEUE, the branch named after the version phones have with an x
#      (0.2.48x while phones are on 0.2.48), where devs merge what should go out with the next desktop release.
#      A conflict leaves the queue out (the desktop update still goes out) and says so in the report. An
#      EmissaryRecomp change in the queue is its android.lock pointing at another EmissaryRecomp commit: that commit
#      is taken when it builds on the one update.sh chose (or update.sh changed nothing there).
#   2. Writes the release's changelog, .github/android-changelog/DESKTOP.md: the desktop update's changes (its
#      commits' titles) and the Android ones (the queue's .github/android-changelog/next.md when it has one, written
#      like the desktop's patch notes, else its commits' titles). android.yml puts it at the top of the release's
#      notes, and the app's update popup shows it.
#
# Needs DESKTOP, QUEUE, BASE (main before update.sh) and UPSTREAM_SHA (the desktop commit update.sh merged); runs
# in the branch update.sh left, with ./emissary. Appends to REPORT; writes queue_merged to GITHUB_OUTPUT.
set -euo pipefail
: "${DESKTOP:?}" "${QUEUE:?}" "${BASE:?}" "${UPSTREAM_SHA:?}"
report=${REPORT:-report.md}
out=${GITHUB_OUTPUT:-/dev/null}
who=(-c user.name="Android auto-update" -c user.email="android-auto-update@users.noreply.github.com")
notes_dir=.github/android-changelog
remote=${QUEUE_REMOTE:-origin}
# A commit title as a changelog line: its first sentence (desktop's titles run on with the bug report and how it was
# fixed), without design-note commits, at most about 160 characters.
lines() {
  sed -E -e '/^(docs\/|Merge |Android[ :])/d' -e 's/ \(.*//' -e 's/\. .*//' -e 's/\.$//' \
    -e 's/^(.{157}).+/\1.../' -e '/^$/d' -e 's/^/- /'
}
merged=false
android_lines=""

# 1. The queue
if ! git fetch -q "$remote" "+refs/heads/$QUEUE:refs/remotes/origin/$QUEUE" 2>/dev/null; then
  echo "- queued Android changes: no $QUEUE branch" >>"$report"
else
  q=$(git rev-parse "origin/$QUEUE")
  if git merge-base --is-ancestor "$q" HEAD; then
    echo "- queued Android changes: $QUEUE (${q::9}) has nothing new" >>"$report"
  else
    lock_e() { git show "$1:android.lock" | jq -r .emissary.commit; }
    base_e=$(lock_e "$BASE")
    queue_e=$(lock_e "$q")
    robot_e=$(jq -r .emissary.commit android.lock)
    ok=true
    if ! git "${who[@]}" merge -q --no-ff --no-commit "$q" 2>/dev/null; then
      conflicted=$(git diff --name-only --diff-filter=U | tr '\n' ' ')
      if [ "$conflicted" = "android.lock " ]; then
        git checkout -q --ours android.lock
      else
        git merge --abort || true
        ok=false
        echo "- **queued Android changes: $QUEUE (${q::9}) conflicts with the desktop update in:** $conflicted;" \
          "left out of this release (it stays queued: fix it in $QUEUE)" >>"$report"
        echo "::warning::$QUEUE conflicts with desktop $DESKTOP in: $conflicted (left out of this release)"
      fi
    fi
    if $ok; then
      e=$robot_e
      if [ "$queue_e" != "$base_e" ]; then
        git -C emissary fetch -q origin '+refs/heads/*:refs/remotes/origin/*' || true
        if ! git -C emissary cat-file -e "$queue_e^{commit}" 2>/dev/null; then
          echo "- **queued EmissaryRecomp ${queue_e::9} isn't on any EmissaryRecomp branch:** kept ${robot_e::9}" >>"$report"
        elif [ "$robot_e" = "$base_e" ] || git -C emissary merge-base --is-ancestor "$robot_e" "$queue_e"; then
          e=$queue_e
          echo "- EmissaryRecomp: the queue's ${queue_e::9}" >>"$report"
        elif git -C emissary merge-base --is-ancestor "$queue_e" "$robot_e"; then
          echo "- EmissaryRecomp: ${robot_e::9} already has the queue's ${queue_e::9}" >>"$report"
        else
          echo "- **EmissaryRecomp: the queue's ${queue_e::9} and this update's ${robot_e::9} both moved:** kept" \
            "${robot_e::9}; merge the two in EmissaryRecomp and point $QUEUE at the merge" >>"$report"
        fi
      fi
      jq --arg v "$DESKTOP" --arg c "$e" '.appVersion = $v | .emissary.commit = $c' android.lock >android.lock.new
      mv android.lock.new android.lock
      git add android.lock
      git "${who[@]}" commit -q --no-edit -m "Android $DESKTOP: the queued Android changes ($QUEUE, ${q::9}) (automatic)"
      merged=true
      n=$(git rev-list --no-merges --count "$BASE..$q")
      echo "- queued Android changes: merged $QUEUE (${q::9}, $n commits)" >>"$report"
      if git cat-file -e "$q:$notes_dir/next.md" 2>/dev/null; then
        android_lines=$(git show "$q:$notes_dir/next.md")
      else
        android_lines=$(git log --no-merges --format='%s' "$BASE..$q" | lines | awk 'NR <= 30')
      fi
    fi
  fi
fi

# 2. The changelog
desktop_lines=$(git log --no-merges --format='%s' "$BASE..$UPSTREAM_SHA" | lines | awk 'NR <= 40')
mkdir -p "$notes_dir"
{
  echo "# Brawl Online $DESKTOP for Android"
  echo
  if [ -n "$desktop_lines" ]; then
    echo "## From the desktop update"
    echo
    echo "$desktop_lines"
    echo
  fi
  if [ -n "$android_lines" ]; then
    echo "## Android"
    echo
    echo "$android_lines"
    echo
  fi
} >"$notes_dir/$DESKTOP.md"
[ -f "$notes_dir/next.md" ] && git rm -q "$notes_dir/next.md"
git add "$notes_dir/$DESKTOP.md"
if ! git diff --cached --quiet; then
  git "${who[@]}" commit -q -m "Android $DESKTOP: changelog (automatic)"
fi
echo "- changelog: $notes_dir/$DESKTOP.md ($(grep -c '^- ' "$notes_dir/$DESKTOP.md" || true) lines)" >>"$report"
echo "queue_merged=$merged" >>"$out"
