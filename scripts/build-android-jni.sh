#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

echo ">> 1/2 Regenerating Kotlin & Swift UniFFI bindings..."
cargo run -p xtask -- gen-bindings

echo ">> 2/2 Building libblink_ffi.so for Android ABIs via cargo-ndk..."
if ! command -v cargo-ndk >/dev/null 2>&1; then
  echo "Error: cargo-ndk is not installed. Run: cargo install cargo-ndk" >&2
  exit 1
fi

mkdir -p mobile/android/app/src/main/jniLibs
cargo ndk \
  --platform 26 \
  -t arm64-v8a \
  -t armeabi-v7a \
  -t x86_64 \
  -o mobile/android/app/src/main/jniLibs \
  build -p blink-ffi --lib --release

echo "Done! JNI libraries are ready under mobile/android/app/src/main/jniLibs/"
