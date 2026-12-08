// The mixer as a graph. Daruma's track -> return -> master path was always a
// patch; this module gives that patch a name and a shape the Studio can draw.
// It is deliberately the same sends the mixer strips write: there is no second
// audio path hiding behind the picture.
import {
  MAX_RETURN,
  type PatchEdge,
  type PatchGraph,
  type PatchNode,
  type Song,
} from './song';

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
  return { nodes, edges };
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
  const edges = src.edges
    .filter((e) => e && typeof e.from === 'string' && typeof e.to === 'string' && ids.has(e.from) && ids.has(e.to))
    .map((e) => ({
      from: e.from,
      to: e.to,
      gain: Math.max(0, Math.min(1, Number(e.gain) || 0)),
    }));
  return { nodes, edges };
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
    const note = patch.edges.find((e) => e.from === `track:${i}` && e.to.startsWith('inst:'));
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
    const note = patch.edges.find((e) => e.from === `track:${i}` && e.to.startsWith('inst:'));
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
