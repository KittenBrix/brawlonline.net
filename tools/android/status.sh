#!/usr/bin/env bash
# Where the Android app is now, from GitHub and the desktop's feed (nothing here goes stale): the desktop's version,
# the phones' release, main's android.lock, the queue, the robot's last runs and EmissaryRecomp. Needs gh (REST only).
#   bash tools/android/status.sh
set -uo pipefail
R=${REPO:-KittenBrix/brawlonline.net}
E=${EMISSARY:-KittenBrix/EmissaryRecomp}
K=${EMISSARY_UPSTREAM:-kalomaze/EmissaryRecomp}
FEED=https://brawlonline.net/updates/launcher/latest.yml

desktop=$(curl -fsSL "$FEED" 2>/dev/null | sed -n 's/^version:[[:space:]]*\([0-9.]*\).*/\1/p' | head -1)
echo "desktop (feed):      ${desktop:-unread}"
gh api "repos/$R/releases?per_page=20" --jq '
  [.[] | select(.tag_name|startswith("android-v"))] as $a
  | ([$a[] | select(.prerelease|not)][0]) as $r
  | "phones (released):   \($r.tag_name)  \($r.published_at)",
    ($a[0] | select(.prerelease and .published_at > $r.published_at)
      | "waiting (prerelease): \(.tag_name), phones get it once android-promote.yml runs")'
lock=$(gh api "repos/$R/contents/android.lock?ref=main" --jq .content | base64 -d)
app=$(jq -r .appVersion <<<"$lock"); emi=$(jq -r .emissary.commit <<<"$lock")
echo "main android.lock:   appVersion $app, EmissaryRecomp ${emi::9}"
queue=$(gh api "repos/$R/branches?per_page=100" --jq '[.[].name | select(test("^[0-9]+\\.[0-9]+\\.[0-9]+x$"))] | sort_by(split(".")|map(tonumber? // 0)) | last // empty')
if [ -n "$queue" ]; then
  gh api "repos/$R/compare/main...$queue" --jq "\"queue ($queue):        \(.ahead_by) commit(s) not on main\" , (.commits[] | \"  - \(.sha[:9]) \(.commit.message|split(\"\n\")[0][:100])\")"
fi
echo "robot (android-auto-release), last runs:"
gh api "repos/$R/actions/workflows/android-auto-release.yml/runs?per_page=3" --jq '.workflow_runs[] | "  \(.created_at) \(.event) \(.status) \(.conclusion // "-") \(.html_url)"'
echo "builds (android.yml), last runs:"
gh api "repos/$R/actions/workflows/android.yml/runs?per_page=3" --jq '.workflow_runs[] | "  \(.created_at) \(.head_branch) \(.status) \(.conclusion // "-")"'
gh api "repos/$R/actions/workflows/android-desktop-watch.yml/runs?per_page=5" --jq '"watcher running:     \([.workflow_runs[] | select(.status=="in_progress")] | length > 0)"'
master=$(gh api "repos/$E/commits/master" --jq .sha)
echo "EmissaryRecomp:      master ${master::9} (lock ${emi::9}$([ "$master" = "$emi" ] && echo ", same"))"
kal=$(git ls-remote "https://github.com/$K.git" refs/heads/master 2>/dev/null | cut -c1-9)
echo "  kalomaze master:   ${kal:-unread} (the robot merges it into the next release)"
