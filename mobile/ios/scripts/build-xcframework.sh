#!/usr/bin/env bash
set -euo pipefail

# Build Rust blink-ffi static libraries for iOS device & simulator
# and package them into dist/ios/BlinkFFI.xcframework.
#
# Requirements:
#   - Full Xcode installed (`sudo xcode-select -s /Applications/Xcode.app/Contents/Developer`)
#   - Rust targets: aarch64-apple-ios, aarch64-apple-ios-sim

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
cd "$ROOT_DIR"

if ! command -v xcodebuild >/dev/null 2>&1 || ! xcodebuild -version >/dev/null 2>&1; then
  echo "ERROR: Full Xcode is required to build BlinkFFI.xcframework." >&2
  echo "Install Xcode from the App Store, then run:" >&2
  echo "  sudo xcode-select -s /Applications/Xcode.app/Contents/Developer" >&2
  exit 1
fi

rustup target add aarch64-apple-ios aarch64-apple-ios-sim >/dev/null

echo ">> Building blink-ffi (aarch64-apple-ios, release)"
cargo build --release -p blink-ffi --target aarch64-apple-ios

echo ">> Building blink-ffi (aarch64-apple-ios-sim, release)"
cargo build --release -p blink-ffi --target aarch64-apple-ios-sim

HEADERS_DIR="$ROOT_DIR/target/ios-headers"
rm -rf "$HEADERS_DIR" "$ROOT_DIR/dist/ios/BlinkFFI.xcframework"
mkdir -p "$HEADERS_DIR" "$ROOT_DIR/dist/ios"

cp "$ROOT_DIR/mobile/ios/generated/blink_ffiFFI.h" "$HEADERS_DIR/blink_ffiFFI.h"
cp "$ROOT_DIR/mobile/ios/generated/blink_ffiFFI.modulemap" "$HEADERS_DIR/module.modulemap"

echo ">> Creating dist/ios/BlinkFFI.xcframework"
xcodebuild -create-xcframework \
  -library "$ROOT_DIR/target/aarch64-apple-ios/release/libblink_ffi.a" \
  -headers "$HEADERS_DIR" \
  -library "$ROOT_DIR/target/aarch64-apple-ios-sim/release/libblink_ffi.a" \
  -headers "$HEADERS_DIR" \
  -output "$ROOT_DIR/dist/ios/BlinkFFI.xcframework"

echo "Built $ROOT_DIR/dist/ios/BlinkFFI.xcframework"
