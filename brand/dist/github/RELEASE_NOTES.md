# Daruma 0.1.0

Release date: 2026-12-10  
License: GPL-3.0-or-later

Daruma 0.1.0 is the first public release. It is a free, open-source microtonal tracker sequencer with any-EDO tuning.

## Downloads

| File | Platform | Notes |
| --- | --- | --- |
| `Daruma-0.1.0.dmg` | macOS 12+ (Apple silicon and Intel) | Universal build. Unsigned and not notarized. Read the install steps below. |
| `Daruma_0.1.0_x64-setup.exe` | Windows x86_64 | NSIS installer. Unsigned; Windows may show a SmartScreen warning. |
| `Daruma_0.1.0_amd64.deb` | Debian / Ubuntu x86_64 | Intel or AMD. |
| `Daruma_0.1.0_arm64.deb` | Debian / Ubuntu arm64 | ARM (aarch64). |
| `Daruma-0.1.0-x86_64.flatpak` | Linux x86_64 | Flatpak bundle. Not on Flathub. |
| `Daruma-0.1.0-aarch64.flatpak` | Linux arm64 | Flatpak bundle. Not on Flathub. |
| `daruma-0.1.0-source.tar.gz` | Source | Source code with `LICENSE`, `CREDITS.md`, and the `mi-plaits-dsp` submodule source. |
| `SHA256SUMS` | Checksums | SHA-256 for every file in this release. |

The Linux, macOS, and Windows files are built from tag `v0.1.0` by the release workflow.

## Mirrors

GitHub Releases has the current builds, the source archive and `SHA256SUMS`. These mirrors carry earlier builds with their own checksums:

- Yandex Disk (earlier macOS, Linux and source files; no Windows installer; own `SHA256SUMS`): <https://disk.yandex.ru/d/FoTy6WKyVnLP1A>
- Gumroad listing (optional; earlier macOS DMG and source archive; own checksums on the listing page): <https://strangeloops.gumroad.com/l/daruma>

## Install

### macOS (unsigned build)

The macOS 0.1.0 build is not signed with an Apple Developer ID and is not notarized. macOS blocks the first open.

1. Open the DMG.
2. Drag **Daruma** to **Applications**. Replace any older copy.
3. Right-click **Remove Quarantine.app** and choose **Open**.
4. Choose **Remove and Open**. If macOS asks again, choose **Open**.

The helper is also unsigned. It removes the download flag from Daruma only. It does not prove that the app is safe. If you do not want to use the helper, open **System Settings > Privacy & Security** and choose **Open Anyway** for Daruma.

### Windows

Run `Daruma_0.1.0_x64-setup.exe` and follow the installer. The installer is unsigned, so Windows SmartScreen may warn you.

### Debian or Ubuntu

Use the file for your processor:

```sh
sudo apt install ./Daruma_0.1.0_amd64.deb
```

For ARM, use `Daruma_0.1.0_arm64.deb`. Start Daruma from the application menu, or run `daruma`.

### Flatpak

```sh
flatpak install --user ./Daruma-0.1.0-x86_64.flatpak
flatpak run com.roseaudio.daruma
```

For ARM, use `Daruma-0.1.0-aarch64.flatpak`. It is a direct file, not a Flathub listing.

## Verify the downloads

Keep `SHA256SUMS` in the same folder as the downloaded files. On macOS, or on Linux with `shasum`:

```sh
shasum -a 256 -c SHA256SUMS
```

On Linux, you can also use:

```sh
sha256sum -c SHA256SUMS
```

Each line must end with `OK`. If a line fails, do not open the file. Download it again.

These checks apply to the files in this release. For Yandex Disk files, use the `SHA256SUMS` in that folder. For Gumroad files, use the checksums on the listing page.

## Highlights

- Any-EDO tuning, maqam, Scala `.scl` files, and keyboard maps feed the pattern grid, piano roll, chord wheel, and spiral keyboard.
- Pattern tracker, order list, automation, clips, and block editor share one song.
- Built-in synth, samples, and effect chains.
- Plugin hosting: CLAP on macOS, Linux and Windows; Audio Unit and VST3 on macOS.
- Exports: `.drmi` project, Standard MIDI file, WAV bounce, and stems.
- Four tutorials, including **Techno 01**, plus a 31-EDO demo song.

## Requirements

- macOS 12 or later, Apple silicon or Intel
- Windows x86_64
- Linux x86_64 or aarch64
- An audio output device
- Plugins that match your platform and plugin format

## Known limits in 0.1.0

- The macOS build is unsigned and not notarized. macOS blocks the first open until you use `Remove Quarantine.app` or approve the app in System Settings.
- The Windows installer is unsigned.
- There is no auto-update. Return to this releases page or the official release page for new versions.
- Audio Unit and VST3 hosting are macOS-only. Windows and Linux host CLAP.
- Linux has no AppImage package. Plugin windows on Wayland use XWayland. The Flatpak is not on Flathub.
- Windows is new in this release. If you find a problem, report it in the repository issues.

## Source, license, and support

- Official release page: <https://daruma-releases.vercel.app/>
- Gumroad listing (earlier macOS DMG and source archive; own checksums on the listing page): <https://strangeloops.gumroad.com/l/daruma>
- Source code repository: <https://github.com/jumpasafox-kata/daruma>
- Source archive: `daruma-0.1.0-source.tar.gz` in this release
- License: GNU General Public License, version 3 or later (`GPL-3.0-or-later`); see `LICENSE` in the source archive and <https://daruma-releases.vercel.app/LICENSE>
- Credits and notices: `CREDITS.md` in the source archive and <https://daruma-releases.vercel.app/CREDITS.md>

Daruma is made by Rose and Buffy (an AI coding agent).
