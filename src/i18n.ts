// Interface languages for Daruma.
//
// The app ships English source strings; `src/locales/en.json` lists every
// translatable string in a fixed order and each `src/locales/<locale>.json`
// holds the same number of translations in the same order. English stays the
// source of truth, so a missing locale file never stops the app from starting.
//
// The interface is built with innerHTML and textContent all over the code, so
// translation works on the rendered DOM: text nodes and a small set of
// attributes (titles, placeholders, accessible labels) are matched against the
// catalog, and a MutationObserver translates nodes that are rendered later.
// Dynamic strings carry `{0}`, `{1}` placeholders and are matched by pattern.
// Elements marked `data-no-i18n` are left alone: names of songs, instruments,
// samples, tunings, themes and plugins are data, not interface copy.
//
// The Help sheet is translated as whole HTML blocks (`data-help`), because
// translating its text nodes one by one would split sentences at every
// inline <kbd>/<code> element. The Workflow/Guide manual prose stays English in
// this pass. The native desktop menu is rebuilt by the Rust shell from the
// labels the page sends it.

import en from './locales/en.json';
import ru from './locales/ru.json';
import zh from './locales/zh.json';
import es from './locales/es.json';
import fr from './locales/fr.json';
import ar from './locales/ar.json';
import helpEn from './locales/help-en.json';
import helpRu from './locales/help-ru.json';
import helpZh from './locales/help-zh.json';
import helpEs from './locales/help-es.json';
import helpFr from './locales/help-fr.json';
import helpAr from './locales/help-ar.json';

export type Locale = 'en' | 'ru' | 'zh' | 'es' | 'fr' | 'ar';

export interface LocaleInfo {
  id: Locale;
  /** Name of the language in that language. */
  label: string;
  /** BCP 47 tag for <html lang>. */
  tag: string;
  dir: 'ltr' | 'rtl';
}

export const LOCALES: LocaleInfo[] = [
  { id: 'en', label: 'English', tag: 'en', dir: 'ltr' },
  { id: 'ru', label: 'Русский', tag: 'ru', dir: 'ltr' },
  { id: 'zh', label: '简体中文', tag: 'zh-Hans', dir: 'ltr' },
  { id: 'es', label: 'Español', tag: 'es', dir: 'ltr' },
  { id: 'fr', label: 'Français', tag: 'fr', dir: 'ltr' },
  { id: 'ar', label: 'العربية', tag: 'ar', dir: 'rtl' },
];

const STORAGE_KEY = 'daruma.locale';
const TRANSLATABLE_ATTRS = ['title', 'placeholder', 'aria-label', 'aria-description'];
const SKIP_SELECTOR = '[data-no-i18n], [data-help], script, style, kbd, code, pre, textarea';

const SOURCES: Record<Locale, string[]> = {
  en,
  ru,
  zh,
  es,
  fr,
  ar,
};

const HELP_SOURCES: Record<Locale, string[]> = {
  en: helpEn,
  ru: helpRu,
  zh: helpZh,
  es: helpEs,
  fr: helpFr,
  ar: helpAr,
};

function isLocale(value: string | null | undefined): value is Locale {
  return value === 'en' || value === 'ru' || value === 'zh' || value === 'es' || value === 'fr' || value === 'ar';
}

function matchLanguage(tag: string): Locale | null {
  const t = tag.toLowerCase();
  if (t === 'en' || t.startsWith('en-')) return 'en';
  if (t.startsWith('ru')) return 'ru';
  if (t.startsWith('zh')) return 'zh';
  if (t.startsWith('es')) return 'es';
  if (t.startsWith('fr')) return 'fr';
  if (t.startsWith('ar')) return 'ar';
  return null;
}

/** Saved choice first; then the system language; English otherwise. */
function detectLocale(): Locale {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (isLocale(saved)) return saved;
  } catch {
    // Storage can be unavailable; the system language still applies.
  }
  const nav = typeof navigator === 'undefined' ? undefined : navigator;
  const tags = nav ? [...(nav.languages ?? []), nav.language] : [];
  for (const tag of tags) {
    if (!tag) continue;
    const hit = matchLanguage(tag);
    if (hit) return hit;
  }
  return 'en';
}

let active: Locale = detectLocale();

export function activeLocale(): Locale {
  return active;
}

export function localeInfo(locale: Locale = active): LocaleInfo {
  return LOCALES.find((l) => l.id === locale) ?? LOCALES[0]!;
}

function normalize(text: string): string {
  return text.replace(/\s+/g, ' ').trim();
}

interface PatternRule {
  re: RegExp;
  /** Placeholder number for each capture group, in source order. */
  order: number[];
  to: string;
  weight: number;
}

const exact = new Map<string, string>();
const patterns: PatternRule[] = [];

// A placeholder that touches a word in the English source is the English
// plural suffix (`step{1}` is "step" + "" or "s"). It must match only that
// suffix: `(.*?)` would let `track{1}` swallow "tracker" in another sentence.
// These keys use letter-adjacent placeholders for text, not for a plural.
const NON_SUFFIX_KEYS = new Set([
  'Exported MIDI{0}: {1} tracks, {2} as pitch bends (±2 semitones)',
  '{0} instrument(s) on plugins{1}',
  '{0} of {1} shapes cannot be spelled in {2} at this root — dashed ones write the nearest degree{3} — a drag still places one on any row',
  'Re-voiced {0} row{1} · {2} note{3} moved{4} · ⌘Z to undo',
]);

function escapeRegExp(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

function compilePattern(key: string, to: string): PatternRule | null {
  const parts = key.split(/(\{\d+\})/g);
  let src = '^';
  let weight = 0;
  const order: number[] = [];
  let adjacent = false;
  let lastChar = '';
  for (const part of parts) {
    const ph = /^\{(\d+)\}$/.exec(part);
    if (ph) {
      order.push(Number(ph[1]));
      if (adjacent) {
        // Two placeholders in a row (a sign and a number): the first can be
        // empty, the second cannot.
        src += '(.+?)';
      } else if (!NON_SUFFIX_KEYS.has(key) && /[A-Za-z]/.test(lastChar)) {
        src += '(s?)';
      } else {
        // A capture may be empty: an optional clause can be absent.
        src += '(.*?)';
      }
      adjacent = true;
      lastChar = '';
    } else {
      weight += part.replace(/[^\p{L}\p{N}]/gu, '').length;
      src += escapeRegExp(part);
      if (part !== '') {
        adjacent = false;
        lastChar = part.slice(-1);
      }
    }
  }
  src += '$';
  try {
    return { re: new RegExp(src, 'su'), order, to, weight };
  } catch {
    return null;
  }
}

function buildCatalog(): void {
  exact.clear();
  patterns.length = 0;
  if (active === 'en') return;
  const keys = SOURCES.en;
  const values = SOURCES[active];
  if (!Array.isArray(values)) return;
  const count = Math.min(keys.length, values.length);
  for (let i = 0; i < count; i += 1) {
    const key = keys[i];
    const val = values[i];
    if (typeof key !== 'string' || typeof val !== 'string') continue;
    const value = val.trim();
    if (!value || value === key) continue;
    if (key.includes('{')) {
      const rule = compilePattern(key, value);
      if (rule) patterns.push(rule);
    } else {
      exact.set(key, value);
    }
  }
  // Longer literal phrases win over short, generic ones.
  patterns.sort((a, b) => b.weight - a.weight || b.to.length - a.to.length);
}

buildCatalog();

function applyLanguageDirection(): void {
  if (typeof document === 'undefined') return;
  const root = document.documentElement;
  const info = localeInfo();
  root.lang = info.tag;
  root.dir = info.dir;
  root.dataset.locale = info.id;
}

// Set lang and dir as soon as the module loads, before the first paint.
applyLanguageDirection();

/** Translate one string. Whitespace at the edges is preserved. */
export function t(raw: string): string {
  if (active === 'en' || !raw) return raw;
  const lead = raw.match(/^\s*/)?.[0] ?? '';
  const trail = raw.match(/\s*$/)?.[0] ?? '';
  const core = raw.slice(lead.length, raw.length - trail.length);
  if (!core) return raw;
  const key = normalize(core);
  const hit = exact.get(key);
  if (hit !== undefined) return lead + hit + trail;
  // Column headings are written in capitals in the DOM (`ORDER`, `ROW`) while
  // the catalog lists the same word in title case. Single words only, so an
  // acronym such as MIDI or EDO is never touched.
  if (/^[A-Za-z]+$/.test(key)) {
    const titled = key.charAt(0).toUpperCase() + key.slice(1).toLowerCase();
    const alt = titled === key ? undefined : exact.get(titled);
    if (alt !== undefined) return lead + alt + trail;
  }
  for (const rule of patterns) {
    const m = rule.re.exec(key);
    if (!m) continue;
    const out = rule.to.replace(/\{(\d+)\}/g, (whole, num: string) => {
      const pos = rule.order.indexOf(Number(num));
      return pos >= 0 && pos + 1 < m.length ? m[pos + 1]! : whole;
    });
    return lead + out + trail;
  }
  return raw;
}

function isSkipped(el: Element): boolean {
  return el.closest(SKIP_SELECTOR) !== null;
}

// Remember what we wrote so our own DOM changes, which the observer also sees,
// are not translated a second time. A translation can contain a word or
// fragment that matches another pattern; without this guard that would cascade
// or loop forever.
const writtenText = new WeakMap<Text, string>();
const writtenAttrs = new WeakMap<Element, Map<string, string>>();

function translateTextNode(node: Text): void {
  const value = node.nodeValue;
  if (!value) return;
  if (writtenText.get(node) === value) return;
  const parent = node.parentElement;
  if (parent && isSkipped(parent)) return;
  const next = t(value);
  if (next !== value) {
    writtenText.set(node, next);
    node.nodeValue = next;
  }
}

function translateAttributes(el: Element): void {
  if (isSkipped(el)) return;
  for (const name of TRANSLATABLE_ATTRS) {
    const value = el.getAttribute(name);
    if (!value) continue;
    let seen = writtenAttrs.get(el);
    if (seen && seen.get(name) === value) continue;
    const next = t(value);
    if (next !== value) {
      if (!seen) {
        seen = new Map();
        writtenAttrs.set(el, seen);
      }
      seen.set(name, next);
      el.setAttribute(name, next);
    }
  }
}

function localizeNode(node: Node): void {
  if (node.nodeType === Node.TEXT_NODE) {
    translateTextNode(node as Text);
    return;
  }
  if (node.nodeType === Node.ELEMENT_NODE) {
    const el = node as Element;
    if (isSkipped(el)) return;
    translateAttributes(el);
    let child = el.firstChild;
    while (child) {
      const next = child.nextSibling;
      localizeNode(child);
      child = next;
    }
    return;
  }
  if (node.nodeType === Node.DOCUMENT_FRAGMENT_NODE) {
    let child = node.firstChild;
    while (child) {
      const next = child.nextSibling;
      localizeNode(child);
      child = next;
    }
  }
}

let observer: MutationObserver | null = null;

/** Save a language and reload so every surface starts from the English DOM. */
export function setLocale(locale: Locale): void {
  try {
    localStorage.setItem(STORAGE_KEY, locale);
  } catch {
    // If storage is blocked the reload falls back to the system language.
  }
  if (locale === active) return;
  location.reload();
}

/**
 * Translate the static page and keep watching for nodes the app renders later.
 * Called once from init() before the first render; safe to call twice.
 */
/** Labels of the native desktop menu, keyed by their English source text. */
const MENU_LABELS = [
  'About Daruma Tauri', 'Hide', 'Hide Others', 'Show All', 'Quit Daruma Tauri',
  'Edit', 'Undo', 'Redo', 'Clear Lane…', 'Preferences…',
  'File', 'New', 'Open…', 'Save', 'Save As…', 'Export…', 'Export MIDI…', 'Import MIDI…',
  'View', 'Language', 'Pattern', 'Piano Scroll', 'Arranger', 'Vertical Arranger',
  'Chordomat', 'Snail Keys', 'Piano Keys', 'Euclidean Generator…', 'PolyMetatron…',
  'Automation Canvas…', 'Automation Record', 'New Pattern', 'Duplicate Pattern',
  'Add to Order', 'Remove from Order',
  'Song', 'Follow Playhead', 'Loop Song', 'Loop Pattern', 'Load Reference Video…',
  'Remove Reference Video',
  'Instrument', 'Modulation Matrix', 'Plugin Parameters…', 'Test Note', 'Plugin Browser…',
  'Help', 'Workflow Guide', 'Keyboard & Manual',
];

/**
 * Rebuild the native desktop menu in the active language. The page runs in a
 * plain browser too, where there is no bridge and no native menu.
 */
function syncNativeMenu(): void {
  const g = globalThis as {
    __TAURI_INTERNALS__?: { invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> };
  };
  const bridge = g.__TAURI_INTERNALS__;
  if (!bridge) return;
  const labels: Record<string, string> = {};
  for (const key of MENU_LABELS) labels[key] = t(key);
  void bridge.invoke('set_menu_locale', { labels }).catch(() => {});
}

/** Swap each static Help-sheet block for its translated HTML. */
function applyHelpLocale(): void {
  if (active === 'en' || typeof document === 'undefined') return;
  const blocks = Array.from(document.querySelectorAll<HTMLElement>('#help-modal [data-help]'));
  const values = HELP_SOURCES[active];
  blocks.forEach((el, i) => {
    const html = values[i];
    if (typeof html === 'string' && html.trim()) el.innerHTML = html;
  });
}

/**
 * Translate the static page and keep watching for nodes the app renders later.
 * Called once from init() before the first render; safe to call twice.
 */
export function initI18n(): void {
  applyLanguageDirection();
  syncNativeMenu();
  applyHelpLocale();
  if (active === 'en' || typeof document === 'undefined') return;
  if (document.title) document.title = t(document.title);
  if (document.body) localizeNode(document.body);
  if (observer) return;
  observer = new MutationObserver((records) => {
    for (const record of records) {
      if (record.type === 'characterData') {
        if (record.target.nodeType === Node.TEXT_NODE) translateTextNode(record.target as Text);
      } else if (record.type === 'attributes') {
        if (record.target.nodeType === Node.ELEMENT_NODE) translateAttributes(record.target as Element);
      } else {
        for (const added of Array.from(record.addedNodes)) localizeNode(added);
      }
    }
  });
  observer.observe(document.body ?? document.documentElement, {
    subtree: true,
    childList: true,
    characterData: true,
    attributes: true,
    attributeFilter: TRANSLATABLE_ATTRS,
  });
}
