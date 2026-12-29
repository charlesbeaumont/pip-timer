#!/usr/bin/env bash
# Run the Swift app's own logic (menu actions, prompts, totals, editing) against a
# throwaway database, in a bundle of its own so Pip's settings are not touched.
#
# Usage: scripts/test-app-swift.sh

set -euo pipefail
cd "$(dirname "$0")/.."

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
APP="$WORK/PipTests.app/Contents"
mkdir -p "$APP/MacOS"
cat >"$APP/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
  <key>CFBundleIdentifier</key><string>com.charlesbeaumont.PipTests</string>
  <key>CFBundleExecutable</key><string>PipTests</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>LSUIElement</key><true/>
</dict></plist>
PLIST

SOURCES=()
for file in Sources/*.swift Sources/Sync/*.swift; do
  [[ "$file" == Sources/main.swift ]] || SOURCES+=("$file")
done
xcrun -sdk macosx swiftc -swift-version 5 "${SOURCES[@]}" Tests/App/main.swift -o "$APP/MacOS/PipTests"
codesign -fs - "$WORK/PipTests.app" 2>/dev/null

PIP_TEST_DIR="$WORK" "$APP/MacOS/PipTests"
