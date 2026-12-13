# Click-to-move and drag-select on the command line.
# Button-event tracking (1002, SGR encoding 1006) is on only while zle edits a line, so zsh
# receives left press, drag motion and release. A wheel tick or a press above the command
# line turns reporting off until the next keypress. During that time herdr handles the
# mouse itself (scrollback, output selection). The first wheel tick goes to zsh and is dropped.
# Tabs and double-width characters count as one cell.

autoload -Uz add-zle-hook-widget

# 1 while the mouse is handed back to the terminal
typeset -gi _mc_off
# Screen row/col of buffer offset 0, measured at the last press
typeset -gi _mc_row0 _mc_col0
# Buffer offset of the last press, anchor for drag selection
typeset -gi _mc_anchor

_mc_enable()  { print -n '\e[?1002h\e[?1006h' }
_mc_disable() { print -n '\e[?1006l\e[?1002l' }

_mc_line_init()   { _mc_off=0; _mc_enable }
_mc_line_finish() { _mc_disable }
# Any widget other than the mouse handler ends a handoff
_mc_pre_redraw() {
  if (( _mc_off )) && [[ $LASTWIDGET != _mc_event ]]; then
    _mc_off=0
    _mc_enable
  fi
}
add-zle-hook-widget line-init _mc_line_init
add-zle-hook-widget line-finish _mc_line_finish
add-zle-hook-widget line-pre-redraw _mc_pre_redraw

_mc_handoff() { _mc_off=1; _mc_disable }

# Redraw with the cursor at offset 0 and ask where it is (reply is ESC [ row ; col R)
_mc_locate_start() {
  local pos
  local -i saved=$CURSOR
  CURSOR=0
  zle -R
  print -n '\e[6n' >/dev/tty
  read -rs -d R -t 0.5 pos </dev/tty
  local -i ok=$?
  CURSOR=saved
  (( ok == 0 )) || return 1
  # Mouse reports queued ahead of the reply end up in pos too, so parse after the last ESC [
  local -a start=( ${(s:;:)${pos##*\[}} )
  _mc_row0=start[1]
  _mc_col0=start[2]
}

# Buffer offset under screen position $1=row $2=col, in REPLY
_mc_offset_at() {
  local -i row=$1 col=$2 r=_mc_row0 c=_mc_col0 i
  REPLY=$#BUFFER
  for (( i = 0; i < $#BUFFER; i++ )); do
    if (( r > row || (r == row && c >= col) )); then
      REPLY=$i
      # Click past the end of a line selects its newline, not the next line's first character
      if (( r > row && i > 0 )) && [[ $BUFFER[i] == $'\n' ]]; then
        REPLY=$(( i - 1 ))
      fi
      return
    fi
    if [[ $BUFFER[i+1] == $'\n' ]]; then
      (( r++, c = 1 ))
    else
      (( c++ ))
      (( c > COLUMNS )) && (( r++, c = 1 ))
    fi
  done
}

# SGR report after the bound ESC [ < prefix is "<button>;<col>;<row>" plus M (press/motion) or m (release)
_mc_event() {
  local seq ch
  while read -rsk1 -t 0.1 ch; do
    seq+=$ch
    [[ $ch == [Mm] ]] && break
  done
  local -a f=( ${(s:;:)seq%[Mm]} )
  local -i btn=f[1] col=f[2] row=f[3]

  if (( btn & 64 )); then
    _mc_handoff
    return 0
  fi
  # Left button only (low bits 0), and releases leave the selection in place
  (( btn & 3 )) && return 0
  [[ $seq == *M ]] || return 0

  if (( btn & 32 )); then
    _mc_offset_at $row $col
    MARK=_mc_anchor
    CURSOR=REPLY
    REGION_ACTIVE=1
  else
    _mc_locate_start || return 0
    if (( row < _mc_row0 )); then
      _mc_handoff
      return 0
    fi
    _mc_offset_at $row $col
    CURSOR=REPLY
    _mc_anchor=REPLY
    REGION_ACTIVE=0
  fi
}
zle -N _mc_event
bindkey '\e[<' _mc_event
