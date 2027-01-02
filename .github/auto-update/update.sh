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
# It doesn't stop on a conflict: the desktop's files are the base and our edits are dropped onto them (drop_in.py). Both
# sides' lines are kept where both only added some; else the desktop's win, and our edits of that file are kept as a
# patch in .github/android-left-out/<version>/ and listed in the report, to put back once the release builds.
# check-launcher.sh then fixes what the merge broke (repair-launcher.sh). Exit 2 or 3: git could not merge at all.
# Writes report.md (what it merged) and, when GITHUB_OUTPUT is set, emissary_sha, emissary_merged, upstream_sha, changed
# and dropped (true: some of our edits were left out). DROP_IN_DIR: where drop_in.py's records go, for that repair.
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
# Our edits dropped onto the other side's files (drop_in.py) in a merge that stopped on conflicts: it never waits for a
# person. RECORD: what was left out. Run in the merging repository.
drop_in() {
  local record=$1 msg=$2
  python3 "$here/drop_in.py" resolve --record "$record"
  [ -z "$(git diff --name-only --diff-filter=U)" ] || return 1
  # Without rerere: it would record these as a person's resolutions and leave the same edits out again, unsaid.
  # "clear" forgets the merge's conflicts: a later git command would record them otherwise.
  # rerere-train.sh skips these merges by the words "our edits dropped onto" in their title.
  git rerere clear
  git "${who[@]}" -c rerere.enabled=false commit -q -m "$msg"
}
# The report's lines on RECORD: each file that lost some of our edits.
left_out_report() {
  python3 "$here/drop_in.py" list --record "$1" | while IFS=$'\t' read -r f how n; do
    case $how in
      deleted) echo "  - $f: deleted there, and our edits of it with it" ;;
      file) echo "  - $f: their whole file" ;;
      *) echo "  - $f: $n of our edits (they changed the same lines)" ;;
    esac
  done
}
# This repository's workflows stay as they are, in a merge that isn't committed yet: the desktop's are for its own
# repository, and GitHub refuses a push of a changed workflow from the run's own token (0.2.68's check-mods.yml stopped
# every run at the push). Only the files at the end count for that, not the desktop's commits behind them.
keep_our_workflows() {
  local dir=.github/workflows theirs f
  theirs=$(git diff --cached --name-only --no-renames "$main_before" -- "$dir" | sort -u)
  [ -n "$theirs" ] || return 0
  while IFS= read -r f; do
    if git cat-file -e "$main_before:$f" 2>/dev/null; then
      git checkout -q "$main_before" -- "$f"
    else
      git rm -qf --cached -- "$f"
      rm -f -- "$f"
    fi
  done <<<"$theirs"
  # (Called where bash doesn't stop on an error: looked at here.)
  if ! git diff --cached --quiet "$main_before" -- "$dir" || ! git diff --quiet "$main_before" -- "$dir"; then
    echo "- **the desktop's changes to workflows could not be left out** (see the log)" >>"$report"
    echo "::error::$dir is not as it was before the merge"
    exit 2
  fi
  echo "- the desktop's changes to workflows, not taken (they run in its own repository):" \
    "$(tr '\n' ' ' <<<"$theirs")" >>"$report"
}
records=${DROP_IN_DIR:-$(mktemp -d)}
mkdir -p "$records"
rm -f "$records"/*.json
msg="Merge upstream ($UPSTREAM_REPO ${up::9}, launcher $DESKTOP) into the Android fork (automatic)"
# Merged and committed; false with conflicts left (or when git could not start it).
merge_desktop() {
  local clean=true
  git "${who[@]}" merge -q --no-ff --no-commit "$up" || clean=false
  [ -f "$(git rev-parse --git-path MERGE_HEAD)" ] || return 1
  keep_our_workflows
  # (Conflicts already resolved, by rerere, are committed below with their own message.)
  $clean || return 1
  git "${who[@]}" commit -q -m "$msg"
}
if [ "$behind" = 0 ]; then
  echo "- Brawl Online: already has $UPSTREAM_REPO ${up::9}" >>"$report"
elif merge_desktop; then
  echo "- Brawl Online: merged $UPSTREAM_REPO ${up::9} ($behind commits), no conflict" >>"$report"
elif [ ! -f "$(git rev-parse --git-path MERGE_HEAD)" ]; then
  # Not a conflict: git could not start the merge at all.
  echo "- **Brawl Online: $UPSTREAM_REPO ${up::9} could not be merged** (see the log)" >>"$report"
  echo "::error::git could not merge $UPSTREAM_REPO ${up::9}"
  exit 2
elif [ -z "$(git diff --name-only --diff-filter=U)" ]; then
  # Every conflict was one resolved before: rerere put its resolution in.
  git "${who[@]}" commit -q --no-edit -m "$msg (conflicts resolved as before: git rerere)"
  echo "- Brawl Online: merged $UPSTREAM_REPO ${up::9} ($behind commits); its conflicts resolved as a person resolved them before (rerere)" >>"$report"
else
  n=$(git diff --name-only --diff-filter=U | grep -c .)
  drop_in "$records/brawlonline.json" "$msg (our edits dropped onto the desktop's files)" ||
    { echo "::error::drop_in.py left conflicts"; exit 2; }
  echo "- Brawl Online: merged $UPSTREAM_REPO ${up::9} ($behind commits); both changed the same places in $n files: the desktop's kept, ours added where both fit" >>"$report"
fi

# 2. EmissaryRecomp
rm -rf emissary
# The whole thing, not --filter=blob:none: git then asks our fork for files only upstream has, and the merge fails (0.2.84).
git clone -q --branch master "https://github.com/$EMISSARY_REPO.git" emissary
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
  elif [ -f .git/MERGE_HEAD ] && drop_in "$records/emissary.json" \
    "Merge upstream master ($EMISSARY_UPSTREAM) into the Android fork for $DESKTOP (automatic; our edits dropped onto theirs)"; then
    echo "- EmissaryRecomp: merged $EMISSARY_UPSTREAM master ${eu::9} ($ebehind commits) into $EMISSARY_REPO master; both changed the same places: theirs kept, ours added where both fit" >>"$report"
    lost=$(left_out_report "$records/emissary.json")
    if [ -n "$lost" ]; then
      { echo "- **EmissaryRecomp: our edits left out, to put back:**"; echo "$lost"; } >>"$report"
      python3 "$here/drop_in.py" patch --record "$records/emissary.json" --out "$records/emissary.patch"
    fi
  else
    echo "- **EmissaryRecomp: $EMISSARY_UPSTREAM master ${eu::9} could not be merged** (see the log)" >>"$report"
    echo "::error::EmissaryRecomp's upstream could not be merged"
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

# What was left out, to put back later (a patch each): .github/android-left-out/<version>/.
left_out=.github/android-left-out/$DESKTOP
dropped=false
aside=false
if [ -f "$records/brawlonline.json" ]; then
  lost=$(left_out_report "$records/brawlonline.json")
  if [ -n "$lost" ]; then
    { echo "- **Brawl Online: our edits left out, to put back:**"; echo "$lost"; } >>"$report"
    mkdir -p "$left_out"
    python3 "$here/drop_in.py" patch --record "$records/brawlonline.json" --out "$left_out/brawlonline.patch"
  fi
fi
if [ -s "$records/emissary.patch" ]; then
  mkdir -p "$left_out"
  cp "$records/emissary.patch" "$left_out/emissary.patch"
fi
if [ -d "$left_out" ]; then
  # What the APK is not made of (the desktop's and iOS's Rust app, the server, the docs) doesn't hold the phones' release.
  if [ -s "$records/emissary.patch" ] ||
    python3 "$here/drop_in.py" list --record "$records/brawlonline.json" | cut -f1 |
    grep -vE '^(launcher/src-tauri/|server/|docs/|\.github/)|\.md$' >/dev/null; then
    dropped=true
  else
    aside=true
    echo "  None of it is in the Android app: the release doesn't wait for it" >>"$report"
  fi
  echo "  Each file's edits: $left_out/ (git apply --3way puts back what still fits)" >>"$report"
  git add "$left_out"
  git "${who[@]}" commit -q -m "Android $DESKTOP: our edits the desktop's changes replaced, as patches (automatic)"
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
  echo "dropped=$dropped"
  echo "aside=$aside"
} >>"$out"
cat "$report"
