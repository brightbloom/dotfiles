#!/bin/sh
# Flip a two-pane tab between side-by-side and stacked, like tmux's
# next-layout between even-horizontal and even-vertical.
set -eu

herdr="${HERDR_BIN_PATH:-herdr}"
pane="${HERDR_ACTIVE_PANE_ID:?run from a herdr keybinding}"

layout=$("$herdr" pane layout --pane "$pane")
count=$(printf '%s' "$layout" | jq '.result.layout.panes | length')
[ "$count" -eq 2 ] || exit 0

tab=$(printf '%s' "$layout" | jq -r '.result.layout.tab_id')
first=$(printf '%s' "$layout" | jq -r '.result.layout.panes[0].pane_id')
second=$(printf '%s' "$layout" | jq -r '.result.layout.panes[1].pane_id')
direction=$(printf '%s' "$layout" | jq -r '.result.layout.splits[0].direction')

if [ "$direction" = right ]; then next=down; else next=right; fi

# pane.move rejects moves within one tab (reason "same_tab"), so the second
# pane goes out to a scratch tab and back. herdr closes the emptied scratch tab.
"$herdr" pane move "$second" --new-tab --no-focus >/dev/null
"$herdr" pane move "$second" --tab "$tab" --target-pane "$first" --split "$next" --no-focus >/dev/null
