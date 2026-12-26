# Daruma 0.3.0

Release date: 2026-12-25

License: GPL-3.0-or-later

Daruma 0.3.0 is the **editing update**. It makes tracker editing faster from the keyboard and adds Mac and PC keyboard maps. It also brings Chordomat and Snail Keys chord writing on one track with a shared note Length and HOLD, chord editing in the Piano Scroll, and colour and crosshair controls for Lissajous art. Every feature from 0.2.0 is still here: a free, open-source microtonal tracker sequencer with any-EDO tuning and an interface in six languages.

## What's new in 0.3.0

- **Keyboard-first tracker editing.** Insert or delete rows on the cursor track or all tracks (`Alt+Enter` / `Alt+Backspace` and their `Shift` forms), duplicate a cell or block (`Cmd/Ctrl+D`), cut a block (`Cmd/Ctrl+X`), change the cursor track's note columns / voices (`Alt+Shift+→/←`), mute or solo (`Alt+Shift+M/S`), select the track, row or all (`Alt+Shift+T/L/A`), extend with `Shift+Home` / `Shift+End`, change the edit step (`Alt+.` / `Alt+,`), and edit the pattern order: new pattern (`Alt+Shift+N`), duplicate pattern (`Alt+Shift+D`), add to order (`Alt+Shift+O`), remove the selected order slot (`Alt+Shift+X`), and previous / next order slot (`Alt+PageUp` / `Alt+PageDown`).
- **Keyboard maps.** New Mac and PC keyboard image maps show the pattern editing keys and hotkeys. Open **Guide** (`F1`) → **Keymap**, press `?` and choose **Keyboard maps: Mac / PC**, or read `docs/KEYBOARD.md`. The maps are generated from the app's note keys and key table.
- **Chordomat.** Chordomat (the chord wheel, `Cmd+K`) now writes the whole chord into one cell on the selected track and raises that track's voice count to fit; it never spreads voices across tracks. It has its own signature icon in the Pattern toolbar. **HOLD** keeps the chosen or hovered chord sounding until HOLD is off or playback stops. The centre figure now eases into a new shape and shows a slow, soft glow while the chord sounds; the trace head and jittery dots are gone.
- **Shared note Length.** Chordomat and Snail Keys share a **Length** selector: Auto, 1/2 row, or 1, 2, 4, 8 or 16 rows. Auto keeps the tracker rule. Any other choice writes an explicit gate in ticks at the current song speed, clamped at the pattern end, and the choice is remembered. Chord library progressions write their chords on the selected track with the same Length.
- **Snail Keys.** Snail Keys (the spiral keyboard, `Cmd+J`) has its own spiral icon and **HOLD** builds a chord from up to four held keys. When two or more keys are held, a chord card in the empty corner draws the chord's Lissajous signature, names its shape and mood (or says `unclassified` with the real intervals), and lists each voice's cents and nearest just ratio. **Return** commits the held keys as one chord cell on the cursor track and advances the row. Clicks and `Shift+Enter` toggle held keys in and out, and the held set stays lit and sounding so it can be changed and committed again.
- **Piano Scroll.** The vertical view (formerly Piano Roll) keeps the length of every other note when you add, move or remove a note. Drawn gates snap to whole ticks from the note's own start, a moved bar keeps its length up to the pattern end, and a note without an explicit gate ends at the next event's micro-timed or swung frame. Daruma Native's Piano Scroll adds full chord editing: stacked voices in one cell, drag a voice, erase one voice, shared gate resizing, `Cmd`-click selection with `Delete` / `Backspace` and `Option+Up/Down` transpose, and a gutter that names the chord each row spells.
- **Lissajous art controls.** Every Lissajous device now has **Foreground** and **Background** colour pickers, a **Crosshair** switch and **Reset**, in the FX card and in a detached window. The colours and crosshair are saved with the device. Rainbow mode keeps its own spectrum and disables the foreground picker. The eight device presets, scale, trail and swap controls remain.
- **Instruments.** Adding or duplicating an instrument in the Instruments card now adds a track that uses it and widens every pattern, so the new instrument appears at once in the Pattern, Piano Scroll and the Mixer. Removing an instrument remaps or clears its track default and route, like its pattern cells.
- **Tool icons.** Chordomat, Snail Keys and PolyMetatron each have their own icon in the Pattern toolbar and menu.
- **Daruma Native.** The native Rust app follows the Chordomat, Snail Keys, Piano Scroll, Lissajous, instrument-list and keyboard changes, and its Guide lists the new shortcuts.
- **Fixes.** Fixed-size CLAP editors are no longer asked to resize (this avoids aborts in plugins such as ACE). CLAP instruments load on the main window thread, so JUCE editors open. The audio host now accepts WebSocket messages up to 1 GiB so large sample banks and WAV imports arrive, and it joins or exits client threads with a deadline so a stuck plugin cannot hold the audio port on quit.
- **Languages.** The interface in English, Russian, Simplified Chinese, Spanish, French and Arabic (right to left) covers the new controls. The translations are still a first draft and need native review.

## Downloads

| File | Platform | Notes |
| --- | --- | --- |
| `Daruma-0.3.0.dmg` | macOS 12+ (Apple silicon and Intel) | Universal build. Unsigned and not notarized. Read the install steps below. |
| `Daruma_0.3.0_x64-setup.exe` | Windows x86_64 | NSIS installer. Unsigned; Windows may show a SmartScreen warning. |
| `Daruma_0.3.0_amd64.deb` | Debian / Ubuntu x86_64 | Intel or AMD. |
| `Daruma_0.3.0_arm64.deb` | Debian / Ubuntu arm64 | ARM (aarch64). |
| `Daruma-0.3.0-x86_64.flatpak` | Linux x86_64 | Flatpak bundle. Not on Flathub. |
| `Daruma-0.3.0-aarch64.flatpak` | Linux arm64 | Flatpak bundle. Not on Flathub. |
| `daruma-native-0.3.0-macos-arm64.tar.gz` | macOS arm64 | Daruma Native (the native Rust desktop app) and `edo-host`. Unzip, then run `./daruma-native`. |
| `daruma-native-0.3.0-linux-x86_64.tar.gz` | Linux x86_64 | Daruma Native and `edo-host`. Extract, then run `./daruma-native`. |
| `daruma-native-0.3.0-windows-x86_64.zip` | Windows x86_64 | Daruma Native and `edo-host.exe`. Unzip, then run `daruma-native.exe`. |
| `daruma-web-0.3.0.tar.gz` | Web app | Static HTML web app. Unpack and serve the folder with any web server. |
| `daruma-0.3.0-source.tar.gz` | Source | Source code with `LICENSE`, `CREDITS.md`, and the `mi-plaits-dsp` submodule source. |
| `SHA256SUMS` | Checksums | SHA-256 for every file in this release. |

The Linux, macOS, and Windows files are built from tag `v0.3.0` by the release workflow. The `v0.2.0` and `v0.1.0` releases stay online with their own files and `SHA256SUMS`.

## Mirrors

GitHub Releases has the current 0.3.0 builds, the 0.3.0 source archive and the 0.3.0 `SHA256SUMS`. The mirrors still carry earlier 0.1.0 builds with their own checksums. They are not interchangeable with the files in this release:

- Yandex Disk (earlier macOS, Linux and source files from the 0.1.0 cycle; no Windows installer; own `SHA256SUMS`): <https://disk.yandex.ru/d/FoTy6WKyVnLP1A>
- Gumroad listing (optional; earlier macOS DMG and 0.1.0 source archive; own checksums on the listing page): <https://strangeloops.gumroad.com/l/daruma>
- Gitee (China mirror; no Windows installer): private; do not link it.

The project page at <https://daruma-releases.vercel.app/> links GitHub Releases for all builds, source and checksums.

## Install

### macOS (unsigned build)

The macOS 0.3.0 build is not signed with an Apple Developer ID and is not notarized. macOS blocks the first open.

1. Open the DMG.
2. Drag **Daruma** to **Applications**. Replace any older copy.
3. Right-click **Remove Quarantine.app** and choose **Open**.
4. Choose **Remove and Open**. If macOS asks again, choose **Open**.

The helper is also unsigned. It removes the download flag from Daruma only. It does not prove that the app is safe. If you do not want to use the helper, open **System Settings > Privacy & Security** and choose **Open Anyway** for Daruma.

### Windows

Run `Daruma_0.3.0_x64-setup.exe` and follow the installer. The installer is unsigned, so Windows SmartScreen may warn you.

### Debian or Ubuntu

Use the file for your processor:

```sh
sudo apt install ./Daruma_0.3.0_amd64.deb
```

For ARM, use `Daruma_0.3.0_arm64.deb`. Start Daruma from the application menu, or run `daruma`.

### Flatpak

```sh
flatpak install --user ./Daruma-0.3.0-x86_64.flatpak
flatpak run com.roseaudio.daruma
```

For ARM, use `Daruma-0.3.0-aarch64.flatpak`. It is a direct file, not a Flathub listing.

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

These checks apply only to the files in this 0.3.0 release. The 0.2.0 and 0.1.0 releases have their own `SHA256SUMS`. For Yandex Disk files, use the `SHA256SUMS` in that folder. For Gumroad files, use the checksums on the listing page. Do not check 0.1.0 mirror files against the 0.3.0 `SHA256SUMS`.

## Highlights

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

## Known limits in 0.3.0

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
- Source archive: `daruma-0.3.0-source.tar.gz` in this release
- License: GNU General Public License, version 3 or later (`GPL-3.0-or-later`); see `LICENSE` in the source archive and <https://daruma-releases.vercel.app/LICENSE>
- Credits and notices: `CREDITS.md` in the source archive and <https://daruma-releases.vercel.app/CREDITS.md>

Daruma is made by Rose and Buffy (an AI coding agent).
