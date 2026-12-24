#!/usr/bin/env bash
# update.sh's keep_our_workflows: a merge that adds, changes, deletes and conflicts in workflows leaves ours as they are,
# with and without another conflict open. Run by hand: bash .github/auto-update/keep_workflows_test.sh
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
eval "$(sed -n '/^keep_our_workflows() {/,/^}/p' "$here/update.sh")"
for conflict in no yes; do
  t=$(mktemp -d); cd "$t"; report=$t/.git/report
  git init -q .; git config user.name t; git config user.email t@t
  w=.github/workflows; mkdir -p $w
  for f in same changed gone both ourgone; do echo base >$w/$f.yml; done
  echo base >code; git add -A; git commit -qm base; git branch theirs
  echo ours >$w/both.yml; echo ours >$w/ours.yml; git rm -q $w/ourgone.yml
  [ $conflict = no ] || echo ours >code
  git add -A; git commit -qm ours; main_before=$(git rev-parse HEAD)
  git checkout -q theirs
  echo theirs >$w/changed.yml; echo theirs >$w/both.yml; echo theirs >$w/new.yml; echo theirs >$w/ourgone.yml
  git rm -q $w/gone.yml; echo theirs >code; echo theirs >code2; git add -A; git commit -qm theirs
  git checkout -q "$main_before"
  git merge -q --no-ff --no-commit theirs >/dev/null 2>&1 || true
  if keep_our_workflows; then :; fi
  git diff --cached --quiet "$main_before" -- $w || { echo "FAIL ($conflict): the workflows changed"; exit 1; }
  [ "$(ls $w | tr '\n' ' ')" = "both.yml changed.yml gone.yml ours.yml same.yml " ] || { echo "FAIL ($conflict): $(ls $w)"; exit 1; }
  open=$(git diff --name-only --diff-filter=U)
  [ "$open" = "$([ $conflict = no ] || echo code)" ] || { echo "FAIL ($conflict): open conflicts: $open"; exit 1; }
  [ "$(cat code2)" = theirs ] || { echo "FAIL ($conflict): the rest of the merge is lost"; exit 1; }
  cd /; rm -rf "$t"
done
echo OK
