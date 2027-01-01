// A first score export: common music notation as SVG, then the browser's print
// sheet (where Save as PDF lives). It is deliberately a reading score, not an
// engraver: one staff per track, a clef, bar lines and the notes the sequencer
// actually sounds, including micro-time and explicit gates.
import { cellNotes, type Song, type Track } from './song';
import { cellLengthTicks, cellStartTicks, chanceAt, duplicateOf, swingTicks } from './timing';
import { hzOf } from './tuning';
import { nearestSemitone } from './midifile';

const STAFF_TOP = 18;
const LINE = 6;
const SYSTEM_HEIGHT = 122;
const PX_PER_ROW = 7;
const ROWS_PER_BAR = 16;

function esc(s: string): string {
  return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
}

/** Diatonic staff step: C0 = 0, D0 = 1, E0 = 2 … */
function diatonic(note: number): number {
  const pc = ((note % 12) + 12) % 12;
  const octave = Math.floor(note / 12);
  const step = [0, 0, 1, 1, 2, 3, 3, 4, 4, 5, 5, 6][pc]!;
  return octave * 7 + step;
}

function staffY(note: number): number {
  // Treble E4 is the bottom line; each diatonic step is half a space (3 px).
  const e4 = 4 * 7 + 2;
  return STAFF_TOP + 4 * LINE - (diatonic(note) - e4) * (LINE / 2);
}

function noteName(note: number): string {
  const names = ['C', 'C♯', 'D', 'E♭', 'E', 'F', 'F♯', 'G', 'A♭', 'A', 'B♭', 'B'];
  return `${names[((note % 12) + 12) % 12]}${Math.floor(note / 12) - 1}`;
}

function trackStaff(
  track: Track,
  trackIndex: number,
  song: Song,
  index: number,
  baseRow: number,
): string {
  const pat = song.patterns[index];
  if (!pat) return '';
  const speed = Math.max(1, song.speed);
  const width = Math.max(560, 120 + pat.lines * PX_PER_ROW);
  const y0 = STAFF_TOP;
  const lines = Array.from({ length: 5 }, (_, i) => `<line x1="46" y1="${y0 + i * LINE}" x2="${width - 14}" y2="${y0 + i * LINE}" stroke="#283037" stroke-width="0.8"/>`).join('');
  const barLines: string[] = [];
  for (let r = ROWS_PER_BAR; r < pat.lines; r += ROWS_PER_BAR) {
    const x = 74 + r * PX_PER_ROW;
    barLines.push(`<line x1="${x}" y1="${y0}" x2="${x}" y2="${y0 + 4 * LINE}" stroke="#283037" stroke-width="0.8"/>`);
  }
  const notes: string[] = [];
  // The next event's exact start, in rows, is the end of a tracker-length note.
  // It follows micro-time and swing just as the roll and engine do.
  const nextStart = (from: number): number => {
    for (let r = from + 1; r < pat.lines; r++) {
      const cell = pat.rows[r]?.[trackIndex];
      if (cell && cell.note !== null) {
        return r + cellStartTicks(cell, speed) / speed + swingTicks(song, track, r) / speed;
      }
    }
    return pat.lines;
  };
  pat.rows.forEach((row, r) => {
    const cell = row[trackIndex];
    if (!cell) return;
    const at = cellStartTicks(cell, speed) / speed;
    const len = cellLengthTicks(cell);
    const start = r + at + swingTicks(song, track, r) / speed;
    // A gate is its own length; an untimed note runs to the next event, exactly
    // as the roll draws it. `dur` is in rows at the song's speed. Duplicator
    // attacks are separate note heads and use the same chance draw as playback.
    const baseTicks = cellStartTicks(cell, speed) + swingTicks(song, track, r);
    const dup = duplicateOf(cell);
    const attacks = [{ time: 0, by: 0, chance: 1 }];
    if (dup) {
      for (let n = 1; n <= dup.count; n++) {
        attacks.push({ time: n * dup.time, by: n * dup.pitch, chance: dup.chance });
      }
    }
    for (const attack of attacks) {
      if (
        attack.chance < 1 &&
        !chanceAt(`${baseRow + r}:${trackIndex}:${Math.round(baseTicks + attack.time)}:${attack.by}`, attack.chance)
      ) continue;
      const attackStart = start + attack.time / speed;
      const end = len === null ? Math.max(attackStart + 1 / speed, nextStart(r)) : attackStart + len / speed;
      const dur = Math.max(0.05, end - attackStart);
      for (const degree of cellNotes(cell)) {
      const sounding = Math.max(0, degree + attack.by);
      const hz = hzOf(song.tuning, sounding);
      const { note } = nearestSemitone(hz);
      const x = 74 + attackStart * PX_PER_ROW;
      const y = staffY(note);
      const stemUp = y > y0 + 2 * LINE;
      const hollow = dur >= 2;
      const stem = hollow && dur >= 3.5
        ? ''
        : stemUp
          ? `<line x1="${x + 4.2}" y1="${y}" x2="${x + 4.2}" y2="${y - 24}" stroke="#1c2226" stroke-width="1"/>`
          : `<line x1="${x - 4.2}" y1="${y}" x2="${x - 4.2}" y2="${y + 24}" stroke="#1c2226" stroke-width="1"/>`;
      const ledger: string[] = [];
      if (y > y0 + 4 * LINE + 4) {
        for (let ly = y0 + 4 * LINE + LINE; ly <= y + 1; ly += LINE) {
          ledger.push(`<line x1="${x - 8}" y1="${ly}" x2="${x + 8}" y2="${ly}" stroke="#283037" stroke-width="0.8"/>`);
        }
      } else if (y < y0 - 4) {
        for (let ly = y0 - LINE; ly >= y - 1; ly -= LINE) {
          ledger.push(`<line x1="${x - 8}" y1="${ly}" x2="${x + 8}" y2="${ly}" stroke="#283037" stroke-width="0.8"/>`);
        }
      }
      const flagCount = dur < 0.5 ? 2 : dur < 1 ? 1 : 0;
      const flags = Array.from({ length: flagCount }, (_, n) =>
        `<path d="M0,${n * 7} q8,4 6,12" stroke="#1c2226" fill="none"/>`,
      ).join('');
      notes.push(
        `<g transform="translate(${x} ${y})">` +
          ledger.join('') +
          `<ellipse cx="0" cy="0" rx="5.1" ry="3.8" fill="${hollow ? '#fbf8f1' : '#1c2226'}" stroke="#1c2226" stroke-width="${hollow ? '1.4' : '0'}" transform="rotate(-18)"/>${stem}` +
          (flags ? `<g transform="translate(${stemUp ? 4.2 : -4.2} ${stemUp ? -24 : 24})">${flags}</g>` : '') +
          `<text x="0" y="${stemUp ? -31 : 34}" text-anchor="middle" font-size="8" fill="#5d6a74">${cell.chord?.length ? sounding : ''}</text>` +
          `<title>${esc(noteName(note))} · degree ${sounding} · ${dur.toFixed(2)} rows</title>` +
        `</g>`,
      );
      }
    }
  });
  const name = track.name || `Track ${trackIndex + 1}`;
  return (
    `<g>` +
    `<text x="12" y="${y0 - 9}" font-size="11" font-weight="600" fill="#283037">${esc(name)}</text>` +
    `<text x="52" y="${y0 + 20}" font-size="25" fill="#283037">𝄞</text>` +
    `<text x="66" y="${y0 + 17}" font-size="9" fill="#5d6a74">4/4</text>` +
    lines +
    barLines.join('') +
    notes.join('') +
    `<text x="12" y="${y0 + 42}" font-size="8" fill="#8a949a">${esc(song.tuning.name ?? '')}</text>` +
    `</g>`
  );
}

/** The whole song as one printable SVG document. */
export function scoreSVG(song: Song): string {
  const tracks = song.tracks;
  const systems: string[] = [];
  let y = 32;
  const tempoMarks: string[] = [];
  const points = (song.tempoLane ?? []).slice().sort((a, b) => a.row - b.row);
  for (const point of points) tempoMarks.push(`${point.row + 1}: ${point.bpm} BPM`);
  // The score follows the order, not the pattern pool: a repeated block is a
  // repeated system, and its tempo lane and duplicator draws use its absolute
  // row. The pattern number is shown so the reader can still find the source.
  const order = song.order.length ? song.order : song.patterns.map((_, i) => i);
  let orderRow = 0;
  order.forEach((pi, oi) => {
    const pat = song.patterns[pi];
    if (!pat) return;
    systems.push(
      `<text x="12" y="${y}" font-size="12" font-weight="600" fill="#283037">Order ${oi + 1} · Pattern ${pi + 1}${pat.name ? ` — ${esc(pat.name)}` : ''}</text>`,
    );
    for (let ti = 0; ti < tracks.length; ti++) {
      systems.push(
        `<g transform="translate(0 ${y + 14})">${trackStaff(tracks[ti]!, ti, song, pi, orderRow)}</g>`,
      );
      y += SYSTEM_HEIGHT;
    }
    orderRow += pat.lines;
  });
  const h = y + 40;
  const w = Math.max(720, ...song.patterns.map((p) => 120 + (p?.lines ?? 64) * PX_PER_ROW));
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}" font-family="Georgia, 'Times New Roman', serif">` +
    `<rect width="100%" height="100%" fill="#fbf8f1"/>` +
    `<text x="12" y="18" font-size="15" font-weight="700" fill="#1c2226">${esc(song.title || 'Untitled')}</text>` +
    `<text x="${w - 12}" y="18" text-anchor="end" font-size="9" fill="#5d6a74">${song.bpm} BPM · ${song.tuning.name ?? 'tuning'}${tempoMarks.length ? ` · tempo: ${esc(tempoMarks.join('  '))}` : ''}</text>` +
    systems.join('') +
    `<text x="12" y="${h - 12}" font-size="8" fill="#8a949a">Daruma Tauri score · micro-time and gates from the sequencer</text>` +
    `</svg>`
  );
}

/**
 * Show the score in the app, in a real frame with its own Print button. An
 * in-app sheet is used instead of a popup because the desktop webview may not
 * allow one, and a blocked popup would make an export that never appears. The
 * Print button opens the system sheet where “Save as PDF” lives.
 */
export function printScore(song: Song): 'sheet' | 'download' {
  const markup = scoreSVG(song);
  let modal = document.getElementById('score-sheet-modal');
  if (!modal) {
    modal = document.createElement('div');
    modal.id = 'score-sheet-modal';
    modal.className = 'modal hidden score-sheet';
    modal.innerHTML =
      '<div class="modal-box score-sheet-box">' +
      '<button class="modal-close" data-close="1">×</button>' +
      '<h2>Score <span class="dim">common music notation</span></h2>' +
      '<div class="score-sheet-actions">' +
      '<button class="preset active" data-print="1">Print / Save as PDF</button>' +
      '<button class="preset" data-svg="1">Download SVG</button>' +
      '<span class="grow"></span>' +
      '<span class="dim">The same notes the sequencer sounds.</span>' +
      '</div>' +
      '<iframe class="score-frame" title="Score"></iframe>' +
      '</div>';
    modal.tabIndex = -1;
    document.body.append(modal);
    modal.addEventListener('click', (e) => {
      if (e.target === modal || (e.target as HTMLElement).dataset.close) modal!.classList.add('hidden');
    });
    modal.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        modal!.classList.add('hidden');
      }
    });
  }
  const frame = modal.querySelector('iframe');
  const html =
    `<!doctype html><meta charset="utf-8"><title>${esc(song.title || 'Score')}</title>` +
    `<style>@page{size:auto;margin:12mm}body{margin:0;background:#fbf8f1}svg{display:block;width:100%;height:auto}</style>` +
    markup;
  if (frame) frame.srcdoc = html;
  modal.classList.remove('hidden');
  modal.focus();
  const print = modal.querySelector<HTMLButtonElement>('[data-print]');
  if (print) {
    print.onclick = () => {
      try {
        frame?.contentWindow?.focus();
        frame?.contentWindow?.print();
      } catch {
        // The sheet stays visible for the user's own Print command.
      }
    };
  }
  const download = modal.querySelector<HTMLButtonElement>('[data-svg]');
  if (download) {
    download.onclick = () => {
      const blob = new Blob([markup], { type: 'image/svg+xml' });
      const a = document.createElement('a');
      a.href = URL.createObjectURL(blob);
      a.download = `${(song.title || 'score').replace(/[^\w.-]+/g, '-')}.svg`;
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 5000);
    };
  }
  return 'sheet';
}
