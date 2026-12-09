// Theme data is easy to break silently: `applyTheme` only sets the keys a theme
// carries, so a missing colour keeps the previous theme's value. This checks
// that every theme has the full set, that ids and groups are unique and that the
// original Daruma palettes stay readable.
import { themeGroups, themes } from '../src/theme';
import { contrastRatio, luminance } from '../src/theme-color';

let failed = 0;
function check(name: string, ok: boolean): void {
  if (ok) return;
  failed += 1;
  console.error(`theme: ${name}`);
}

const all = themes();
const keys = Object.keys(all[0]!.vars).sort();
const ids = new Set<string>();
const groups = themeGroups();
for (const theme of all) {
  check(`${theme.id} id is unique`, !ids.has(theme.id));
  ids.add(theme.id);

  const own = Object.keys(theme.vars).sort();
  check(`${theme.id} has ${keys.length} colours`, own.length === keys.length);
  for (const key of keys) check(`${theme.id} has ${key}`, key in theme.vars);
  for (const [key, value] of Object.entries(theme.vars)) {
    check(`${theme.id} ${key} is a hex colour (${value})`, /^#[0-9a-f]{6}$/i.test(value));
  }
  check(
    `${theme.id} is in exactly one theme group`,
    groups.filter((group) => group.match(theme)).length === 1,
  );
}

function pair(id: string, a: string, b: string, minimum: number): void {
  const theme = all.find((t) => t.id === id);
  if (!theme) {
    check(`${id} exists`, false);
    return;
  }
  const one = theme.vars[a];
  const two = theme.vars[b];
  if (!one || !two) return;
  check(`${id} ${a} on ${b} is ${minimum}:1 (${contrastRatio(one, two).toFixed(1)}:1)`, contrastRatio(one, two) >= minimum);
}

const custom = all.filter((theme) => theme.custom);
for (const theme of custom) {
  const id = theme.id;
  pair(id, 'text', 'bg', 4.5);
  pair(id, 'text', 'panel', 4.5);
  pair(id, 'dim', 'panel', 4.5);
  pair(id, 'dim-2', 'panel', 4.0);
  pair(id, 'accent', 'panel', 4.5);
  pair(id, 'accent', 'accent-bg', 4.5);
  pair(id, 'accent-2', 'panel', 4.5);
  pair(id, 'btn-text', 'btn-bg', 4.5);
  pair(id, 'sel-text', 'sel-bg', 4.5);
  pair(id, 'pat-note', 'pat-bg', 4.5);
  pair(id, 'pat-num', 'pat-bg', 4.5);
  pair(id, 'pat-play-fg', 'pat-play-bg', 4.5);
  pair(id, 'pat-cut', 'pat-bg', 3.5);
  pair(id, 'pat-inst', 'pat-bg', 3.5);
  pair(id, 'pat-vol', 'pat-bg', 3.5);
  pair(id, 'pat-fx', 'pat-bg', 3.5);
  pair(id, 'ok-text', 'ok-bg', 3.5);
  pair(id, 'info-text', 'info-bg', 3.5);
  pair(id, 'mute-text', 'mute-bg', 3.5);
  pair(id, 'solo-text', 'solo-bg', 3.5);
  if (luminance(theme.vars.bg!) > 0.5) {
    pair(id, 'dim-3', 'panel', 3.0);
  }
}

if (failed > 0) {
  console.error(`${failed} theme check${failed === 1 ? '' : 's'} failed`);
  process.exit(1);
}
console.log(`theme checks pass: ${all.length} themes, ${custom.length} Daruma`);
