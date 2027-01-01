# Daruma tutorial videos

Motion-graphics engine for the Daruma tutorial videos. It turns stills and frame
sequences of the real Daruma 0.1.0 interface into short, caption-driven tutorial
clips with the Daruma brand look: Georgia and Arial type, ink, warm white and red,
animated callouts, a pointer, and the one-eyed Daruma mascot.

It renders four episodes, each in two formats:

- `*_9x16.mp4` — 1080 × 1920, 30 fps. For RedNote, Instagram Reels and YouTube Shorts.
- `*_16x9.mp4` — 1920 × 1080, 30 fps. For YouTube.

Each episode also gets a title-card cover in the same two sizes.

## Quick start

Runs on macOS: it reads the system fonts Georgia, Arial and Hiragino / Arial Unicode
(fallback for the ⌘ glyph). Needs Python 3 with Pillow and `ffmpeg` on `PATH`.

```
bun run video:build                        # all 8 videos and 8 covers
python3 brand/tools/video/build.py all     # the same, without bun
```

Output goes to `brand/dist/video/` (ignored by git):

```
brand/dist/video/01-hear-the-tuning_9x16.mp4   … 04-techno-01_16x9.mp4
brand/dist/video/covers/01-hear-the-tuning_9x16.jpg … 04-techno-01_16x9.jpg
```

## Commands

| Command | What it does |
| --- | --- |
| `build.py all` | Render the 8 videos and 8 covers into `brand/dist/video/`. |
| `build.py one 02 v` | Render one video. `v` = 1080 × 1920, `h` = 1920 × 1080. Optional output path as 4th argument. |
| `build.py covers` | Build the 8 cover JPGs only. |
| `build.py preview 02 v 5.5 11.6` | Save PNG frames at the given times into `brand/dist/video/preview/`. |
| `build.py scenes` | Print the scene table and each scene's lowest text (`layout_bottom`). Fast check, no render. |

A full `all` run takes about four minutes on an Apple silicon Mac.

## Episodes

| # | Slug | Length | What it teaches | Music bed |
| --- | --- | --- | --- | --- |
| 01 | `hear-the-tuning` | 23.4 s | Daruma opens on a 31-EDO song, Harmonics. Press Space. 31 equal steps, 38.71 cents each. Switch to 53-EDO. | `audio/ep1.flac` |
| 02 | `chord-wheel` | 26.8 s | Open Chordomat (⌘K), hover a shape, walk the ring, write a chord (shown in Piano Scroll), same shape in 31-EDO and 12-EDO. | `audio/ep2.flac` |
| 03 | `spiral-keyboard` | 23.0 s | Open the Spiral (⌘J), walk the keys with `[` and `]`, jump an octave with `{` and `}`, click to write. | `audio/ep3.flac` |
| 04 | `techno-01` | 22.4 s | Techno 01: four patterns (A Intro, B Groove, C Drop, D Break), the Arranger order (28 slots, 112 bars), and the guide's one edit. | `audio/ep4.flac` |

## Folder map

```
brand/tools/video/
  vgfx.py       toolkit: palette, type (T, T1), backgrounds, Lissajous figure, mascot,
                Still and Seq sources, Card (rounded screenshot card with zoom and overlays)
  scenes.py     scene classes: HookScene, DemoScene, TuningScene, ArrangerScene, EndScene
  episodes.py   the four episode scripts: copy, timings, crops, overlays
  build.py      CLI: renders frames with Pillow and pipes them to ffmpeg
  capture.mjs   re-captures stills/ and frames/ from the running app (Playwright)
  stills/       12 PNG stills of the 1440 × 900 window at 2x (2880 × 1800)
  frames/       frame sequences: p31 (31-EDO playback), p53 (53-EDO playback), spiralwalk2
  audio/        ep1.flac … ep4.flac, 48 kHz stereo music beds
```

## Output specs

- H.264 High, level 4.2, yuv420p, 30 fps, BT.709 tagged (matrix, transfer, primaries, range).
- AAC LC, 48 kHz, stereo, 192 kbps. Fast start. Tags: artist "Daruma", album "Daruma Tutorials", track n/4.
- Music: about −16 LUFS integrated, true peak −1.5 dBFS or lower.
- Covers: 1080 × 1920 and 1280 × 720 JPEG. They are the final frame of each hook (title card).
- There is no voice-over. On-screen captions carry the steps. The vertical layout keeps
  all text above y ≈ 1460 px, so the lower ~460 px stay free for platform UI.
- Frame 0 is the start of the title-card fade-in. Use `covers/` for thumbnails, or a frame after 0.5 s.

## How it works

- `episodes.py` holds the episode scripts. Each episode is a list of
  `(start, length, scene)` tuples in seconds, and `build.py` checks that they cover the
  episode duration. A scene is a `hook`, `demo`, `tuning`, `arranger` or `end` dict.
  Captions, headlines and chip labels are in `episodes.py`; the hook and end-card copy
  is in `episodes.py` (`hook_segs`, `HOOK_SUB`) and `scenes.py` (`EndScene`).
- Demo scenes take a source, a headline, paragraphs, optional keycap or chip rows,
  and optional `overlays`. A `Still('name', crop)` carries its own crop box; a `Seq`
  (pre-clipped frames) gets `crop=(x0, y0, x1, y1)` beside the source. All boxes are CSS
  pixels of the 1440 × 900 window. Overlay boxes (`spot`, `rings`, `ptr`) use the same
  units; `DemoScene.prepare()` maps them through the crop and the clamped zoom window,
  so they stay on their target while the card zooms 3–4 %, and stops with an error if
  a point falls outside the crop.
- `vgfx.Card` draws the rounded card, its shadow and border, crops/zooms the source,
  and paints the overlays on top: spotlight with dimmed surroundings, pulsing ring,
  pointer with click ripple. Overlays are clipped to the card mask.
- Frame timing: 0.40 s crossfade between scenes. Hooks and end cards draw an animated
  Lissajous figure behind the mascot.
- `build.py` builds each frame as RGB, writes the raw bytes to `ffmpeg`, and the audio
  bed is muxed in the same pass. `ffmpeg` logs go to `brand/dist/video/preview/`.

## Change copy or timing

Edit `episodes.py` (captions, headlines, chip labels), `scenes.py` (end-card copy) or
`build.py` (ffmpeg metadata). Then run `build.py one <ep> <v|h>` or `bun run video:build`.
`build.py scenes` shows the lowest text line of every scene; keep it under about 1460 px
in the vertical format and 900 px in the horizontal format.

## Re-capture the UI

`stills/` and `frames/` were captured from the real frontend in headless Chromium at
1440 × 900 with device scale 2 (DPR 2). To capture again against a newer build:

1. Start the frontend: `bun run dev` (port 5177).
2. Start the audio host: `bun run host`, or the installed app's host
   (`/Applications/Daruma Tauri.app/Contents/MacOS/edo-host --serve --port 8766`).
3. Make `playwright-core` importable and give `capture.mjs` a Chrome binary:
   `bun add -d playwright-core` (or set `NODE_PATH`), and `DARUMA_CHROME=/path/to/Chrome`
   if the browser is not in `~/Library/Caches/ms-playwright/chromium-*`.
4. Run `bun brand/tools/video/capture.mjs`. It replays the same clicks and keys an
   artist uses: welcome sheet, chord cursor and Chordomat (maj, min, 12-EDO), Piano Scroll,
   Spiral walk and octave jump, Techno 01 with the guide open and the Arranger in
   focus, then records the 31-EDO and 53-EDO playback frames and the Spiral-walk
   frames (panel boxes `CLIP_MAIN` and `CLIP_SPIRAL` at the top of the file). Old
   frame files for a tag are removed before that tag is recorded. A failed session
   exits non-zero; check `stills/` and `frames/` before you rebuild.

If the UI layout moves, the crop boxes and overlay points in `episodes.py` must
follow. `build.py preview <ep> <fmt> <t…>` shows a frame without rendering the clip.

## Audio beds

`audio/ep1.flac` … `ep4.flac` are FLAC (lossless, 48 kHz stereo, 16-bit). They are cut
from renders of Daruma's own built-in demo songs, so the music matches what the
screens show:

| Bed | Source songs | Cut |
| --- | --- | --- |
| ep1 | "Harmonics" (31-EDO) → "Fifty-Three Steps" (53-EDO) | crossfade lands on the 53-EDO scene at 14.6 s |
| ep2 | "Tutorial 02 · 31 Steps of Color" (31-EDO) → "Tutorial 03 · Motion & Space" (12-EDO) | 0.8 s crossfade that starts at the 12-EDO cut (19.6 s) and is complete at 20.4 s |
| ep3 | "Harmonics" (31-EDO) | 9.0 s to the end |
| ep4 | "Techno 01" (12-EDO) | first 22.4 s, 2.5 s fade-out |

Each bed ends with a fade and is normalised to about −16 LUFS with true peak at or
below −1.5 dBFS. To change music, drop a new `audio/epN.flac` (or `.wav`) with the
same length as the episode and rebuild. To check a bed:

```
ffmpeg -hide_banner -nostats -i brand/tools/video/audio/ep2.flac -filter_complex ebur128=peak=true -f null -
```

## Add a fifth episode

1. Capture any new stills or frame sequences into `stills/` or `frames/` (extend
   `capture.mjs` so the capture stays reproducible).
2. Add a branch to `ep()` in `episodes.py` (info dict + scene list), its hook text in
   `hook_segs`, `HOOK_SUB` and `HOOK_LISS`, and an audio bed `audio/ep5.flac`.
3. Add `'05'` to `EPS` in `build.py` and update the `/ 04` counters (`scenes.py`
   `make_topbar`, `build.py` track metadata) and the docs.

## Credits and constraints

- The footage is the real Daruma interface; no mock screens. Added graphics are the
  title cards, pointer, rings, spotlights, keycap labels, tuning numbers, the
  arrangement strip and the brand type.
- `stills/`, `frames/` and `audio/` hold only Daruma's own UI, mascot and demo songs.
  No third-party footage, music or fonts.
- The mascot is `brand/png/daruma-idle-512.png` (one-eyed idle face). Do not swap it
  for the achieved or closed faces.
