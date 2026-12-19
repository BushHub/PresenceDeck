#!/usr/bin/env bash
# Measures idle memory and CPU of a PresenceDeck build on Linux and macOS.
#
#   scripts/measure-idle.sh <path to the app binary>
#
# Five cases: window open, window closed to the tray after being open, a
# start in the tray only (--minimized), the tray panel opened by a second
# launch with --panel, and the panel closed again the same way. Memory is the sum over the app and
# its webview processes: private memory on Linux (like the Memory column of
# the Windows Task Manager), resident memory on macOS. CPU is the average over the sample period, in percent of one core.
# The result is printed and, in GitHub Actions, added to the job summary.
#
# Closing the window needs a window manager with wmctrl on Linux, and
# Accessibility access for osascript on macOS. Without them that case is
# reported as n/a.

set -euo pipefail

BIN=${1:?usage: measure-idle.sh <app binary>}
WARMUP=${WARMUP:-15}
SAMPLE=${SAMPLE:-30}
OS=$(uname -s)
APP_PID=

tree_pids() {
  local pids=$1 queue=$1 next
  while [ -n "$queue" ]; do
    next=$(for p in $queue; do pgrep -P "$p" || true; done | tr '\n' ' ')
    pids="$pids $next"
    queue=$next
  done
  # WebKit on macOS runs the web content in XPC services started by launchd,
  # so they are not children of the app. On a clean runner they are ours.
  if [ "$OS" = Darwin ]; then
    pids="$pids $(pgrep -f 'com.apple.WebKit' | tr '\n' ' ' || true)"
  fi
  echo "$pids" | tr ' ' '\n' | grep -E '^[0-9]+$' | sort -u | tr '\n' ' '
}

memory_kib() {
  local total=0 kib p
  for p in $(tree_pids "$APP_PID"); do
    if [ "$OS" = Linux ]; then
      kib=$(awk '/^Private_(Clean|Dirty):/ {s += $2} END {print s + 0}' "/proc/$p/smaps_rollup" 2>/dev/null || echo 0)
    else
      kib=$(ps -o rss= -p "$p" 2>/dev/null | tr -d ' ' || echo 0)
    fi
    total=$((total + ${kib:-0}))
  done
  echo "$total"
}

# CPU time of each process in the tree, as "pid milliseconds" lines.
cpu_ms() {
  local p ms
  for p in $(tree_pids "$APP_PID"); do
    if [ "$OS" = Linux ]; then
      ms=$(awk -v hz="$(getconf CLK_TCK)" '{print int(($14 + $15) * 1000 / hz)}' "/proc/$p/stat" 2>/dev/null || true)
    else
      # macOS prints [[hh:]mm:]ss.cc
      ms=$(ps -o time= -p "$p" 2>/dev/null | awk -F: '{s = 0; for (i = 1; i <= NF; i++) s = s * 60 + $i; print int(s * 1000)}' || true)
    fi
    [ -n "$ms" ] && echo "$p $ms"
  done
}

process_count() {
  tree_pids "$APP_PID" | wc -w | tr -d ' '
}

ROWS=()

measure() {
  local label=$1 before after mem cpu count
  before=$(cpu_ms)
  sleep "$SAMPLE"
  after=$(cpu_ms)
  mem=$(memory_kib)
  count=$(process_count)
  # Only processes alive at both ends of the sample are counted.
  cpu=$(printf '%s\n--\n%s\n' "$before" "$after" | awk -v s="$SAMPLE" '
    $0 == "--" {second = 1; next}
    !second {start[$1] = $2; next}
    ($1 in start) {d += $2 - start[$1]}
    END {printf "%.2f", d / (s * 10)}')
  ROWS+=("| $label | $(awk -v k="$mem" 'BEGIN {printf "%.1f", k / 1024}') MB | $cpu % | $count |")
}

close_window() {
  if [ "$OS" = Linux ]; then
    wmctrl -c PresenceDeck
  else
    osascript -e 'tell application "System Events" to set frontmost of process "presencedeck" to true' \
      -e 'delay 1' \
      -e 'tell application "System Events" to keystroke "w" using command down'
  fi
}

start_app() {
  "$BIN" "$@" >/dev/null 2>&1 &
  APP_PID=$!
  sleep "$WARMUP"
}

stop_app() {
  kill "$APP_PID" 2>/dev/null || true
  wait "$APP_PID" 2>/dev/null || true
  sleep 2
}

trap stop_app EXIT

start_app
measure "Window open"
OPEN_COUNT=$(process_count)
close_window >/dev/null 2>&1 || true
sleep "$WARMUP"
# The webview processes end with the window, so a closed window shows up as
# fewer processes. Otherwise closing did not work on this machine.
if [ "$(process_count)" -lt "$OPEN_COUNT" ]; then
  measure "Window closed to tray"
else
  ROWS+=("| Window closed to tray | n/a | n/a | n/a |")
fi
stop_app

# A second launch hands --panel to the running app and exits. If it keeps
# running instead, it is stopped so it does not count.
toggle_panel() {
  "$BIN" --panel >/dev/null 2>&1 &
  local second=$!
  sleep 5
  kill "$second" 2>/dev/null || true
  sleep "$WARMUP"
}

start_app --minimized
measure "Started in tray"
toggle_panel
measure "Tray panel open"
toggle_panel
measure "Tray panel closed"
stop_app

REPORT=$(
  echo "### Idle usage: $OS"
  echo
  if [ "$OS" = Linux ]; then METRIC="Private memory"; else METRIC="Resident memory"; fi
  echo "| Case | $METRIC | CPU | Processes |"
  echo "| --- | --- | --- | --- |"
  printf '%s\n' "${ROWS[@]}"
)
echo "$REPORT"
if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
  echo "$REPORT" >> "$GITHUB_STEP_SUMMARY"
fi
