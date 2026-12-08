// Generate the printable manual and keymap from the same records the in-app
// Guide reads. Run with `bun run manual`; `bun run build` runs it first so the
// checked-in docs cannot describe an older instrument than the one that ships.

import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { keymapMarkdown, manualMarkdown } from '../src/workflow';

const docs = join(process.cwd(), 'docs');
mkdirSync(docs, { recursive: true });

const files = [
  ['MANUAL.md', manualMarkdown()],
  ['KEYMAP.md', keymapMarkdown()],
] as const;

for (const [name, body] of files) {
  const path = join(docs, name);
  writeFileSync(path, body, 'utf8');
  console.log(`${path} · ${body.length} bytes`);
}
