#!/bin/sh
# Ask before closing the focused pane. Runs in a popup from a herdr keybinding.
set -eu

herdr="${HERDR_BIN_PATH:-herdr}"
pane="${HERDR_ACTIVE_PANE_ID:?run from a herdr keybinding}"

printf 'Close this pane? [y/N] '
stty -icanon -echo
answer=$(dd bs=1 count=1 2>/dev/null)
stty icanon echo
printf '\n'

case "$answer" in
  y|Y) "$herdr" pane close "$pane" >/dev/null ;;
esac
