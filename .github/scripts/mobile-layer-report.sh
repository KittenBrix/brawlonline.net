#!/usr/bin/env bash
# Seam report by area (docs/mobile-backends.md section 2.5). For the files changed since the upstream commit this
# fork last merged: upstream files EDITED (each can conflict with an upstream release) and files ADDED (fork-only,
# no conflict unless upstream adds the same name), counted per area, with the largest edits listed. Line endings
# are ignored when counting. Unlike android-layer-report.sh (the old app's robot, unchanged) nothing is excluded
# as "Android-only": the areas are the measure.
#
#   .github/scripts/mobile-layer-report.sh [UPSTREAM_REF [FORK_REF]]   (defaults upstream/main and HEAD)
#   e.g. .github/scripts/mobile-layer-report.sh 41240e362 7a93f390a
set -euo pipefail
up=${1:-upstream/main}
head=${2:-HEAD}
base=$(git merge-base "$head" "$up")
areas=("launcher/src-tauri" "launcher/src and package.json" "everything else")
area_of() {
  case "$1" in
    launcher/src-tauri/*) echo 0 ;;
    launcher/src/*|launcher/package.json|package.json) echo 1 ;;
    *) echo 2 ;;
  esac
}
ef=(0 0 0); el=(0 0 0); af=(0 0 0); al=(0 0 0); df=(0 0 0)
top=""
while IFS=$'\t' read -r st add del file; do
  [ "$add" = "-" ] && continue   # binary
  a=$(area_of "$file")
  case "$st" in
    M) real=$(git diff --ignore-cr-at-eol --numstat "$base" "$head" -- "$file" | awk '{print $1 + $2}')
       real=${real:-0}
       [ "$real" -eq 0 ] && continue   # line endings only
       ef[$a]=$((ef[a] + 1)); el[$a]=$((el[a] + real))
       top+=$(printf '%5s  %s' "$real" "$file")$'\n' ;;
    A) af[$a]=$((af[a] + 1)); al[$a]=$((al[a] + add)) ;;
    D) df[$a]=$((df[a] + 1)) ;;
  esac
done < <(git diff --numstat --diff-filter=MAD "$base" "$head" | while IFS=$'\t' read -r add del file; do
  st=$(git diff --name-status --diff-filter=MAD "$base" "$head" -- "$file" | cut -f1 | head -1)
  printf '%s\t%s\t%s\t%s\n' "$st" "$add" "$del" "$file"
done)
echo "Upstream base: $(git log -1 --format='%h %cs' "$base")   compared with: $(git log -1 --format='%h %cs' "$head")"
echo
echo "Upstream files EDITED (lines changed, line endings aside)"
printf '%-32s %6s %7s\n' Area Files Lines
for i in 0 1 2; do printf '%-32s %6s %7s\n' "${areas[$i]}" "${ef[$i]}" "${el[$i]}"; done
echo
echo "Fork-only files ADDED (no conflict unless upstream adds the same name)"
printf '%-32s %6s %7s\n' Area Files Lines
for i in 0 1 2; do printf '%-32s %6s %7s\n' "${areas[$i]}" "${af[$i]}" "${al[$i]}"; done
echo
echo "Upstream files DELETED by the fork: ${df[0]} in launcher/src-tauri, ${df[1]} in launcher/src, ${df[2]} elsewhere"
echo
echo "Largest edits in launcher/ (lines):"
echo "$top" | grep -E '  launcher/(src-tauri|src|package\.json)' | sort -rn | head -10
