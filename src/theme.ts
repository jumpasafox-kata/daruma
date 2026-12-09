// Applies the Renoise palettes in `themes.ts` to the interface: every colour the
// UI uses is a CSS custom property, so switching a theme is setting those
// properties on :root. The pattern editor draws on a canvas, which cannot read
// CSS, so it asks for a resolved palette instead.

import { DARUMA_THEMES } from './daruma-themes';
import { DEFAULT_THEME, THEMES, type Theme } from './themes';

const STORAGE_KEY = 'edo.theme';

export interface PatternPalette {
  bg: string;
  row4: string;
  row16: string;
  playBg: string;
  playFg: string;
  num: string;
  num4: string;
  note: string;
  off: string;
  cut: string;
  inst: string;
  vol: string;
  fx: string;
  empty: string;
  sel: string;
  selLine: string;
  cursor: string;
  cursorBg: string;
  grid: string;
  sep: string;
}

export interface ScopeColors {
  bg: string;
  grid: string;
  dim: string;
  accent: string;
  accent2: string;
  ok: string;
}

let current: Theme | null = null;
let resolved: PatternPalette | null = null;
let resolvedScopes: ScopeColors | null = null;

const ALL_THEMES: Theme[] = [...THEMES, ...DARUMA_THEMES];

export function themes(): Theme[] {
  return ALL_THEMES;
}

export interface ThemeGroup {
  label: string;
  match: (theme: Theme) => boolean;
}

/** The picker's groups, in order. A theme matches exactly one. */
export function themeGroups(): ThemeGroup[] {
  return [
    { label: 'Daruma themes', match: (theme) => Boolean(theme.custom) },
    { label: 'Renoise themes', match: (theme) => !theme.custom && !theme.legacy },
    { label: 'More (older themes)', match: (theme) => !theme.custom && Boolean(theme.legacy) },
  ];
}

export function currentThemeId(): string {
  return current?.id ?? DEFAULT_THEME;
}

/** Paint the whole UI with `id`, remembering the choice for next launch. */
export function applyTheme(id: string): Theme {
  const theme = ALL_THEMES.find((t) => t.id === id) ?? ALL_THEMES[0]!;
  const root = document.documentElement;
  for (const [key, value] of Object.entries(theme.vars)) {
    root.style.setProperty(`--${key}`, value);
  }
  current = theme;
  resolved = null; // the canvas palettes are derived from the properties
  resolvedScopes = null;
  try {
    localStorage.setItem(STORAGE_KEY, theme.id);
  } catch {
    // Storage can be unavailable in a sandboxed window; the theme still applies.
  }
  return theme;
}

/** Restore the saved theme, or Renoise's default on first run. */
export function initTheme(): Theme {
  let saved: string | null = null;
  try {
    saved = localStorage.getItem(STORAGE_KEY);
  } catch {
    saved = null;
  }
  return applyTheme(saved ?? DEFAULT_THEME);
}

/** Colours for the scope views, read once per theme change. */
export function scopeColors(): ScopeColors {
  if (resolvedScopes) return resolvedScopes;
  const css = getComputedStyle(document.documentElement);
  const v = (name: string, fallback: string): string => css.getPropertyValue(name).trim() || fallback;
  resolvedScopes = {
    bg: v('--pat-bg', '#161616'),
    grid: v('--pat-grid', '#2a2a2a'),
    dim: v('--dim-2', '#6b6b6b'),
    accent: v('--accent', '#f16a32'),
    accent2: v('--accent-2', '#42c1ea'),
    ok: v('--ok', '#2a905e'),
  };
  return resolvedScopes;
}

/** Canvas colours, read once per theme change rather than once per frame. */
export function patternPalette(): PatternPalette {
  if (resolved) return resolved;
  const css = getComputedStyle(document.documentElement);
  const v = (name: string, fallback: string): string => css.getPropertyValue(name).trim() || fallback;
  resolved = {
    bg: v('--pat-bg', '#161616'),
    row4: v('--pat-row4', '#292929'),
    row16: v('--pat-row16', '#2f2f2f'),
    playBg: v('--pat-play-bg', '#994000'),
    playFg: v('--pat-play-fg', '#ffffff'),
    num: v('--pat-num', '#949494'),
    num4: v('--pat-num4', '#ffffff'),
    note: v('--pat-note', '#c8c8c8'),
    off: v('--pat-off', '#7d7d7d'),
    cut: v('--pat-cut', '#b45022'),
    inst: v('--pat-inst', '#d4ce2a'),
    vol: v('--pat-vol', '#9ed68c'),
    fx: v('--pat-fx', '#ba68bb'),
    empty: v('--pat-empty', '#424242'),
    sel: v('--pat-sel', '#5c3a1f'),
    selLine: v('--pat-sel-line', '#803918'),
    cursor: v('--pat-cursor', '#f16a32'),
    cursorBg: v('--pat-cursor-bg', '#2e241c'),
    grid: v('--pat-grid', '#2a2a2a'),
    sep: v('--pat-sep', '#232323'),
  };
  return resolved;
}
