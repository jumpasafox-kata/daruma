#!/bin/sh
# Pack the Vite web build (dist/) as a static-site archive for release.
#
#   bun run build
#   sh scripts/package-web.sh
#
# Output: brand/dist/web/daruma-web-<version>.tar.gz
# Unpack it and serve the folder with any static web server.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$ROOT"

if [ ! -f dist/index.html ]; then
  echo "package-web: dist/index.html is missing; run 'bun run build' first" >&2
  exit 1
fi
VERSION=$(python3 -c 'import json; print(json.load(open("package.json"))["version"])')
NAME="daruma-web-$VERSION"
STAGE=$(mktemp -d)
mkdir -p "$STAGE/$NAME" brand/dist/web
cp -R dist/. "$STAGE/$NAME/"
OUT="$ROOT/brand/dist/web/$NAME.tar.gz"
tar -czf "$OUT" -C "$STAGE" "$NAME"
rm -rf "$STAGE"
echo "Wrote $OUT"
