#!/usr/bin/env bash
set -euo pipefail

# BlinkIM Cross-Platform End-to-End Verification & Live Interop Script
#
# Modes:
#   Default (--ci): Runs all automated E2E verification stages across:
#     1. Rust Workspace (check-loc, check-bindings, full-workspace clippy, 112 unit + multi-node QUIC E2E tests)
#     2. Android (pure JVM Controller unit tests + Debug APK assembly)
#     3. iOS (unsigned Simulator build-for-testing, plus unit tests when a simulator runtime is available)
#
#   --live: After automated checks (or with --skip-*), launches available local
#     Desktop + Android Emulator + iOS Simulator instances for live LAN interop testing
#     (pairing, E2EE chat, group epoch rotation, TOTP SelfCluster sync, Quick Drop).

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

RUN_RUST=1
RUN_ANDROID=1
RUN_IOS=1
LIVE_MODE=0
IOS_RUN_TESTS=0

usage() {
    cat <<'EOF'
Usage: ./scripts/e2e-cross-platform.sh [options]

Options:
  --skip-rust        Skip Rust CI + multi-node QUIC E2E suite
  --skip-android     Skip Android unit tests + Debug APK build
  --skip-ios         Skip iOS unsigned Simulator build-for-testing
  --ios-test         Run iOS Simulator XCTest (requires booted/available iOS Simulator runtime)
  --live             After checks, launch Desktop + connected Android Emulator + booted iOS Simulator
  -h, --help         Show this help message
EOF
}

for arg in "$@"; do
    case "$arg" in
        --skip-rust) RUN_RUST=0 ;;
        --skip-android) RUN_ANDROID=0 ;;
        --skip-ios) RUN_IOS=0 ;;
        --ios-test) IOS_RUN_TESTS=1 ;;
        --live) LIVE_MODE=1 ;;
        -h|--help) usage; exit 0 ;;
        *)
            echo "[e2e] Unknown argument: $arg" >&2
            usage
            exit 1
            ;;
    esac
done

# Ensure Cargo toolchain is on PATH (works in normal shells and sandboxed runners)
resolve_user_home() {
    if [[ -d "$HOME/.cargo/bin" ]]; then
        echo "$HOME"
        return 0
    fi
    local owner
    owner=$(stat -f '%Su' "$ROOT_DIR" 2>/dev/null || id -un)
    if [[ -d "/Users/$owner/.cargo/bin" ]]; then
        echo "/Users/$owner"
        return 0
    fi
    echo "$HOME"
}
USER_HOME="$(resolve_user_home)"
if [[ -d "$USER_HOME/.cargo/bin" ]]; then
    export PATH="$USER_HOME/.cargo/bin:$PATH"
fi
export CARGO_HOME="${CARGO_HOME:-$USER_HOME/.cargo}"
export RUSTUP_HOME="${RUSTUP_HOME:-$USER_HOME/.rustup}"

# Auto-detect JDK 17+ for Android Gradle if JAVA_HOME is not set
detect_java_home() {
    if [[ -n "${JAVA_HOME:-}" && -x "$JAVA_HOME/bin/java" ]]; then
        return 0
    fi
    local candidates=(
        "/Applications/Android Studio.app/Contents/jbr/Contents/Home"
        "/Library/Java/JavaVirtualMachines/temurin-17.jdk/Contents/Home"
        "/opt/homebrew/opt/openjdk@17/libexec/openjdk.jdk/Contents/Home"
    )
    for c in "${candidates[@]}"; do
        if [[ -x "$c/bin/java" ]]; then
            export JAVA_HOME="$c"
            export PATH="$JAVA_HOME/bin:$PATH"
            return 0
        fi
    done
    if command -v java >/dev/null 2>&1; then
        return 0
    fi
    return 1
}

# Auto-detect Android SDK
detect_android_sdk() {
    if [[ -n "${ANDROID_HOME:-}" && -d "$ANDROID_HOME" ]]; then
        export ANDROID_SDK_ROOT="${ANDROID_SDK_ROOT:-$ANDROID_HOME}"
        export PATH="$ANDROID_HOME/platform-tools:$PATH"
        return 0
    fi
    local default_sdk="$HOME/Library/Android/sdk"
    if [[ -d "$default_sdk" ]]; then
        export ANDROID_HOME="$default_sdk"
        export ANDROID_SDK_ROOT="$default_sdk"
        export PATH="$ANDROID_HOME/platform-tools:$PATH"
        return 0
    fi
    return 1
}

STAGE_NAMES=()
STAGE_STATUS=()
STAGE_SECS=()

record_stage() {
    local name="$1"
    local status="$2"
    local secs="$3"
    STAGE_NAMES+=("$name")
    STAGE_STATUS+=("$status")
    STAGE_SECS+=("$secs")
}

run_stage() {
    local name="$1"
    shift
    echo ""
    echo "=================================================================="
    echo "[e2e] Stage: $name"
    echo "=================================================================="
    local t0
    t0=$(date +%s)
    if "$@"; then
        local dt=$(( $(date +%s) - t0 ))
        record_stage "$name" "PASS" "${dt}s"
    else
        local dt=$(( $(date +%s) - t0 ))
        record_stage "$name" "FAIL" "${dt}s"
        return 1
    fi
}

stage_rust() {
    cargo run -p xtask -- ci
}

stage_android() {
    if ! detect_java_home; then
        echo "[e2e] JDK not found; set JAVA_HOME or install JDK 17." >&2
        return 1
    fi
    detect_android_sdk || true
    echo "[e2e] Using JAVA_HOME=${JAVA_HOME:-<PATH>}"
    ./mobile/android/gradlew -p mobile/android :app:testDebugUnitTest :app:assembleDebug
}

stage_ios() {
    if [[ "$(uname -s)" != "Darwin" ]]; then
        echo "[e2e] Skipping iOS stage on non-macOS host."
        return 0
    fi
    if ! command -v xcodebuild >/dev/null 2>&1; then
        echo "[e2e] xcodebuild not found; install Xcode.app." >&2
        return 1
    fi
    local proj="$ROOT_DIR/mobile/ios/BlinkIM.xcodeproj"
    if [[ ! -d "$proj" ]]; then
        if command -v xcodegen >/dev/null 2>&1; then
            (cd "$ROOT_DIR/mobile/ios" && xcodegen generate)
        else
            echo "[e2e] Missing $proj and xcodegen is not installed." >&2
            return 1
        fi
    fi

    local derived="$ROOT_DIR/target/ios-e2e-derived"
    local action="build-for-testing"
    local dest="generic/platform=iOS Simulator"
    if [[ "$IOS_RUN_TESTS" -eq 1 ]]; then
        action="test"
        local sim_udid
        sim_udid=$(xcrun simctl list devices available -j | python3 -c '
import json, sys
data = json.load(sys.stdin)
booted = []
avail = []
for rt, devs in data.get("devices", {}).items():
    if "iOS" not in rt:
        continue
    for d in devs:
        if not d.get("isAvailable"):
            continue
        if d.get("state") == "Booted":
            booted.append(d["udid"])
        elif "iPhone" in d.get("name", ""):
            avail.append(d["udid"])
print((booted or avail or [""])[0])
')
        if [[ -n "$sim_udid" ]]; then
            dest="platform=iOS Simulator,id=$sim_udid"
        else
            echo "[e2e] No available iOS Simulator runtime found; falling back to build-for-testing."
            action="build-for-testing"
        fi
    fi

    local arch_flags=()
    if [[ "$(uname -m)" == "arm64" ]]; then
        arch_flags=(ARCHS=arm64 ONLY_ACTIVE_ARCH=YES)
    fi
    echo "[e2e] Running xcodebuild $action ($dest)..."
    xcodebuild "$action" \
        -project "$proj" \
        -scheme BlinkIM \
        -destination "$dest" \
        -derivedDataPath "$derived" \
        "${arch_flags[@]}" \
        CODE_SIGNING_ALLOWED=NO \
        OTHER_SWIFT_FLAGS='$(inherited) -Xfrontend -disable-sandbox' \
        -quiet
}

run_live_interop() {
    echo ""
    echo "=================================================================="
    echo "[e2e] Live Cross-Platform LAN Interop Launcher"
    echo "=================================================================="

    local lan_ip="127.0.0.1"
    if [[ "$(uname -s)" == "Darwin" ]]; then
        lan_ip=$(ipconfig getifaddr en0 2>/dev/null || ipconfig getifaddr en1 2>/dev/null || echo "127.0.0.1")
    fi
    echo "[e2e] Host LAN IP: $lan_ip"

    # 1. Android Emulator / Device
    if detect_android_sdk && command -v adb >/dev/null 2>&1; then
        local apk="$ROOT_DIR/mobile/android/app/build/outputs/apk/debug/app-debug.apk"
        local device_count
        device_count=$(adb devices | awk 'NR>1 && $2=="device" {count++} END {print count+0}')
        if [[ "$device_count" -gt 0 && -f "$apk" ]]; then
            echo "[e2e] Installing & launching Android Debug APK on connected device/emulator..."
            adb install -r "$apk" >/dev/null
            adb shell am start -n dev.blinkim.android/.MainActivity >/dev/null
            echo "[e2e] Android app launched (use $lan_ip:<desktop_port> for emulator manual connect)."
        else
            echo "[e2e] Android live deploy skipped (connected devices: $device_count, apk exists: $( [[ -f "$apk" ]] && echo yes || echo no ))."
        fi
    fi

    # 2. iOS Simulator (if booted and app built)
    if [[ "$(uname -s)" == "Darwin" ]] && command -v xcrun >/dev/null 2>&1; then
        local booted_udid
        booted_udid=$(xcrun simctl list devices booted -j | python3 -c '
import json, sys
data = json.load(sys.stdin)
for devs in data.get("devices", {}).values():
    for d in devs:
        if d.get("state") == "Booted":
            print(d["udid"]); sys.exit(0)
' || true)
        local ios_app="$ROOT_DIR/target/ios-e2e-derived/Build/Products/Debug-iphonesimulator/BlinkIM.app"
        if [[ -n "$booted_udid" && -d "$ios_app" ]]; then
            echo "[e2e] Installing & launching iOS Simulator app on $booted_udid..."
            xcrun simctl install "$booted_udid" "$ios_app"
            SIMCTL_CHILD_BLINK_TAB="${SIMCTL_CHILD_BLINK_TAB:-}" \
                xcrun simctl launch "$booted_udid" dev.blinkim.ios >/dev/null || true
            echo "[e2e] iOS Simulator app launched."
        else
            echo "[e2e] iOS live deploy skipped (booted simulator: ${booted_udid:-none})."
        fi
    fi

    # 3. Desktop build check + manual smoke checklist
    cat <<'EOF'

[e2e] Cross-Platform Live Smoke Checklist:
  1. Launch Desktop:    cargo run -p blink
  2. Discovery/Pair:    Verify mDNS discovery (or IP:Port manual connect from Android emulator) & 6-digit SPAKE2 pairing
  3. E2EE Messaging:    Send text + image + file between Desktop <-> Android <-> iOS, verify read/reply/reaction/recall
  4. Group & Epoch:     Create 3-device group, send message, remove member, verify epoch rotation
  5. TOTP & Clipboard:  Upgrade to SelfCluster, add TOTP entry, verify CRDT sync & clipboard anti-loop
  6. Quick Drop:        Send multi-file / folder via Quick Drop, confirm zero IM message / FTS5 pollution
EOF
}

OVERALL_RC=0

if [[ "$RUN_RUST" -eq 1 ]]; then
    run_stage "Rust CI (LOC + Bindings + Full Clippy + 112 Tests)" stage_rust || OVERALL_RC=1
fi

if [[ "$RUN_ANDROID" -eq 1 ]]; then
    run_stage "Android Unit Tests + Debug APK" stage_android || OVERALL_RC=1
fi

if [[ "$RUN_IOS" -eq 1 ]]; then
    run_stage "iOS Unsigned Simulator Build/Test" stage_ios || OVERALL_RC=1
fi

echo ""
echo "=================================================================="
echo "[e2e] Cross-Platform E2E Summary"
echo "=================================================================="
for i in "${!STAGE_NAMES[@]}"; do
    printf "  %-52s %-6s (%s)\n" "${STAGE_NAMES[$i]}" "${STAGE_STATUS[$i]}" "${STAGE_SECS[$i]}"
done

if [[ "$OVERALL_RC" -ne 0 ]]; then
    echo "[e2e] One or more stages failed." >&2
    exit "$OVERALL_RC"
fi

if [[ "$LIVE_MODE" -eq 1 ]]; then
    run_live_interop
fi

echo "[e2e] All requested stages passed."
