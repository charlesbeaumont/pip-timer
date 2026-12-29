#!/usr/bin/env bash
# Run the multi-device sync tests against a local copy of the Worker.
# Nothing here touches the real cloud database or Pip's own data.
#
# Usage: scripts/test-sync.sh [swift|rust]   (default: rust, the code in app/)
# Requires: pnpm install in cloud/sync-worker

set -euo pipefail
cd "$(dirname "$0")/.."

export WRANGLER_SEND_METRICS=false
WORK="$(mktemp -d)"
PORT="${PORT:-8797}"
CLIENT="${1:-rust}"
D1="./node_modules/.bin/wrangler d1 execute pip-sync --local --persist-to $WORK/d1"

(cd cloud/sync-worker && $D1 --file schema.sql >"$WORK/log" 2>&1) || { cat "$WORK/log"; exit 1; }
(cd cloud/sync-worker && exec ./node_modules/.bin/wrangler dev --persist-to "$WORK/d1" --port "$PORT" --var PIP_TOKEN:local-test) >"$WORK/worker.log" 2>&1 &
WORKER=$!
trap 'kill $WORKER 2>/dev/null; wait $WORKER 2>/dev/null || true; rm -rf "$WORK"' EXIT

if [[ "$CLIENT" == swift ]]; then
  xcrun -sdk macosx swiftc -O -swift-version 5 Sources/Category.swift Sources/StatusItemRenderer.swift Sources/Sync/*.swift Tests/Sync/main.swift -o "$WORK/test-sync"
  TEST=("$WORK/test-sync")
else
  TEST=(cargo test --quiet --release --manifest-path app/Cargo.toml -p pip-core --test sync -- --include-ignored --nocapture --test-threads=1)
  cargo test --quiet --release --manifest-path app/Cargo.toml -p pip-core --test sync --no-run
fi

for _ in $(seq 60); do
  curl -s -o /dev/null "http://localhost:$PORT/sync" && break
  sleep 0.5
done
curl -s -o /dev/null "http://localhost:$PORT/sync" || { cat "$WORK/worker.log"; exit 1; }

PIP_TEST_URL="http://localhost:$PORT" PIP_TEST_TOKEN=local-test PIP_TEST_DIR="$WORK" \
PIP_TEST_WIPE="cd '$PWD/cloud/sync-worker' && $D1 --command 'DELETE FROM entries; DELETE FROM categories'" \
  "${TEST[@]}"
