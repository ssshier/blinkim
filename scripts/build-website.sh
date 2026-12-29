#!/usr/bin/env bash
set -euo pipefail

# Assemble the static BlinkIM landing page into _site/ by combining
# website/ sources with canonical screenshots & icons from repo assets/.
#
# Usage:
#   ./scripts/build-website.sh                 # Build into ./_site
#   ./scripts/build-website.sh dist-site       # Build into custom output dir
#   ./scripts/build-website.sh --serve [port]  # Build and serve locally (default 8080)

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SERVE=false
PORT="8080"
OUT_DIR="${ROOT_DIR}/_site"

if [[ "${1:-}" == "--serve" ]]; then
  SERVE=true
  PORT="${2:-8080}"
elif [[ -n "${1:-}" ]]; then
  if [[ "$1" = /* ]]; then
    OUT_DIR="$1"
  else
    OUT_DIR="${ROOT_DIR}/$1"
  fi
fi

rm -rf "${OUT_DIR}"
mkdir -p "${OUT_DIR}/assets/images"

# 1. Copy website source files (HTML, CSS, JS, SEO metadata, web-only derived assets)
cp -R "${ROOT_DIR}/website/." "${OUT_DIR}/"

# 2. Hydrate canonical shared icons & screenshots from repo assets/ (single source of truth)
cp "${ROOT_DIR}/assets/blinkim-windows.ico"   "${OUT_DIR}/favicon.ico"
cp "${ROOT_DIR}/assets/blinkim-icon.svg"      "${OUT_DIR}/assets/favicon.svg"
cp "${ROOT_DIR}/assets/blinkim-icon-dark.svg" "${OUT_DIR}/assets/blinkim-icon-dark.svg"

SHARED_SHOTS=(
  desktop-chat-dark.png
  desktop-chat-light.png
  desktop-totp-dark.png
  desktop-webdav.png
  android-chat.png
  android-quickdrop.png
  ios-messages.png
  ios-toolbox.png
  demo-overview.gif
)

for file in "${SHARED_SHOTS[@]}"; do
  cp "${ROOT_DIR}/assets/screenshots/${file}" "${OUT_DIR}/assets/images/${file}"
done

echo "Built BlinkIM website -> ${OUT_DIR}"

if [[ "${SERVE}" == true ]]; then
  echo "Serving http://127.0.0.1:${PORT}/ (EN) and http://127.0.0.1:${PORT}/zh/ (ZH-CN)"
  exec python3 -m http.server "${PORT}" --bind 127.0.0.1 --directory "${OUT_DIR}"
fi
