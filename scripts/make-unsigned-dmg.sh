#!/bin/sh
# Build Daruma without an Apple Developer ID.
#
# This builds only the .app (not Tauri's DMG), then wraps it in the brand-controlled
# DMG. The image ad-hoc signs the staged app and adds a Daruma-only quarantine
# helper and a first-run note.
#
#   bun run app:dmg:unsigned
#
# Env:
#   SKIP_BUILD=1   use the app already in src-tauri/target
#   LAYOUT=0       skip the Finder icon arrangement (headless)

set -eu

ROOT=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT"

VERSION=$(bun -e 'console.log((await Bun.file("package.json").json()).version)')
if [ "${SKIP_BUILD:-0}" != "1" ]; then
  bun run app:build:app
fi

APP="$ROOT/src-tauri/target/release/bundle/macos/Daruma.app"
if [ ! -d "$APP" ]; then
  echo "missing $APP; run bun run app:build:app first" >&2
  exit 1
fi

LAYOUT="${LAYOUT:-1}" "$ROOT/brand/dist/make-dmg.sh" "$APP" "$VERSION"
