#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

skip_build=0
while [ $# -gt 0 ]; do
    case "$1" in
        --skip-build)
            skip_build=1
            shift
            ;;
        -h|--help)
            cat <<'USAGE'
Usage: ./scripts/build-linux-appimage.sh [--skip-build]

Environment overrides:
  BLINK_VERSION   Release version string (defaults to Cargo.toml package version)
  BLINK_BINARY    Path to compiled blink binary (defaults to target/release/blink)
  APPIMAGETOOL    Path to appimagetool executable (auto-downloaded if unset)
  ARCH            Target AppImage architecture (defaults to uname -m)
USAGE
            exit 0
            ;;
        *)
            echo "Unknown argument: $1" >&2
            exit 1
            ;;
    esac
done

if [ "$(uname -s)" != "Linux" ]; then
    echo "Error: AppImage packaging must run on Linux (detected: $(uname -s))." >&2
    exit 1
fi

if [ "$skip_build" -eq 0 ]; then
    cargo build --locked --release -p blink
fi

binary="${BLINK_BINARY:-${CARGO_TARGET_DIR:-target}/release/blink}"
if [ ! -x "$binary" ]; then
    echo "Error: compiled binary not found or not executable: $binary" >&2
    exit 1
fi

if [ -n "${BLINK_VERSION:-}" ]; then
    version="${BLINK_VERSION#v}"
else
    pkg_id="$(cargo pkgid -p blink)"
    version="${pkg_id##*#}"
fi

arch="${ARCH:-$(uname -m)}"
case "$arch" in
    amd64) arch="x86_64" ;;
    arm64) arch="aarch64" ;;
esac

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

appdir="$work/BlinkIM.AppDir"
mkdir -p \
    "$appdir/usr/bin" \
    "$appdir/usr/share/applications" \
    "$appdir/usr/share/icons/hicolor/256x256/apps" \
    "$appdir/usr/share/icons/hicolor/scalable/apps" \
    "$appdir/usr/share/licenses/blinkim"

install -m 755 "$binary" "$appdir/usr/bin/blink"

cat >"$appdir/AppRun" <<'APPRUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export PATH="${HERE}/usr/bin:${PATH}"
exec "${HERE}/usr/bin/blink" "$@"
APPRUN
chmod +x "$appdir/AppRun"

install -m 644 packaging/linux/blinkim.desktop "$appdir/blinkim.desktop"
install -m 644 packaging/linux/blinkim.desktop "$appdir/usr/share/applications/blinkim.desktop"

install -m 644 assets/blinkim-windows.png "$appdir/blinkim.png"
ln -sf blinkim.png "$appdir/.DirIcon"
install -m 644 assets/blinkim-windows.png "$appdir/usr/share/icons/hicolor/256x256/apps/blinkim.png"
install -m 644 assets/blinkim-icon.svg "$appdir/usr/share/icons/hicolor/scalable/apps/blinkim.svg"
install -m 644 LICENSE "$appdir/usr/share/licenses/blinkim/LICENSE"

appimagetool="${APPIMAGETOOL:-}"
if [ -z "$appimagetool" ]; then
    if command -v appimagetool >/dev/null 2>&1; then
        appimagetool="$(command -v appimagetool)"
    else
        appimagetool="$work/appimagetool-${arch}.AppImage"
        url="https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-${arch}.AppImage"
        echo "Downloading appimagetool from $url ..."
        curl -fsSL "$url" -o "$appimagetool"
        chmod +x "$appimagetool"
    fi
fi

mkdir -p dist
output="dist/BlinkIM-${version}-linux-${arch}.AppImage"
ARCH="$arch" APPIMAGE_EXTRACT_AND_RUN=1 "$appimagetool" --no-appstream "$appdir" "$output"
chmod +x "$output"
echo "Built $output"
