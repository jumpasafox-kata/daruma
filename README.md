# Daruma

Daruma is a free and open-source microtonal tracker sequencer with any-EDO
tuning, a pattern grid, piano scroll, Chordomat, Snail Keys, built-in synth
and native CLAP plugin hosting. It builds for macOS, Linux and Windows.

The interface comes in English, Russian, Simplified Chinese, Spanish, French and
Arabic (right to left). Pick a language in Preferences → Language. The Help
sheet, Guide tutorial steps and native menu follow it. The translations are a
first pass and need native review.

Daruma is a human-and-machine collaboration. Rose directs the project, design
and product decisions. Buffy, the Freebuff coding agent (an AI), wrote most of
the implementation. AI systems make mistakes, so review the code and test the
app before you rely on it.

## License

Rose's original code and documentation are licensed under the GNU General
Public License, version 3 or any later version (`GPL-3.0-or-later`). See
`LICENSE`. Third-party material and exceptions keep their own terms; credits,
licenses and exceptions are in `CREDITS.md`.

The `com.roseaudio.daruma` app ID is a legacy identifier kept for compatibility.
"Rose Audio" is not a company.

## Releases and source

- **All builds (0.3.1 published):** [GitHub Releases](https://github.com/jumpasafox-kata/daruma/releases) has the 0.3.1 macOS, Windows and Linux builds, the 0.3.1 source archive, and the 0.3.1 `SHA256SUMS`. The `v0.3.0`, `v0.2.0` and `v0.1.0` GitHub Releases stay online with their own files and `SHA256SUMS`.
- Downloads and project page: <https://daruma-releases.vercel.app/>
- **Earlier mirror builds with their own checksums (0.1.0):** The [Yandex Disk mirror](https://disk.yandex.ru/d/FoTy6WKyVnLP1A) carries earlier 0.1.0 macOS, Linux and source files (no Windows installer), with its own `SHA256SUMS`. The optional [Gumroad listing](https://strangeloops.gumroad.com/l/daruma) carries an earlier 0.1.0 macOS DMG and the 0.1.0 source archive, with its own checksums on the listing page.
- Source archive: `daruma-0.3.1-source.tar.gz` is on GitHub Releases for 0.3.1; the 0.3.0, 0.2.0 and 0.1.0 source archives stay on their GitHub Releases, and `daruma-0.1.0-source.tar.gz` stays on the Gumroad listing. The Yandex Disk mirror carries an earlier 0.1.0 source archive with its own `SHA256SUMS`.

The reference folders `inspiration/` and `research/` are not part of Daruma.
They keep their own terms and are excluded from the source archive.

## Build

The build needs Bun, Rust, Tauri prerequisites and the platform packages listed
in `HANDOFF.md`.

```
bun install
bun run build       # type-check, checks and web build
bun run dev         # frontend on http://127.0.0.1:5177
bun run host:build  # Rust audio host
bun run app:build   # Tauri desktop app
bun run native:run  # native Rust app (Daruma Native)
```

## Native app and web app

Daruma ships in two forms:

- **Daruma Native** (`native-app/`): the native Rust desktop app, forked from
  the HTML interface. This first pass opens, edits and saves `.drmi` projects
  and plays them through `edo-host`. Build with `bun run native:build`; test with
  `bun run native:test`. See `docs/NATIVE_APP.md` for limits and keys.
- **Web app** (`dist/`): the HTML interface, still built and shipped as
  `daruma-web-<version>.tar.gz` (`bun run web:package`). The project page keeps
  working as a website.

Release assets add `daruma-native-<version>-{macos-arm64,linux-x86_64}.tar.gz`,
`daruma-native-<version>-windows-x86_64.zip` and `daruma-web-<version>.tar.gz`
next to the Tauri packages.

More detail is in `HANDOFF.md` and `docs/`.
