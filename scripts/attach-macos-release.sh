#!/usr/bin/env bash
set -euo pipefail

# Build macOS arm64 DMG + auto-update ZIP locally, merge `macos-arm64` into the
# GitHub Release's `latest.json`, re-sign `latest.json.sig`, update `SHA256SUMS`,
# and upload all updated assets back to the Release via `gh`.
#
# Usage:
#   ./scripts/attach-macos-release.sh <tag> [--publish] [--skip-build] [--key-file <path>]

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

REPO="${BLINKIM_GH_REPO:-ssshier/blinkim}"
KEY_FILE="${BLINKIM_UPDATE_KEY_FILE:-$HOME/.blinkim/update-signing-key.hex}"
TAG=""
PUBLISH=0
SKIP_BUILD=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --publish) PUBLISH=1; shift ;;
    --skip-build) SKIP_BUILD=1; shift ;;
    --key-file) KEY_FILE="$2"; shift 2 ;;
    -h|--help)
      echo "Usage: $0 <tag> [--publish] [--skip-build] [--key-file <path>]"
      exit 0
      ;;
    -*)
      echo "Unknown option: $1" >&2
      exit 1
      ;;
    *)
      if [[ -z "$TAG" ]]; then TAG="$1"; shift; else echo "Unexpected arg: $1" >&2; exit 1; fi
      ;;
  esac
done

if [[ -z "$TAG" ]]; then
  echo "Usage: $0 <tag> [--publish] [--skip-build] [--key-file <path>]" >&2
  exit 1
fi
[[ "$TAG" == v* ]] || TAG="v${TAG}"
VER="${TAG#v}"

# 1. Verify tools, permissions, version alignment, and signing key before building.
command -v gh >/dev/null 2>&1 || { echo "Error: gh CLI not found." >&2; exit 1; }

PERM="$(gh repo view "$REPO" --json viewerPermission --jq .viewerPermission 2>/dev/null || echo NONE)"
if [[ "$PERM" != "ADMIN" && "$PERM" != "MAINTAIN" && "$PERM" != "WRITE" ]]; then
  echo "Error: current gh account has '$PERM' permission on $REPO (need WRITE/ADMIN)." >&2
  echo "Run: gh auth switch -u ssshier" >&2
  exit 1
fi

CARGO_VER="$(awk '/^\[workspace\.package\]/{in_pkg=1;next} /^\[/{in_pkg=0} in_pkg && /^version[[:space:]]*=/{sub(/^[^=]*=[[:space:]]*"/,""); sub(/".*$/,""); print; exit}' Cargo.toml)"
if [[ "$CARGO_VER" != "$VER" ]]; then
  echo "Error: Cargo.toml version ($CARGO_VER) != tag version ($VER)." >&2
  exit 1
fi

if [[ -z "${UPDATE_SIGNING_KEY_HEX:-}" ]]; then
  if [[ ! -f "$KEY_FILE" ]]; then
    echo "Error: signing key not found at $KEY_FILE (and UPDATE_SIGNING_KEY_HEX not set)." >&2
    exit 1
  fi
  UPDATE_SIGNING_KEY_HEX="$(tr -d '[:space:]' < "$KEY_FILE")"
fi
export UPDATE_SIGNING_KEY_HEX

echo ">> Checking GitHub Release ${TAG} in ${REPO}..."
gh release view "$TAG" --repo "$REPO" >/dev/null

# 2. Build BlinkIM.app and package macOS DMG + auto-update ZIP.
if [[ "$SKIP_BUILD" -eq 0 || ! -d "dist/BlinkIM.app" ]]; then
  echo ">> Building macOS BlinkIM.app..."
  ./scripts/build-macos.sh
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

DMG_NAME="BlinkIM-${VER}-macos-arm64.dmg"
ZIP_NAME="BlinkIM-${VER}-macos-arm64.zip"
DMG_PATH="${WORK}/${DMG_NAME}"
ZIP_PATH="${WORK}/${ZIP_NAME}"

echo ">> Packaging ${DMG_NAME} and ${ZIP_NAME}..."
mkdir -p "${WORK}/dmg_staging"
cp -R dist/BlinkIM.app "${WORK}/dmg_staging/"
ln -s /Applications "${WORK}/dmg_staging/Applications"
hdiutil create -volname "BlinkIM" \
  -srcfolder "${WORK}/dmg_staging" \
  -ov -format UDZO \
  "$DMG_PATH" >/dev/null
rm -rf "${WORK}/dmg_staging"
ditto -c -k --sequesterRsrc --keepParent dist/BlinkIM.app "$ZIP_PATH"

# 3. Download existing latest.json & SHA256SUMS from the Release (~2 KB).
DL_DIR="${WORK}/dl"
mkdir -p "$DL_DIR"
echo ">> Downloading existing latest.json and SHA256SUMS from ${TAG}..."
gh release download "$TAG" --repo "$REPO" -p "latest.json" -p "SHA256SUMS" -D "$DL_DIR"

# 4. Merge macos-arm64 into latest.json, re-sign latest.json.sig, and verify against built-in key.
BASE_URL="https://github.com/${REPO}/releases/download/${TAG}"
echo ">> Merging macos-arm64 into latest.json and re-signing..."
cargo run --locked -p xtask -- merge-release-manifest \
  --manifest "${DL_DIR}/latest.json" \
  --assets-dir "$WORK" \
  --base-url "$BASE_URL" \
  --require-signature \
  --verify-builtin-key

# 5. Update SHA256SUMS (preserve Win/Linux/Android hashes, refresh macOS + latest.json + .sig).
echo ">> Updating SHA256SUMS..."
{
  if [[ -f "${DL_DIR}/SHA256SUMS" ]]; then
    grep -Ev "  (${DMG_NAME}|${ZIP_NAME}|latest\.json|latest\.json\.sig)\$" "${DL_DIR}/SHA256SUMS" || true
  fi
  (cd "$WORK" && shasum -a 256 "$DMG_NAME" "$ZIP_NAME" "latest.json" "latest.json.sig")
} | LC_ALL=C sort -k2 > "${WORK}/SHA256SUMS"

# 6. Upload macOS installers + updated manifest, signature, and checksums.
echo ">> Uploading macOS assets and refreshed manifest to ${REPO} ${TAG}..."
gh release upload "$TAG" --repo "$REPO" --clobber \
  "$DMG_PATH" \
  "$ZIP_PATH" \
  "${WORK}/latest.json" \
  "${WORK}/latest.json.sig" \
  "${WORK}/SHA256SUMS"

if [[ "$PUBLISH" -eq 1 ]]; then
  echo ">> Publishing release ${TAG}..."
  gh release edit "$TAG" --repo "$REPO" --draft=false
  echo "Done! Release ${TAG} is now published with all platforms."
else
  echo "Done! macOS assets and signed latest.json uploaded to ${TAG} (still Draft unless already published)."
  echo "To publish: gh release edit ${TAG} --repo ${REPO} --draft=false"
fi
