#!/bin/bash

# Read JSON input
input=$(cat)

# Extract key information
model=$(echo "$input" | jq -r '.model.display_name // "Claude"')
cwd=$(echo "$input" | jq -r '.cwd // ""')
session_name=$(echo "$input" | jq -r '.session_name // ""')
git_worktree=$(echo "$input" | jq -r '.workspace.git_worktree // ""')
thinking_enabled=$(echo "$input" | jq -r '.thinking.enabled // false')

# Get current directory basename
dir_name=$(basename "$cwd")

# Current git branch, if cwd is inside a repo (skip optional locks to avoid contention)
git_branch=$(git -C "$cwd" --no-optional-locks branch --show-current 2>/dev/null)

# Color palette (256-color codes chosen for contrast on both light and dark
# backgrounds -- mid-range 60-150 and 170-220, avoiding near-black/near-white).
COLOR_DIR="\033[38;5;38m"       # cyan
COLOR_BRANCH="\033[38;5;71m"    # green
COLOR_WORKTREE="\033[38;5;173m" # muted orange
COLOR_SESSION="\033[38;5;140m"  # purple
COLOR_MODEL="\033[38;5;109m"    # muted gray-blue
COLOR_THINKING="\033[38;5;222m" # warm yellow
COLOR_CTX_OK="\033[38;5;109m"   # muted gray-blue (matches model, calm state)
COLOR_CTX_WARN="\033[38;5;173m" # muted orange
COLOR_CTX_LOW="\033[38;5;167m"  # muted red
COLOR_TIME="\033[38;5;102m"     # dim gray
COLOR_SEP="\033[38;5;102m"      # dim gray
RESET="\033[0m"

# Build status line components
components=()

# Directory
components+=("$(printf "${COLOR_DIR}%s${RESET}" "$dir_name")")

# Git branch
if [ -n "$git_branch" ]; then
  components+=("$(printf "${COLOR_BRANCH} %s${RESET}" "$git_branch")")
fi

# Git worktree if in one
if [ -n "$git_worktree" ]; then
  components+=("$(printf "${COLOR_WORKTREE}%s${RESET}" "$git_worktree")")
fi

# Session name if set
if [ -n "$session_name" ]; then
  components+=("$(printf "${COLOR_SESSION}[%s]${RESET}" "$session_name")")
fi

# Model name
components+=("$(printf "${COLOR_MODEL}%s${RESET}" "$model")")

# Extended thinking indicator
if [ "$thinking_enabled" = "true" ]; then
  components+=("$(printf "${COLOR_THINKING}\xf0\x9f\x92\xa1${RESET}")")
fi

# Context usage (if available)
remaining=$(echo "$input" | jq -r '.context_window.remaining_percentage // empty')
if [ -n "$remaining" ]; then
  # Color code based on remaining context
  if (( $(echo "$remaining < 20" | bc -l) )); then
    color="$COLOR_CTX_LOW"
  elif (( $(echo "$remaining < 50" | bc -l) )); then
    color="$COLOR_CTX_WARN"
  else
    color="$COLOR_CTX_OK"
  fi
  components+=("$(printf "${color}ctx:%.0f%%${RESET}" "$remaining")")
fi

# Time
components+=("$(printf "${COLOR_TIME}%s${RESET}" "$(date +%H:%M:%S)")")

# Join components with separator
separator=" $(printf "${COLOR_SEP}│${RESET}") "
output=""
for i in "${!components[@]}"; do
  if [ $i -eq 0 ]; then
    output="${components[$i]}"
  else
    output="$output$separator${components[$i]}"
  fi
done

echo "$output"
