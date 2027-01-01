#!/bin/sh
# Build the native Rust desktop app and the audio host for this machine, and
# pack them into one archive under brand/dist/native/.
#
#   sh scripts/build-native-app.sh
#
# Output name: daruma-native-<version>-<os>-<arch>.tar.gz (or .zip on Windows).
# Each archive holds the daruma-native binary, the edo-host audio host, and
# README.txt. Linux archives also hold edo-host-windows.exe, the Windows host
# that runs through Wine to load Windows VST2 plugins. Run it from the
# repository root on macOS, Linux or Windows.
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
if [ "$PLATFORM" = "macos" ]; then
  # The host is universal so Daruma Rusty can restart it under Rosetta for an
  # Intel-only plugin. Homebrew's rustc has no x86_64 std: rustup's stable does.
  HOST_RUSTC="$(rustup which --toolchain stable rustc)"
  for target in aarch64-apple-darwin x86_64-apple-darwin; do
    RUSTC="$HOST_RUSTC" rustup run stable cargo build --release --locked \
      --manifest-path native/Cargo.toml --bin edo-host --target "$target"
  done
  mkdir -p native/target/release
  lipo -create -output native/target/release/edo-host \
    native/target/aarch64-apple-darwin/release/edo-host \
    native/target/x86_64-apple-darwin/release/edo-host
else
  cargo build --release --locked --manifest-path native/Cargo.toml --bin edo-host
fi
cargo build --release --locked --manifest-path native-app/Cargo.toml
WIN_HOST=""
if [ "$PLATFORM" = "linux" ]; then
  # Needs `gcc-mingw-w64-x86-64` and `rustup target add x86_64-pc-windows-gnu`.
  cargo build --release --locked --manifest-path native/Cargo.toml --bin edo-host --target x86_64-pc-windows-gnu
  WIN_HOST="native/target/x86_64-pc-windows-gnu/release/edo-host.exe"
fi

STAGE_PARENT=$(mktemp -d)
NAME="daruma-native-$VERSION-$PLATFORM-$ARCH_NAME"
STAGE="$STAGE_PARENT/$NAME"
mkdir -p "$STAGE" brand/dist/native
cp "native/target/release/edo-host$EXE" "$STAGE/"
if [ -n "$WIN_HOST" ]; then
  cp "$WIN_HOST" "$STAGE/edo-host-windows.exe"
fi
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
