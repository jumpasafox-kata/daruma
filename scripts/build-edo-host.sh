#!/bin/sh
# Build edo-host from source for this machine.
#
# Run from the main Daruma repository:
#   sh scripts/build-edo-host.sh
#
# Run from the standalone Daruma B-type mirror:
#   sh build-edo-host.sh
#
# It builds native/target/release/edo-host for the current architecture
# (x86_64 on Intel Macs, arm64 on Apple Silicon) with the locked Cargo.lock.
set -eu

NAME=$(basename -- "$0")
HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
if [ -f "$HERE/../native/Cargo.toml" ] && [ -f "$HERE/../package.json" ] && [ -f "$HERE/../blood/package.blood" ]; then
  ROOT=$(CDPATH= cd -- "$HERE/.." && pwd)
elif [ -f "$HERE/native/Cargo.toml" ] && [ -f "$HERE/blood/package.blood" ]; then
  ROOT=$HERE
elif [ -f "$HERE/../native/Cargo.toml" ]; then
  ROOT=$(CDPATH= cd -- "$HERE/.." && pwd)
else
  echo "$NAME: cannot find native/Cargo.toml" >&2
  exit 1
fi

CARGO=${CARGO:-cargo}
if ! command -v "$CARGO" >/dev/null 2>&1; then
  echo "$NAME: cargo (Rust 1.92 or newer) is needed to build edo-host; install Rust from https://rustup.rs" >&2
  exit 1
fi

OS=$(uname -s)
ARCH=$(uname -m)
EXE=""
case "$OS" in
  MINGW*|MSYS*|CYGWIN*) EXE=".exe" ;;
esac

echo "Building edo-host for $OS $ARCH from $ROOT/native"
"$CARGO" build --release --locked --manifest-path "$ROOT/native/Cargo.toml" --bin edo-host
HOST="$ROOT/native/target/release/edo-host$EXE"
if [ ! -f "$HOST" ]; then
  echo "$NAME: cargo finished but $HOST is missing" >&2
  exit 1
fi
echo "Built $HOST ($ARCH)"
