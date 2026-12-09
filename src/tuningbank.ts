// The user's tuning bank: scales authored in Daruma, kept outside any one song
// so a tuning can be reused across projects. Scala files remain the interchange
// format; this is the shelf the app owns.

import { MAX_EDO, type Tuning } from './tuning';
import { normaliseKbm } from './kbm';

const KEY = 'edo.tuning.bank.v1';
const LIMIT = 200;

export interface SavedTuning {
  id: string;
  tuning: Tuning;
  savedAt: number;
}

/** Deep copy, so a caller editing a draft cannot mutate the shelf. */
function cloneTuning(t: Tuning): Tuning {
  return {
    ...t,
    steps: t.steps ? [...t.steps] : null,
    intervals: t.intervals ? [...t.intervals] : null,
    kbm: t.kbm
      ? { ...t.kbm, map: [...t.kbm.map] }
      : null,
  };
}

/** Validate a tuning read from storage; null means discard the record. */
export function normaliseTuning(raw: unknown): Tuning | null {
  if (!raw || typeof raw !== 'object') return null;
  const src = raw as Partial<Tuning>;
  const type: Tuning['type'] = src.type === 'scale' ? 'scale' : 'edo';
  const name = typeof src.name === 'string' && src.name.trim() ? src.name.trim() : 'Untitled tuning';
  const periodCents = Number(src.periodCents);
  if (!Number.isFinite(periodCents) || periodCents <= 0 || periodCents > 100000) return null;
  const rootHz = Number(src.rootHz);
  if (!Number.isFinite(rootHz) || rootHz <= 0 || rootHz > 20000) return null;

  let steps: number[] | null = null;
  let intervals: (string | null)[] | null = null;
  let divisions: number;
  if (type === 'scale') {
    const sourceIntervals = Array.isArray(src.intervals) ? src.intervals : [];
    const rows = Array.isArray(src.steps)
      ? src.steps.flatMap((value, i) => {
          if (!Number.isFinite(value) || value < 0 || value >= periodCents) return [];
          const spelling = sourceIntervals[i];
          return [{ cents: value, interval: typeof spelling === 'string' ? spelling : null }];
        })
      : [];
    // The engine's scale always begins at its root; a hand-edited bank entry
    // without one gets the implicit 0 Scala itself would have supplied.
    if (!rows.some((row) => Math.abs(row.cents) < 1e-9)) rows.push({ cents: 0, interval: null });
    rows.sort((a, b) => a.cents - b.cents);
    const kept = rows.slice(0, 1024);
    steps = kept.map((row) => row.cents);
    intervals = kept.map((row) => row.interval);
    divisions = steps.length;
  } else {
    divisions = Math.max(1, Math.min(MAX_EDO, Math.round(Number(src.divisions) || 12)));
  }

  return {
    name,
    type,
    divisions,
    periodCents,
    rootHz,
    steps,
    intervals,
    kbm: src.kbm ? normaliseKbm(src.kbm) : null,
  };
}

/** The saved shelf, in save order. Corrupt and obsolete entries are skipped. */
export function loadTuningBank(): SavedTuning[] {
  try {
    const parsed: unknown = JSON.parse(localStorage.getItem(KEY) ?? '[]');
    if (!Array.isArray(parsed)) return [];
    const out: SavedTuning[] = [];
    for (const entry of parsed) {
      const record = entry as Partial<SavedTuning>;
      const tuning = normaliseTuning(record.tuning);
      if (!tuning) continue;
      out.push({
        id: typeof record.id === 'string' && record.id ? record.id : `t${out.length}`,
        tuning,
        savedAt: Number.isFinite(record.savedAt) ? (record.savedAt as number) : 0,
      });
    }
    return out.slice(-LIMIT);
  } catch {
    return [];
  }
}

function writeBank(bank: SavedTuning[]): boolean {
  try {
    localStorage.setItem(KEY, JSON.stringify(bank.slice(-LIMIT)));
    return true;
  } catch {
    return false;
  }
}

/**
 * Put a tuning on the shelf. A tuning with the same name replaces the earlier
 * one, keeping its id; otherwise this appends a new record.
 */
export function saveTuningToBank(tuning: Tuning): { saved: SavedTuning; bank: SavedTuning[] } | null {
  const clean = normaliseTuning(tuning);
  if (!clean) return null;
  const bank = loadTuningBank();
  const same = bank.find((entry) => entry.tuning.name.toLowerCase() === clean.name.toLowerCase());
  const saved: SavedTuning = {
    id: same?.id ?? `t${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`,
    tuning: cloneTuning(clean),
    savedAt: Date.now(),
  };
  const next = same
    ? bank.map((entry) => (entry.id === same.id ? saved : entry))
    : [...bank, saved];
  if (!writeBank(next)) return null;
  return { saved, bank: next };
}

export function deleteSavedTuning(id: string): boolean {
  const bank = loadTuningBank().filter((entry) => entry.id !== id);
  return writeBank(bank);
}
