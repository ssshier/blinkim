#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

# Default to arm64-v8a (~99% of modern Android devices) to keep APK size minimal.
# Pass `--all-abis` or set `ANDROID_ABIS=arm64-v8a,armeabi-v7a,x86_64` when needed.
ABIS_CSV="${ANDROID_ABIS:-arm64-v8a}"
if [[ "${1:-}" == "--all-abis" ]]; then
  ABIS_CSV="arm64-v8a,armeabi-v7a,x86_64"
fi

IFS=',' read -r -a ABIS <<< "$ABIS_CSV"
TARGET_ARGS=()
for abi in "${ABIS[@]}"; do
  abi="$(echo "$abi" | xargs)"
  [[ -n "$abi" ]] && TARGET_ARGS+=(-t "$abi")
done

if [[ ${#TARGET_ARGS[@]} -eq 0 ]]; then
  echo "Error: no valid ABIs specified (ANDROID_ABIS='$ABIS_CSV')" >&2
  exit 1
fi

echo ">> 1/2 Regenerating Kotlin & Swift UniFFI bindings..."
cargo run -p xtask -- gen-bindings

echo ">> 2/2 Building libblink_ffi.so for Android ABIs (${ABIS_CSV}) via cargo-ndk..."
if ! command -v cargo-ndk >/dev/null 2>&1; then
  echo "Error: cargo-ndk is not installed. Run: cargo install cargo-ndk" >&2
  exit 1
fi

JNI_DIR="mobile/android/app/src/main/jniLibs"
mkdir -p "$JNI_DIR"
# Remove stale ABI folders that are not part of the active build set.
for existing in arm64-v8a armeabi-v7a x86_64 x86; do
  if [[ ",${ABIS_CSV}," != *",${existing},"* && -d "${JNI_DIR}/${existing}" ]]; then
    rm -rf "${JNI_DIR}/${existing}"
  fi
done

cargo ndk \
  --platform 26 \
  "${TARGET_ARGS[@]}" \
  -o "$JNI_DIR" \
  build -p blink-ffi --lib --release

echo "Done! JNI libraries (${ABIS_CSV}) are ready under ${JNI_DIR}/"
