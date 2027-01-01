#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DESKTOP_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
REPO_ROOT="$(cd "$DESKTOP_DIR/.." && pwd)"

TARGET="aarch64-apple-darwin"
SKIP_TESTS=0
OUT_DIR="dist-artifacts"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --target)
      TARGET="${2:-}"
      shift 2
      ;;
    --skip-tests)
      SKIP_TESTS=1
      shift
      ;;
    --out-dir)
      OUT_DIR="${2:-}"
      shift 2
      ;;
    *)
      echo "Unknown argument: $1" >&2
      exit 1
      ;;
  esac
done

if [[ "$TARGET" != "aarch64-apple-darwin" ]]; then
  echo "Unsupported macOS target: $TARGET (only Apple Silicon aarch64-apple-darwin is supported)" >&2
  exit 1
fi

ARCH_LABEL="arm64"
HOST_ARCH="$(uname -m)"
HOST_MATCHES=$([[ "$HOST_ARCH" == "arm64" ]] && echo 1 || echo 0)

VERSION="$(python3 -c '
import re, pathlib
text = pathlib.Path("'"$DESKTOP_DIR/Cargo.toml"'").read_text(encoding="utf-8")
m = re.search(r"(?ms)^\[package\]\s*$.*?^\s*version\s*=\s*\"([^\"]+)\"", text)
assert m, "Failed to parse version"
print(m.group(1))
')"

if [[ "$OUT_DIR" = /* ]]; then
  ARTIFACT_DIR="$OUT_DIR"
else
  ARTIFACT_DIR="$REPO_ROOT/$OUT_DIR"
fi
mkdir -p "$ARTIFACT_DIR"

echo "=== Packaging Clash Traffic Stats v$VERSION (macOS $ARCH_LABEL / $TARGET) ==="

pushd "$DESKTOP_DIR" >/dev/null
if [[ "$HOST_MATCHES" -eq 1 ]]; then
  # Build natively without --target so Cargo shares dual-use proc-macro/build-script dependencies.
  cargo build --release --locked
  if [[ "$SKIP_TESTS" -eq 0 ]]; then
    cargo test --release --locked --bins
  fi
  BIN_PATH="$DESKTOP_DIR/target/release/clash-traffic-stats-desktop"
else
  cargo build --release --locked --target "$TARGET"
  BIN_PATH="$DESKTOP_DIR/target/$TARGET/release/clash-traffic-stats-desktop"
fi
popd >/dev/null

if [[ ! -f "$BIN_PATH" ]]; then
  echo "Missing built binary: $BIN_PATH" >&2
  exit 1
fi

if [[ "$HOST_MATCHES" -eq 1 ]]; then
  echo "Running --self-test smoke check..."
  "$BIN_PATH" --self-test
fi

STAGE_DIR="$(mktemp -d)"
trap 'rm -rf "$STAGE_DIR"' EXIT

APP_DIR="$STAGE_DIR/Clash Traffic Stats.app"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"
cp "$BIN_PATH" "$APP_DIR/Contents/MacOS/clash-traffic-stats-desktop"
chmod 755 "$APP_DIR/Contents/MacOS/clash-traffic-stats-desktop"
cp "$DESKTOP_DIR/packaging/macos/Info.plist" "$APP_DIR/Contents/Info.plist"
cp "$DESKTOP_DIR/assets/AppIcon.icns" "$APP_DIR/Contents/Resources/AppIcon.icns"

# Ensure plist version matches Cargo.toml
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $VERSION" "$APP_DIR/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleVersion $VERSION" "$APP_DIR/Contents/Info.plist"

# Ad-hoc sign so Apple Silicon executes the bundle cleanly without Gatekeeper crashing
codesign --force --deep --sign - "$APP_DIR"

DMG_STAGE="$STAGE_DIR/dmg-root"
mkdir -p "$DMG_STAGE"
cp -R "$APP_DIR" "$DMG_STAGE/"
ln -s /Applications "$DMG_STAGE/Applications"

DMG_NAME="ClashTrafficStats-v${VERSION}-macos-${ARCH_LABEL}.dmg"
DMG_PATH="$ARTIFACT_DIR/$DMG_NAME"
rm -f "$DMG_PATH"

hdiutil create \
  -volname "Clash Traffic Stats" \
  -srcfolder "$DMG_STAGE" \
  -ov \
  -format UDZO \
  "$DMG_PATH"

DMG_BYTES="$(stat -f%z "$DMG_PATH")"
if (( DMG_BYTES < 2097152 || DMG_BYTES > 41943040 )); then
  echo "DMG size $DMG_BYTES bytes outside expected [2MB, 40MB]" >&2
  exit 1
fi

(
  cd "$ARTIFACT_DIR"
  shasum -a 256 "$DMG_NAME" > SHA256SUMS.txt
)

echo "=== Done: $DMG_PATH ($DMG_BYTES bytes) ==="
