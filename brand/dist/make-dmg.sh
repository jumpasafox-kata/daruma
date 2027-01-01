#!/bin/bash
# Build Daruma.dmg around a real .app.
#
#   ./brand/dist/make-dmg.sh "/path/to/Daruma Tauri.app" [version]
#
# Flags (environment):
#   LAYOUT=0          skip the Finder arrangement (headless / CI)
#   SIGN=1            Developer ID sign + notarize + staple
#     SIGN_IDENTITY     "Developer ID Application: Name (TEAMID)"
#     NOTARY_PROFILE    keychain profile from `xcrun notarytool store-credentials ...`
#                       (or set APPLE_ID + TEAM_ID + APP_PASSWORD instead)
#     ENTITLEMENTS      optional .entitlements file, applied to the app
#   HELPER=0          skip the unsigned first-run helper (default: on when
#                     SIGN is not 1)
#
# Without SIGN=1 the image is built unsigned: no certificate, no network, no
# notarization. It also carries a small Daruma-only quarantine helper for first
# launch. That path is what local development and CI smoke tests use.
#
# Run brand/tools/distribution.py first — it writes dist/png/dmg-background*.png,
# dist/DarumaVolume.icns and dist/Info.plist.

set -euo pipefail

APP="${1:?usage: make-dmg.sh /path/to/Daruma Tauri.app [version]}"
VERSION="${2:-0.1.0}"
APP_NAME="$(basename "$APP" .app)"
HERE="$(cd "$(dirname "$0")" && pwd)"
BRAND="$(dirname "$HERE")"
NAME="Daruma"
VOL="${NAME} ${VERSION}"
OUT="${HERE}/${NAME}-${VERSION}.dmg"
STAGE="$(mktemp -d)"
RW="$(mktemp -u).dmg"
MNT="/Volumes/${VOL}"

SIGN="${SIGN:-0}"
HELPER="${HELPER:-$([ "$SIGN" = "1" ] && echo 0 || echo 1)}"
if [ "$SIGN" = "1" ] && [ "$HELPER" = "1" ]; then
  echo "error: HELPER=1 is only for unsigned builds" >&2
  exit 1
fi
HELPER_SRC="${HERE}/quarantine-remover.applescript"
README_SRC="${HERE}/UNSIGNED-README.txt"
SIGN_IDENTITY="${SIGN_IDENTITY:-}"
NOTARY_PROFILE="${NOTARY_PROFILE:-}"
ENTITLEMENTS="${ENTITLEMENTS:-${HERE}/Daruma.entitlements}"
APPLE_ID="${APPLE_ID:-}"
TEAM_ID="${TEAM_ID:-}"
APP_PASSWORD="${APP_PASSWORD:-}"

die() { echo "error: $*" >&2; exit 1; }
step() { printf '\n== %s\n' "$*"; }

[ -d "$APP" ] || die "not an app bundle: $APP"
[ -f "$HERE/png/dmg-background.png" ] || die "run brand/tools/distribution.py first"

cleanup() { hdiutil detach "$MNT" -quiet 2>/dev/null || true; rm -rf "$STAGE" "${RW}"; }
trap cleanup EXIT

# --- signing preflight: fail before spending a minute on an image -------------
NOTARY_AUTH=()
if [ "$SIGN" = "1" ]; then
  command -v codesign >/dev/null || die "codesign not found"
  command -v xcrun >/dev/null || die "xcrun not found"
  [ -n "$SIGN_IDENTITY" ] || die 'SIGN=1 needs SIGN_IDENTITY="Developer ID Application: Name (TEAMID)"'
  security find-identity -v -p codesigning | grep -qF "$SIGN_IDENTITY" \
    || die "no codesigning identity matching '$SIGN_IDENTITY' in the login keychain"

  if [ -n "$NOTARY_PROFILE" ]; then
    NOTARY_AUTH=(--keychain-profile "$NOTARY_PROFILE")
  elif [ -n "$APPLE_ID" ] && [ -n "$TEAM_ID" ] && [ -n "$APP_PASSWORD" ]; then
    NOTARY_AUTH=(--apple-id "$APPLE_ID" --team-id "$TEAM_ID" --password "$APP_PASSWORD")
  else
    die "SIGN=1 needs notary credentials: NOTARY_PROFILE, or APPLE_ID + TEAM_ID + APP_PASSWORD"
  fi
fi

sign_app() {
  step "codesign app"
  local args=(--force --timestamp --options runtime --sign "$SIGN_IDENTITY")
  if [ -f "$ENTITLEMENTS" ]; then
    echo "   entitlements: $ENTITLEMENTS"
    args+=(--entitlements "$ENTITLEMENTS")
  fi
  # nested code first, then the bundle: notarization rejects an outer signature
  # that seals an unsigned framework.
  while IFS= read -r -d '' inner; do
    echo "   sign ${inner#"$APP"/}"
    codesign "${args[@]}" "$inner"
  done < <(find "$APP/Contents" -maxdepth 3 \
             \( -name "*.framework" -o -name "*.dylib" -o -name "*.xpc" -o -name "*.app" \) -print0)
  codesign "${args[@]}" "$APP"
  codesign --verify --strict --verbose=2 "$APP"
}

if [ "$SIGN" = "1" ]; then
  sign_app
fi

# --- assemble ----------------------------------------------------------------
step "staging"
mkdir -p "$STAGE/.background"
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
cp "$HERE/png/dmg-background.png" "$STAGE/.background/background.png"
cp "$HERE/png/dmg-background@2x.png" "$STAGE/.background/background@2x.png"
cp "$HERE/DarumaVolume.icns" "$STAGE/.VolumeIcon.icns"

if [ "$SIGN" != "1" ]; then
  # Tauri leaves the app linker-signed. A bundle signature with resources and a
  # sealed sidecar is required after the wrapper adds its own files. Re-sign the
  # staged copy ad hoc, and give it an identity the helper can check.
  if [ "$HELPER" = "1" ]; then
    BUILD_STAMP="$(date +%Y%m%d%H%M%S)-$$"
    PLIST="$STAGE/$APP_NAME.app/Contents/Info.plist"
    /usr/libexec/PlistBuddy -c "Set :DarumaUnsignedBuild $BUILD_STAMP" "$PLIST" 2>/dev/null \
      || /usr/libexec/PlistBuddy -c "Add :DarumaUnsignedBuild string $BUILD_STAMP" "$PLIST"
  fi
  step "ad-hoc sign app"
  codesign --force --deep --sign - "$STAGE/$APP_NAME.app"
  codesign --verify --deep --strict "$STAGE/$APP_NAME.app"
fi

if [ "$HELPER" = "1" ]; then
  step "unsigned first-run helper"
  [ -f "$HELPER_SRC" ] || die "missing $HELPER_SRC"
  [ -f "$README_SRC" ] || die "missing $README_SRC"
  STAMPED_SRC="$STAGE/quarantine-remover.applescript"
  sed "s/__BUILD_STAMP__/$BUILD_STAMP/g" "$HELPER_SRC" > "$STAMPED_SRC"
  osacompile -o "$STAGE/Remove Quarantine.app" "$STAMPED_SRC"
  rm -f "$STAMPED_SRC"
  codesign --force --deep --sign - "$STAGE/Remove Quarantine.app"
  codesign --verify --strict "$STAGE/Remove Quarantine.app"
  cp "$README_SRC" "$STAGE/Read Me (Unsigned).txt"
fi

# size the image to the payload, with headroom for the Finder's .DS_Store
SIZE_KB=$(( $(du -sk "$STAGE" | cut -f1) + 8000 ))
hdiutil create -srcfolder "$STAGE" -volname "$VOL" -fs HFS+ -format UDRW \
  -size "${SIZE_KB}k" -ov "$RW" >/dev/null
hdiutil attach "$RW" -nobrowse -noautoopen -mountpoint "$MNT" >/dev/null

SetFile -a C "$MNT"                       # volume claims the custom icon
SetFile -a V "$MNT/.background"           # hide the backdrop assets

HELPER_LAYOUT=""
if [ "$HELPER" = "1" ]; then
  HELPER_LAYOUT='    set position of item "Remove Quarantine.app" of container window to {70, 80}
    set position of item "Read Me (Unsigned).txt" of container window to {540, 80}'
fi

if [ "${LAYOUT:-1}" = "1" ]; then
  if ! osascript >/dev/null 2>&1 <<APPLESCRIPT
tell application "Finder"
  tell disk "$VOL"
    open
    set current view of container window to icon view
    set toolbar visible of container window to false
    set statusbar visible of container window to false
    set the bounds of container window to {200, 140, 860, 560}
    set opts to the icon view options of container window
    set arrangement of opts to not arranged
    set icon size of opts to 96
    set background picture of opts to file ".background:background.png"
    set position of item "$APP_NAME.app" of container window to {165, 190}
    set position of item "Applications" of container window to {495, 190}
${HELPER_LAYOUT}
    close
    open
    update without registering applications
    delay 1
  end tell
end tell
APPLESCRIPT
  then
    echo "warning: Finder layout step failed — image built without window arrangement" >&2
  fi
fi

sync
hdiutil detach "$MNT" -quiet
rm -f "$OUT"
hdiutil convert "$RW" -format UDZO -imagekey zlib-level=9 -o "$OUT" >/dev/null
shasum -a 256 "$OUT" > "${OUT}.sha256"
step "built $OUT ($(du -h "$OUT" | cut -f1 | tr -d ' '))"
printf 'sha256: %s\n' "$(cut -d ' ' -f1 "${OUT}.sha256")"

# --- sign the image, notarize, staple ----------------------------------------
if [ "$SIGN" = "1" ]; then
  step "codesign image"
  codesign --force --timestamp --sign "$SIGN_IDENTITY" "$OUT"
  codesign --verify --verbose=2 "$OUT"

  step "notarize (this waits on Apple)"
  SUBMISSION="$(xcrun notarytool submit "$OUT" "${NOTARY_AUTH[@]}" --wait --output-format json)"
  printf '%s\n' "$SUBMISSION" | /usr/bin/python3 -c '
import json, sys
r = json.load(sys.stdin)
print("   submission", r.get("id", "?"), "-", r.get("status", "?"))
sys.exit(0 if r.get("status") == "Accepted" else 1)' || {
    ID="$(printf '%s' "$SUBMISSION" | /usr/bin/python3 -c 'import json,sys; print(json.load(sys.stdin).get("id",""))')"
    echo "--- notary log ($ID) ---" >&2
    xcrun notarytool log "$ID" "${NOTARY_AUTH[@]}" >&2 || true
    die "notarization did not return Accepted"
  }

  step "staple"
  xcrun stapler staple "$OUT"
  xcrun stapler validate "$OUT"

  step "gatekeeper check"
  spctl --assess --type open --context context:primary-signature --verbose=2 "$OUT"
  echo "signed, notarized and stapled: $OUT"
else
  echo "unsigned build — no certificate, no notarization"
  if [ "$HELPER" = "1" ]; then
    echo "first run: right-click Remove Quarantine.app, choose Open, then choose Remove and Open"
  fi
fi
