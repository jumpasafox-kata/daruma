# Daruma B-type

**Experimental.** Daruma B-type is an early prototype with fewer features than
Daruma Tauri. Keep the experimental disclaimer in the README.

Daruma B-type is the Blood-language port of Daruma. Its one canonical home is
`blood/` for the Blood package and `native/` for the `edo-host` source in the
main repository:
[jumpasafox-kata/daruma](https://github.com/jumpasafox-kata/daruma).

This repository is a generated mirror. Do not edit it here. Edit `blood/`,
`native/`, the brand art in `brand/tools/build.py`,
`scripts/install-blood-app.sh`, `scripts/build-edo-host.sh`, or the mirror
files in `packaging/darumaz/` in the main repository. Then run
`python3 scripts/sync-darumaz.py /path/to/darumaz` (or `bun run blood:sync`).
`bun run blood:sync:check` fails if this mirror differs from the main
repository.

- `blood/` is a Blood package. Run `blood guide` for syntax, `blood guide std`
  for typed stdlib signatures, and `blood guide list` for all topics.
  Run `blood check`, `blood lint` and `blood test` after edits.
- Do not use `let mut`; write explicit `pub`/`priv`, `fails { }` and `provide`.
- `blood/gui.blood` is the native `pkg/ui` window; `blood/main.blood` is the
  `darumaz` CLI. The core modules are `chords.blood`, `tuning.blood`,
  `sevish.blood`, `notations.blood`, `song.blood`, `euclid.blood`,
  `vector.blood`, `host.blood`, `render.blood`, `generative.blood`,
  `midi.blood`, `score.blood` and the generated 79-theme `themes.blood`.
- `native/` is the Rust source for `edo-host`. Build it with
  `sh build-edo-host.sh`; the output is `native/target/release/edo-host` for the
  current Mac architecture. Do not commit host binaries.
- `assets/Darumaz.icns` and `assets/Darumaz.ico` come from the main
  repository's `brand/Darumaz.icns` and `brand/Darumaz.ico` output (`brand/tools/build.py`). Do not edit
  the icon copies by hand.
- `install.sh` is a copy of the main repository's
  `scripts/install-blood-app.sh`; `build-edo-host.sh` is a copy of its
  `scripts/build-edo-host.sh`. `install.sh` builds and installs `Daruma B-type.app`,
  bundles the source-built `edo-host`, and installs the `darumaz` CLI on macOS.
