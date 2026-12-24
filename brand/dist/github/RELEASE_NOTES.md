# Daruma 0.2.0

Release date: 2026-12-24

License: GPL-3.0-or-later

Daruma 0.2.0 is the **language update**. It adds a translated interface, Help sheet, Guide tutorial steps and desktop menu in six languages, with right-to-left layout for Arabic. Every feature from 0.1.0 is still here: a free, open-source microtonal tracker sequencer with any-EDO tuning.

## What's new in 0.2.0

- **Six interface languages:** English, Russian (`ru`), Simplified Chinese (`zh-Hans`), Spanish (`es`), French (`fr`) and Arabic (`ar`, right to left).
- **Preferences → Language** picks the language. Daruma follows the system language until you choose one, and remembers the choice on the next launch. Changing the language reloads the window once.
- **The Help sheet, the Guide tutorial steps and the native desktop menu** follow the selected language too, not only the main window.
- **Arabic lays out right to left.** Code, shortcut keys and numbers stay readable left to right.
- **Preferences** shows the version number and labels 0.2.0 as the Language update.
- **The translations are a first draft and still need native review.** If a music term is wrong, report it in the repository issues.

### More in this 0.2.0 build

- **Windows VST2 and LADSPA plugins.** The Windows host loads 64-bit VST2 DLLs and LADSPA plugins in addition to CLAP. Windows VST2 editors idle and apply resize requests on the editor thread without pausing audio.
- **Linux Wine VST2 host.** The Linux `.deb` includes a Windows host that runs under Wine to load Windows VST2 DLLs. Engine settings has **Use Windows plugins (Wine)** and **Use the Linux plugin host**. Daruma remembers the choice across launches, and opening or restoring a song with a VST2 instrument or insert switches to Wine automatically. Install Wine separately (`sudo apt install wine`); the `.deb` recommends it.
- **Daruma Native updates.** The native Rust app adds a sampler with zones and PaulStretch, 21 note-notation spellings with bundled fonts, the Scale explorer, the Spiral keyboard, the Euclidean generator, FX editing and playback in the Pattern grid, and foldable side panels.
- **Fixes.** The note hover tooltip stays inside the window, and the Spiral keyboard and Scale explorer audition the selected note correctly.

## Downloads

| File | Platform | Notes |
| --- | --- | --- |
| `Daruma-0.2.0.dmg` | macOS 12+ (Apple silicon and Intel) | Universal build. Unsigned and not notarized. Read the install steps below. |
| `Daruma_0.2.0_x64-setup.exe` | Windows x86_64 | NSIS installer. Unsigned; Windows may show a SmartScreen warning. |
| `Daruma_0.2.0_amd64.deb` | Debian / Ubuntu x86_64 | Intel or AMD. |
| `Daruma_0.2.0_arm64.deb` | Debian / Ubuntu arm64 | ARM (aarch64). |
| `Daruma-0.2.0-x86_64.flatpak` | Linux x86_64 | Flatpak bundle. Not on Flathub. |
| `Daruma-0.2.0-aarch64.flatpak` | Linux arm64 | Flatpak bundle. Not on Flathub. |
| `daruma-native-0.2.0-macos-arm64.tar.gz` | macOS arm64 | First pass of the native Rust desktop app (Daruma Native) and `edo-host`. Unzip, then run `./daruma-native`. |
| `daruma-native-0.2.0-linux-x86_64.tar.gz` | Linux x86_64 | First pass of the native Rust desktop app and `edo-host`. Extract, then run `./daruma-native`. |
| `daruma-native-0.2.0-windows-x86_64.zip` | Windows x86_64 | First pass of the native Rust desktop app and `edo-host.exe`. Unzip, then run `daruma-native.exe`. |
| `daruma-web-0.2.0.tar.gz` | Web app | Static HTML web app. Unpack and serve the folder with any web server. |
| `daruma-0.2.0-source.tar.gz` | Source | Source code with `LICENSE`, `CREDITS.md`, and the `mi-plaits-dsp` submodule source. |
| `SHA256SUMS` | Checksums | SHA-256 for every file in this release. |

The Linux, macOS, and Windows files are built from tag `v0.2.0` by the release workflow. The `v0.1.0` release stays online with all of its files.

## Mirrors

GitHub Releases has the current 0.2.0 builds, the 0.2.0 source archive and the 0.2.0 `SHA256SUMS`. The mirrors still carry earlier 0.1.0 builds with their own checksums. They are not interchangeable with the files in this release:

- Yandex Disk (earlier macOS, Linux and source files from the 0.1.0 cycle; no Windows installer; own `SHA256SUMS`): <https://disk.yandex.ru/d/FoTy6WKyVnLP1A>
- Gumroad listing (optional; earlier macOS DMG and 0.1.0 source archive; own checksums on the listing page): <https://strangeloops.gumroad.com/l/daruma>
- Gitee (China mirror; no Windows installer): private; do not link it.

The project page at <https://daruma-releases.vercel.app/> links GitHub Releases for all builds, source and checksums.

## Install

### macOS (unsigned build)

The macOS 0.2.0 build is not signed with an Apple Developer ID and is not notarized. macOS blocks the first open.

1. Open the DMG.
2. Drag **Daruma** to **Applications**. Replace any older copy.
3. Right-click **Remove Quarantine.app** and choose **Open**.
4. Choose **Remove and Open**. If macOS asks again, choose **Open**.

The helper is also unsigned. It removes the download flag from Daruma only. It does not prove that the app is safe. If you do not want to use the helper, open **System Settings > Privacy & Security** and choose **Open Anyway** for Daruma.

### Windows

Run `Daruma_0.2.0_x64-setup.exe` and follow the installer. The installer is unsigned, so Windows SmartScreen may warn you.

### Debian or Ubuntu

Use the file for your processor:

```sh
sudo apt install ./Daruma_0.2.0_amd64.deb
```

For ARM, use `Daruma_0.2.0_arm64.deb`. Start Daruma from the application menu, or run `daruma`.

### Flatpak

```sh
flatpak install --user ./Daruma-0.2.0-x86_64.flatpak
flatpak run com.roseaudio.daruma
```

For ARM, use `Daruma-0.2.0-aarch64.flatpak`. It is a direct file, not a Flathub listing.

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

These checks apply only to the files in this 0.2.0 release. For Yandex Disk files, use the `SHA256SUMS` in that folder. For Gumroad files, use the checksums on the listing page. Do not check 0.1.0 mirror files against the 0.2.0 `SHA256SUMS`.

## Highlights

- Six-language interface: English, Russian, Simplified Chinese, Spanish, French and Arabic (right to left).
- Help sheet, Guide tutorial steps and desktop menu translated too.
- Any-EDO tuning, maqam, Scala `.scl` files, and keyboard maps feed the pattern grid, piano roll, chord wheel, and spiral keyboard.
- Pattern tracker, order list, automation, clips, and block editor share one song.
- Built-in synth, samples, and effect chains.
- Plugin hosting: CLAP and LADSPA on all platforms; Audio Unit and VST3 on macOS; VST2 on Windows and on Linux through Wine.
- Exports: `.drmi` project, Standard MIDI file, WAV bounce, and stems.
- Four tutorials, including **Techno 01**, plus a 31-EDO demo song.

## Requirements

- macOS 12 or later, Apple silicon or Intel
- Windows x86_64
- Linux x86_64 or aarch64
- Wine on Linux, only for Windows VST2 plugins
- An audio output device
- Plugins that match your platform and plugin format

## Known limits in 0.2.0

- The translations are a first draft and need review by native speakers. Some music terms may change in a later update.
- The macOS build is unsigned and not notarized. macOS blocks the first open until you use `Remove Quarantine.app` or approve the app in System Settings.
- The Windows installer is unsigned.
- There is no auto-update. Return to this releases page or the official release page for new versions.
- Audio Unit and VST3 hosting are macOS-only. Windows hosts CLAP, VST2 and LADSPA. Linux hosts CLAP and LADSPA natively and Windows VST2 through Wine.
- The Flatpak bundle carries no Wine runtime, so the Wine VST2 host is not available inside it.
- Linux has no AppImage package. Plugin windows on Wayland use XWayland. The Flatpak is not on Flathub.
- If you find a problem, report it in the repository issues.

## Source, license, and support

- Official release page: <https://daruma-releases.vercel.app/>
- Gumroad listing (earlier 0.1.0 macOS DMG and 0.1.0 source archive; own checksums on the listing page): <https://strangeloops.gumroad.com/l/daruma>
- Source code repository: <https://github.com/jumpasafox-kata/daruma>
- Source archive: `daruma-0.2.0-source.tar.gz` in this release
- License: GNU General Public License, version 3 or later (`GPL-3.0-or-later`); see `LICENSE` in the source archive and <https://daruma-releases.vercel.app/LICENSE>
- Credits and notices: `CREDITS.md` in the source archive and <https://daruma-releases.vercel.app/CREDITS.md>

Daruma is made by Rose and Buffy (an AI coding agent).
