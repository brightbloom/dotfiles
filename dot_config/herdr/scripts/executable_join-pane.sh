#!/bin/sh
# Pick a tab and move the focused pane into it, like tmux's join-pane.
# Enter splits side by side, ctrl-s splits stacked.
set -eu

# Popups start with a minimal PATH that lacks Homebrew, where fzf lives.
PATH="/opt/homebrew/bin:$PATH"

herdr="${HERDR_BIN_PATH:-herdr}"
pane="${HERDR_ACTIVE_PANE_ID:?run from a herdr keybinding}"
current_tab="${HERDR_ACTIVE_TAB_ID:?run from a herdr keybinding}"

workspaces=$("$herdr" workspace list | jq -c '[.result.workspaces[] | {key: .workspace_id, value: .label}] | from_entries')

choice=$("$herdr" tab list | jq -r --arg cur "$current_tab" --argjson ws "$workspaces" '
  .result.tabs
  | group_by(.workspace_id)[]
  | to_entries[]
  | select(.value.tab_id != $cur)
  | "\(.value.tab_id)\t\($ws[.value.workspace_id])  \(.key + 1): \(.value.label)  (\(.value.pane_count) panes)"' |
  fzf --delimiter='\t' --with-nth=2 --expect=ctrl-s \
      --header='enter: side by side   ctrl-s: stacked') || exit 0

key=$(printf '%s\n' "$choice" | sed -n 1p)
tab=$(printf '%s\n' "$choice" | sed -n 2p | cut -f1)
[ -n "$tab" ] || exit 0

if [ "$key" = ctrl-s ]; then split=down; else split=right; fi

"$herdr" pane move "$pane" --tab "$tab" --split "$split" --focus >/dev/null
