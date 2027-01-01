#!/bin/sh
# Pack the Linux Daruma build as a Flatpak.
#
# Tauri has no Flatpak bundle target, so this stages the binaries and icon
# from the Tauri .deb and lets flatpak-builder pack them. Build the .deb first
# with `bun run app:build:linux`; this script only reuses it.
#
# Run from anywhere with `bun run app:build:flatpak` (or `sh scripts/build-flatpak.sh`).
# It needs flatpak, flatpak-builder, eu-strip (elfutils), dpkg-deb and the
# Flathub remotes. The first build installs org.gnome.Platform//51 and
# org.gnome.Sdk//51 for the user if they are missing.
#
# The architecture is the host's (`flatpak --default-arch`). Set FLATPAK_ARCH
# to name it explicitly, and FLATPAK_DEB to use a specific Tauri .deb. The .deb
# must match the Flatpak architecture: amd64 for x86_64, arm64 for aarch64.
# flatpak-builder only builds for a host-compatible architecture, so x86_64
# builds run on an x86_64 Linux machine, not under the arm64 host.
# FLATPAK_BUILD_DIR, FLATPAK_STATE_DIR and FLATPAK_REPO move scratch output;
# the build and state directories must be on the same filesystem.

set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"

manifest=flatpak/com.roseaudio.daruma.yml
staging=flatpak/staging
repo=${FLATPAK_REPO:-flatpak/repo}
build=${FLATPAK_BUILD_DIR:-flatpak/build}
state=${FLATPAK_STATE_DIR:-.flatpak-builder}

for tool in flatpak flatpak-builder dpkg-deb eu-strip; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "flatpak: $tool is required" >&2
    exit 1
  fi
done

version=$(sed -n 's/^  "version": "\(.*\)",$/\1/p' package.json | head -n 1)
if [ -z "$version" ]; then
  echo "flatpak: could not read the version from package.json" >&2
  exit 1
fi

flatpak_arch=${FLATPAK_ARCH:-$(flatpak --default-arch)}
case "$flatpak_arch" in
  x86_64) deb_arch=amd64 ;;
  aarch64) deb_arch=arm64 ;;
  *)
    echo "flatpak: unsupported Flatpak architecture: $flatpak_arch" >&2
    exit 1
    ;;
esac

host_flatpak_arch=$(flatpak --default-arch)
if [ "$flatpak_arch" != "$host_flatpak_arch" ]; then
  echo "flatpak: a $flatpak_arch build must run on a $flatpak_arch host; this is $host_flatpak_arch" >&2
  exit 1
fi

deb=${FLATPAK_DEB:-}
if [ -z "$deb" ]; then
  deb=$(find src-tauri/target/release/bundle/deb -maxdepth 1 -name '*.deb' 2>/dev/null | head -n 1)
fi
if [ -z "$deb" ] || [ ! -f "$deb" ]; then
  echo "flatpak: no .deb found; run 'bun run app:build:linux' on that host first" >&2
  exit 1
fi

actual_deb_arch=$(dpkg-deb -f "$deb" Architecture)
if [ "$actual_deb_arch" != "$deb_arch" ]; then
  echo "flatpak: $deb is $actual_deb_arch but $flatpak_arch needs $deb_arch" >&2
  exit 1
fi

deb_version=$(dpkg-deb -f "$deb" Version)
if [ "$deb_version" != "$version" ]; then
  echo "flatpak: $deb is version $deb_version but package.json is $version" >&2
  exit 1
fi

if ! flatpak info --arch="$flatpak_arch" org.gnome.Platform//51 >/dev/null 2>&1 \
  || ! flatpak info --arch="$flatpak_arch" org.gnome.Sdk//51 >/dev/null 2>&1; then
  flatpak --user remote-add --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
  flatpak --user install -y --noninteractive --arch="$flatpak_arch" flathub \
    org.gnome.Platform//51 org.gnome.Sdk//51
fi

# Stage exactly what the manifest installs: the Linux host, the Windows host
# used through Wine, the asset-protocol GStreamer plugin and the 512 px icon. The .deb also carries
# the desktop file, but the manifest installs the Flatpak-named copy from here.
rm -rf "$staging"
mkdir -p "$staging/payload"
dpkg-deb -x "$deb" "$staging/root"
install -Dm755 "$staging/root/usr/bin/daruma" "$staging/payload/daruma"
install -Dm755 "$staging/root/usr/bin/edo-host" "$staging/payload/edo-host"
install -Dm755 "$staging/root/usr/bin/edo-host-wine.exe" "$staging/payload/edo-host-wine.exe"
asset_src=$(find "$staging/root/usr/lib" -path '*/gstreamer-1.0/libgsttauriasset.so' 2>/dev/null | head -n 1)
if [ -z "$asset_src" ] || [ ! -f "$asset_src" ]; then
  echo "flatpak: libgsttauriasset.so is missing from $deb" >&2
  exit 1
fi
install -Dm644 "$asset_src" "$staging/payload/libgsttauriasset.so"
install -Dm644 src-tauri/icons/icon.png "$staging/payload/com.roseaudio.daruma.png"
tar -C "$staging/payload" -czf "$staging/daruma.tar.gz" .
rm -rf "$staging/root" "$staging/payload"

# `flatpak-builder` 1.2.3 from Debian 12 tries to run `appstream-compose` in the
# GNOME 51 SDK, which no longer ships that tool, and the build stops after the
# app dir is complete. Flatpak's own finish and export do not need it, and the
# metainfo, desktop file and icon are already in the app dir.
#
# Keep these finish arguments in sync with `finish-args` in the manifest.
flatpak-builder --arch="$flatpak_arch" --state-dir="$state" \
  --force-clean --disable-cache --build-only "$build" "$manifest"
flatpak build-finish "$build" \
  --command=daruma \
  --share=ipc \
  --share=network \
  --socket=x11 \
  --socket=pulseaudio \
  --device=dri \
  --filesystem=home \
  --env=GST_PLUGIN_PATH=/app/lib/Daruma/gstreamer-1.0

rm -rf "$repo"
mkdir -p "$repo"
flatpak build-export --arch="$flatpak_arch" "$repo" "$build" stable

bundle="flatpak/Daruma-$version-$flatpak_arch.flatpak"
flatpak build-bundle --arch="$flatpak_arch" \
  --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
  "$repo" "$bundle" com.roseaudio.daruma stable

echo "flatpak: $bundle"
echo "flatpak: install with 'flatpak install --user $bundle'"
