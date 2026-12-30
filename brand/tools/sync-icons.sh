#!/bin/sh
# Copy the generated brand art into the places the app reads it.
#
# build.py is the only source of truth for the artwork, so every path below is a
# destination, never an original: run this after brand/tools/build.py (the
# app:build script does it for you) instead of editing those files by hand.
#
#   src-tauri/icons   the bundle icon: the one-eyed doll, no plate behind him. The
#                     same face the window shows, so Finder, Launchpad and the DMG
#                     carry the mascot rather than a silkscreen of it. The Windows
#                     build reads icon.ico, so that copy must be right too.
#   blood             the Windows executable icon of the Daruma-in-Blood build: the
#                     same doll in red lacquer (DarumaBlood.ico), so the Blood
#                     binary reads apart from Daruma in Explorer and the taskbar.
#   src/assets        the marks the window draws, as SVG
#   public            the same marks as 128 px PNG, tile-free, for the export and
#                     save sheets; the idle and closed SVGs also feed the launch
#                     splash (the closed doll under the painted eye)
set -eu

ROOT=$(cd "$(dirname "$0")/../.." && pwd)
BRAND="$ROOT/brand"
SRC="$BRAND/png"
DST="$ROOT/src-tauri/icons"

for f in daruma-icon-idle-32.png daruma-icon-idle-128.png daruma-icon-idle-256.png \
         daruma-idle-128.png daruma-achieved-128.png; do
  if [ ! -f "$SRC/$f" ]; then
    echo "sync-icons: $SRC/$f is missing — run brand/tools/build.py first" >&2
    exit 1
  fi
done
for f in daruma-idle.svg daruma-playing.svg daruma-achieved.svg; do
  if [ ! -f "$BRAND/$f" ]; then
    echo "sync-icons: $BRAND/$f is missing — run brand/tools/build.py first" >&2
    exit 1
  fi
done
if [ ! -f "$BRAND/Daruma.icns" ]; then
  echo "sync-icons: brand/Daruma.icns is missing — run brand/tools/build.py first" >&2
  exit 1
fi
if [ ! -f "$BRAND/Daruma.ico" ]; then
  echo "sync-icons: brand/Daruma.ico is missing — run brand/tools/build.py first" >&2
  exit 1
fi
if [ ! -f "$BRAND/DarumaBlood.ico" ]; then
  echo "sync-icons: brand/DarumaBlood.ico is missing — run brand/tools/build.py first" >&2
  exit 1
fi

cp "$SRC/daruma-icon-idle-32.png" "$DST/32x32.png"
cp "$SRC/daruma-icon-idle-128.png" "$DST/128x128.png"
cp "$SRC/daruma-icon-idle-256.png" "$DST/128x128@2x.png"
cp "$BRAND/Daruma.icns" "$DST/icon.icns"
cp "$BRAND/Daruma.ico" "$DST/icon.ico"
cp "$BRAND/DarumaBlood.ico" "$ROOT/blood/daruma-blood.ico"

# The window's mascot and the sheets: marks, no icon plate behind them.
cp "$BRAND/daruma-idle.svg" "$BRAND/daruma-playing.svg" "$BRAND/daruma-achieved.svg" "$ROOT/src/assets/"
cp "$BRAND/daruma-idle.svg" "$BRAND/daruma-closed.svg" "$ROOT/public/"
cp "$SRC/daruma-idle-128.png" "$ROOT/public/daruma-idle.png"
cp "$SRC/daruma-achieved-128.png" "$ROOT/public/daruma-achieved.png"


echo "sync-icons: bundle icon (one-eyed, no plate), Blood icon, src/assets marks and public/daruma-* now match brand/"
