#!/usr/bin/env bash
# The upstream commit a Brawl Online desktop release was built from (docs/android-hooks-updater.md), so the Android
# build merges exactly that release and not upstream main, which is often ahead of it.
#
#   .github/auto-update/release-commit.sh 0.2.45      -> prints the commit id; details on stderr
#
# Upstream's versions are VERSION_MINOR.<client.yml run number - VERSION_FIRST_RUN> (its client.yml), so release
# 0.2.N is client.yml's run number VERSION_FIRST_RUN + N, and that run's head_sha is the release's commit. Read from
# GitHub's public API (GH_TOKEN, when set, only raises the rate limit). Fails (exit 1) rather than guess: a version of
# another minor than client.yml's current one, a run that isn't there, or one that isn't a push to main (a run
# "finishing" another one by hand, whose version is an input the API doesn't show).
set -euo pipefail
version=${1:?desktop version}
repo=${UPSTREAM_REPO:-sarahkittyy/brawlonline.net}
[[ "$version" =~ ^([0-9]+\.[0-9]+)\.([0-9]+)$ ]] || { echo "not a version: $version" >&2; exit 1; }
minor=${BASH_REMATCH[1]}
patch=${BASH_REMATCH[2]}

api() {
  local auth=()
  [ -n "${GH_TOKEN:-}" ] && auth=(-H "Authorization: Bearer $GH_TOKEN")
  curl -fsSL --retry 3 "${auth[@]}" -H "Accept: application/vnd.github+json" "https://api.github.com/repos/$repo/$1"
}

workflow=$(api "contents/.github/workflows/client.yml" | jq -r .content | base64 -d)
wf_minor=$(sed -n 's/^ *VERSION_MINOR: *"\{0,1\}\([0-9.]*\)"\{0,1\} *$/\1/p' <<<"$workflow" | head -1)
first=$(sed -n 's/^ *VERSION_FIRST_RUN: *"\{0,1\}\([0-9]*\)"\{0,1\} *$/\1/p' <<<"$workflow" | head -1)
[[ -n "$wf_minor" && -n "$first" ]] || { echo "client.yml's VERSION_MINOR / VERSION_FIRST_RUN not found" >&2; exit 1; }
[ "$minor" = "$wf_minor" ] ||
  { echo "$version is not of client.yml's current minor version $wf_minor: its run can't be worked out" >&2; exit 1; }
want=$((first + patch))

# Runs come newest first; the one numbered `want` is within the newest few hundred.
for page in $(seq 1 10); do
  runs=$(api "actions/workflows/client.yml/runs?per_page=100&page=$page")
  run=$(jq -c --argjson n "$want" '.workflow_runs[] | select(.run_number == $n)' <<<"$runs" | head -1)
  if [ -n "$run" ]; then
    sha=$(jq -r .head_sha <<<"$run")
    event=$(jq -r .event <<<"$run")
    branch=$(jq -r .head_branch <<<"$run")
    echo "desktop $version = $repo client.yml run #$want ($event on $branch, $(jq -r .conclusion <<<"$run")): ${sha::9}" >&2
    if [ "$event" != push ] || [ "$branch" != main ]; then
      echo "run #$want is not a push to main: not taken as $version's commit" >&2
      exit 1
    fi
    echo "$sha"
    exit 0
  fi
  [ "$(jq '.workflow_runs | length' <<<"$runs")" -gt 0 ] || break
  oldest=$(jq '[.workflow_runs[].run_number] | min' <<<"$runs")
  [ "$oldest" -gt "$want" ] || break
done
echo "client.yml run #$want (desktop $version) not found on $repo" >&2
exit 1
