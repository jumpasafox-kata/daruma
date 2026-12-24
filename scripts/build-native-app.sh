#!/bin/sh
# Build the native Rust desktop app and the audio host for this machine, and
# pack them into one archive under brand/dist/native/.
#
#   sh scripts/build-native-app.sh
#
# Output name: daruma-native-<version>-<os>-<arch>.tar.gz (or .zip on Windows).
# Each archive holds the daruma-native binary, the edo-host audio host, and
# README.txt. Run it from the repository root on macOS, Linux or Windows.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$ROOT"

VERSION=$(python3 -c 'import json; print(json.load(open("package.json"))["version"])')
OS=$(uname -s)
ARCH=$(uname -m)
case "$OS" in
  Darwin) PLATFORM="macos"; EXE="" ;;
  Linux) PLATFORM="linux"; EXE="" ;;
  MINGW*|MSYS*|CYGWIN*) PLATFORM="windows"; EXE=".exe" ;;
  *) echo "build-native-app: unsupported OS: $OS" >&2; exit 1 ;;
esac
case "$ARCH" in
  arm64|aarch64) ARCH_NAME="arm64" ;;
  x86_64|amd64) ARCH_NAME="x86_64" ;;
  *) ARCH_NAME="$ARCH" ;;
esac

echo "Building daruma-native $VERSION for $PLATFORM-$ARCH_NAME"
cargo build --release --locked --manifest-path native/Cargo.toml --bin edo-host
cargo build --release --locked --manifest-path native-app/Cargo.toml

STAGE_PARENT=$(mktemp -d)
NAME="daruma-native-$VERSION-$PLATFORM-$ARCH_NAME"
STAGE="$STAGE_PARENT/$NAME"
mkdir -p "$STAGE" brand/dist/native
cp "native/target/release/edo-host$EXE" "$STAGE/"
cp "native-app/target/release/daruma-native$EXE" "$STAGE/"
cp docs/NATIVE_APP.md "$STAGE/README.txt"

if [ "$PLATFORM" = "windows" ]; then
  OUT="$ROOT/brand/dist/native/$NAME.zip"
  (cd "$STAGE_PARENT" && python3 -c 'import shutil,sys; shutil.make_archive(sys.argv[2][:-4], "zip", sys.argv[1])' "$NAME" "$OUT")
else
  OUT="$ROOT/brand/dist/native/$NAME.tar.gz"
  tar -czf "$OUT" -C "$STAGE_PARENT" "$NAME"
fi
rm -rf "$STAGE_PARENT"
echo "Wrote $OUT"
