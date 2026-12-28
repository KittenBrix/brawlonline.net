#!/usr/bin/env bash
# What an Android auto-release run is made of (android-auto-release.yml), as one short id: when a run with the same id
# already failed, nothing it would merge or check has changed since, and it fails the same way again. The robot then
# stops at once rather than merge, type-check and fail every 10 minutes (desktop 0.2.63, Dec 19: 16 identical failed
# runs in 2.5 hours, until a person fixed main).
#
# The id covers everything the run reads:
#   - DESKTOP, the desktop version, and the upstream commit it was built from (release-commit.sh)
#   - main (HEAD of this checkout), where the run starts, and GITHUB_SHA, the robot's own workflow and scripts
#   - QUEUE's head, the queued Android changes (queue.sh), when the branch exists
#   - EmissaryRecomp: EMISSARY_REPO's master and EMISSARY_UPSTREAM's master (update.sh step 2), or the version of it
#     this run is for (EMISSARY_UPSTREAM_REF, a tag's full ref)
# A person's fix lands in one of them (main, the queue, EmissaryRecomp), so the next run after it builds again.
#
#   DESKTOP=0.2.63 QUEUE=0.2.62x UPSTREAM_REPO=sarahkittyy/brawlonline.net EMISSARY_UPSTREAM=kalomaze/EmissaryRecomp \
#     .github/auto-update/fingerprint.sh
#
# UPSTREAM_MAIN=1: upstream's main instead of DESKTOP's commit (android-preflight.yml). In a checkout of main
# (android.lock names EMISSARY_REPO). Prints the parts; writes fingerprint, upstream_sha and
# upstream_why to GITHUB_OUTPUT. An upstream commit that can't be found is "unknown" in the id (update.sh then stops
# on it with its own report), so a run after the lookup works again has another id.
set -euo pipefail
: "${DESKTOP:?}" "${UPSTREAM_REPO:?}" "${EMISSARY_UPSTREAM:?}"
out=${GITHUB_OUTPUT:-/dev/null}
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)

head_of() { # repository URL, ref: the commit, or "none"
  local sha
  sha=$(git ls-remote "$1" "$2" 2>/dev/null | awk 'NR == 1 {print $1}')
  echo "${sha:-none}"
}

main=$(git rev-parse HEAD)
why=$(mktemp)
if [ "${UPSTREAM_MAIN:-0}" = 1 ]; then
  # android-preflight.yml: upstream's main, before it is a release.
  upstream=$(head_of "https://github.com/$UPSTREAM_REPO.git" refs/heads/main)
  echo "$UPSTREAM_REPO main ${upstream::9}" >"$why"
  [ "$upstream" != none ] || upstream=unknown
elif upstream=$(UPSTREAM_REPO="$UPSTREAM_REPO" bash "$here/release-commit.sh" "$DESKTOP" 2>"$why"); then
  :
else
  upstream=unknown
fi
emissary_repo=$(jq -er .emissary.repo android.lock)
emissary=$(head_of "https://github.com/$emissary_repo.git" refs/heads/master)
emissary_up=$(head_of "https://github.com/$EMISSARY_UPSTREAM.git" "${EMISSARY_UPSTREAM_REF:-refs/heads/master}")
queue=none
if [ -n "${QUEUE:-}" ] && [ "$QUEUE" != none ]; then
  queue=$(head_of origin "refs/heads/$QUEUE")
fi

parts="desktop=$DESKTOP upstream=$upstream main=$main robot=${GITHUB_SHA:-local} queue=${QUEUE:-none}@$queue"
parts="$parts emissary=$emissary_repo@$emissary emissary_upstream=$EMISSARY_UPSTREAM@$emissary_up"
fingerprint=$(printf '%s' "$parts" | sha256sum | cut -c1-16)
tr ' ' '\n' <<<"$parts"
echo "fingerprint=$fingerprint"
{
  echo "fingerprint=$fingerprint"
  echo "upstream_sha=$upstream"
  echo "upstream_why=$(tr '\n' ' ' <"$why")"
} >>"$out"
rm -f "$why"
