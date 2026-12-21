#!/usr/bin/env bash
# Tells a person about the Android robot: a release that needs them (android-auto-release.yml, android.yml), one that
# is fixed, one that went out to phones (android-promote.yml). Issues are off on KittenBrix/brawlonline.net, so a red
# run alone told nobody (0.2.63 waited 2.5 hours on a type error). Each channel is optional; every one set is used:
#
#   ANDROID_ROBOT_WEBHOOK   a Discord or Slack incoming webhook URL (secret): the message posted to that channel
#   ANDROID_ROBOT_NTFY      an ntfy topic URL, e.g. https://ntfy.sh/<a long random name> (secret: the name is the
#                           password): a push to every phone subscribed to it in the ntfy app
#   ISSUE_TITLE             with issues on in the repository: that open issue is commented on, or opened ("needs");
#                           closed with the message ("fixed")
#
#   .github/auto-update/notify.sh <needs|fixed|released|heads-up> "<title>" <body.md> [<link>]
#
# heads-up: android-preflight.yml's early warning (the next release will need a person); it leaves the issue alone.
#
# Without any channel it says so as a warning and exits 0: a message that can't be sent never fails a release.
# Needs GH_TOKEN and GITHUB_REPOSITORY for the issue.
set -uo pipefail
kind=${1:?needs|fixed|released|heads-up}
title=${2:?title}
body_file=${3:?body file}
link=${4:-}
body=$(cat "$body_file" 2>/dev/null || true)
[ -z "$link" ] || body=$(printf '%s\n\n%s' "$body" "$link")
sent=0

case $kind in
  needs) icon="🔴"; tags="red_circle" ;;
  fixed) icon="🟢"; tags="green_circle" ;;
  released) icon="📱"; tags="iphone" ;;
  heads-up) icon="🟡"; tags="warning" ;;
  *) echo "notify.sh: kind is needs, fixed, released or heads-up, not $kind" >&2; exit 2 ;;
esac

if [ -n "${ANDROID_ROBOT_WEBHOOK:-}" ]; then
  # Discord reads "content" (2,000 characters at most), Slack "text"; each ignores the other.
  msg=$(printf '%s **%s**\n%s' "$icon" "$title" "$body" | head -c 1900)
  if jq -n --arg m "$msg" '{content: $m, text: $m}' |
    curl -fsS --retry 3 -o /dev/null -H 'Content-Type: application/json' --data-binary @- "$ANDROID_ROBOT_WEBHOOK"; then
    echo "notify: posted to the webhook"
    sent=$((sent + 1))
  else
    echo "::warning::notify: the webhook refused the message"
  fi
fi

if [ -n "${ANDROID_ROBOT_NTFY:-}" ]; then
  # ntfy: the title in a header (ASCII there), the body as the message, a tap opens the link.
  args=(-H "Title: $(printf '%s' "$title" | tr -cd '[:print:]')" -H "Tags: $tags")
  [ "$kind" != needs ] || args+=(-H "Priority: high")
  [ -z "$link" ] || args+=(-H "Click: $link")
  if printf '%s' "$body" | head -c 3500 | curl -fsS --retry 3 -o /dev/null "${args[@]}" --data-binary @- "$ANDROID_ROBOT_NTFY"; then
    echo "notify: pushed to ntfy"
    sent=$((sent + 1))
  else
    echo "::warning::notify: ntfy refused the message"
  fi
fi

if [ "$kind" != heads-up ] && [ -n "${ISSUE_TITLE:-}" ] && [ -n "${GITHUB_REPOSITORY:-}" ] &&
  [ "$(gh api "repos/$GITHUB_REPOSITORY" --jq .has_issues 2>/dev/null)" = true ]; then
  issue=$(gh issue list --repo "$GITHUB_REPOSITORY" --state open --search "\"$ISSUE_TITLE\" in:title" \
    --json number -q '.[0].number // ""' 2>/dev/null)
  tmp=$(mktemp)
  printf '%s\n' "$body" >"$tmp"
  if [ "$kind" = needs ]; then
    if [ -n "$issue" ]; then
      gh issue comment "$issue" --repo "$GITHUB_REPOSITORY" --body-file "$tmp" >/dev/null && sent=$((sent + 1))
    else
      gh issue create --repo "$GITHUB_REPOSITORY" --title "$ISSUE_TITLE" --body-file "$tmp" >/dev/null && sent=$((sent + 1))
    fi
  elif [ -n "$issue" ]; then
    gh issue close "$issue" --repo "$GITHUB_REPOSITORY" --comment "$(cat "$tmp")" >/dev/null && sent=$((sent + 1))
  fi
  rm -f "$tmp"
fi

if [ "$sent" = 0 ]; then
  echo "::warning::notify: no channel set (secret ANDROID_ROBOT_WEBHOOK or ANDROID_ROBOT_NTFY, or issues on): \"$title\" told no one"
fi
exit 0
