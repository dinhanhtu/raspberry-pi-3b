#!/usr/bin/env bash
# Desktop notification when a coding agent finishes a turn or wants input.
#
# omp and pi already notify themselves — they shell out to notify-send once
# their terminal detection lands on the BEL branch (see TUI_NOTIFY_FIX in
# nixos/home/editors/nvim/lua/plugins/toggleterm.lua). Claude Code, agy and
# opencode have no such path, so they call this instead via their own hooks:
#
#   claude    ~/.claude/settings.json               Stop + Notification hooks
#   agy       ~/.gemini/antigravity-cli/settings.json   AfterAgent hook
#   opencode  ~/.config/opencode/plugin/notify.js   session.idle event
#
# Usage: agent-notify.sh <agent> [done|input] [message]
#
# Never fails and never blocks: hook runners wait on this, and a non-zero exit
# from a Claude Code hook is surfaced to the model as an error.

AGENT="${1:-agent}"
STATE="${2:-done}"
MESSAGE="${3:-}"

# Claude Code pipes hook JSON on stdin. Drain it — leaving it unread can leave
# the agent blocked writing into a full pipe.
if [ ! -t 0 ]; then
  STDIN_JSON=$(timeout 1 cat 2>/dev/null || true)
else
  STDIN_JSON=""
fi

PROJECT=$(basename "$PWD")

case "$STATE" in
  input)
    URGENCY="critical"
    ICON="dialog-question"
    SUMMARY="$AGENT needs input"
    ;;
  *)
    URGENCY="normal"
    ICON="dialog-information"
    SUMMARY="$AGENT finished"
    ;;
esac

if [ -z "$MESSAGE" ]; then
  # Claude Code's Notification hook carries the real prompt text in .message.
  if [ -n "$STDIN_JSON" ] && command -v jq >/dev/null 2>&1; then
    MESSAGE=$(printf '%s' "$STDIN_JSON" | jq -r '.message // empty' 2>/dev/null)
  fi
  [ -z "$MESSAGE" ] && MESSAGE="$PROJECT"
fi

notify-send \
  -a "$AGENT" \
  -u "$URGENCY" \
  -i "$ICON" \
  -c "im.received" \
  -t 8000 \
  -h "string:x-canonical-private-synchronous:agent-$AGENT" \
  "$SUMMARY" "$MESSAGE" 2>/dev/null || true

# Set AGENT_NOTIFY_LOG to a path to record every invocation. The agents call
# this from inside their own process, so a log is the only way to confirm a
# hook actually fired without watching the tray.
if [ -n "${AGENT_NOTIFY_LOG:-}" ]; then
  printf '%s\t%s\t%s\t%s\n' "$(date -Is)" "$AGENT" "$STATE" "$MESSAGE" >>"$AGENT_NOTIFY_LOG" 2>/dev/null || true
fi

exit 0
