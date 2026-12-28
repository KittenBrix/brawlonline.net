#!/usr/bin/env bash
# What goes around Dolphin in the app (settings.gradle's :dolphin-host), out of EmissaryRecomp: the module as the older
# Android app has it (its process, the screen that starts a game, the controllers' set-up), and the two classes of that app
# which the module calls by name. Not committed here. scripts/gradle-dolphin.sh runs it.
# EMISSARY_RECOMP_DIR: a clone that has the commit, instead of fetching it from GitHub.
set -euo pipefail
# (Not android.lock's: the module takes a game's own settings (its CONFIG extra) from this commit on.)
repo=KittenBrix/EmissaryRecomp commit=9888045e65581afcc126c87145bc68ff4c100fb6
project=$(cd "$(dirname "$0")/.." && pwd)
out=$project/build/dolphin-host
android=wiicompiled/android
app=$android/app/src/main/java/net/brawlonline/emissary
if [ -n "${EMISSARY_RECOMP_DIR:-}" ]; then
  git=(git -C "$EMISSARY_RECOMP_DIR")
else
  cache=$project/build/emissary-recomp.git
  git=(git -C "$cache")
  [ -d "$cache" ] || { git init -q --bare "$cache"; "${git[@]}" remote add origin "${EMISSARY_RECOMP_URL:-https://github.com/$repo.git}"; }
  "${git[@]}" cat-file -e "$commit" 2>/dev/null || "${git[@]}" fetch -q --depth 1 --filter=blob:none origin "$commit"
fi
rm -rf "$out"
mkdir -p "$out"
"${git[@]}" archive "$commit" "$android/dolphin-host" | tar -x -C "$out" --strip-components 3
java=$out/src/main/java/net/brawlonline/emissary
"${git[@]}" archive "$commit" "$app/NetworkWatch.java" "$app/MenuButton.java" | tar -x -C "$java" --strip-components 9
cat > "$java/Online.java" <<'JAVA'
package net.brawlonline.emissary;

import android.content.Context;

import java.io.File;

/** The one thing NetworkWatch asks of the older app's class: Dolphin's User folder (DolphinEngineActivity.kt useFolder). */
final class Online {
    private Online() {}

    static File userDir(Context c) {
        return new File(c.getFilesDir(), "data/User");
    }
}
JAVA
echo "staged $(find "$out" -name '*.java' | wc -l | tr -d ' ') Java files of $repo $commit in $out"
