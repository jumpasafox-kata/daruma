# Daruma

Daruma is a free and open-source microtonal tracker sequencer with any-EDO
tuning, a pattern grid, piano roll, chord wheel, spiral keyboard, built-in synth
and native CLAP plugin hosting. It builds for macOS, Linux and Windows.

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

- **All builds:** [GitHub Releases](https://github.com/jumpasafox-kata/daruma/releases) has the macOS, Windows and Linux builds, the source archive, and `SHA256SUMS`.
- Downloads and project page: <https://daruma-releases.vercel.app/>
- Optional macOS-only listing: <https://strangeloops.gumroad.com/l/daruma> (the DMG and install notes are also in GitHub Releases).
- Mirrors without the Windows installer: [Gitee](https://gitee.com/jumpasafox/daruma-releases/releases/tag/v0.1.0) and [Yandex Disk](https://disk.yandex.ru/d/FoTy6WKyVnLP1A).
- Source archive for 0.1.0: `daruma-0.1.0-source.tar.gz` on GitHub Releases and both mirrors.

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
```

More detail is in `HANDOFF.md` and `docs/`.
