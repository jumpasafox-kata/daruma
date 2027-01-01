#!/bin/sh
# Build Daruma B-type and install it on this Mac.
#
# From the main Daruma repository:
#   sh scripts/install-blood-app.sh
#   sh scripts/install-blood-app.sh "$HOME/Applications"
#   DARUMAZ_CLI_DEST=/some/path sh scripts/install-blood-app.sh
#
# From the published Daruma B-type mirror the same script is install.sh:
#   sh install.sh
#   sh install.sh "$HOME/Applications"
#   DARUMAZ_CLI_DEST=/some/path sh install.sh
#
# The bundle goes to /Applications by default (or the directory given as $1).
# It holds the compiled native Daruma B-type window (Blood `pkg/ui`), the red
# Daruma B-type icon (Darumaz.icns), edo-host built from source for this Mac (Intel
# or Apple Silicon) and a standard Info.plist. The command-line core is
# installed as `darumaz` in ~/.local/bin so `darumaz tune 31` and friends work
# in a shell.
set -eu

NAME=$(basename -- "$0")
HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
if [ -f "$HERE/../blood/package.blood" ] && [ -f "$HERE/../package.json" ]; then
  ROOT=$(CDPATH= cd -- "$HERE/.." && pwd)
elif [ -f "$HERE/blood/package.blood" ]; then
  ROOT=$HERE
else
  echo "$NAME: cannot find blood/package.blood" >&2
  exit 1
fi
cd "$ROOT"

VERSION=$(sed -n 's/^[[:space:]]*version:[[:space:]]*"\([^"]*\)".*/\1/p' "$ROOT/blood/package.blood" | head -1)
[ -n "$VERSION" ] || { echo "$NAME: cannot read the version from blood/package.blood" >&2; exit 1; }
DEST="${1:-/Applications}"
APP="$DEST/Daruma B-type.app"
CLI_DEST="${DARUMAZ_CLI_DEST:-${BLOOD_CLI_DEST:-$HOME/.local/bin}}"
ICON_SRC="$ROOT/brand/Darumaz.icns"
[ -f "$ICON_SRC" ] || ICON_SRC="$ROOT/assets/Darumaz.icns"

if [ "$(uname -s)" != "Darwin" ]; then
  echo "$NAME: this installer builds the macOS app bundle; run it on macOS" >&2
  exit 1
fi
if ! command -v blood >/dev/null 2>&1; then
  echo "$NAME: the blood toolchain (0.0.27 or newer) is not on PATH" >&2
  exit 1
fi
if [ ! -f "$ROOT/blood/package.blood" ]; then
  echo "$NAME: blood/package.blood is missing" >&2
  exit 1
fi
if [ ! -f "$ICON_SRC" ]; then
  echo "$NAME: Daruma B-type icon is missing — run python3 brand/tools/build.py in the main repo and sync the mirror" >&2
  exit 1
fi

STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT HUP INT TERM
B="$STAGE/Daruma B-type.app"
mkdir -p "$B/Contents/MacOS" "$B/Contents/Resources"
printf 'APPL????' > "$B/Contents/PkgInfo"

printf 'Building Daruma B-type %s (native Blood window + CLI)\n' "$VERSION"
(cd "$ROOT/blood" && blood build darumaz.gui.main -o "$B/Contents/MacOS/darumaz") >/dev/null
(cd "$ROOT/blood" && blood build darumaz.main -o "$STAGE/darumaz-cli") >/dev/null
cp "$ICON_SRC" "$B/Contents/Resources/Darumaz.icns"

# Build the native audio/plugin host from source for this Mac (Intel or Apple
# Silicon) so full renders do not depend on a prebuilt binary or an installed
# Daruma app.
BUILD_HOST="$HERE/build-edo-host.sh"
[ -f "$BUILD_HOST" ] || BUILD_HOST="$HERE/scripts/build-edo-host.sh"
if [ ! -f "$BUILD_HOST" ]; then
  echo "$NAME: build-edo-host.sh is missing; cannot build edo-host from source" >&2
  exit 1
fi
sh "$BUILD_HOST"
HOST_SRC="$ROOT/native/target/release/edo-host"
if [ ! -f "$HOST_SRC" ]; then
  echo "$NAME: edo-host was not built at $HOST_SRC" >&2
  exit 1
fi
# Keep a per-user copy so an app installed in a custom folder and the
# installed CLI can find the source-built host from any working directory.
SUPPORT_DIR="${DARUMAZ_SUPPORT_DIR:-$HOME/.local/share/darumaz}"
mkdir -p "$SUPPORT_DIR"
install -m 755 "$HOST_SRC" "$SUPPORT_DIR/edo-host"

cp "$HOST_SRC" "$B/Contents/MacOS/edo-host"
chmod 755 "$B/Contents/MacOS/edo-host"

cat > "$B/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>English</string>
  <key>CFBundleDisplayName</key>
  <string>Daruma B-type</string>
  <key>CFBundleName</key>
  <string>Daruma B-type</string>
  <key>CFBundleIdentifier</key>
  <string>com.roseaudio.darumaz</string>
  <key>CFBundleExecutable</key>
  <string>darumaz</string>
  <key>CFBundleIconFile</key>
  <string>Darumaz.icns</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key>
  <string>11.0</string>
  <key>LSApplicationCategoryType</key>
  <string>public.app-category.music</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSMicrophoneUsageDescription</key>
  <string>Daruma B-type records microphone takes into audio lane clips.</string>
</dict>
</plist>
EOF
plutil -lint "$B/Contents/Info.plist" >/dev/null

cat > "$STAGE/Daruma B-type.entitlements" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>com.apple.security.device.audio-input</key>
  <true/>
  <key>com.apple.security.cs.disable-library-validation</key>
  <true/>
</dict>
</plist>
EOF
plutil -lint "$STAGE/Daruma B-type.entitlements" >/dev/null
codesign --force --deep --sign - --entitlements "$STAGE/Daruma B-type.entitlements" "$B" >/dev/null
codesign --verify --deep --strict "$B"

mkdir -p "$DEST"
rm -rf "$APP"
ditto "$B" "$APP"

# Remove the old name of this app when installing into /Applications.
if [ "$DEST" = "/Applications" ]; then
  rm -rf "/Applications/Daruma in Blood.app"
  rm -rf "/Applications/Darumaz.app"
fi

mkdir -p "$CLI_DEST"
install -m 755 "$STAGE/darumaz-cli" "$CLI_DEST/darumaz"
if [ "$DEST" = "/Applications" ]; then
  rm -f "$CLI_DEST/daruma-blood"
fi

echo "Installed $APP ($VERSION)"
echo "Installed $CLI_DEST/darumaz ($VERSION)"
