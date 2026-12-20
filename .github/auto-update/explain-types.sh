#!/usr/bin/env bash
# The launcher's type errors after the robot's merge (android-auto-release.yml), each with what likely caused it, so a
# person starts from the upstream commit and not from the compiler's line (desktop 0.2.63: the Android-only
# project_punch.ts returned an object without the "pack" field that upstream's a66ad1f2 added to the type; the report
# said only "type errors").
#
#   ERRORS=<tsc errors after the merge> BASE_ERRORS=<tsc errors on main, optional> FROM=<merge base> TO=<upstream commit> \
#     .github/auto-update/explain-types.sh            (prints markdown; in the merged checkout)
#
# For each error (tsc's "file(line,col): error TSnnnn: message", file relative to launcher/):
#   - on main already (the same file, code and message in BASE_ERRORS): not this release's doing
#   - else the file: the Android fork's own (not in upstream at TO), or upstream's; and the upstream commits FROM..TO that
#     changed it, or that added or removed a name the message mentions (a property, an export, a member)
set -euo pipefail
: "${ERRORS:?}" "${FROM:?}" "${TO:?}"
base_errors=${BASE_ERRORS:-/dev/null}
[ -f "$base_errors" ] || base_errors=/dev/null
max=${MAX_ERRORS:-15}

key() { sed -E 's/\([0-9]+,[0-9]+\)//'; } # an error without its line and column: the same error after lines moved
title() { git log -1 --format='%h %an: %s' "$1" | sed -E 's/\. .*//' | cut -c1-140; }

# The names a message is about: quoted identifiers ('pack', 'Foo'), and the fields one of its object types has and
# another hasn't ('{ a: string; } is not assignable to { a: string; pack: ... }' -> pack).
names() {
  local msg=$1
  {
    grep -oE "'[A-Za-z_\$][A-Za-z0-9_\$]*'" <<<"$msg" | tr -d "'"
    # Each quoted type's fields, one line per type, then the fields not in every type.
    grep -oE "'[^']*\{[^']*'" <<<"$msg" | while IFS= read -r t; do
      grep -oE '[A-Za-z_$][A-Za-z0-9_$]*\??:' <<<"$t" | tr -d '?:' | sort -u | tr '\n' ' '
      echo
    done | awk '{ for (i = 1; i <= NF; i++) n[$i]++ } END { for (f in n) if (n[f] < NR) print f }'
  } | grep -vxE 'string|number|boolean|null|undefined|any|unknown|void|never|object|true|false|Promise|Array|Record' |
    awk 'length($0) > 2' | sort -u | head -6
}

total=$(grep -cE 'error TS' "$ERRORS" || true)
[ "$total" -gt 0 ] || exit 0
new=0
old=0
out=$(mktemp)
while IFS= read -r line; do
  file=${line%%(*}
  msg=${line#*: error }
  if grep -qxF "$(key <<<"$line")" <(key <"$base_errors"); then
    old=$((old + 1))
    continue
  fi
  new=$((new + 1))
  [ "$new" -le "$max" ] || continue
  path="launcher/$file"
  {
    echo "- \`${line%%: error*}\`: ${msg:0:300}"
    if git cat-file -e "$TO:$path" 2>/dev/null; then
      changed=$(git log --format=%h "$FROM..$TO" -- "$path" | head -3)
      if [ -n "$changed" ]; then
        echo "  - upstream's file, changed by this release in:"
        for c in $changed; do echo "    - $(title "$c")"; done
      else
        echo "  - upstream's file, not changed by this release: what it uses changed (below), or the fork's edits in it"
      fi
    else
      echo "  - the Android fork's own file: it uses something this release changed"
    fi
    seen=""
    found=$(names "$msg" || true)
    if [ -z "$found" ]; then
      # A message without names ("Expected 2 arguments, but got 1"): the name tsc points at in the source.
      pos=${line#*(}; pos=${pos%%)*}
      src=$(sed -n "${pos%%,*}p" "launcher/$file" 2>/dev/null | cut -c"${pos##*,}"- || true)
      found=$(grep -oE '^[^A-Za-z_$]*[A-Za-z_$][A-Za-z0-9_$]*' <<<"$src" | grep -oE '[A-Za-z_$][A-Za-z0-9_$]*$' |
        awk 'length($0) > 2' || true)
    fi
    for n in $found; do
      # Oldest first: the commit that brought the name in (or took it out) says most.
      for c in $(git log --reverse --format=%h -G"\\b$n\\b" "$FROM..$TO" -- launcher/src | head -2); do
        case " $seen " in *" $c "*) continue ;; esac
        seen="$seen $c"
        echo "  - \`$n\` changed upstream in: $(title "$c")"
      done
    done
  } >>"$out"
done < <(grep -E 'error TS' "$ERRORS")

echo "**$new type error(s) from this release**$([ "$old" = 0 ] || echo ", and $old already on main before it (not this release's)"):"
echo
cat "$out"
[ "$new" -le "$max" ] || echo "- … and $((new - max)) more (the step's log has them all)"
[ "$new" -gt 0 ] || echo "- none: every error is on main already; main needs the fix, not this merge"
rm -f "$out"
