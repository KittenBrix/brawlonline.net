#!/usr/bin/env bash
# The Java that goes with Emissary's library ("host": "android-sdl"), out of EmissaryRecomp at android.lock's commit:
# SDL's, which must be of the SDL in libmain.so, and the touch controls, whose native names are fixed to their class.
# Not committed here. Gradle runs it (app/build.gradle.kts):
#   scripts/stage-sdl.sh <empty folder for the sources>
# EMISSARY_RECOMP_DIR: a clone that has the commit, instead of fetching it from GitHub.
set -euo pipefail
out=$1
project=$(cd "$(dirname "$0")/.." && pwd)
lock=$project/../../../../../android.lock
read -r repo commit < <(python3 -c 'import json,sys; e=json.load(open(sys.argv[1]))["emissary"]; print(e["repo"], e["commit"])' "$lock")
[[ $commit =~ ^[0-9a-f]{40}$ ]] || { echo "android.lock: $commit is not a full commit id" >&2; exit 1; }
java=wiicompiled/android/app/src/main/java
paths=("$java/org/libsdl/app" "$java/net/brawlonline/emissary/TouchControls.java")
if [ -n "${EMISSARY_RECOMP_DIR:-}" ]; then
  git=(git -C "$EMISSARY_RECOMP_DIR")
else
  # Kept between builds. Only the files asked for are downloaded, not the repository's.
  cache=$project/build/emissary-recomp.git
  git=(git -C "$cache")
  [ -d "$cache" ] || { git init -q --bare "$cache"; "${git[@]}" remote add origin "${EMISSARY_RECOMP_URL:-https://github.com/$repo.git}"; }
  "${git[@]}" cat-file -e "$commit" 2>/dev/null || "${git[@]}" fetch -q --depth 1 --filter=blob:none origin "$commit"
fi
mkdir -p "$out"
# (A commit id names its files' contents, so there is nothing else to check.)
"${git[@]}" archive "$commit" "${paths[@]}" | tar -x -C "$out" --strip-components 6
echo "staged $(find "$out" -name '*.java' | wc -l | tr -d ' ') Java files of $repo $commit"
