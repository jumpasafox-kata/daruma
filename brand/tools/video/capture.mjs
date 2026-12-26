// Re-capture the stills and frame sequences the tutorial-video engine uses.
//
// Needs the Daruma frontend on http://127.0.0.1:5177 (`bun run dev`) and the audio
// host on ws://127.0.0.1:8766 (`bun run host`, or the installed app's edo-host).
// Needs playwright-core and a Chrome/Chromium build:
//   bun add -d playwright-core        (or NODE_PATH to an existing install)
//   DARUMA_CHROME="/path/to/Chrome"   (optional; default: newest ms-playwright cache)
//   DARUMA_URL="http://127.0.0.1:5177/"  (optional)
//
//   bun brand/tools/video/capture.mjs
//
// Writes stills/<name>.png (2880x1800, i.e. 1440x900 at 2x) and frames/<tag>-NNN.jpg.
// The sessions follow the demo flow an artist clicks by hand: welcome sheet, 31-EDO
// and 53-EDO song, chord cursor, Chordomat (maj, min, 12-EDO), Piano Scroll, Spiral walk,
// Techno 01 with the guide open, Arranger in focus. Hand-drawn overlays in
// episodes.py use CSS coordinates of the 1440x900 window, so keep the viewport.
import { chromium } from 'playwright-core';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const STILLS = path.join(HERE, 'stills');
const FRAMES = path.join(HERE, 'frames');
const URL = process.env.DARUMA_URL || 'http://127.0.0.1:5177/';
// CSS boxes of the two panels that get frame sequences, in the 1440x900 window.
const CLIP_MAIN = { x: 293, y: 43, width: 964, height: 417 };     // pattern sheet
const CLIP_SPIRAL = { x: 648, y: 81, width: 786, height: 518 };   // spiral window

function findChrome() {
  if (process.env.DARUMA_CHROME) return process.env.DARUMA_CHROME;
  const cache = path.join(os.homedir(), 'Library/Caches/ms-playwright');
  if (fs.existsSync(cache)) {
    for (const d of fs.readdirSync(cache).filter((n) => n.startsWith('chromium-')).sort().reverse()) {
      for (const rel of ['chrome-mac-arm64', 'chrome-mac', 'chrome-mac-x64']) {
        const p = path.join(cache, d, rel, 'Google Chrome for Testing.app', 'Contents', 'MacOS', 'Google Chrome for Testing');
        if (fs.existsSync(p)) return p;
      }
    }
  }
  throw new Error('No Chrome found. Set DARUMA_CHROME to a Chrome or Chromium binary.');
}

fs.mkdirSync(STILLS, { recursive: true });
fs.mkdirSync(FRAMES, { recursive: true });
const browser = await chromium.launch({
  executablePath: findChrome(),
  headless: true,
  args: ['--force-device-scale-factor=1', '--autoplay-policy=no-user-gesture-required'],
});
let failed = 0;

async function fresh() {
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2 });
  const page = await ctx.newPage();
  page.on('pageerror', (e) => console.log('[pageerror]', String(e).slice(0, 200)));
  page.on('dialog', (d) => { console.log('[dialog]', d.message().slice(0, 120)); d.accept(); });
  await page.goto(URL, { waitUntil: 'load' });
  await page.waitForTimeout(4300);
  const welcome = page.getByRole('button', { name: /Explore the demo/i });
  if (await welcome.count()) { await welcome.click(); await page.waitForTimeout(500); }
  return { ctx, page };
}

// Screenshots that show a hover state keep the pointer where the session put it.
async function shot(page, name, keep = false) {
  if (!keep) await page.mouse.move(4, 500);
  await page.waitForTimeout(150);
  await page.screenshot({ path: path.join(STILLS, `${name}.png`) });
  console.log('still', name);
}

// Chordomat slots sit on a ring of radius 202 in the 480x480 canvas; slot 1 is maj, 2 is min.
async function wheelSlot(page, i, n = 20) {
  const r = await page.evaluate(() => {
    const c = document.querySelector('canvas.cw-canvas');
    if (!c) return null;
    const b = c.getBoundingClientRect();
    return { x: b.x, y: b.y, w: b.width, h: b.height };
  });
  if (!r) throw new Error('no Chordomat canvas');
  const a = -Math.PI / 2 + (i * Math.PI * 2) / n;
  return { x: r.x + r.w * (0.5 + (Math.cos(a) * 202) / 480), y: r.y + r.h * (0.5 + (Math.sin(a) * 202) / 480) };
}

async function session(label, fn) {
  try {
    await fn();
  } catch (e) {
    failed += 1;
    console.log(`SESSION ${label} FAILED:`, e.message);
  }
}

// Playback frame sequence: press Space, grab `fps` clipped screenshots per second.
function clearFrames(tag) {
  for (const f of fs.readdirSync(FRAMES)) {
    if (f.startsWith(`${tag}-`) && f.endsWith('.jpg')) fs.unlinkSync(path.join(FRAMES, f));
  }
}

async function playback(tag, prepare, seconds, fps, clip) {
  const { ctx, page } = await fresh();
  try {
    clearFrames(tag);
    if (prepare) await prepare(page);
    await page.waitForTimeout(400);
    await page.keyboard.press('Space');
    const t0 = Date.now();
    let i = 0;
    while (Date.now() - t0 < seconds * 1000) {
      await page.screenshot({ path: path.join(FRAMES, `${tag}-${String(i).padStart(3, '0')}.jpg`), type: 'jpeg', quality: 95, clip });
      i += 1;
      const wait = t0 + (i * 1000) / fps - Date.now();
      if (wait > 0) await new Promise((r) => setTimeout(r, wait));
    }
    await page.keyboard.press('Space');
    console.log('frames', tag, i);
  } finally {
    await ctx.close();
  }
}

// ---- 1. Grid still: the idle 31-EDO pattern view
await session('grid', async () => {
  const { ctx, page } = await fresh();
  await shot(page, 'grid-idle');
  await ctx.close();
});

// ---- 2. Chordomat stills: cursor, maj, min, written chord in the Scroll, 12-EDO maj
await session('Chordomat', async () => {
  const first = await fresh();
  try {
    const { page } = first;
    for (let i = 0; i < 4; i++) await page.keyboard.press('ArrowDown');
    for (let i = 0; i < 8; i++) await page.keyboard.press('ArrowRight');
    await page.waitForTimeout(300);
    await shot(page, 'chord-cursor');
    await page.getByRole('button', { name: /^Chord/i }).first().click(); await page.waitForTimeout(800);
    let p = await wheelSlot(page, 1); await page.mouse.move(p.x, p.y); await page.waitForTimeout(700); await shot(page, 'wheel-maj', true);
    p = await wheelSlot(page, 2); await page.mouse.move(p.x, p.y); await page.waitForTimeout(700); await shot(page, 'wheel-min', true);
    p = await wheelSlot(page, 1); await page.mouse.move(p.x, p.y); await page.waitForTimeout(650);
    await page.mouse.click(p.x, p.y); await page.waitForTimeout(700);       // writes the chord at the cursor
    await page.getByRole('button', { name: /^Scroll$/ }).first().click(); await page.waitForTimeout(900);
    await shot(page, 'chord-roll');
  } finally {
    await first.ctx.close();
  }

  const second = await fresh();
  try {
    await second.page.getByRole('button', { name: /^12-EDO$/ }).first().click(); await second.page.waitForTimeout(1300);
    await second.page.getByRole('button', { name: /^Chord/i }).first().click(); await second.page.waitForTimeout(800);
    const q = await wheelSlot(second.page, 1); await second.page.mouse.move(q.x, q.y); await second.page.waitForTimeout(700);
    await shot(second.page, 'wheel-12edo-maj', true);
  } finally {
    await second.ctx.close();
  }
});

// ---- 3. Spiral stills: open, octave jump, a written row
await session('spiral', async () => {
  const { ctx, page } = await fresh();
  await page.getByRole('button', { name: /^Spiral/i }).first().click(); await page.waitForTimeout(800);
  await shot(page, 'spiral-open');
  await page.keyboard.press(']'); await page.waitForTimeout(250);
  await page.keyboard.press(']'); await page.waitForTimeout(450);
  for (let i = 0; i < 6; i++) { await page.keyboard.press(']'); await page.waitForTimeout(120); }
  await page.waitForTimeout(300);
  await page.keyboard.press('Shift+BracketRight'); await page.waitForTimeout(500);
  await shot(page, 'spiral-octave');
  await page.keyboard.press('Shift+Enter'); await page.waitForTimeout(500);
  for (let i = 0; i < 6; i++) { await page.keyboard.press(']'); await page.waitForTimeout(100); }
  await page.keyboard.press('Shift+Enter'); await page.waitForTimeout(500);
  await shot(page, 'spiral-write-2');
  await ctx.close();
});

// ---- 4. Techno 01 stills: grid, guide open (Set up), Arranger in focus at fit
await session('techno', async () => {
  const { ctx, page } = await fresh();
  await page.getByRole('button', { name: /Techno 01/i }).first().click(); await page.waitForTimeout(1400);
  await shot(page, 'techno-grid');
  const setup = page.locator('button', { hasText: /^Set up$/ }).first();
  if (!(await setup.count())) throw new Error('no "Set up" button in the Techno 01 guide');
  await setup.click(); await page.waitForTimeout(900);
  await shot(page, 'techno-setup');
  await page.getByRole('button', { name: /^Arranger$/ }).first().click(); await page.waitForTimeout(800);
  await page.keyboard.press('Alt+f'); await page.waitForTimeout(500);
  await page.keyboard.press('0'); await page.waitForTimeout(800);
  await shot(page, 'techno-focus-fit');
  await ctx.close();
});

// ---- 5. Frame sequences: 31-EDO playback, 53-EDO playback (Ep 1), Spiral walk (Ep 3)
await session('playback', async () => {
  await playback('p31', null, 5.5, 10, CLIP_MAIN);
  await playback('p53', async (page) => {
    await page.getByRole('button', { name: /^53-EDO$/ }).first().click();
    await page.waitForTimeout(1200);
  }, 5.0, 10, CLIP_MAIN);
});

await session('spiral walk', async () => {
  const { ctx, page } = await fresh();
  await page.getByRole('button', { name: /^Spiral/i }).first().click(); await page.waitForTimeout(800);
  clearFrames('spiralwalk2');
  for (let i = 0; i < 16; i++) {
    await page.keyboard.press(']'); await page.waitForTimeout(95);
    await page.screenshot({ path: path.join(FRAMES, `spiralwalk2-${String(i).padStart(3, '0')}.jpg`), type: 'jpeg', quality: 96, clip: CLIP_SPIRAL });
  }
  console.log('frames spiralwalk2 16');
  await ctx.close();
});

await browser.close();
if (failed) {
  console.error(`${failed} capture session(s) failed`);
  process.exit(1);
}
console.log('capture done: 12 stills, 121 frames');
