#!/bin/bash
# Build Daruma.dmg around a real .app.
#
#   ./brand/dist/make-dmg.sh /path/to/Daruma.app [version]
#
# Flags (environment):
#   LAYOUT=0          skip the Finder arrangement (headless / CI)
#   SIGN=1            Developer ID sign + notarize + staple
#     SIGN_IDENTITY     "Developer ID Application: Name (TEAMID)"
#     NOTARY_PROFILE    keychain profile from `xcrun notarytool store-credentials ...`
#                       (or set APPLE_ID + TEAM_ID + APP_PASSWORD instead)
#     ENTITLEMENTS      optional .entitlements file, applied to the app
#
# Without SIGN=1 the image is built unsigned: no certificate, no network, no
# notarization. That path is what local development and CI smoke tests use.
#
# Run brand/tools/distribution.py first — it writes dist/png/dmg-background*.png,
# dist/DarumaVolume.icns and dist/Info.plist.

set -euo pipefail

APP="${1:?usage: make-dmg.sh /path/to/Daruma.app [version]}"
VERSION="${2:-0.1.0}"
HERE="$(cd "$(dirname "$0")" && pwd)"
BRAND="$(dirname "$HERE")"
NAME="Daruma"
VOL="${NAME} ${VERSION}"
OUT="${HERE}/${NAME}-${VERSION}.dmg"
STAGE="$(mktemp -d)"
RW="$(mktemp -u).dmg"
MNT="/Volumes/${VOL}"

SIGN="${SIGN:-0}"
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

# size the image to the payload, with headroom for the Finder's .DS_Store
SIZE_KB=$(( $(du -sk "$STAGE" | cut -f1) + 8000 ))
hdiutil create -srcfolder "$STAGE" -volname "$VOL" -fs HFS+ -format UDRW \
  -size "${SIZE_KB}k" -ov "$RW" >/dev/null
hdiutil attach "$RW" -nobrowse -noautoopen -mountpoint "$MNT" >/dev/null

SetFile -a C "$MNT"                       # volume claims the custom icon
SetFile -a V "$MNT/.background"           # hide the backdrop assets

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
    set icon size of opts to 128
    set background picture of opts to file ".background:background.png"
    set position of item "$NAME.app" of container window to {165, 190}
    set position of item "Applications" of container window to {495, 190}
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
step "built $OUT ($(du -h "$OUT" | cut -f1 | tr -d ' '))"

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
  echo "unsigned local build — set SIGN=1 with SIGN_IDENTITY and notary credentials to distribute"
fi
