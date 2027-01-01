#!/bin/sh
# Build Daruma Rusty and install it as an app bundle for this Mac.
#
#   sh scripts/install-native-app.sh
#   sh scripts/install-native-app.sh "$HOME/Applications"
#
# The bundle goes to /Applications by default (or the directory given as $1).
# It holds daruma-native, edo-host, the app icon and the project-file icon.
# The compiled Cocoa launcher receives Finder's open-document Apple Events,
# opens the file through --open, starts edo-host when no host is listening on
# 8766/8767, and stops that host when the app quits.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$ROOT"
VERSION=$(python3 - <<'PY'
import json, pathlib, re
p = pathlib.Path("package.json")
if p.is_file():
    print(json.loads(p.read_text())["version"])
else:
    text = pathlib.Path("native-app/Cargo.toml").read_text()
    print(re.search(r'^version\s*=\s*"([^"]+)"', text, re.M).group(1))
PY
)
DEST="${1:-/Applications}"
APP="$DEST/Daruma Rusty.app"

sh scripts/build-native-app.sh

STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT HUP INT TERM
B="$STAGE/Daruma Rusty.app"
mkdir -p "$B/Contents/MacOS" "$B/Contents/Resources"
cp native-app/target/release/daruma-native "$B/Contents/MacOS/daruma-native"
cp native/target/release/edo-host "$B/Contents/MacOS/edo-host"
cp brand/DarumaRusty.icns "$B/Contents/Resources/icon.icns"
cp brand/dist/DarumaProject.icns "$B/Contents/Resources/DarumaProject.icns"
printf 'APPL????' > "$B/Contents/PkgInfo"

# Finder delivers a double-clicked .drmi as an Apple Event, so the bundle
# launcher is a tiny Cocoa accessory app instead of a shell script.
/usr/bin/clang -fobjc-arc -O2 -framework Cocoa \
  -o "$B/Contents/MacOS/daruma-native-launcher" \
  "$ROOT/scripts/daruma-native-launcher.m"
chmod +x "$B/Contents/MacOS/daruma-native-launcher"

cat > "$B/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>English</string>
  <key>CFBundleDisplayName</key>
  <string>Daruma Rusty</string>
  <key>CFBundleName</key>
  <string>Daruma Rusty</string>
  <key>CFBundleIdentifier</key>
  <string>com.roseaudio.daruma.native</string>
  <key>CFBundleExecutable</key>
  <string>daruma-native-launcher</string>
  <key>CFBundleIconFile</key>
  <string>icon.icns</string>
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
  <key>CFBundleDocumentTypes</key>
  <array>
    <dict>
      <key>CFBundleTypeName</key>
      <string>Daruma Project</string>
      <key>CFBundleTypeRole</key>
      <string>Editor</string>
      <key>LSHandlerRank</key>
      <string>Alternate</string>
      <key>LSItemContentTypes</key>
      <array>
        <string>com.daruma.project</string>
      </array>
      <key>CFBundleTypeExtensions</key>
      <array>
        <string>drmi</string>
        <string>drma</string>
      </array>
      <key>CFBundleTypeIconFile</key>
      <string>DarumaProject.icns</string>
    </dict>
  </array>
</dict>
</plist>
EOF

plutil -lint "$B/Contents/Info.plist" >/dev/null
codesign --force --deep --sign - "$B" >/dev/null
codesign --verify --deep --strict "$B"

mkdir -p "$DEST"
rm -rf "$APP"
ditto "$B" "$APP"
echo "Installed $APP ($VERSION)"
