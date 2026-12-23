// The mixer as a modular graph.
//
// Note edges send a track's note events to an instrument or to another track,
// with a level that scales velocity. Audio edges send an instrument channel's
// post-insert audio to another instrument channel (a later one), to a return
// bus, or to the master; returns can feed a later return or the master.
// Forward-only audio edges keep the graph acyclic. The existing faders and
// sends remain as the quick controls over the same nodes.
import {
  MAX_RETURN,
  type PatchEdge,
  type PatchGraph,
  type PatchNode,
  type Song,
} from './song';

const INST = /^inst:(\d+)$/;
const RETURN = /^return:(\d+)$/;
const TRACK = /^track:(\d+)$/;

/** Whether an audio edge is one the host can honour: forward only, known nodes. */
export function isAudioEdge(song: Song, from: string, to: string): boolean {
  if (to === 'master') {
    const fi = INST.exec(from);
    const fr = RETURN.exec(from);
    if (fi) return Number(fi[1]) < song.instruments.length;
    if (fr) return Number(fr[1]) < MAX_RETURN;
    return false;
  }
  const fi = INST.exec(from);
  const fr = RETURN.exec(from);
  if (fi) {
    const a = Number(fi[1]);
    if (a >= song.instruments.length) return false;
    const ti = INST.exec(to);
    if (ti) {
      const b = Number(ti[1]);
      return b > a && b < song.instruments.length;
    }
    const tr = RETURN.exec(to);
    return tr ? Number(tr[1]) < MAX_RETURN : false;
  }
  if (fr) {
    const a = Number(fr[1]);
    if (a >= MAX_RETURN) return false;
    const tr = RETURN.exec(to);
    // A return into a later return is allowed; a return never feeds an instrument.
    return tr ? Number(tr[1]) > a && Number(tr[1]) < MAX_RETURN : false;
  }
  return false;
}

/** The audio edge list for the host, or null for the fixed mixer. */
export function audioRouteEdges(
  song: Song,
): Array<{ from: string; to: string; gain: number }> | null {
  const patch = song.patch;
  // Older projects stored a patch without audio edges: their mixer is the
  // fixed one, so the host keeps its default routing.
  if (!patch || !patch.audioRouted) return null;
  const out: Array<{ from: string; to: string; gain: number }> = [];
  for (const edge of patch.edges) {
    if (edge.kind !== 'audio') continue;
    if (!isAudioEdge(song, edge.from, edge.to)) continue;
    out.push({ from: edge.from, to: edge.to, gain: Math.max(0, Math.min(1, Number(edge.gain) || 0)) });
    if (out.length >= 128) break;
  }
  return out;
}

/** The instrument a track's notes play when no free note edges override it. */
function singleInstrument(song: Song, track: number, seen: Set<number>): number | null {
  if (seen.has(track)) return null;
  seen.add(track);
  const patch = song.patch;
  if (patch) {
    for (const e of patch.edges) {
      if (e.kind === 'audio' || e.from !== `track:${track}`) continue;
      const m = INST.exec(e.to);
      if (!m) continue;
      const i = Number(m[1]);
      if (i < song.instruments.length) return i;
    }
  }
  const inst = song.tracks[track]?.inst;
  if (inst !== undefined && inst >= 0 && inst < song.instruments.length) return Math.round(inst);
  if (patch) {
    for (const e of patch.edges) {
      if (e.kind === 'audio' || e.from !== `track:${track}`) continue;
      const m = TRACK.exec(e.to);
      if (!m) continue;
      const j = Number(m[1]);
      if (j < song.tracks.length) {
        const found = singleInstrument(song, j, seen);
        if (found !== null) return found;
      }
    }
  }
  return null;
}

/**
 * Free note connections for one track: every note edge from the track to an
 * instrument, or to another track (which forwards to that track's instrument).
 * The edge gain scales note velocity. Returns null when the track has no such
 * edges, which means the cell/track instrument plays as it always did.
 */
export function noteDestinations(
  song: Song,
  track: number,
): Array<{ inst: number; gain: number }> | null {
  const patch = song.patch;
  if (!patch) return null;
  const edges = patch.edges.filter(
    (e) =>
      e.kind !== 'audio' &&
      e.from === `track:${track}` &&
      (INST.test(e.to) || TRACK.test(e.to)),
  );
  if (edges.length === 0) return null;
  const byInst = new Map<number, number>();
  for (const e of edges) {
    const gain = Math.max(0, Math.min(1.5, Number(e.gain) || 0));
    if (gain <= 0) continue;
    let target: number | null = null;
    const m = INST.exec(e.to);
    if (m) {
      target = Number(m[1]);
      if (target >= song.instruments.length) continue;
    } else {
      const t = TRACK.exec(e.to);
      if (!t) continue;
      const j = Number(t[1]);
      if (j >= song.tracks.length) continue;
      target = singleInstrument(song, j, new Set([track]));
      if (target === null) continue;
    }
    byInst.set(target, (byInst.get(target) ?? 0) + gain);
  }
  return [...byInst.entries()].map(([inst, gain]) => ({ inst, gain: Math.min(1.5, gain) }));
}

export function patchFromMixer(song: Song): PatchGraph {
  const nodes: PatchNode[] = [];
  for (let i = 0; i < song.tracks.length; i++) {
    nodes.push({ id: `track:${i}`, kind: 'track', index: i, name: song.tracks[i]?.name || `Track ${i}` });
  }
  for (let r = 0; r < MAX_RETURN; r++) {
    nodes.push({ id: `return:${r}`, kind: 'return', index: r, name: song.returns?.[r]?.name || String.fromCharCode(65 + r) });
  }
  (song.audioTracks ?? []).forEach((lane, i) => {
    nodes.push({ id: `audio:${i}`, kind: 'audio', index: i, name: lane.name || `Audio ${i + 1}` });
  });
  song.instruments.forEach((inst, i) => {
    nodes.push({ id: `inst:${i}`, kind: 'instrument', index: i, name: inst.name || `Instrument ${i}` });
  });
  nodes.push({ id: 'master', kind: 'master', index: 0, name: 'Master' });
  const edges: PatchEdge[] = [];
  song.tracks.forEach((track, i) => {
    if (track.inst === undefined) return;
    const inst = Math.max(0, Math.min(song.instruments.length - 1, track.inst));
    if (song.instruments[inst]) edges.push({ from: `track:${i}`, to: `inst:${inst}`, gain: 1 });
  });
  song.tracks.forEach((track, i) => {
    edges.push({ from: `track:${i}`, to: 'master', gain: Math.max(0, Math.min(1, track.gain)) });
    for (let r = 0; r < MAX_RETURN; r++) {
      const gain = Math.max(0, Math.min(1, track.sends?.[r] ?? 0));
      if (gain > 0.0001) edges.push({ from: `track:${i}`, to: `return:${r}`, gain });
    }
  });
  (song.audioTracks ?? []).forEach((lane, i) => {
    edges.push({ from: `audio:${i}`, to: 'master', gain: Math.max(0, Math.min(1, lane.gain)) });
  });
  for (let r = 0; r < MAX_RETURN; r++) {
    edges.push({ from: `return:${r}`, to: 'master', gain: Math.max(0, Math.min(1, song.returns?.[r]?.gain ?? 1)) });
  }
  // The default modular graph: each instrument channel and each return bus
  // feeds the master, which is what the fixed mixer does. From here the user
  // can rewire, chain or disconnect any of them.
  song.instruments.forEach((_, i) => {
    edges.push({ from: `inst:${i}`, to: 'master', gain: 1, kind: 'audio' });
  });
  for (let r = 0; r < MAX_RETURN; r++) {
    edges.push({ from: `return:${r}`, to: 'master', gain: 1, kind: 'audio' });
  }
  return { nodes, edges, audioRouted: true };
}

/** A file's graph, every node and edge in range. Unknown nodes are dropped. */
export function normalisePatch(raw: unknown): PatchGraph | undefined {
  if (!raw || typeof raw !== 'object') return undefined;
  const src = raw as Partial<PatchGraph>;
  if (!Array.isArray(src.nodes) || !Array.isArray(src.edges)) return undefined;
  const nodes: PatchNode[] = [];
  for (const node of src.nodes) {
    if (!node || typeof node.id !== 'string') continue;
    if (
      node.kind !== 'track' &&
      node.kind !== 'audio' &&
      node.kind !== 'return' &&
      node.kind !== 'master' &&
      node.kind !== 'instrument'
    ) continue;
    const index = Math.max(0, Math.round(Number(node.index) || 0));
    nodes.push({
      id: node.id.slice(0, 80),
      kind: node.kind,
      index,
      name: String(node.name ?? node.id).slice(0, 80),
    });
  }
  const ids = new Set(nodes.map((n) => n.id));
  const edges: PatchEdge[] = [];
  for (const e of Array.isArray(src.edges) ? src.edges : []) {
    if (!e || typeof e.from !== 'string' || typeof e.to !== 'string') continue;
    if (!ids.has(e.from) || !ids.has(e.to)) continue;
    const Ed = e as PatchEdge;
    const edge: PatchEdge = {
      from: e.from,
      to: e.to,
      gain: Math.max(0, Math.min(1, Number(e.gain) || 0)),
    };
    if (Ed.kind === 'audio' || Ed.kind === 'note') edge.kind = Ed.kind;
    edges.push(edge);
    if (edges.length >= 256) break;
  }
  const audioRouted =
    (src as { audioRouted?: unknown }).audioRouted === true || edges.some((e) => e.kind === 'audio');
  return { nodes, edges, audioRouted };
}

/** Put a graph's edges onto the song's mixer. Direct master edges are the track
 *  faders, send edges are the sends, and audio-lane edges are their lane gains. */
export function applyPatchToMixer(song: Song, patch: PatchGraph): boolean {
  let changed = false;
  for (let i = 0; i < song.tracks.length; i++) {
    const track = song.tracks[i]!;
    const master = patch.edges.find((e) => e.from === `track:${i}` && e.to === 'master');
    if (master) {
      const level = Math.max(0, Math.min(1, master.gain));
      if (Math.abs(track.gain - level) > 0.0001) {
        track.gain = level;
        changed = true;
      }
    } else if (track.gain !== 0) {
      // A missing master edge means no path to the output, not a forgotten
      // fader: the graph is the whole mixer when it is written down.
      track.gain = 0;
      changed = true;
    }
    // A note edge is the track's instrument destination: a note event is not
    // sent to a return, it is played by the instrument at the end of its edge.
    // Free `note` edges are additive and do not own this single destination.
    const note = patch.edges.find(
      (e) => e.kind !== 'note' && e.kind !== 'audio' && e.from === `track:${i}` && e.to.startsWith('inst:'),
    );
    if (note) {
      const target = Number(note.to.slice(5));
      if (Number.isInteger(target) && target >= 0 && target < song.instruments.length && track.inst !== target) {
        track.inst = target;
        changed = true;
      }
    } else if (track.inst !== undefined) {
      track.inst = undefined;
      changed = true;
    }
    const sends = track.sends ? [...track.sends] : [];
    for (let r = 0; r < MAX_RETURN; r++) {
      const edge = patch.edges.find((e) => e.from === `track:${i}` && e.to === `return:${r}`);
      const level = edge ? Math.max(0, Math.min(1, edge.gain)) : 0;
      if (Math.abs((sends[r] ?? 0) - level) > 0.0001) {
        sends[r] = level;
        changed = true;
      }
    }
    track.sends = sends;
  }
  if (patch.nodes.some((n) => n.kind === 'audio')) {
    (song.audioTracks ?? []).forEach((lane, i) => {
      const edge = patch.edges.find((e) => e.from === `audio:${i}` && e.to === 'master');
      const level = edge ? Math.max(0, Math.min(1, edge.gain)) : 0;
      if (Math.abs(lane.gain - level) > 0.0001) {
        lane.gain = level;
        changed = true;
      }
    });
  }
  (song.returns ?? []).forEach((bus, i) => {
    const edge = patch.edges.find((e) => e.from === `return:${i}` && e.to === 'master');
    const level = edge ? Math.max(0, Math.min(1, edge.gain)) : 0;
    if (Math.abs(bus.gain - level) > 0.0001) {
      bus.gain = level;
      changed = true;
    }
  });
  return changed;
}

/** Whether the graph still describes the mixer's current send levels. */
export function patchMatchesMixer(song: Song, patch: PatchGraph): boolean {
  for (let i = 0; i < song.tracks.length; i++) {
    const note = patch.edges.find(
      (e) => e.kind !== 'note' && e.kind !== 'audio' && e.from === `track:${i}` && e.to.startsWith('inst:'),
    );
    if (note) {
      const target = Number(note.to.slice(5));
      if (song.tracks[i]?.inst !== target) return false;
    } else if (song.tracks[i]?.inst !== undefined) return false;
    for (let r = 0; r < MAX_RETURN; r++) {
      const edge = patch.edges.find((e) => e.from === `track:${i}` && e.to === `return:${r}`);
      const level = edge ? edge.gain : 0;
      if (Math.abs((song.tracks[i]?.sends?.[r] ?? 0) - level) > 0.0001) return false;
    }
    const master = patch.edges.find((e) => e.from === `track:${i}` && e.to === 'master');
    if (Math.abs((song.tracks[i]?.gain ?? 1) - (master?.gain ?? 0)) > 0.0001) return false;
  }
  if (patch.nodes.some((n) => n.kind === 'audio')) {
    (song.audioTracks ?? []).forEach((lane, i) => {
      const edge = patch.edges.find((e) => e.from === `audio:${i}` && e.to === 'master');
      if (Math.abs(lane.gain - (edge?.gain ?? 0)) > 0.0001) return false;
    });
  }
  (song.returns ?? []).forEach((bus, i) => {
    const edge = patch.edges.find((e) => e.from === `return:${i}` && e.to === 'master');
    if (Math.abs(bus.gain - (edge?.gain ?? 0)) > 0.0001) return false;
  });
  return true;
}
