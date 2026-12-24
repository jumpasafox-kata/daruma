# PaulStretch in the sampler

Daruma's sampler can run a sample through PaulStretch's spectral time
stretcher. The engine is `native/src/paulstretch.rs`, adapted from
[paulnasca/paulstretch_cpp](https://github.com/paulnasca/paulstretch_cpp)
(GPL-2.0-or-later; see `CREDITS.md`).

## Where the settings live

- **Sampler zone** — open a sample instrument's **Sampler** tab, select a
  zone, and use the **PaulStretch** card at the bottom of the tab. Notes that
  land on that zone carry the settings. The card starts off; **Enable**
  creates the settings. Once enabled, the preset picker offers Stretch ×8,
  Ambient wash, Infinite pad, Metallic choir and Shorten, and *Clear* removes
  them.
- **Clip** — in the Studio's Clips list, set a clip's **Mode** to
  **PaulStretch**. The clip gets its own panel. A clip with no settings of its
  own inherits the zone's; resample and granular clips ignore the zone's
  PaulStretch settings and keep the plain sample read head.

The settings travel with the sample payload to the native host and are saved in
the project file (`.drmi`).

## Parameters

| Group | Controls |
| --- | --- |
| Stretch | Mode (Stretch up to 10,000×, HyperStretch up to 10^18×, Shorten below 1×), amount, Freeze, FFT size (64–32768, half the FFT), window (Rectangular, Hamming, Hann, Blackman, Blackman-Harris), onset detection sensitivity |
| Spectral effects | Pitch shift (cents), octave mixer (−2, −1, 0, +1, +1½, +2), frequency shift (Hz), harmonics (frequency, bandwidth in cents, 1–100 harmonics, Gaussian peaks), tonal/noise (preserve, bandwidth), spread (bandwidth), band filter (low, high, high damping, stop band), free filter, compressor (power) |
| Free envelopes | Stretch multiplier over input position (×0.25–×4, 0.5 = ×1); free filter over log frequency 20 Hz–Nyquist (−36…+36 dB, 0.5 = 0 dB). Both have smoothing and linear/cosine interpolation. Drag points on the curve, click empty space to add, double-click to remove, *Reset* for the flat curve. |
| Binaural beats | On/off, stereo mode (Left/Right, Right/Left, Symmetric), mono mix, beat frequency in Hz, and an optional beat-frequency curve over input position (0–60 Hz). The voice runs two spectral channels (left and right sample channels when the sample is stereo) and the Hilbert all-pass binaural processor. |

## Playback notes

- A PaulStretch note or clip reads its input at the normal sample ratio (for a
  clip, only the clip's Pitch). The stretch amount is spectral. A one-shot
  window ends when the stretched input runs out; a looped window, or any window
  shorter than three FFT blocks, keeps sounding until the note or clip ends.
- Freeze is read when the note starts in this version; toggling it on a held
  note needs a new note.
- The stretch-multiplier and binaural-frequency curves use input progress, so
  over a loop they follow the loop.
- Free-envelope edits apply to the next note that starts.
- The sampler voice is stereo while PaulStretch is active (two spectral
  channels), so stereo samples keep their two sides and binaural beats reach
  both ears.

## Code map

- `native/src/paulstretch.rs` — FFT, stretch core, ProcessedStretch effects,
  free-envelope tables, Hilbert binaural beats and the streaming `PsVoice`.
- `native/src/synth.rs` — `SampleSpec.ps`, `Voice` stereo sample path.
- `native/src/main.rs` — `parse_paulstretch` and `parse_free_curve`.
- `src/paulstretch.ts`, `src/psui.ts` — types, defaults, normalisation and the
  shared panel.
- `src/sequencer.ts`, `src/native.ts`, `src/timing.ts` — payloads and clip
  timing.
