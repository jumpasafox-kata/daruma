#!/bin/sh
# Build Daruma in Blood and install it for testing on this Mac.
#
#   sh scripts/install-blood-app.sh
#   sh scripts/install-blood-app.sh "$HOME/Applications"
#
# The bundle goes to /Applications by default (or the directory given as $1).
# Blood is a command-line tool, so the bundle holds the compiled daruma-blood
# binary, the red Blood app icon (brand/DarumaBlood.icns) and a launcher that
# opens Terminal with the CLI's usage and a shell prompt. The binary is also
# copied to ~/.local/bin/daruma-blood so `daruma-blood ...` works in a shell;
# BLOOD_CLI_DEST picks another directory.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$ROOT"
VERSION=$(python3 -c 'import json; print(json.load(open("package.json"))["version"])')
DEST="${1:-/Applications}"
APP="$DEST/Daruma in Blood.app"
CLI_DEST="${BLOOD_CLI_DEST:-$HOME/.local/bin}"

if ! command -v blood >/dev/null 2>&1; then
  echo "install-blood-app: the blood toolchain is not on PATH" >&2
  exit 1
fi
if [ ! -f "$ROOT/brand/DarumaBlood.icns" ]; then
  echo "install-blood-app: brand/DarumaBlood.icns is missing — run python3 brand/tools/build.py first" >&2
  exit 1
fi

STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT HUP INT TERM
B="$STAGE/Daruma in Blood.app"
mkdir -p "$B/Contents/MacOS" "$B/Contents/Resources"
printf 'APPL????' > "$B/Contents/PkgInfo"

printf 'Building daruma-blood %s\n' "$VERSION"
(cd "$ROOT/blood" && blood build daruma.main -o "$B/Contents/MacOS/daruma-blood") >/dev/null
cp "$ROOT/brand/DarumaBlood.icns" "$B/Contents/Resources/DarumaBlood.icns"
cp "$ROOT/scripts/daruma-blood-launcher.sh" "$B/Contents/MacOS/daruma-blood-launcher"
chmod +x "$B/Contents/MacOS/daruma-blood-launcher"

cat > "$B/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>English</string>
  <key>CFBundleDisplayName</key>
  <string>Daruma in Blood</string>
  <key>CFBundleName</key>
  <string>Daruma in Blood</string>
  <key>CFBundleIdentifier</key>
  <string>com.roseaudio.daruma.blood</string>
  <key>CFBundleExecutable</key>
  <string>daruma-blood-launcher</string>
  <key>CFBundleIconFile</key>
  <string>DarumaBlood.icns</string>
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
</dict>
</plist>
EOF
plutil -lint "$B/Contents/Info.plist" >/dev/null


codesign --force --deep --sign - "$B" >/dev/null
codesign --verify --deep --strict "$B"

mkdir -p "$DEST"
rm -rf "$APP"
ditto "$B" "$APP"

mkdir -p "$CLI_DEST"
install -m 755 "$APP/Contents/MacOS/daruma-blood" "$CLI_DEST/daruma-blood"

echo "Installed $APP ($VERSION)"
echo "Installed $CLI_DEST/daruma-blood ($VERSION)"
