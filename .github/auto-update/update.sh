#!/usr/bin/env bash
# The automatic Android update's merge step (android-auto-release.yml on KittenBrix/brawlonline.net, and the test
# harness android-auto-update.yml on lanehdh1-lab's fork), run in a checkout of the branch to update: what
# docs/android-releases.md "Keeping up with upstream" does by hand (docs/android-hooks-updater.md: the design).
#
#   1. Merge upstream Brawl Online into this branch: the commit the desktop release DESKTOP was built from
#      (UPSTREAM_REF=release, release-commit.sh), else UPSTREAM_REF (a branch or a commit; default main). A conflict
#      resolved by a person before is resolved the same way again (git rerere, its records kept in RERERE_DIR, default
#      .github/auto-update/rr-cache of this checkout).
#   2. Bring EmissaryRecomp up to date: EMISSARY_REPO's master with EMISSARY_UPSTREAM's master merged in, in
#      ./emissary (a merge commit there only when upstream has something new; EMISSARY_MERGE_UPSTREAM=0: master as it
#      is, for a run that can't push a merge to EMISSARY_REPO).
#   3. android.lock: appVersion the desktop release (DESKTOP), emissary.commit that EmissaryRecomp commit.
#   4. Commit.
#
# It stops at the first conflict (exit 2: Brawl Online, exit 3: EmissaryRecomp): that update needs a person. Writes
# report.md (what it merged) and, when GITHUB_OUTPUT is set, emissary_sha, emissary_merged, upstream_sha and changed.
#
#   DESKTOP=0.2.45 UPSTREAM_REPO=sarahkittyy/brawlonline.net EMISSARY_REPO=KittenBrix/EmissaryRecomp \
#     EMISSARY_UPSTREAM=kalomaze/EmissaryRecomp .github/auto-update/update.sh
#
# UPSTREAM_REF, EMISSARY_REF and EMISSARY_UPSTREAM_REF (a branch or a commit; default main, master, master) pin what is
# merged: to replay an earlier update as a test. UPSTREAM_REF=release: DESKTOP's own commit (or that commit, looked up
# already, with UPSTREAM_WHY: release-commit.sh's note on it for the report). RERERE_TRAIN (default 15):
# how many recent merges rerere learns from; RERERE_FROM: other branches whose merges it learns from too.
set -euo pipefail
: "${DESKTOP:?desktop version}" "${UPSTREAM_REPO:?}" "${EMISSARY_REPO:?}" "${EMISSARY_UPSTREAM:?}"
[[ "$DESKTOP" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "bad desktop version $DESKTOP" >&2; exit 1; }
report=${REPORT:-report.md}
: >"$report"
report=$(readlink -f "$report")
out=${GITHUB_OUTPUT:-/dev/null}
export GIT_LFS_SKIP_SMUDGE=1
who=(-c user.name="Android auto-update" -c user.email="android-auto-update@users.noreply.github.com")

lock_before=$(jq -c . android.lock)
{
  echo "## Android $DESKTOP, automatically"
  echo
  echo "- branch: $(git rev-parse --abbrev-ref HEAD) at $(git rev-parse --short HEAD), android.lock before: \`$lock_before\`"
} >"$report"

# 1. Brawl Online
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
git remote remove upstream 2>/dev/null || true
git remote add upstream "https://github.com/$UPSTREAM_REPO.git"
UPSTREAM_REF=${UPSTREAM_REF:-main}
if [ "$UPSTREAM_REF" = release ]; then
  if ! UPSTREAM_REF=$(UPSTREAM_REPO="$UPSTREAM_REPO" bash "$here/release-commit.sh" "$DESKTOP" 2>"$report.why"); then
    echo "- **Brawl Online: desktop $DESKTOP's commit not found:** $(tr '\n' ' ' <"$report.why")" >>"$report"
    echo "::error::desktop $DESKTOP's commit not found: $(tr '\n' ' ' <"$report.why")"
    exit 4
  fi
  echo "- Brawl Online: $(tr '\n' ' ' <"$report.why")" >>"$report"
elif [ -n "${UPSTREAM_WHY:-}" ]; then
  # The release's commit looked up before (android-auto-release.yml: fingerprint.sh), passed as UPSTREAM_REF.
  echo "- Brawl Online: $UPSTREAM_WHY" >>"$report"
fi
rm -f "$report.why"
git fetch -q upstream "$UPSTREAM_REF"
up=$(git rev-parse FETCH_HEAD)
# Conflicts resolved before (a person's resolution, recorded by git rerere and committed to RERERE_DIR).
rerere=${RERERE_DIR:-.github/auto-update/rr-cache}
git config rerere.enabled true
git config rerere.autoupdate true
if [ -d "$rerere" ]; then
  mkdir -p "$(git rev-parse --git-path rr-cache)"
  cp -r "$rerere"/. "$(git rev-parse --git-path rr-cache)"/
fi
# And the resolutions of this branch's recent merges (a person's merge of an earlier release, made by hand).
# RERERE_FROM: more branches to learn from (a hand-made update not merged yet).
# shellcheck disable=SC2086
merges=$(git rev-list --merges --max-count="${RERERE_TRAIN:-15}" HEAD ${RERERE_FROM:-})
if [ -n "$merges" ]; then
  # shellcheck disable=SC2086
  bash "$here/rerere-train.sh" $merges 2>/dev/null | tail -1 | sed 's/^/- /' >>"$report"
fi
behind=$(git rev-list --count HEAD.."$up")
main_before=$(git rev-parse HEAD)
# The merge again, each of FILES (the conflicting ones) as the desktop has it.
ui_fallback() {
  local up=$1 files=$2 msg=$3 f
  git "${who[@]}" merge -q --no-ff --no-commit "$up" >/dev/null 2>&1 || true
  for f in $files; do
    git checkout -q "$up" -- "$f" || return 1
  done
  [ -z "$(git diff --name-only --diff-filter=U)" ] || return 1
  git "${who[@]}" commit -q -m "$msg (conflicts in the launcher's pages: the desktop's version taken of $files)"
}
msg="Merge upstream ($UPSTREAM_REPO ${up::9}, launcher $DESKTOP) into the Android fork (automatic)"
if [ "$behind" = 0 ]; then
  echo "- Brawl Online: already has $UPSTREAM_REPO ${up::9}" >>"$report"
elif git "${who[@]}" merge -q --no-ff -m "$msg" "$up"; then
  echo "- Brawl Online: merged $UPSTREAM_REPO ${up::9} ($behind commits), no conflict" >>"$report"
else
  files=$(git diff --name-only --diff-filter=U | tr '\n' ' ')
  if [ -z "$files" ]; then
    # Every conflict was one resolved before: rerere put its resolution in.
    git "${who[@]}" commit -q --no-edit -m "$msg (conflicts resolved as before: git rerere)"
    echo "- Brawl Online: merged $UPSTREAM_REPO ${up::9} ($behind commits); its conflicts resolved as a person resolved them before (rerere)" >>"$report"
  else
    git merge --abort || true
    echo "- **Brawl Online: $UPSTREAM_REPO ${up::9} conflicts in:** $files" >>"$report"
    echo "  (once a person resolves them with rerere on, commit .git/rr-cache to $rerere: the next time they're resolved by themselves)" >>"$report"
    # Conflicts only in the launcher's pages (the phone layout inside the desktop's UI files, which the desktop
    # redesigns often): the update still goes out as a prerelease, with the desktop's own version of each of those
    # files, whole (only its conflicting lines would leave the phone's code there half merged: names it declared
    # gone). Every other Android change is kept. The type check and tests after this still gate it, phones get it only
    # once a person promotes it, and the report says which files' phone layout to put back. UI_FALLBACK=0: stop.
    outside=$(tr ' ' '\n' <<<"$files" | grep -v '^$' | grep -v '^launcher/src/renderer/' || true)
    if [ "${UI_FALLBACK:-1}" != 0 ] && [ -z "$outside" ] && ui_fallback "$up" "$files" "$msg"; then
      echo "- **Brawl Online: merged with the desktop's own version of:** $files" >>"$report"
      echo "  The phone layout there needs a person to put it back (the merge before this one shows how); the build goes on as a prerelease." >>"$report"
      # What was left out, file by file: the fork's own edits of each (the merge base to the fork's side, which
      # main still has), so the person puts back exactly that.
      fork_base=$(git merge-base HEAD^1 "$up")
      max=${UI_FALLBACK_DIFF_LINES:-80}
      for f in $files; do
        n=$(git diff --numstat "$fork_base" HEAD^1 -- "$f" | awk '{print $1 + $2}')
        hunks=$(git diff "$fork_base" HEAD^1 -- "$f" | sed -n '/^@@/,$p')
        {
          echo "  <details><summary>$f: the phone's edits left out (${n:-0} lines; git diff ${fork_base::9} ${main_before::9} -- $f)</summary>"
          echo
          echo '  ```diff'
          head -"$max" <<<"$hunks" | sed 's/^/  /'
          [ "$(wc -l <<<"$hunks")" -le "$max" ] || echo "  ... (the rest: the command above)"
          echo '  ```'
          echo "  </details>"
        } >>"$report"
      done
      echo "::warning::conflicts in the launcher's pages, the desktop's side taken (phone layout to put back): $files"
      echo "ui_fallback=$files" >>"$out"
    else
      git merge --abort 2>/dev/null || true
      echo "::error::upstream conflicts in: $files"
      exit 2
    fi
  fi
fi

# 2. EmissaryRecomp
rm -rf emissary
git clone -q --filter=blob:none --branch master "https://github.com/$EMISSARY_REPO.git" emissary
(
  cd emissary
  git checkout -q "${EMISSARY_REF:-master}"
  git remote add upstream "https://github.com/$EMISSARY_UPSTREAM.git"
  git fetch -q upstream "${EMISSARY_UPSTREAM_REF:-master}"
  eu=$(git rev-parse FETCH_HEAD)
  ebehind=$(git rev-list --count HEAD.."$eu")
  if [ "${EMISSARY_MERGE_UPSTREAM:-1}" = 0 ]; then
    echo "- EmissaryRecomp: $EMISSARY_REPO $(git rev-parse --short HEAD) as it is ($EMISSARY_UPSTREAM is $ebehind commits ahead; not merged here)" >>"$report"
  elif [ "$ebehind" = 0 ]; then
    echo "- EmissaryRecomp: $EMISSARY_REPO $(git rev-parse --short HEAD) already has $EMISSARY_UPSTREAM ${eu::9}" >>"$report"
  elif git "${who[@]}" merge -q --no-ff -m "Merge upstream master ($EMISSARY_UPSTREAM) into the Android fork for $DESKTOP (automatic)" "$eu"; then
    echo "- EmissaryRecomp: merged $EMISSARY_UPSTREAM master ${eu::9} ($ebehind commits) into $EMISSARY_REPO master, no conflict" >>"$report"
  else
    files=$(git diff --name-only --diff-filter=U | tr '\n' ' ')
    git merge --abort || true
    echo "- **EmissaryRecomp: $EMISSARY_UPSTREAM master ${eu::9} conflicts in:** $files" >>"$report"
    echo "::error::EmissaryRecomp's upstream conflicts in: $files"
    exit 3
  fi
  echo "  $(git log -1 --format='%h %s' | cut -c1-140)" >>"$report"
)
esha=$(git -C emissary rev-parse HEAD)
# Whether this made a merge commit in EmissaryRecomp (it exists only here until it is pushed).
emerged=false
[ "$(git -C emissary log -1 --format=%an)" = "Android auto-update" ] && emerged=true
if [ -f emissary/VERSION ]; then
  echo "- EmissaryRecomp version: $(tr -d '[:space:]' <emissary/VERSION)" >>"$report"
fi

# 3. android.lock
jq --arg v "$DESKTOP" --arg c "$esha" '.appVersion = $v | .emissary.commit = $c' android.lock >android.lock.new
mv android.lock.new android.lock
lock_after=$(jq -c . android.lock)
echo "- android.lock after: \`$lock_after\`" >>"$report"

# 4. Commit
changed=false
if ! git diff --quiet android.lock || [ "$behind" != 0 ]; then
  changed=true
fi
if ! git diff --quiet android.lock; then
  git "${who[@]}" commit -q -m "Android: $DESKTOP (desktop's live launcher), EmissaryRecomp ${esha::7} (automatic)" android.lock
fi
echo "- result: $(git rev-parse --short HEAD)" >>"$report"
# How much of the Android layer is still inside upstream's files (each line can conflict with a later release).
layer_report="$here/../scripts/android-layer-report.sh"
[ -f "$layer_report" ] || layer_report=.github/scripts/android-layer-report.sh
if [ -f "$layer_report" ] && git rev-parse -q --verify "$up" >/dev/null; then
  layer=$(bash "$layer_report" "$up" 2>/dev/null | tail -3 | sed 's/^/  /')
  echo "- the Android layer inside upstream's files:" >>"$report"
  echo "$layer" >>"$report"
fi
{
  echo "emissary_sha=$esha"
  echo "emissary_merged=$emerged"
  echo "upstream_sha=$up"
  echo "changed=$changed"
} >>"$out"
cat "$report"
