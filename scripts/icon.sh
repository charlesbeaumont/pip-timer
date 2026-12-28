#!/bin/bash
# Redraws the app icon and docs/icon.png. Pass another variant from icon-pip.swift to change the colours.
set -euo pipefail
cd "$(dirname "$0")/.."

variant="${1:-1-bengara-shironeri}"
out=Resources/Assets.xcassets/AppIcon.appiconset
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

swift scripts/icon-pip.swift "$tmp" "$variant"
png="$tmp/$variant.png"
for s in 16 32 128 256 512; do
    sips -z $s $s "$png" --out "$out/icon_${s}x${s}.png" >/dev/null
    sips -z $((s * 2)) $((s * 2)) "$png" --out "$out/icon_${s}x${s}@2x.png" >/dev/null
done
sips -z 512 512 "$png" --out docs/icon.png >/dev/null
