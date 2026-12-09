// Original Daruma palettes. They live beside the generated Renoise list rather
// than inside it, so regenerating that list cannot overwrite them.
import { inkOn, mixColor } from './theme-color';
import type { Theme } from './themes';

interface DarumaSeed {
  id: string;
  name: string;
  mode: 'dark' | 'light';
  bg: string;
  panel: string;
  well: string;
  text: string;
  dim: string;
  accent: string;
  accent2: string;
  ok: string;
  fx: string;
}

/**
 * Builds a full theme from nine seeds. Every property is written, because
 * `applyTheme` only sets the keys a theme carries: a missing key would keep the
 * previous theme's colour. The derived shades keep light and dark themes on the
 * same structure, so every panel, line and control has a sane role.
 */
function darumaTheme(seed: DarumaSeed): Theme {
  const dark = seed.mode === 'dark';
  const { bg, panel, well, text, dim, accent, accent2, ok, fx } = seed;
  const panel2 = mixColor(panel, text, dark ? 0.06 : 0.04);
  const line = mixColor(panel, text, dark ? 0.13 : 0.12);
  const lineSoft = mixColor(panel, text, dark ? 0.07 : 0.06);
  const text2 = mixColor(text, bg, 0.12);
  const dim2 = mixColor(dim, bg, dark ? 0.1 : 0.06);
  const dim3 = mixColor(dim, bg, dark ? 0.38 : 0.2);
  const bright = dark ? mixColor(text, '#ffffff', 0.55) : mixColor(text, '#000000', 0.35);
  // The active-button text is `accent` on `accent-bg`; a light tint of the
  // accent would leave that pair below 4.5:1, so keep the tint deep.
  const accentBg = mixColor(bg, accent, dark ? 0.1 : 0.08);
  const accentLine = mixColor(accent, text, 0.18);
  const btnBg = mixColor(panel, text, dark ? 0.07 : 0.05);
  const btnHover = mixColor(panel, text, dark ? 0.14 : 0.1);
  const btnLine = mixColor(panel, text, dark ? 0.12 : 0.1);
  const btnLineHover = mixColor(panel, text, dark ? 0.2 : 0.16);
  const inputBg = mixColor(bg, panel, 0.45);
  const sliderTrack = mixColor(panel, bg, 0.3);
  const selBg = mixColor(bg, accent, dark ? 0.32 : 0.18);
  const selLine = mixColor(accent, bg, 0.2);
  const selText = inkOn(selBg);
  const modalBg = mixColor(panel, bg, 0.2);
  const kbdBg = mixColor(panel, text, dark ? 0.1 : 0.06);
  const kbdLine = mixColor(panel, text, dark ? 0.2 : 0.14);

  const status = (color: string, strength: number): { bg: string; line: string; text: string } => {
    const base = mixColor(bg, color, strength);
    return {
      bg: base,
      line: mixColor(color, bg, 0.38),
      text: mixColor(inkOn(base), color, 0.3),
    };
  };
  const okSet = status(ok, dark ? 0.24 : 0.12);
  const infoSet = status(accent2, dark ? 0.22 : 0.1);
  const muteSet = status(accent, dark ? 0.26 : 0.12);
  const soloSet = status(accent2, dark ? 0.22 : 0.1);

  const patBg = dark ? mixColor(bg, '#000000', 0.16) : mixColor(bg, '#ffffff', 0.3);
  const pat = (color: string): string => (dark ? color : mixColor(color, text, 0.32));
  const patRow4 = mixColor(patBg, text, dark ? 0.07 : 0.05);
  const patRow16 = mixColor(patBg, text, dark ? 0.12 : 0.09);
  const patEmpty = mixColor(patBg, text, dark ? 0.16 : 0.22);
  const patSel = mixColor(patBg, accent, dark ? 0.3 : 0.16);
  const patSelLine = mixColor(accent, patBg, 0.2);
  const patCursorBg = mixColor(patBg, accent, dark ? 0.2 : 0.12);
  const patGrid = mixColor(patBg, text, dark ? 0.12 : 0.14);
  const patSep = mixColor(patBg, text, dark ? 0.07 : 0.05);

  return {
    id: seed.id,
    name: seed.name,
    custom: true,
    vars: {
      bg,
      panel,
      'panel-2': panel2,
      well,
      line,
      'line-soft': lineSoft,
      text,
      'text-2': text2,
      dim,
      'dim-2': dim2,
      'dim-3': dim3,
      bright,
      accent,
      'accent-bg': accentBg,
      'accent-line': accentLine,
      'accent-2': accent2,
      ok,
      'btn-bg': btnBg,
      'btn-bg-hover': btnHover,
      'btn-line': btnLine,
      'btn-line-hover': btnLineHover,
      'btn-text': text,
      'input-bg': inputBg,
      'slider-track': sliderTrack,
      'slider-knob': dim,
      'slider-knob-line': text2,
      'sel-bg': selBg,
      'sel-line': selLine,
      'sel-text': selText,
      'ok-bg': okSet.bg,
      'ok-line': okSet.line,
      'ok-text': okSet.text,
      'info-bg': infoSet.bg,
      'info-line': infoSet.line,
      'info-text': infoSet.text,
      'mute-bg': muteSet.bg,
      'mute-line': muteSet.line,
      'mute-text': muteSet.text,
      'solo-bg': soloSet.bg,
      'solo-line': soloSet.line,
      'solo-text': soloSet.text,
      'meter-a': ok,
      'meter-b': accent2,
      'meter-c': accent,
      'kbd-bg': kbdBg,
      'kbd-line': kbdLine,
      'modal-bg': modalBg,
      'modal-line': line,
      code: pat(fx),
      'pat-bg': patBg,
      'pat-row4': patRow4,
      'pat-row16': patRow16,
      'pat-play-bg': accent,
      'pat-play-fg': inkOn(accent),
      'pat-num': dim,
      'pat-num4': bright,
      'pat-note': text,
      'pat-off': dim2,
      'pat-cut': pat(accent),
      'pat-inst': pat(accent2),
      'pat-vol': pat(ok),
      'pat-fx': pat(fx),
      'pat-empty': patEmpty,
      'pat-sel': patSel,
      'pat-sel-line': patSelLine,
      'pat-cursor': pat(accent),
      'pat-cursor-bg': patCursorBg,
      'pat-grid': patGrid,
      'pat-sep': patSep,
    },
  };
}

const DARUMA_SEEDS: DarumaSeed[] = [
  {
    id: 'daruma-sumi',
    name: 'Sumi',
    mode: 'dark',
    bg: '#131313',
    panel: '#1d1d1d',
    well: '#181818',
    text: '#e9e3d8',
    dim: '#9a9388',
    accent: '#e05a33',
    accent2: '#5aa88a',
    ok: '#5aa88a',
    fx: '#b58ac9',
  },
  {
    id: 'daruma-koyo',
    name: 'Koyo',
    mode: 'dark',
    bg: '#1a130f',
    panel: '#241b15',
    well: '#1f1712',
    text: '#e9dcc9',
    dim: '#9b8a74',
    accent: '#d97a32',
    accent2: '#97a95c',
    ok: '#7fa05c',
    fx: '#c76b83',
  },
  {
    id: 'daruma-rin',
    name: 'Rin',
    mode: 'dark',
    bg: '#0e1320',
    panel: '#171d2c',
    well: '#131a27',
    text: '#dde4f2',
    dim: '#8793a8',
    accent: '#6f8fe8',
    accent2: '#d9b25f',
    ok: '#5fa88b',
    fx: '#c77bb5',
  },
  {
    id: 'daruma-matcha',
    name: 'Matcha',
    mode: 'dark',
    bg: '#10140f',
    panel: '#1a2118',
    well: '#151b13',
    text: '#e0e8d5',
    dim: '#94a184',
    accent: '#8fbf6a',
    accent2: '#c9a25e',
    ok: '#8fbf6a',
    fx: '#7fa6c9',
  },
  {
    id: 'daruma-yoru',
    name: 'Yoru',
    mode: 'dark',
    bg: '#080b14',
    panel: '#101728',
    well: '#0c1220',
    text: '#d8e4ff',
    dim: '#7f8ca6',
    accent: '#3fd0d4',
    accent2: '#ff6f9c',
    ok: '#4ed6a0',
    fx: '#b58aff',
  },
  {
    id: 'daruma-ume',
    name: 'Ume',
    mode: 'dark',
    bg: '#1a1016',
    panel: '#261722',
    well: '#20131c',
    text: '#f0dce5',
    dim: '#a58a97',
    accent: '#e06a9a',
    accent2: '#d9b25f',
    ok: '#8fbf9a',
    fx: '#8f9fe0',
  },
  {
    id: 'daruma-tide',
    name: 'Tide',
    mode: 'dark',
    bg: '#081616',
    panel: '#0f2323',
    well: '#0c1d1d',
    text: '#d8ece8',
    dim: '#82a09b',
    accent: '#4fd1b5',
    accent2: '#ff8a5c',
    ok: '#4fd18a',
    fx: '#c79ae0',
  },
  {
    id: 'daruma-carbon',
    name: 'Carbon',
    mode: 'dark',
    bg: '#141414',
    panel: '#1f1f1f',
    well: '#191919',
    text: '#dedede',
    dim: '#8d8d8d',
    accent: '#ff5d5d',
    accent2: '#9aa7b8',
    ok: '#7fbf8f',
    fx: '#b58ac9',
  },
  {
    id: 'daruma-washi',
    name: 'Washi',
    mode: 'light',
    bg: '#f2ede3',
    panel: '#e7dfd1',
    well: '#f7f3eb',
    text: '#2a2621',
    dim: '#635b50',
    accent: '#a83a24',
    accent2: '#315e7b',
    ok: '#3f7a5a',
    fx: '#7a4f8f',
  },
  {
    id: 'daruma-sakura',
    name: 'Sakura',
    mode: 'light',
    bg: '#f7ecef',
    panel: '#efe0e5',
    well: '#fbf4f6',
    text: '#34252b',
    dim: '#6f555e',
    accent: '#a83f63',
    accent2: '#426b7a',
    ok: '#4f8a6a',
    fx: '#7f5a9f',
  },
  {
    id: 'daruma-sora',
    name: 'Sora',
    mode: 'light',
    bg: '#eaf1f7',
    panel: '#dfe9f1',
    well: '#f2f7fb',
    text: '#1e2a33',
    dim: '#56656f',
    accent: '#286383',
    accent2: '#954a1e',
    ok: '#3f7a5a',
    fx: '#7f5a9f',
  },
  {
    id: 'daruma-kogane',
    name: 'Kogane',
    mode: 'light',
    bg: '#f6f0df',
    panel: '#ece2c8',
    well: '#fbf7ea',
    text: '#332b1c',
    dim: '#6f6048',
    accent: '#855213',
    accent2: '#41627b',
    ok: '#5f7a3f',
    fx: '#7f4f8a',
  },
];

export const DARUMA_THEMES: Theme[] = DARUMA_SEEDS.map(darumaTheme);
