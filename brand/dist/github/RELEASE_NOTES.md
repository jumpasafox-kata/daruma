# Daruma Trifecta 0.5.0

Release date: 2027-01-01

License: GPL-3.0-or-later

Daruma Trifecta 0.5.0 is the first release of the three-app Daruma family: **Daruma Tauri**, **Daruma Rusty** (Rust) and **Daruma B-type** (Blood).

**Daruma Tauri is the most complete app.** Use Daruma Tauri for full songs, plugins, samples and exports.

**Disclaimer: Daruma Rusty (Rust) and Daruma B-type (Blood) are experimental experiments.** They are early prototypes with fewer features, rough edges and unfinished parts. They can break, crash or lose work. Keep backups, do not rely on them for important projects, and use Daruma Tauri for complete work. They are provided as-is, with no warranty.

Each app's source has its own home on GitHub:

- **Daruma Tauri (complete):** <https://github.com/jumpasafox-kata/daruma>
- **Daruma Rusty (Rust, experimental):** <https://github.com/jumpasafox-kata/daruma-rusty>
- **Daruma B-type (Blood, experimental):** <https://github.com/jumpasafox-kata/darumaz>

## What's new in 0.5.0

- **Daruma Trifecta 0.5.0.** All three apps now carry version 0.5.0. Daruma Tauri and Daruma Rusty keep their shared `.drmi` projects and `edo-host` audio engine; Daruma B-type adds a native desktop app and red icon.
- **Daruma Tauri.** Adds the Piano Keys window with a shared REC switch across Chordomat, Snail Keys and Piano Keys, draggable titlebars for Chordomat and Snail Keys, picker follow-ups, and **File → New** opens the start screen with a fresh-project flow and an unsaved-changes prompt.
- **Daruma Rusty (experimental).** Gets the Piano Keys window, picker follow-ups, draggable titlebars, File → New start screen, and the new crab-daruma app icon and start-screen splash.
- **Daruma B-type (experimental).** Gets a native Blood desktop app with ten tabs (Pattern, Scroll, Arranger, Mixer, Chords, Snail, Tuning, Sound, Rhythm, Studio), 79 themes, Piano Keys, a start screen and the red Blood app icon. Its renderer adds filters, sends, returns and more waveforms.
- **Docs.** `README.md`, `docs/NATIVE_APP.md` and `brand/dist/MIRRORS.md` describe the three apps and their source homes.

## Downloads

| File | App | Platform | Notes |
| --- | --- | --- | --- |
| `Daruma-0.5.0.dmg` | Daruma Tauri (complete) | macOS 12+ (Apple silicon and Intel) | Universal build. Unsigned and not notarized. Read the install steps below. |
| `Daruma.Tauri_0.5.0_x64-setup.exe` | Daruma Tauri (complete) | Windows x86_64 | NSIS installer. Unsigned; Windows may show a SmartScreen warning. |
| `Daruma.Tauri_0.5.0_amd64.deb` | Daruma Tauri (complete) | Debian / Ubuntu x86_64 | Intel or AMD. |
| `Daruma.Tauri_0.5.0_arm64.deb` | Daruma Tauri (complete) | Debian / Ubuntu arm64 | ARM (aarch64). |
| `Daruma-0.5.0-x86_64.flatpak` | Daruma Tauri (complete) | Linux x86_64 | Flatpak bundle. Not on Flathub. |
| `Daruma-0.5.0-aarch64.flatpak` | Daruma Tauri (complete) | Linux arm64 | Flatpak bundle. Not on Flathub. |
| `daruma-native-0.5.0-macos-arm64.tar.gz` | Daruma Rusty (experimental) | macOS arm64 | `daruma-native` and `edo-host`. Unpack, start `./edo-host --serve`, then run `./daruma-native`. |
| `daruma-native-0.5.0-linux-x86_64.tar.gz` | Daruma Rusty (experimental) | Linux x86_64 | `daruma-native` and `edo-host`. Extract, start `./edo-host --serve`, then run `./daruma-native`. |
| `daruma-native-0.5.0-windows-x86_64.zip` | Daruma Rusty (experimental) | Windows x86_64 | `daruma-native` and `edo-host.exe`. Unzip, start `edo-host.exe --serve`, then run `daruma-native.exe`. |
| `daruma-web-0.5.0.tar.gz` | Web app | Browser | Static HTML web app. Unpack and serve the folder with any web server, or open the hosted copy at <https://daruma-web-app.vercel.app/>. |
| `daruma-0.5.0-source.tar.gz` | Source (all three apps) | Any | Source code for Daruma Tauri, Daruma Rusty and Daruma B-type, with `LICENSE`, `CREDITS.md`, and the `mi-plaits-dsp` submodule source. |
| `SHA256SUMS` | Checksums | Any | SHA-256 for every file in this release. |

The Linux, macOS and Windows files are built from tag `v0.5.0` by the release workflow. `SHA256SUMS` uses the same file names as the release assets. Daruma B-type is not in the release workflow binaries; build its native app and CLI from its source repository. The earlier releases stay online with their own files and `SHA256SUMS`.

## Mirrors

GitHub Releases has the current 0.5.0 builds, the web app archive, the 0.5.0 source archive and the 0.5.0 `SHA256SUMS`. The hosted web app is at <https://daruma-web-app.vercel.app/>. The optional Gumroad listing carries the 0.5.0 macOS DMG (Daruma Tauri) and the 0.5.0 source archive, with their own checksums on the listing page. The live [itch.io page](https://catattakprotonme.itch.io/daruma) carries 10 0.5.0 files: the six Daruma Tauri desktop builds, the three Daruma Rusty archives and `SHA256SUMS`; the web and source archives link to GitHub Releases. Yandex Disk and Gitee still carry earlier 0.1.0 builds with their own checksums, and they are not interchangeable with the files in this release:

- Gumroad listing (optional; the 0.5.0 macOS DMG and the 0.5.0 source archive; checksums on the listing page): <https://strangeloops.gumroad.com/l/daruma>
- itch.io (10 files: the six Daruma Tauri desktop builds, the three Daruma Rusty archives and `SHA256SUMS`; the web and source archives link to GitHub Releases): <https://catattakprotonme.itch.io/daruma>
- Yandex Disk (earlier macOS, Linux and source files from the 0.1.0 cycle; no Windows installer; own `SHA256SUMS`): <https://disk.yandex.ru/d/FoTy6WKyVnLP1A>
- Gitee (China mirror; no Windows installer): private; do not link it.

The project page at <https://daruma-releases.vercel.app/> links GitHub Releases for all builds, the hosted web app, the [itch.io page](https://catattakprotonme.itch.io/daruma), source and checksums.

## Install

### macOS (unsigned build)

The macOS 0.5.0 build is not signed with an Apple Developer ID and is not notarized. macOS blocks the first open.

1. Open the DMG.
2. Drag **Daruma Tauri** to **Applications**. Replace any older copy.
3. Right-click **Remove Quarantine.app** and choose **Open**.
4. Choose **Remove and Open**. If macOS asks again, choose **Open**.

The helper is also unsigned. It removes the download flag from the copied app and opens it. It does not prove the app is safe.

### Windows

Run `Daruma.Tauri_0.5.0_x64-setup.exe`. It is unsigned, so Windows SmartScreen may ask you to confirm.

### Linux

Install `Daruma.Tauri_0.5.0_amd64.deb` with `sudo apt install ./Daruma.Tauri_0.5.0_amd64.deb`, or run the Flatpak bundle with `flatpak install --bundle Daruma-0.5.0-x86_64.flatpak`.

### Daruma Rusty (experimental)

Unpack the archive for your platform. Start `edo-host --serve` in one terminal, then run `daruma-native` in another. On macOS, `scripts/install-native-app.sh` in the Daruma Rusty source repository builds and installs a `Daruma Rusty.app` bundle.

### Daruma B-type (experimental)

Build from source in <https://github.com/jumpasafox-kata/darumaz> with the Blood toolchain. See that repository's README and `scripts/install-blood-app.sh`.

## Checksums

Use `SHA256SUMS` from this release to verify every download. The itch.io uploads are the same 0.5.0 files, so the same `SHA256SUMS` values apply. The Gumroad listing carries the macOS DMG and the source archive with their own checksums on the listing page.

## License

GPL-3.0-or-later. See `LICENSE` and `CREDITS.md`.
