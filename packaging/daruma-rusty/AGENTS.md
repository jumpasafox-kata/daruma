# Daruma Rusty

Daruma Rusty is the experimental native Rust desktop app for Daruma. Its one
canonical home is the main Daruma repository:
[jumpasafox-kata/daruma](https://github.com/jumpasafox-kata/daruma).

This repository is a generated source mirror of `native-app/`, `native/` and
the native build helpers from the main repository. Do not edit it here. Edit
the main repository, then run `python3 scripts/sync-daruma-rusty.py
/path/to/daruma-rusty` (or `bun run rusty:sync`). `bun run rusty:sync:check`
fails if this mirror differs from the main repository.

- `native-app/` is the egui desktop app (`daruma-native`). Run
  `cargo test --manifest-path native-app/Cargo.toml` and
  `cargo check --manifest-path native-app/Cargo.toml` after changes.
- `native/` is the Rust audio host (`edo-host`) and its platform crate. The
  vendored `mi-plaits-dsp` source is included here for standalone builds.
- `index.html`, `src/locales/` and `src/wavetable-data.ts` are copied compile-time inputs; do not edit them here.
- `scripts/` holds copies of the main repository's build and install scripts.
- `brand/` holds icon copies from the main repository's `brand/` output. Do
  not edit them by hand.
- This app is experimental. Keep the experimental disclaimer in the README.
