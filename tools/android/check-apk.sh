#!/usr/bin/env bash
# Checks a released APK before its link is sent: SHA256SUMS, a valid zip, package, versionCode and signing key, and
# that it installs over the newest release (same package and key, higher versionCode).
#   bash tools/android/check-apk.sh android-v0.2.58                       (KittenBrix/brawlonline.net)
#   REPO=lanehdh1-lab/brawlonline.netmobile bash tools/android/check-apk.sh mobile-test-suggestions
# Needs gh, unzip and apksigner+aapt2 (Android build-tools) or python's androguard (pip install androguard colorama).
set -euo pipefail
TAG=${1:?tag}
R=${REPO:-KittenBrix/brawlonline.net}
RELEASE_KEY=dae386f976c6b7ceca49898a784f37fb0f8610c7568fc2452664ddb008d10612  # net.brawlonline.emissary
TEST_KEY=8987eca6af02b7bda5dfad93513d56b5c9af60432e8721ef31c7a701d4f33ea5     # net.brawlonline.emissary.test
dir=$(mktemp -d); trap 'rm -rf "$dir"' EXIT
apk=$(gh api "repos/$R/releases/tags/$TAG" --jq '.assets[].name | select(endswith("arm64.apk"))' | head -1)
[ -n "$apk" ] || { echo "FAIL: $TAG has no arm64 APK"; exit 1; }
for f in "$apk" SHA256SUMS; do  # (REST and plain downloads: Claude Code sessions have no GraphQL, which gh release uses)
  curl -fsSL -o "$dir/$f" "https://github.com/$R/releases/download/$TAG/$f"
done
(cd "$dir" && grep -E "[ *]$apk\$" SHA256SUMS | sha256sum -c --quiet) && echo "ok   checksum"
unzip -tq "$dir/$apk" > /dev/null && echo "ok   valid zip"
info() {
  if command -v aapt2 >/dev/null && command -v apksigner >/dev/null; then
    aapt2 dump badging "$1" | sed -n "s/^package: name='\([^']*\)' versionCode='\([^']*\)'.*/\1 \2/p"
    apksigner verify --print-certs "$1" | sed -n 's/.*SHA-256 digest: //p' | head -1
  else
    python3 - "$1" <<'PY'
import sys, hashlib, logging
logging.disable(logging.CRITICAL)
from loguru import logger; logger.remove()
from androguard.core.apk import APK
a = APK(sys.argv[1])
print(a.get_package(), a.get_androidversion_code())
der = (a.get_certificates_der_v3() or a.get_certificates_der_v2() or [a.get_certificate_der(n) for n in a.get_signature_names()])[0]
print(hashlib.sha256(der).hexdigest())
PY
  fi
}
out=$(info "$dir/$apk" 2>/dev/null)
read -r pkg code <<<"$(head -1 <<<"$out")"; key=$(tail -1 <<<"$out")
case "$pkg:$key" in
  net.brawlonline.emissary:$RELEASE_KEY|net.brawlonline.emissary.test:$TEST_KEY) echo "ok   $pkg signed with its key (${key::8}), versionCode $code";;
  *) echo "FAIL: $pkg signed with ${key::8}, not its key"; exit 1;;
esac
if [ "$pkg" = net.brawlonline.emissary ]; then
  prev=$(gh api "repos/$R/releases?per_page=20" --jq "[.[] | select(.tag_name|startswith(\"android-v\")) | select(.prerelease|not) | select(.tag_name != \"$TAG\")][0].tag_name")
  v=${prev#android-v}; n=${v#*-}; [ "$n" = "$v" ] && n=0; v=${v%%-*}
  IFS=. read -r a b c <<<"$v"; pcode=$((a*1000000 + b*10000 + c*100 + n))
  [ "$code" -gt "$pcode" ] && echo "ok   installs over $prev ($pcode)" || { echo "FAIL: versionCode $code is not above $prev's $pcode"; exit 1; }
fi
echo "link: https://github.com/$R/releases/download/$TAG/$apk"
