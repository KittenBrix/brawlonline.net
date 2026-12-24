#!/usr/bin/env bash
# Teaches git rerere how merges already in the history resolved their conflicts (as git's contrib/rerere-train.sh):
# each merge is made again, rerere records its conflicts, and the merge commit's own files are recorded as their
# resolutions. update.sh runs it over the branch's recent merges before merging upstream, so a conflict a person
# resolved by hand once (KittenBrix's merge of an upstream release, say) resolves itself the next time it comes up.
#
#   .github/auto-update/rerere-train.sh <merge commit>...      (in a clean checkout; it comes back to where it was)
set -u
start=$(git symbolic-ref -q --short HEAD || git rev-parse HEAD)
git config rerere.enabled true
learned=0
for m in "$@"; do
  p2=$(git rev-parse -q --verify "$m^2") || continue
  # The robot's own (update.sh's drop_in): it left edits out where they conflicted, which is nothing to learn.
  case $(git log -1 --format=%s "$m") in *"our edits dropped onto"*) continue ;; esac
  git checkout -q --detach "$m^1" || continue
  if git -c user.name=train -c user.email=train@localhost merge -q --no-ff --no-edit "$p2" >/dev/null 2>&1; then
    :
  else
    files=$(git diff --name-only --diff-filter=U | grep -c .)
    git rerere >/dev/null 2>&1
    git checkout -q "$m" -- . 2>/dev/null
    git rerere >/dev/null 2>&1
    [ "$files" -gt 0 ] && { echo "rerere: learned $files file(s) from $(git log -1 --format='%h %s' "$m" | cut -c1-100)"; learned=$((learned + files)); }
  fi
  git reset -q --hard
done
git checkout -q "$start"
echo "rerere: $learned resolution(s) learned from $# merge(s)"
