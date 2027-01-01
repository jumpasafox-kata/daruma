#!/bin/sh
# Build Daruma Tauri without an Apple Developer ID.
#
# This builds only the .app (not Tauri's DMG), then wraps it in the brand-controlled
# DMG. The image ad-hoc signs the staged app and adds a Daruma-only quarantine
# helper and a first-run note.
#
#   bun run app:dmg:unsigned              native arm64
#   bun run app:dmg:unsigned:universal    Intel + Apple silicon
#
# Env:
#   ARCH=universal  build/use the universal app instead of the native app
#   SKIP_BUILD=1    use the app already in src-tauri/target
#   LAYOUT=0        skip the Finder icon arrangement (headless)

set -eu

ROOT=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT"

ARCH="${ARCH:-native}"
case "$ARCH" in
  native|universal) ;;
  *)
    echo "unknown ARCH=$ARCH; use native or universal" >&2
    exit 1
    ;;
esac

VERSION=$(bun -e 'console.log((await Bun.file("package.json").json()).version)')
if [ "${SKIP_BUILD:-0}" != "1" ]; then
  if [ "$ARCH" = "universal" ]; then
    # Homebrew's rustc has no x86_64 std; rustup must be first.
    bun run app:icons
    bun run app:sync-sidecar
    PATH="$HOME/.cargo/bin:$PATH" bun run tauri build --target universal-apple-darwin --bundles app
  else
    bun run app:build:app
  fi
fi

if [ "$ARCH" = "universal" ]; then
  APP="$ROOT/src-tauri/target/universal-apple-darwin/release/bundle/macos/Daruma Tauri.app"
else
  APP="$ROOT/src-tauri/target/release/bundle/macos/Daruma Tauri.app"
fi
if [ ! -d "$APP" ]; then
  echo "missing $APP; build it first (ARCH=$ARCH)" >&2
  exit 1
fi

LAYOUT="${LAYOUT:-1}" "$ROOT/brand/dist/make-dmg.sh" "$APP" "$VERSION"
