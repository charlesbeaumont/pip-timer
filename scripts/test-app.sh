#!/usr/bin/env bash
# Build Pip Check, a copy of the app with its own name and data, and let it
# drive its own menu, window and prompts. Pip itself is not touched.
#
# Usage: scripts/test-app.sh [folder for pictures of the window]
# Requires: pnpm install in app

set -euo pipefail
cd "$(dirname "$0")/../app"

export PIP_SNAPSHOTS="${1:-}"
[[ -n "$PIP_SNAPSHOTS" ]] || unset PIP_SNAPSHOTS
LOG="$(mktemp)"
trap 'rm -f "$LOG"' EXIT

pnpm run check >"$LOG" 2>&1 || { cat "$LOG"; exit 1; }
APP="target/debug/bundle/macos/Pip Check.app/Contents/MacOS/pip"

rm -rf "$HOME/Library/Application Support/Pip Check"
defaults delete com.charlesbeaumont.PipCheck >/dev/null 2>&1 || true

"$APP"
"$APP" crash
sqlite3 "$HOME/Library/Application Support/Pip Check/pip.sqlite" \
  "SELECT count(*) FROM entries WHERE deleted = 0 AND ended_at IS NULL" | grep -qx 0 \
  && echo "  ok    quitting stops the timer" || { echo "  FAIL  quitting stops the timer"; exit 1; }
echo
echo "All passed"
