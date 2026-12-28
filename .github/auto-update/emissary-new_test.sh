#!/usr/bin/env bash
# emissary-new.sh on made-up releases and tags. Run by hand: bash .github/auto-update/emissary-new_test.sh
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
export RELEASES=$dir/releases TAGS=$dir/tags EMISSARY_UPSTREAM=x/y
failed=0
rel() { # tag, prerelease, pack version or "", draft
  jq -n --arg t "$1" --argjson p "$2" --arg v "$3" --argjson d "${4:-false}" '{tag_name: $t, prerelease: $p, draft: $d,
    assets: (if $v == "" then [] else [{name: "EmissaryRecomp-v\($v)-Android-arm64.zip"}, {name: "SHA256SUMS"}] end)}'
}
tags() { for t in "$@"; do printf '1\trefs/tags/%s\n' "$t"; done >"$TAGS"; }
expect() { # what, wanted; the releases on stdin
  jq -s . >"$RELEASES"
  got=$(DESKTOP=0.2.77 bash "$here/emissary-new.sh" 2>/dev/null)
  if [ "$got" = "$2" ]; then echo "ok: $1"; else echo "FAILED: $1: '$got', not '$2'"; failed=1; fi
}
tags v0.7.9 v0.7.40 v0.7.39
{ rel android-v0.2.77 false 0.7.40; } | expect "phones have the newest" ""
tags v0.7.9 v0.7.40 v0.7.41 nightly v0.7.42-rc1
{ rel android-v0.2.77 false 0.7.40; } | expect "a new one: build 1" "v0.7.41 1"
{ rel tauri-android-v0.2.77-9 true ""; rel android-v0.2.77-2 true 0.7.40; rel android-v0.2.77-1 true 0.7.40
  rel android-v0.2.77 false 0.7.40; } | expect "after the test builds" "v0.7.41 3"
{ rel android-v0.2.77-9 true "" true; rel android-v0.2.77 false 0.7.40; } | expect "a draft has its number" "v0.7.41 10"
{ rel android-v0.2.77-1 true 0.7.41; rel android-v0.2.77 false 0.7.40; } | expect "a prerelease has it and waits" ""
{ rel android-v0.2.77-1 false 0.7.41; rel android-v0.2.77 false 0.7.40; } | expect "released already" ""
{ rel android-v0.2.76 false 0.7.40; } | expect "a desktop release goes first" ""
{ rel android-v0.2.77-1 true 0.7.41; rel android-v0.2.76 false 0.7.40; } | expect "a desktop release being tested" ""
{ rel ios-v0.2.77 false ""; } | expect "no Android release" ""
echo '[]' >"$RELEASES"
exit "$failed"
