# Credits and notices

Daruma is free and open-source software. It is a collaboration between a human
and a machine:

- **Rose** — project direction, design decisions, requirements, testing and
  release decisions.
- **Buffy** (the Freebuff coding agent, an AI) — most of the implementation:
  application code, native audio host, packaging, scripts and documentation,
  working under Rose's direction.

AI systems can make mistakes. Review the code and test the app before you rely
on it.

## License

Rose's original code and documentation are licensed under the GNU General
Public License, version 3 or any later version (GPL-3.0-or-later); see
`LICENSE`. Third-party components, and portions adapted from or based on
third-party work listed below, are not relicensed by Rose and keep their own
terms. Where a third-party term conflicts with the GPL, that term governs the
affected portion.

## Third-party components and notices

- **PaulStretch** (`native/src/paulstretch.rs`, the PaulStretch panel and its
  settings) — adapted from PaulStretch / `paulstretch_cpp` by Nasca Octavian
  Paul, https://github.com/paulnasca/paulstretch_cpp. The source headers license
  it under GPL-2.0-or-later (version 2 or any later version); the stretch core,
  spectral effects, free envelopes and binaural beats follow that code.

- **mi-plaits-dsp** (`native/vendor/mi-plaits-dsp`) — MIT License, Copyright
  (c) 2022 Oliver Rockstedt. A Rust port of DSP code from Mutable Instruments
  Plaits; see its `LICENSE.txt`.
- **Bundled fonts** (`public/fonts`) — OpenDyslexic and OpenDyslexic Mono
  (SIL Open Font License 1.1 and Creative Commons Attribution 3.0), and Noto
  Naskh Arabic and Noto script subsets (SIL Open Font License 1.1). See
  `public/fonts/CREDITS.md` and the license files beside the fonts.
- **Generative rhythm ideas** — `src/generative.ts` is adapted from Firma
  Tovaren's "Hypnotic Time Engine" (Max for Live, author @MINODURO). The
  original Max patch is not included, and no license or permission for the
  adaptation is recorded in this tree. This file is excluded from Rose's GPL
  grant until its terms are confirmed.
- **Sternmull vector shapes and presets** — `native/src/vector.rs` is an
  independent Rust implementation of geometry from Sternmull's public Max for
  Live devices: five close readings and ten creative reinterpretations
  inspired by the rest of the profile (shapes 5–14), written as original
  figures without copying the patchers. Shape 14 is an original harmonic bank
  inspired by the idea of `sincos 4001`, not a port of its graph. `src/fx.ts`
  uses the colour and drawing presets of
  Sternmull's Oscilloscope 2.0. The original devices are reference material,
  are not included, and keep their own terms (CC BY-NC-SA, or no license for
  `sincos 4001`). Credit: Sternmull,
  <https://maxforlive.com/profile/user/sternmull>. To the extent those portions
  are derivative works, CC BY-NC-SA applies.
- **Oscilloscope layout** — `src/scopes.ts` follows the waveform and XY scope
  pair and pad behaviour of RyanRitchie's Oscilloscope (Max for Live). The
  original device is not included; its terms remain with its author.
- **Renoise themes** — `src/themes.ts` contains colour values generated from
  theme files bundled with Renoise 3.5.4. No license or permission for
  redistribution is recorded in this tree. This file is excluded from Rose's
  GPL grant and remains subject to any rights of the Renoise authors. Daruma is
  not affiliated with or endorsed by Renoise.
- **Reference material** — `inspiration/` (Iconfactory freeware) and
  `research/` (third-party Max patches) are not part of the build, are excluded
  from the source archive and keep their own terms. Do not redistribute them
  with Daruma.
- **Build dependencies** — Vite, TypeScript, Tauri, Rust crates and other
  packages remain under their own licenses; see `bun.lock` and the Cargo lock
  files.
