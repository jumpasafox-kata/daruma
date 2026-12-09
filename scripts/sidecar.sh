#!/bin/sh
# Build the audio host as one universal binary for Tauri's sidecar.
#
# Daruma runs the host through Rosetta (`host_arch` in src-tauri/src/main.rs)
# when an Intel-only plugin's editor is wanted: an arm64 host gets that editor
# as a remote view macOS will not draw, while an Intel host loads the plugin
# itself and shows its own window. A single-architecture sidecar cannot be
# exec'd as x86_64, so both slices are built and joined here.
#
# Homebrew's Rust ships only its host standard library, so the cross build goes
# through rustup's toolchain and names that toolchain's rustc explicitly: the
# rustup cargo proxy otherwise calls whichever `rustc` PATH finds first.
set -eu
cd "$(dirname "$0")/../native"

RUSTC="$(rustup which --toolchain stable rustc)"
export RUSTC
for target in aarch64-apple-darwin x86_64-apple-darwin; do
  rustup run stable cargo build --release --target "$target"
done

cd ..
triple="$(rustup run stable rustc -vV | sed -n 's/^host: //p')"
mkdir -p src-tauri/binaries
out="src-tauri/binaries/edo-host-$triple"
lipo -create -output "$out" \
  native/target/aarch64-apple-darwin/release/edo-host \
  native/target/x86_64-apple-darwin/release/edo-host
# A universal build asks for each architecture's slice and may also ask for the
# universal-apple-darwin name. This one file already carries both slices, so it
# is copied under each name the bundler can request.
for target in aarch64-apple-darwin x86_64-apple-darwin universal-apple-darwin; do
  dest="src-tauri/binaries/edo-host-$target"
  [ "$dest" = "$out" ] || cp "$out" "$dest"
done
echo "sidecar: $(lipo -archs "$out") -> $out (+ per-target copies)"
