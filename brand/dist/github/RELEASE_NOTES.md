# Daruma 0.3.1

Release date: 2026-12-27 (rebuilt 2026-12-28 with the native-style UI redesign and PolyMetatron seed scrollbar)

License: GPL-3.0-or-later

Daruma 0.3.1 is a **Daruma Native update**. Daruma Native's Guide now has a keyboard map with Mac and PC layouts, and its Pattern tab has block selection, a block clipboard, block duplicate and block transforms. The 0.3.1 downloads also bring the native-style UI redesign and a PolyMetatron seed scrollbar to Daruma and Daruma Native. Every feature from 0.3.0 is still here: a free, open-source microtonal tracker sequencer with any-EDO tuning, keyboard-first tracker editing, Chordomat, Snail Keys, Piano Scroll chord editing, Lissajous art controls and an interface in six languages.

## What's new in 0.3.1

- **Native-style UI redesign.** Daruma and Daruma Native share the new layout: a right-hand Instrument inspector, the Mixer as a workspace tab (`⌘4`), a two-row pattern toolbar, a vertical piano scroll (`⌘3`) and refreshed toolbars and panels. On macOS, an Intel-only plugin editor can open in its own window through the Rosetta audio host.
- **PolyMetatron seed scrollbar in both apps.** Drag the scrollbar below **Seed** to sweep the full 1–2147483646 range. The scrollbar, the typed seed and the dice button stay in sync, the preview follows each move, and the hover hint is translated into all six languages.
- **Guide keyboard map in Daruma Native.** Open **Guide** (`F1`) → **Keyboard map** to see the native key layout. The **Mac** / **PC** buttons switch layouts. The map shows a base action on each key, a modifier legend and shortcut cards for tracker editing, block selection, block transforms, row insert/delete, pattern and order keys, Piano Scroll, Chordomat and Snail Keys. **Shortcuts** holds the full text guide.
- **Block selection and clipboard in Daruma Native.** On the Pattern tab, a plain click starts a block and `Shift`-click extends it. `Shift`+arrows and `Shift+Home` / `Shift+End` extend the selection; `Cmd+A` selects the whole pattern; `Alt+Shift+T` / `L` select the cursor track / row and `Alt+Shift+A` collapses the selection back to the cursor. `Cmd+C` copies, `Cmd+X` cuts, `Cmd+V` pastes at the cursor, `Cmd+D` duplicates a block directly below itself, and `Delete` / `Backspace` clears the block. Cut, Copy, Paste and Select All in the menu bar act on the block when no text field is focused.
- **Block transforms in Daruma Native.** `Alt+↑` / `Alt+↓` transpose the block one degree (`Alt+Shift` moves one tuning period). `Alt+I` interpolates the volume or FX column between the block's ends. `Alt+[` / `Alt+]` shrink or expand the rows. `Alt+Shift+R` / `I` / `G` / `H` reverse, invert, glissando or humanize the block. Each transform works in one undo step.
- **Order-step keys in both apps.** `Alt+PageUp` / `Alt+PageDown` step through the order slots in Daruma and Daruma Native, as the keyboard map shows. `Alt+Shift+PageUp` / `Alt+Shift+PageDown` still works as an alias.
- **Docs.** `docs/KEYBOARD.md` and `docs/NATIVE_APP.md` describe the native keys and the Guide keyboard map.

## Downloads

| File | Platform | Notes |
| --- | --- | --- |
| `Daruma-0.3.1.dmg` | macOS 12+ (Apple silicon and Intel) | Universal build. Unsigned and not notarized. Read the install steps below. |
| `Daruma_0.3.1_x64-setup.exe` | Windows x86_64 | NSIS installer. Unsigned; Windows may show a SmartScreen warning. |
| `Daruma_0.3.1_amd64.deb` | Debian / Ubuntu x86_64 | Intel or AMD. |
| `Daruma_0.3.1_arm64.deb` | Debian / Ubuntu arm64 | ARM (aarch64). |
| `Daruma-0.3.1-x86_64.flatpak` | Linux x86_64 | Flatpak bundle. Not on Flathub. |
| `Daruma-0.3.1-aarch64.flatpak` | Linux arm64 | Flatpak bundle. Not on Flathub. |
| `daruma-native-0.3.1-macos-arm64.tar.gz` | macOS arm64 | Daruma Native with the Guide keyboard map and block transforms, and `edo-host`. Unpack, start `./edo-host --serve`, then run `./daruma-native`. |
| `daruma-native-0.3.1-linux-x86_64.tar.gz` | Linux x86_64 | Daruma Native and `edo-host`. Extract, start `./edo-host --serve`, then run `./daruma-native`. |
| `daruma-native-0.3.1-windows-x86_64.zip` | Windows x86_64 | Daruma Native and `edo-host.exe`. Unzip, start `edo-host.exe --serve`, then run `daruma-native.exe`. |
| `daruma-web-0.3.1.tar.gz` | Web app | Static HTML web app. Unpack and serve the folder with any web server. |
| `daruma-0.3.1-source.tar.gz` | Source | Source code with `LICENSE`, `CREDITS.md`, and the `mi-plaits-dsp` submodule source. |
| `Daruma-Keyboard-Map-0.3.1.pdf` | Guide (PDF) | Visual guide to the keyboard map: full Mac and PC keyboard maps, plus Daruma Native's Guide keyboard map and block transforms. |
| `SHA256SUMS` | Checksums | SHA-256 for every file in this release. |

The Linux, macOS, and Windows files are built from tag `v0.3.1` by the release workflow, which also packs the keyboard map visual guide PDF from the repository into the release and `SHA256SUMS`. The `v0.3.0`, `v0.2.0` and `v0.1.0` releases stay online with their own files and `SHA256SUMS`.

## Mirrors

GitHub Releases has the current 0.3.1 builds, the keyboard map guide, the 0.3.1 source archive and the 0.3.1 `SHA256SUMS`. The optional Gumroad listing also carries the 0.3.1 macOS DMG and the 0.3.1 source archive, with their own checksums on the listing page. The other mirrors still carry earlier 0.1.0 builds with their own checksums, and they are not interchangeable with the files in this release:

- Gumroad listing (optional; the 0.3.1 macOS DMG and the 0.3.1 source archive; checksums on the listing page): <https://strangeloops.gumroad.com/l/daruma>
- Yandex Disk (earlier macOS, Linux and source files from the 0.1.0 cycle; no Windows installer; own `SHA256SUMS`): <https://disk.yandex.ru/d/FoTy6WKyVnLP1A>
- Gitee (China mirror; no Windows installer): private; do not link it.

The project page at <https://daruma-releases.vercel.app/> links GitHub Releases for all builds, the keyboard map guide, source and checksums.

## Install

### macOS (unsigned build)

The macOS 0.3.1 build is not signed with an Apple Developer ID and is not notarized. macOS blocks the first open.

1. Open the DMG.
2. Drag **Daruma** to **Applications**. Replace any older copy.
3. Right-click **Remove Quarantine.app** and choose **Open**.
4. Choose **Remove and Open**. If macOS asks again, choose **Open**.

The helper is also unsigned. It removes the download flag from Daruma only. It does not prove that the app is safe. If you do not want to use the helper, open **System Settings > Privacy & Security** and choose **Open Anyway** for Daruma.

### Daruma Native (macOS)

Unpack `daruma-native-0.3.1-macos-arm64.tar.gz`. In the unpacked folder, start `./edo-host --serve &` and then run `./daruma-native`. If macOS blocks the app on first start, allow it in **System Settings > Privacy & Security**. To install it as an app bundle with an icon, unpack `daruma-0.3.1-source.tar.gz` and run `sh scripts/install-native-app.sh` in the source folder.

### Windows

Run `Daruma_0.3.1_x64-setup.exe` and follow the installer. The installer is unsigned, so Windows SmartScreen may warn you.

### Debian or Ubuntu

Use the file for your processor:

```sh
sudo apt install ./Daruma_0.3.1_amd64.deb
```

For ARM, use `Daruma_0.3.1_arm64.deb`. Start Daruma from the application menu, or run `daruma`.

### Flatpak

```sh
flatpak install --user ./Daruma-0.3.1-x86_64.flatpak
flatpak run com.roseaudio.daruma
```

For ARM, use `Daruma-0.3.1-aarch64.flatpak`. It is a direct file, not a Flathub listing.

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

These checks apply only to the files in this 0.3.1 release. The 0.3.0, 0.2.0 and 0.1.0 releases have their own `SHA256SUMS`. For Yandex Disk files, use the `SHA256SUMS` in that folder. For Gumroad files, use the checksums on the listing page. Do not check Yandex Disk files against the 0.3.1 `SHA256SUMS`.

## Highlights

- Guide keyboard map with Mac and PC layouts, in the app and in Daruma Native.
- Daruma Native block selection, block clipboard, block duplicate and block transforms on the Pattern tab.
- Keyboard-first tracker editing with Mac and PC keyboard maps in Guide → Keymap.
- Chordomat and Snail Keys write chords on one track, with a shared Length and HOLD.
- Piano Scroll chord editing and stable note lengths while editing.
- Lissajous art controls: foreground and background colours and a crosshair switch.
- Six-language interface: English, Russian, Simplified Chinese, Spanish, French and Arabic (right to left).
- Any-EDO tuning, maqam, Scala `.scl` files, and keyboard maps feed the pattern grid, Piano Scroll, Chordomat, and Snail Keys.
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

## Known limits in 0.3.1

- The translations are a first draft and need review by native speakers. Some music terms may change in a later update.
- The macOS build is unsigned and not notarized. macOS blocks the first open until you use `Remove Quarantine.app` or approve the app in System Settings. The Daruma Native archive is also unsigned.
- The Windows installer is unsigned.
- There is no auto-update. Return to this releases page or the official release page for new versions.
- Audio Unit and VST3 hosting are macOS-only. Windows hosts CLAP, VST2 and LADSPA. Linux hosts CLAP and LADSPA natively and Windows VST2 through Wine.
- The Flatpak bundle carries no Wine runtime, so the Wine VST2 host is not available inside it.
- Linux has no AppImage package. Plugin windows on Wayland use XWayland. The Flatpak is not on Flathub.
- If you find a problem, report it in the repository issues.

## Source, license, and support

- Official release page: <https://daruma-releases.vercel.app/>
- Keyboard map guide: `Daruma-Keyboard-Map-0.3.1.pdf` in this release
- Gumroad listing (optional; the 0.3.1 macOS DMG and the 0.3.1 source archive; checksums on the listing page): <https://strangeloops.gumroad.com/l/daruma>
- Source code repository: <https://github.com/jumpasafox-kata/daruma>
- Source archive: `daruma-0.3.1-source.tar.gz` in this release
- License: GNU General Public License, version 3 or later (`GPL-3.0-or-later`); see `LICENSE` in the source archive and <https://daruma-releases.vercel.app/LICENSE>
- Credits and notices: `CREDITS.md` in the source archive and <https://daruma-releases.vercel.app/CREDITS.md>

Daruma is made by Rose and Buffy (an AI coding agent).
