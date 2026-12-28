#!/usr/bin/env bash
# Whether EmissaryRecomp has a version phones don't have yet, for the robot (android-desktop-watch.yml asks every 5
# minutes, android-auto-release.yml builds it). Prints "v0.7.41 3": the version (EMISSARY_UPSTREAM's newest v* tag)
# and the build number its Android release gets (android-v<DESKTOP>-3); prints nothing when there is nothing to build,
# and why on stderr.
#
# Only while phones are on DESKTOP, the desktop's newest version: a desktop release takes EmissaryRecomp's newest with it,
# and goes first. A prerelease of DESKTOP that has the version already waits for Android promote.
#
#   DESKTOP=0.2.77 EMISSARY_UPSTREAM=kalomaze/EmissaryRecomp GITHUB_REPOSITORY=KittenBrix/brawlonline.net \
#     .github/auto-update/emissary-new.sh
#
# Needs gh. RELEASES and TAGS (files: GitHub's releases list, git ls-remote --tags' output) stand in for the network
# (emissary-new_test.sh).
set -euo pipefail
: "${DESKTOP:?}" "${EMISSARY_UPSTREAM:?}"
say() { echo "emissary: $*" >&2; }
releases=$(if [ -n "${RELEASES:-}" ]; then cat "$RELEASES"; else gh api "repos/${GITHUB_REPOSITORY:?}/releases?per_page=100"; fi)
tags=$(if [ -n "${TAGS:-}" ]; then cat "$TAGS"; else git ls-remote --tags --refs "https://github.com/$EMISSARY_UPSTREAM.git" 'v*'; fi)
newest=$(sed -nE 's,.*refs/tags/v([0-9]+\.[0-9]+\.[0-9]+)$,\1,p' <<<"$tags" | sort -V | tail -1)
[ -n "$newest" ] || { say "no v* tag in $EMISSARY_UPSTREAM"; exit 0; }

# Every Android release: tag, prerelease, its EmissaryRecomp pack's version (- when it has none). Newest first.
list=$(jq -r '.[] | select(.draft | not) | select(.tag_name | test("^android-v[0-9.]+(-[0-9]+)?$")) |
  [.tag_name, .prerelease, ([.assets[].name | capture("^EmissaryRecomp-v(?<v>[0-9.]+)-Android-arm64\\.zip$").v][0] // "-")] | @tsv' <<<"$releases")
read -r released _ have <<<"$(awk '$2 == "false"' <<<"$list" | head -1)" || true
of=${released#android-v}
if [ "${of%%-*}" != "$DESKTOP" ]; then
  say "phones have ${released:-nothing}, the desktop is on $DESKTOP: that goes first"
  exit 0
fi
at_least() { [ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | tail -1)" = "$1" ]; }
[ "$have" != - ] || { say "$released has no pack to compare"; exit 0; }
if at_least "$have" "$newest"; then
  say "phones have v$have, the newest is v$newest: nothing to do"
  exit 0
fi
while read -r tag pre pack; do
  [ "$pre" = true ] && [ "$pack" != - ] || continue
  case $tag in "android-v$DESKTOP" | "android-v$DESKTOP-"*) ;; *) continue ;; esac
  if at_least "$pack" "$newest"; then
    say "$tag has v$pack already and waits for Android promote"
    exit 0
  fi
done <<<"$list"
# The next number no release of this version has, a draft or a test build included.
last=$(jq -r '.[].tag_name' <<<"$releases" | sed -nE "s/^android-v${DESKTOP//./\\.}(-([0-9]+))?\$/0\2/p" | sort -n | tail -1)
n=$((10#${last:-0} + 1))
[ "$n" -le 99 ] || { say "no build number left for $DESKTOP"; exit 0; }
say "phones have v$have, v$newest is out: android-v$DESKTOP-$n"
echo "v$newest $n"
