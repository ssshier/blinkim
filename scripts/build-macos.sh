#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

cargo build --locked --release -p blink
pkg_id="$(cargo pkgid -p blink)"
version="${pkg_id##*#}"
app="dist/BlinkIM.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m 755 "${CARGO_TARGET_DIR:-target}/release/blink" "$app/Contents/MacOS/BlinkIM"

# Center the 824 px tile on a 1024 px transparent canvas for the Dock.
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
icons="$work/BlinkIM.iconset"
mkdir "$icons"
sed 's/viewBox="0 0 512 512"/viewBox="-62 -62 636 636"/' assets/blinkim-icon.svg > "$work/icon.svg"
sips -s format png "$work/icon.svg" --out "$work/icon.png" >/dev/null
for size in 16 32 128 256 512; do
    double=$((size * 2))
    sips -z "$size" "$size" "$work/icon.png" --out "$icons/icon_${size}x${size}.png" >/dev/null
    sips -z "$double" "$double" "$work/icon.png" --out "$icons/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/BlinkIM.icns"

cat >"$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key><string>BlinkIM</string>
    <key>CFBundleName</key><string>BlinkIM</string>
    <key>CFBundleIconFile</key><string>BlinkIM.icns</string>
    <key>CFBundleIdentifier</key><string>dev.blinkim.macos</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>$version</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSLocalNetworkUsageDescription</key>
    <string>BlinkIM uses the local network to discover devices and exchange messages and files.</string>
    <key>NSBonjourServices</key><array><string>_blinkim._udp</string></array>
</dict>
</plist>
PLIST

plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict --verbose "$app"
echo "Built $app"
