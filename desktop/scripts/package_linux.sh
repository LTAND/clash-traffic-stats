#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DESKTOP_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
REPO_ROOT="$(cd "$DESKTOP_DIR/.." && pwd)"

SKIP_TESTS=0
OUT_DIR="dist-artifacts"

while [[ $# -gt 0 ]]; do
  case "$1" in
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

echo "=== Packaging Clash Traffic Stats v$VERSION (Linux x64) ==="

pushd "$DESKTOP_DIR" >/dev/null
cargo build --release --locked
if [[ "$SKIP_TESTS" -eq 0 ]]; then
  cargo test --release --locked --bins
fi
popd >/dev/null

BIN_PATH="$DESKTOP_DIR/target/release/clash-traffic-stats-desktop"
if [[ ! -f "$BIN_PATH" ]]; then
  echo "Missing built binary: $BIN_PATH" >&2
  exit 1
fi

echo "Running --self-test smoke check..."
"$BIN_PATH" --self-test

STAGE_DIR="$(mktemp -d)"
trap 'rm -rf "$STAGE_DIR"' EXIT

# 1. Portable tar.gz
PORTABLE_DIR="$STAGE_DIR/ClashTrafficStats-v${VERSION}-linux-x64-portable"
mkdir -p "$PORTABLE_DIR"
cp "$BIN_PATH" "$PORTABLE_DIR/clash-traffic-stats"
chmod 755 "$PORTABLE_DIR/clash-traffic-stats"
: > "$PORTABLE_DIR/.portable"
for doc in README.md README_EN.md CHANGELOG.md; do
  if [[ -f "$REPO_ROOT/$doc" ]]; then
    cp "$REPO_ROOT/$doc" "$PORTABLE_DIR/$doc"
  fi
done

TAR_NAME="ClashTrafficStats-v${VERSION}-linux-x64-portable.tar.gz"
TAR_PATH="$ARTIFACT_DIR/$TAR_NAME"
rm -f "$TAR_PATH"
tar -C "$STAGE_DIR" -czf "$TAR_PATH" "ClashTrafficStats-v${VERSION}-linux-x64-portable"

TAR_BYTES="$(stat -c%s "$TAR_PATH")"
if (( TAR_BYTES < 2097152 || TAR_BYTES > 41943040 )); then
  echo "Portable tar.gz size $TAR_BYTES bytes outside expected [2MB, 40MB]" >&2
  exit 1
fi

# 2. Debian package (.deb)
DEB_ROOT="$STAGE_DIR/deb-root"
mkdir -p \
  "$DEB_ROOT/DEBIAN" \
  "$DEB_ROOT/usr/bin" \
  "$DEB_ROOT/usr/share/applications" \
  "$DEB_ROOT/usr/share/icons/hicolor/256x256/apps" \
  "$DEB_ROOT/usr/share/icons/hicolor/scalable/apps"

cp "$BIN_PATH" "$DEB_ROOT/usr/bin/clash-traffic-stats"
chmod 755 "$DEB_ROOT/usr/bin/clash-traffic-stats"
cp "$DESKTOP_DIR/packaging/linux/clash-traffic-stats.desktop" \
  "$DEB_ROOT/usr/share/applications/clash-traffic-stats.desktop"
cp "$DESKTOP_DIR/assets/icon-256.png" \
  "$DEB_ROOT/usr/share/icons/hicolor/256x256/apps/clash-traffic-stats.png"
cp "$DESKTOP_DIR/assets/logo.svg" \
  "$DEB_ROOT/usr/share/icons/hicolor/scalable/apps/clash-traffic-stats.svg"

cat > "$DEB_ROOT/DEBIAN/control" <<EOF
Package: clash-traffic-stats
Version: ${VERSION}
Section: net
Priority: optional
Architecture: amd64
Maintainer: LTAND <29198894+LTAND@users.noreply.github.com>
Depends: libc6 (>= 2.35), libgcc-s1, libx11-6, libxcb1, libxkbcommon0, libxkbcommon-x11-0, libdbus-1-3
Recommends: libvulkan1, libwayland-client0, libwayland-cursor0, mesa-vulkan-drivers
Homepage: https://github.com/LTAND/clash-traffic-stats
Description: Local per-app and per-domain traffic stats for Clash Verge
 Lightweight native desktop client built with Rust, gpui-kit, and bundled
 SQLite WAL for tracking proxy vs. direct traffic per app and domain.
EOF

DEB_NAME="ClashTrafficStats-v${VERSION}-linux-x64.deb"
DEB_PATH="$ARTIFACT_DIR/$DEB_NAME"
rm -f "$DEB_PATH"
dpkg-deb --build --root-owner-group "$DEB_ROOT" "$DEB_PATH"

DEB_BYTES="$(stat -c%s "$DEB_PATH")"
if (( DEB_BYTES < 2097152 || DEB_BYTES > 41943040 )); then
  echo "DEB size $DEB_BYTES bytes outside expected [2MB, 40MB]" >&2
  exit 1
fi

(
  cd "$ARTIFACT_DIR"
  sha256sum "$TAR_NAME" "$DEB_NAME" > SHA256SUMS.txt
)

echo "=== Done ==="
ls -lh "$TAR_PATH" "$DEB_PATH"
