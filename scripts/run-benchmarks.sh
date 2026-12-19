#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

MODE="--quick"
EXTRA_ARGS=()
for arg in "$@"; do
    case "$arg" in
        --quick|--full)
            MODE="$arg"
            ;;
        *)
            EXTRA_ARGS+=("$arg")
            ;;
    esac
done

echo "[blink-bench] Building release binary..."
cargo build --release -p blink-bench

echo "[blink-bench] Running benchmarks ($MODE ${EXTRA_ARGS[*]:-})..."
if [[ ${#EXTRA_ARGS[@]} -gt 0 ]]; then
    exec "$ROOT_DIR/target/release/blink-bench" "$MODE" "${EXTRA_ARGS[@]}"
else
    exec "$ROOT_DIR/target/release/blink-bench" "$MODE"
fi
