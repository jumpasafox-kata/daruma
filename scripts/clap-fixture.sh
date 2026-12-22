#!/bin/sh
# Build the CLAP editor fixture against pinned CLAP headers.
#
# The fixture is the 420x280 X11 plugin that smoke-linux-app.sh and
# smoke-flatpak-app.sh load through the app's plugin browser. Its headers come
# from free-audio/clap at the commit behind release tag 1.2.10, and the
# downloaded archive is checked against a recorded sha256, so every machine
# compiles the same ABI. The tarball is kept in CLAP_CACHE and downloaded only
# when it is missing; an offline run works once the cache holds it.
#
# Usage: sh scripts/clap-fixture.sh <output-dir>
#
# Environment:
#   CLAP_CACHE=<dir>   where the archive and headers live
#                      (default: native/target/clap-headers)
#   CC=<compiler>      C compiler (default: cc)

set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
out=${1:-}
if [ -z "$out" ]; then
  echo "usage: sh scripts/clap-fixture.sh <output-dir>" >&2
  exit 1
fi

# free-audio/clap 1.2.10; the tag's commit is the pin, so a moved tag cannot
# change the build. The archive hash is of that commit's codeload tarball.
clap_tag=1.2.10
clap_commit=195b42a004144fab0b3cf95e9c067187d15365b7
clap_sha256=30f68830ee462dbe86acf0cdb57743cfb9539c6f1fa0d3e2275aa1b06b179cca
clap_url=https://codeload.github.com/free-audio/clap/tar.gz/$clap_commit

cc=${CC:-cc}
for tool in "$cc" tar; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "clap-fixture: $tool is required" >&2
    exit 1
  fi
done

cache=${CLAP_CACHE:-$root/native/target/clap-headers}
mkdir -p "$cache"
archive=$cache/clap-$clap_commit.tar.gz
headers=$cache/clap-$clap_tag-$clap_commit

hash_of() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d' ' -f1
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | cut -d' ' -f1
  else
    openssl dgst -sha256 -r "$1" | cut -d' ' -f1
  fi
}

fetch() {
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL "$1" -o "$2"
  elif command -v wget >/dev/null 2>&1; then
    wget -qO "$2" "$1"
  elif command -v python3 >/dev/null 2>&1; then
    python3 - "$1" "$2" <<'PY'
import sys
import urllib.request

urllib.request.urlretrieve(sys.argv[1], sys.argv[2])
PY
  else
    echo "clap-fixture: curl, wget or python3 is needed to fetch the headers" >&2
    exit 1
  fi
}

if [ ! -f "$archive" ] || [ "$(hash_of "$archive")" != "$clap_sha256" ]; then
  echo "clap-fixture: fetching CLAP $clap_tag ($clap_commit)"
  rm -f "$archive"
  fetch "$clap_url" "$archive"
fi
got=$(hash_of "$archive")
if [ "$got" != "$clap_sha256" ]; then
  echo "clap-fixture: CLAP $clap_tag archive is $got, expected $clap_sha256" >&2
  exit 1
fi

# The tree is trusted only when it was unpacked from this exact archive: a
# partial or foreign extraction is thrown away instead of compiled.
stamp=$headers/.clap-archive
if [ ! -f "$headers/include/clap/clap.h" ] \
  || [ "$(cat "$stamp" 2>/dev/null || true)" != "$clap_sha256" ]; then
  rm -rf "$headers"
  mkdir -p "$headers"
  tar -xzf "$archive" -C "$headers" --strip-components=1
  printf '%s\n' "$clap_sha256" >"$stamp"
fi

mkdir -p "$out"
"$cc" -shared -fPIC -O2 -I"$headers/include" \
  -o "$out/daruma-test.clap" \
  "$root/native/tests/fixtures/daruma-test-plugin.c" \
  -lX11

echo "clap-fixture: $out/daruma-test.clap (CLAP $clap_tag, $clap_commit)"
