#!/usr/bin/env bash
# How long the desktop's release has been out: "3h40m since the desktop's 0.2.63", for the robot's report and
# Android promote's summary and message (how long phones waited). Read from the desktop's update feed (FEED,
# electron-builder's latest.yml: version and releaseDate); prints nothing when the feed is on another version, has
# no date, or can't be read. Never fails.
#
#   FEED=https://brawlonline.net/updates/launcher/latest.yml .github/auto-update/desktop-age.sh 0.2.63
set -u
want=${1:?version}
feed=$(curl -fsSL --retry 2 --max-time 20 "${FEED:-https://brawlonline.net/updates/launcher/latest.yml}" 2>/dev/null) || exit 0
field() { sed -n "s/^$1:[[:space:]]*[\"']\{0,1\}\([^\"']*\)[\"']\{0,1\}[[:space:]]*\$/\1/p" <<<"$feed" | head -1; }
[ "$(field version)" = "$want" ] || exit 0
released=$(date -d "$(field releaseDate)" +%s 2>/dev/null) || exit 0
mins=$(( ($(date +%s) - released) / 60 ))
[ "$mins" -ge 0 ] || exit 0
if [ "$mins" -ge 1440 ]; then
  age="$((mins / 1440))d$(((mins % 1440) / 60))h"
else
  age="$((mins / 60))h$((mins % 60))m"
fi
echo "$age since the desktop's $want"
exit 0
