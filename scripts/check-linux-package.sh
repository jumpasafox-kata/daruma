#!/bin/sh
# Check the Linux .deb that Tauri builds: both ELF binaries must match this
# machine, the sidecar must start, the Windows host for Wine must be a PE file,
# and the package must carry the desktop entry, icons and Tauri asset plugin. It is the package gate for both CI jobs and
# checks the host's Debian architecture by default.
#
# Usage: sh scripts/check-linux-package.sh [path/to/Daruma_<version>_<arch>.deb]
#
# Environment:
#   EXPECT_ARCH=amd64|arm64  check a package built for another Debian arch
#   SKIP_RUN=1               do not execute the extracted sidecar
#
# The script needs dpkg-deb and readelf (binutils), plus desktop-file-validate
# when that tool is installed.

set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"

failed=0
ok() { printf 'ok   %s\n' "$*"; }
bad() { printf 'FAIL %s\n' "$*" >&2; failed=1; }

for tool in dpkg-deb readelf; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "check-linux-package: $tool is required" >&2
    exit 1
  fi
done

arch=${EXPECT_ARCH:-$(dpkg --print-architecture)}
case "$arch" in
  amd64) machine='X86-64' ;;
  arm64) machine='AArch64' ;;
  *)
    echo "check-linux-package: unsupported Debian architecture: $arch" >&2
    exit 1
    ;;
esac

version=$(sed -n 's/^  "version": "\(.*\)",$/\1/p' package.json | head -n 1)
if [ -z "$version" ]; then
  echo "check-linux-package: could not read the version from package.json" >&2
  exit 1
fi

deb=${1:-}
if [ -z "$deb" ]; then
  deb=$(find src-tauri/target/release/bundle/deb -maxdepth 1 -name '*.deb' 2>/dev/null | head -n 1)
fi
if [ -z "$deb" ] || [ ! -f "$deb" ]; then
  echo "check-linux-package: no package found in src-tauri/target/release/bundle/deb" >&2
  echo "check-linux-package: build it with 'bun run app:build:linux'" >&2
  exit 1
fi
deb=$(cd "$(dirname "$deb")" && pwd)/$(basename "$deb")

field() { dpkg-deb --field "$deb" "$1"; }

echo "checking $deb"
[ "$(field Package)" = "daruma-tauri" ] && ok "package name daruma-tauri" || bad "package name is $(field Package)"
[ "$(field Version)" = "$version" ] && ok "version $version" || bad "version is $(field Version), expected $version"
[ "$(field Architecture)" = "$arch" ] && ok "architecture $arch" || bad "architecture is $(field Architecture), expected $arch"
[ "$(field Section)" = "sound" ] && ok "section sound" || bad "section is $(field Section)"
case "$(basename "$deb")" in
  *_"${version}"_"${arch}".deb) ok "file name matches the package" ;;
  *) bad "file name is $(basename "$deb"), expected version $version and arch $arch" ;;
esac

# The sidecar's runtime libraries plus Tauri's WebKit/GTK dependencies. Keep
# this list in sync with src-tauri/tauri.linux.conf.json and Tauri's defaults.
deps=$(field Depends)
for dep in libpulse0 libx11-6 libasound2 libwebkit2gtk-4.1-0 libgtk-3-0; do
  if printf '%s\n' "$deps" | tr ',' '\n' | sed 's/^[[:space:]]*//' | cut -d' ' -f1 | grep -qx "$dep"; then
    ok "depends on $dep"
  else
    bad "missing dependency $dep"
  fi
done
recs=$(field Recommends)
if printf '%s\n' "$recs" | tr ',' '\n' | sed 's/^[[:space:]]*//' | cut -d' ' -f1 | grep -qx "wine"; then
  ok "recommends wine"
else
  bad "missing recommendation wine"
fi

installed=$(field Installed-Size)
case "$installed" in
  ''|*[!0-9]*) bad "installed size is not a number: $installed" ;;
  *)
    if [ "$installed" -gt 1000 ]; then
      ok "installed size ${installed} KiB"
    else
      bad "installed size looks too small: ${installed} KiB"
    fi
    ;;
esac

tmp=$(mktemp -d "${TMPDIR:-/tmp}/daruma-deb.XXXXXX")
trap 'rm -rf "$tmp"' EXIT HUP INT TERM
if ! dpkg-deb -x "$deb" "$tmp/root"; then
  bad "could not extract the package"
  echo "Linux package check: FAIL" >&2
  exit 1
fi

check_elf() {
  path=$1
  label=${path#"$tmp/root/"}
  if [ ! -f "$path" ]; then
    bad "missing $label"
    return
  fi
  if readelf -h "$path" 2>/dev/null | grep -q "Machine:.*$machine"; then
    ok "ELF $machine: $label"
  else
    bad "wrong ELF machine: $label"
  fi
}

app="$tmp/root/usr/bin/daruma"
sidecar="$tmp/root/usr/bin/edo-host"
winehost="$tmp/root/usr/bin/edo-host-wine.exe"
asset=$(find "$tmp/root/usr/lib" -path '*/gstreamer-1.0/libgsttauriasset.so' 2>/dev/null | head -n 1)
desktop=$(find "$tmp/root/usr/share/applications" -maxdepth 1 -name '*.desktop' 2>/dev/null | head -n 1)
icon512=$(find "$tmp/root/usr/share/icons/hicolor/512x512/apps" -maxdepth 1 -name '*.png' 2>/dev/null | head -n 1)

check_elf "$app"
check_elf "$sidecar"
check_elf "$asset"
[ -x "$app" ] && ok "daruma is executable" || bad "daruma is not executable"
[ -x "$sidecar" ] && ok "edo-host is executable" || bad "edo-host is not executable"
if [ -f "$winehost" ]; then
  magic=$(dd if="$winehost" bs=1 count=2 2>/dev/null || true)
  if [ "$magic" = "MZ" ]; then
    ok "Windows host is a PE binary: usr/bin/edo-host-wine.exe"
  else
    bad "usr/bin/edo-host-wine.exe is not a PE binary"
  fi
else
  bad "missing usr/bin/edo-host-wine.exe"
fi
[ -n "$desktop" ] && [ -f "$desktop" ] && ok "desktop entry is present" || bad "desktop entry is missing"
[ -n "$icon512" ] && [ -f "$icon512" ] && ok "512 px icon is present" || bad "512 px icon is missing"

icon_count=$(find "$tmp/root/usr/share/icons/hicolor" -path '*/apps/*.png' 2>/dev/null | wc -l | tr -d ' ')
case "$icon_count" in
  ''|*[!0-9]*) bad "could not count the icons" ;;
  *)
    if [ "$icon_count" -ge 3 ]; then
      ok "$icon_count icon sizes are present"
    else
      bad "only $icon_count icon sizes are present"
    fi
    ;;
esac

check_needed() {
  path=$1
  lib=$2
  label=${path#"$tmp/root/"}
  if readelf -d "$path" 2>/dev/null | grep -F "Shared library: [$lib]" >/dev/null; then
    ok "$label links $lib"
  else
    bad "$label does not link $lib"
  fi
}
check_needed "$app" libwebkit2gtk-4.1.so.0
check_needed "$app" libgtk-3.so.0
check_needed "$app" libsoup-3.0.so.0
check_needed "$sidecar" libX11.so.6
check_needed "$sidecar" libasound.so.2

if [ -n "$desktop" ] && [ -f "$desktop" ]; then
  grep -q '^Name=Daruma Tauri$' "$desktop" && ok "desktop Name=Daruma Tauri" || bad "desktop Name is missing"
  grep -q '^Exec=daruma' "$desktop" && ok "desktop Exec=daruma" || bad "desktop Exec is missing"
  grep -q '^Icon=' "$desktop" && ok "desktop Icon is set" || bad "desktop Icon is missing"
  grep -q '^MimeType=.*application/x-daruma-project' "$desktop" \
    && ok "desktop declares the project MIME type" \
    || bad "desktop does not declare the project MIME type"
  if command -v desktop-file-validate >/dev/null 2>&1; then
    if desktop-file-validate "$desktop"; then
      ok "desktop-file-validate"
    else
      bad "desktop-file-validate rejected the entry"
    fi
  else
    echo "skip desktop-file-validate (not installed)"
  fi
fi

if [ "${SKIP_RUN:-0}" != "1" ] && [ -x "$sidecar" ]; then
  if help=$("$sidecar" --help 2>&1); then
    case "$help" in
      *"native audio + plugin host"*) ok "sidecar starts and prints its help" ;;
      *) bad "sidecar help did not name the audio/plugin host" ;;
    esac
  else
    bad "sidecar --help failed: $help"
  fi
  if paths=$("$sidecar" --clap-paths 2>&1); then
    case "$paths" in
      *".clap"*) ok "sidecar prints its CLAP roots" ;;
      *) bad "sidecar CLAP roots did not mention .clap" ;;
    esac
  else
    bad "sidecar --clap-paths failed: $paths"
  fi
fi

sha256sum "$deb" 2>/dev/null || true
if [ "$failed" -ne 0 ]; then
  echo "Linux package check: FAIL" >&2
  exit 1
fi
echo "Linux package check: PASS ($arch)"
