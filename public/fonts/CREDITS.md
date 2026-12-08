# Bundled fonts

All files are unmodified copies. Nothing here is fetched at runtime.

## OpenDyslexic-Regular.woff2 / OpenDyslexic-Bold.woff2

- **Source:** `compiled/` on the project's GitHub repository,
  <https://github.com/antijingoist/opendyslexic> (branch `main`), retrieved
  2026-12-04. These are the author's own build, not a mirror.
- **License:** SIL Open Font License 1.1 — see `OFL.txt` in this directory,
  taken from the same repository. Copyright (c) 2019-07-29 Abbie Gonzalez,
  with Reserved Font Name OpenDyslexic.
- **Used for:** the interface when the transport bar's `Aa` toggle is on.

## OpenDyslexicMono-Regular.otf

- **Source:** tag `20160623-Stable` of the project's earlier repository,
  <https://github.com/antijingoist/open-dyslexic>, file
  `otf/OpenDyslexicMono-Regular.otf`. This is the same artifact the Homebrew
  cask `font-opendyslexic` installs, and the only compiled OpenDyslexic Mono the
  author distributes at a stable URL — the current compiled release and the
  itch.io download both ship it as this 2015 build, and the newer sources in
  `forge.hackers.town/antijingoist/opendyslexic` contain the Mono only as a
  Glyphs source (`sources/opendyslexic-mono/OpenDyslexic-Mono.glyphs`), not as
  a built font.
- **Version:** 1.001 (name table: `OpenDyslexicMono`, Regular).
- **SHA-256:** `cbb54f92f232b2314339a076c1e9a8ee9bbed227dfd89448800d08aff4e0f436`
- **License:** Creative Commons Attribution 3.0 Unported, as stated in the
  font's own name table: "Fonts are © Bitstream. OpenDyslexic changes and
  additional glyphs by Abelardo Gonzalez are licensed under a Creative Commons
  Attribution 3.0 Unported License. Based on a work at http://dyslexicfonts.com.
  _2012 by Abelardo Gonzalez." It is not under the OFL that the newer UI
  weights use; CC BY 3.0 requires this credit and permits bundling and
  redistribution, including commercially.
- **Widths:** every glyph advances 732/1000 em (a few are double or zero), so
  the tracker's columns line up. It has no braille block (U+2800-28FF), which
  is why the grid's font stack keeps the system monospace behind it.
- **Used for:** the pattern grid when the `Aa` toggle is on.

## NotoNaskhArabic-Regular.woff2

- **Source:** the `@fontsource/noto-naskh-arabic` package (v5) on npm, whose
  Arabic-subset woff2 is built from Google's Noto Naskh Arabic. Retrieved from
  the package CDN 2026-12-04.
- **Coverage:** the Arabic subset only (52 KB) — Arabic script, presentation
  forms and Arabic Supplement. It has no Latin glyphs, so the CSS `@font-face`
  gives it a `unicode-range` and the interface keeps its monospace for
  everything else.
- **License:** SIL Open Font License 1.1 — see `NotoNaskhArabic-OFL.txt` in this
  directory. Copyright 2022 The Noto Project Authors
  (<https://github.com/notofonts/arabic>).
- **Used for:** the Arabic spellings of the maqam degrees, next to the Latin
  code and romanisation in the keys legend, and in the pattern's hover readout.

## NotoSansRunic-Regular.woff2, NotoSansOgham-Regular.woff2, NotoSansOldHungarian-Regular.woff2, NotoSansCoptic-Regular.woff2, NotoSansGothic-Regular.woff2

- **Source:** the script-subset woff2 files served by Google Fonts for Noto Sans
  Runic, Noto Sans Ogham, Noto Sans Old Hungarian, Noto Sans Coptic and Noto Sans
  Gothic, retrieved 2026-12-07 from
  `fonts.gstatic.com`. These are the first (`unicode-range`-limited) face in each
  family's CSS, not the Latin subset: 3.5 KB, 1.3 KB, 17 KB, 14 KB and 2.7 KB.
  The source families are the Noto Project's
  (<https://github.com/notofonts>); the files are unmodified copies.
- **Coverage:** Runic U+16A0-16F8, Ogham U+1680-169C, Old Hungarian
  U+10C80-10CFF, Coptic U+03E2-03EF and U+2C80-2CFF (the standard seven
  demotic letters are in the Greek block) and Gothic U+10330-1034F. Each `@font-face`
  in `src/style.css` repeats its block as a `unicode-range`, so the faces only
  supply the script glyphs and leave the interface monospace alone.
- **SHA-256:**
  - Runic `3ca789eca2c28026ab8a22332a63298d05b2604a3f8a4b78786f799a0a859b49`
  - Ogham `48fe467d799f90a9a9851dc3b4692e4473adf4c22b3feca4a10b36cbfc657300`
  - Gothic `e7fd30975796a92fbda66733c39fb10f55b9bdc8a6fd8128962706a9abd687a8`
  - Coptic `b5b1c927ad872575ae67e62bef181f1eea3adeae79ac9d7cea5a5634a19c48d9`
  - Old Hungarian `be203ec3deaae402c4f33520aa41844e08859690fb5103e9169806d131a074c8`
- **License:** SIL Open Font License 1.1 — see `NotoSansScripts-OFL.txt` in this
  directory. Copyright 2022 The Noto Project Authors
  (<https://github.com/notofonts>).
- **Used for:** the Runic, Ogham, Old Hungarian, Coptic and Gothic note columns
  in the pattern grid, their hover readouts and the keys legend.
