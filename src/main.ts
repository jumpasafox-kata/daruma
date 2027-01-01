import './style.css';
import { activeLocale, initI18n, LOCALES, setLocale, t as translate, type Locale } from './i18n';
import type { TrackerEngine } from './backend';
import type { MeterState } from './sequencer';
import { MAX_INSERTS, NativeEngine, type PluginInfo, type PluginParam } from './native';
import { defaultPaulStretch, normalisePaulStretch } from './paulstretch';
import { renderPaulStretchControls } from './psui';
import {
  EUCLID_DEFAULT_VOL,
  euclidRows,
  fillEuclidRows,
  parseEuclidLines,
  polyrhythmMasks,
  rhythmText,
  serializeEuclidLines,
  type EuclidFill,
  type EuclidUILine,
} from './euclid';
import {
  generatePattern,
  generativeMasks,
  normalizeGenerativeOptions,
  writeGenerativeRows,
  type GenerativeOptions,
  type GenerativeResult,
} from './generative';
import {
  BAND_DIVS,
  FILTER_TYPES,
  FX_KINDS,
  GATE_PATTERNS,
  chainOf,
  filterChain,
  filterMagnitude,
  fxName,
  GATE_MASKS,
  LFO_WAVES,
  SYNC_RATES,
  makeDevice,
  makePluginDevice,
  moveDevice,
  firstFilter,
  padXOf,
  PAD_MAX_HZ,
  PAD_MIN_HZ,
  LISSAJOUS_PRESETS,
  lissajousFields,
  hexColour,
  KEY_MASTER,
  KEY_NONE,
  KEY_RETURN_BASE,
  keyOfReturn,
  parseChain,
  scopeGain,
  scopeSpan,
  syncHz,
  type BandSpec,
  type FilterType,
  type FxDevice,
  type FxKind,
} from './fx';
import darumaIdle from './assets/daruma-idle.svg';
import darumaPlaying from './assets/daruma-playing.svg';
import {
  AUTO_TARGETS,
  curveFor,
  cutoffOf,
  cutoffValue,
  curveOf,
  filterToPad,
  normaliseCurves,
  padToFilter,
  pruneAutomation,
  resOf,
  resValue,
  valueAt,
  type AutoTarget,
} from './automation';
import {
  chordById,
  DEFAULT_WRITE,
  heldChordReadout,
  normaliseChordLength,
  noteLengthTicks,
  rowDrifts,
  scaleChord,
  SCALE_CHORD_ID,
  voiceDegrees,
  voicedCents,
  type ChordShape,
  type ChordWrite,
  type RowDrift,
} from './chords';
import { ChordLibraryUI } from './chordlibraryui';
import { writeProgression } from './progressionwriter';
import {
  loadChordLibrary,
  resolveSavedChord,
  writeFor,
  type SavedChord,
  type SavedProgression,
} from './chordlibrary';
import {
  adsrWidget,
  duckWidget,
  gateEnvWidget,
  knobRow,
  lfoWidget,
  sweepWidget,
  voiceWidget,
  waveAt,
  type KnobSpec,
  type VoiceFigure,
} from './graphs';
import { ChordWheel, chordLengthLabel } from './chordwheel';
import { SpiralKeyboard } from './spiral';
import { PianoKeys } from './pianokeys';
import {
  demo31,
  demoFor,
  TUTORIALS,
  tutorialFor,
  type DemoKind,
  type TutorialInfo,
  type TutorialView,
} from './demos';
import { History } from './history';
import { kbmSummary, kbmText, noteToDegree, parseKbm, withKbm } from './kbm';
import { MidiHub } from './midi';
import {
  NOTE_KEYS,
  PatternView,
  pinHolds,
  relocateEvent,
  startResizeHolds,
  type PatternHost,
} from './pattern';
import { PianoRoll, type PianoRollHost } from './pianoroll';
import { Arranger } from './arranger';
import { Studio, type StudioHost } from './studio';
import { CpuPanel } from './cpupanel';
import { adoptFrozenLane, chooseFreezeLane, exclusiveTrackInstruments, frozenTrackForClip, rowsForSeconds } from './freeze';
import { printScore } from './score';
import { comboMatches, loadKeymap, type LearnedControl } from './learn';
import { cellStartTicks, rowSeconds } from './timing';
import { settleTake, takeNoteLine, type MidiTakeNote } from './miditake';
import { VideoSync, videoClock } from './video';
import {
  LISSAJOUS_MODES,
  Lissajous,
  Scopes,
  gainOf,
  paintColourGrid,
  spanOf,
  traceColour,
  type ScopeScales,
} from './scopes';
import { applyTheme, currentThemeId, initTheme, scopeColors, themeGroups, themes } from './theme';
import { luminance } from './theme-color';
import {
  MAX_RETURN,
  MAX_VCA,
  NOTE_OFF,
  PLAITS_ENGINES,
  SMP_LFO_DESTS,
  ampSpec,
  clampVoice,
  clipVoice,
  clampVector,
  defaultVector,
  blankSong,
  defaultInstrument,
  defaultReturns,
  defaultSmpLfo,
  defaultVcas,
  makePattern,
  normaliseCell,
  MAX_MOD_ROUTES,
  MAX_VOICES,
  MOD_DESTS,
  MOD_PLUGIN_PARAM,
  MOD_VECTOR_SHAPE,
  MOD_SOURCES,
  normalizeMod,
  type ModMatrix,
  type ModRoute,
  type ModSource,
  frozenLaneAudible,
  trackName,
  trackNum,
  trackVoices,
  VECTOR_SHAPES,
  vectorName,
  songDurationSeconds,
  songUsesVst2,
  orderStartRow,
  type Instrument,
  type SampleData,
  type SmpLfo,
  type Song,
  type VideoTrack,
  voiceModel,
  voiceModelName,
} from './song';
import { decodeMidi, encodeMidi } from './midifile';
import { applyPatchToMixer, normalisePatch } from './routing';
import { clearRecovery, readRecovery, writeRecovery, type Recovery } from './autosave';
import {
  encodeBank,
  makeZone,
  newSampleId,
  sliceInstrument,
  normaliseBank,
  normaliseZones,
  sampleFrames,
  sampleFromAudioBuffer,
} from './samples';
import { SampleEditor } from './sampledit';
import { AutoCanvas } from './autocanvas';
import { WorkflowGuide } from './guide';
import { FxPicker, type FxPickerTarget } from './fxreference';
import { fxStatusText } from './stepfx';
import { TET12_TOLERANCE_CENTS, missingTetNotes, scaleRows } from './scale';
import {
  EDO_PRESETS,
  NOTATIONS,
  a4Hz,
  brailleStep,
  centsOf,
  edoTuning,
  hzOf,
  NAMED_TABLES,
  SCRIPT_TABLES,
  MAQAM_DEGREES,
  MAQAMAT,
  maqamTuning,
  systemTuning,
  TUNING_SYSTEMS,
  MAX_EDO,
  noteLabel,
  noteName,
  parseDegree,
  parseScl,
  sclText,
  stepCents,
  tuningSummary,
  TRIGRAM_HANZI,
  TRIGRAM_LINES,
  TRIGRAM_NAMES,
  TRIGRAMS,
  type Notation,
  type Tuning,
} from './tuning';
import { TuningEditor } from './tuningeditor';
import { deleteSavedTuning, loadTuningBank, saveTuningToBank, type SavedTuning } from './tuningbank';

function $(id: string): HTMLElement {
  const el = document.getElementById(id);
  if (!el) throw new Error(`missing #${id}`);
  return el;
}

function $input(id: string): HTMLInputElement {
  return $(id) as HTMLInputElement;
}

function div(cls: string): HTMLDivElement {
  const d = document.createElement('div');
  d.className = cls;
  return d;
}

function button(text: string, cls = ''): HTMLButtonElement {
  const b = document.createElement('button');
  b.textContent = text;
  if (cls) b.className = cls;
  return b;
}

const state = {
  // First launch opens on the 31-EDO demo: the point of the app is audible
  // before anything is typed.
  song: demo31(),
  patternIndex: 0,
  orderIndex: 0,
  instrument: 0,
  octave: 4,
  step: 1,
  followOn: true,
  notation: 'names' as Notation,
  /** The note columns the grid draws; the primary notation is always first. */
  columns: ['names'] as Notation[],
  chord: null as ChordShape | null,
  /** Inversion, spread and tracks the chord writer uses; not part of the song. */
  chordWrite: { ...DEFAULT_WRITE } as ChordWrite,
  /** Which automation lane the pattern view shows, or null when it is shut. */
  autoTarget: null as AutoTarget | null,
  /** While playing, moving a supported control writes its value at the playhead. */
  autoRecord: false,
  plugins: [] as PluginInfo[],
  assignments: {} as Record<number, string>,
};

const nativeEngine = new NativeEngine();
/** The base BPM last sent from an edit; a tempo-lane row may own the host now. */
let committedBpm = Number.NaN;
// The host is the whole engine: there is no second synth behind it any more.
const engine: TrackerEngine = nativeEngine;
const midi = new MidiHub();
const history = new History();
/** The tuning editor owns its draft; the shell owns applying and writing it. */
const tuningEditor = new TuningEditor({
  apply: (tuning) => applyTuning(tuning),
  save: (tuning) => {
    const result = saveTuningToBank(tuning);
    if (!result) return false;
    renderTuningPanel();
    return true;
  },
  exportScl: async (tuning) => {
    const result = await saveFile(
      new Blob([sclText(tuning)], { type: 'text/plain;charset=utf-8' }),
      { name: `${slug(tuning.name)}.scl`, filter: 'Scala scale', extensions: ['scl'] },
    );
    if (result.outcome !== 'cancelled') {
      setStatus(`Exported ${tuning.name} as ${result.path ? baseName(result.path) : `${slug(tuning.name)}.scl`}`);
    }
  },
  exportKbm: async (tuning) => {
    if (!tuning.kbm) throw new Error('This tuning has no keyboard map to export');
    const result = await saveFile(
      new Blob([kbmText(tuning.kbm)], { type: 'text/plain;charset=utf-8' }),
      { name: `${slug(tuning.name)}.kbm`, filter: 'Scala keyboard map', extensions: ['kbm'] },
    );
    if (result.outcome !== 'cancelled') {
      setStatus(`Exported ${tuning.name} keyboard map as ${result.path ? baseName(result.path) : `${slug(tuning.name)}.kbm`}`);
    }
  },
  status: (text) => setStatus(text),
});
let view: PatternView;
let arranger: Arranger;
/** The vertical piano scroll: another reading of the same pattern cells. */
let roll: PianoRoll;
let studio: Studio;
/** The Load panel: per-track estimate, master headroom and freeze buttons. */
let cpuPanel: CpuPanel | null = null;
/** The reference picture: one video, decoded by the webview, following the
 *  host's row clock. The song keeps only its path. */
let videoSync: VideoSync | null = null;
/** Where the transport is, in the order: absolute rows come from this. */
let playAt: { order: number; row: number } | null = null;
/** When the first row of this run landed, for the gate strips' own clock. */
let playClockAt = 0;

/** The scopes' two scales, as the pad last set them: the picture the card shows
 *  and the state the pad writes. One scope card is the norm, so one set here. */
const scopeScales: ScopeScales = { span: 512, gain: 1 };
let scopes: Scopes | null = null;
/** The Lissajous cards' figures, rebuilt with their cards. Every card in the
 *  chain gets its own figure, fed from the same scope frames. */
const lissFigures: Lissajous[] = [];
/** The vector figure's own screen, rebuilt with the instrument editor. */
let vectorScope: Lissajous | null = null;
let voiceFace: VoiceFigure | null = null;

/** The readout under the pad, in the words the pad's two axes mean. It is read
 *  by id rather than through `$`, because the card can be drawn before it is in
 *  the document and `$` treats a missing id as a bug — which it usually is. */
function paintScopeReadout(): void {
  const span = document.getElementById('scope-span');
  const gain = document.getElementById('scope-gain');
  if (span) span.textContent = `${Math.round(scopeScales.span)} smp`;
  if (gain) gain.textContent = `${scopeScales.gain.toFixed(1)}×`;
}
/** A detached scope: its own window, fed by the same frames as its card. */
interface ScopeWindow {
  dev: FxDevice;
  el: HTMLElement;
  liss: Lissajous;
  sync: () => void;
  syncTools: () => void;
}

/**
 * One window per detached figure. It reads the same device its card reads, so
 * colour, mode, trail and scale are whatever the card says, and it outlives the
 * chain being re-rendered — the card is rebuilt on every edit, the window is not.
 */
const scopeWindows = new Map<FxDevice, ScopeWindow>();

interface LissajousControlState {
  fg: string;
  bg: string;
  crosshair: boolean;
  mode: number;
}

/** The card's colour and crosshair controls, so a detached window can update them. */
const lissajousCardSync = new WeakMap<FxDevice, (look: LissajousControlState) => void>();

/** True when Rainbow mode draws its own spectrum and ignores the foreground colour. */
const LISSAJOUS_RAINBOW_MODE = 3;
const RAINBOW_NOTE = 'Rainbow mode uses its own spectrum';

/** Push a device's colours and crosshair to its open card and detached window. */
function refreshLissajousControls(dev: FxDevice): void {
  const fields = lissajousFields(dev);
  const look: LissajousControlState = {
    fg: fields.fg ?? traceColour(fields.hue, fields.level),
    bg: fields.bg ?? hexColour(scopeColors().bg) ?? '#151515',
    crosshair: fields.crosshair,
    mode: fields.mode,
  };
  lissajousCardSync.get(dev)?.(look);
  scopeWindows.get(dev)?.syncTools();
}

/** Return the Lissajous ink to its colour grid and its screen to the theme. */
function resetLissajousColours(dev: FxDevice): void {
  delete dev.fg;
  delete dev.bg;
  commit('lissajous colour', true);
  refreshLissajousControls(dev);
  if (chainOf(state.song.instruments[state.instrument]).includes(dev)) renderInstrumentEditor();
}

/**
 * Pull a figure out of the rack into a window of its own. That window resizes,
 * from its corner — the whole reason to detach a figure is to make it big — and
 * is dragged by its head. A second detach of the same device raises the window
 * that is already open.
 */
function openScopeWindow(dev: FxDevice): void {
  const already = scopeWindows.get(dev);
  if (already) {
    // A second detach raises the window; if it was collapsed, it opens again.
    already.el.classList.remove('sw-min');
    already.sync();
    already.liss.draw(true);
    already.el.style.zIndex = '75';
    return;
  }

  const el = div('scope-window');
  const head = div('sw-head');
  const name = document.createElement('span');
  name.className = 'sw-name';
  name.textContent = 'Lissajous';
  head.append(name);
  const body = div('sw-body scope');
  const canvas = document.createElement('canvas');
  body.appendChild(canvas);
  el.append(head, body);
  document.body.appendChild(el);

  // Open near the middle, stepped a little for each window already out, and kept
  // inside the viewport.
  const w = 460;
  const h = 340;
  const step = scopeWindows.size * 26;
  el.style.width = `${w}px`;
  el.style.height = `${h}px`;
  el.style.left = `${Math.max(12, Math.min(window.innerWidth - w - 12, (window.innerWidth - w) / 2 + step))}px`;
  el.style.top = `${Math.max(12, Math.min(window.innerHeight - h - 12, (window.innerHeight - h) / 2 + step))}px`;

  const figure = new Lissajous(canvas, () => ({
    ...lissajousFields(dev),
    on: dev.on && dev.active !== false,
  }));
  const tools = div('sw-tools');
  const initial = lissajousFields(dev);
  const fgControl = colourRow(
    tools,
    'Foreground',
    initial.fg ?? traceColour(initial.hue, initial.level),
    (hex) => {
      dev.fg = hex;
      figure.draw(true);
      refreshLissajousControls(dev);
      commit('lissajous foreground', true);
    },
  );
  const bgControl = colourRow(
    tools,
    'Background',
    initial.bg ?? hexColour(scopeColors().bg) ?? '#151515',
    (hex) => {
      dev.bg = hex;
      figure.draw(true);
      refreshLissajousControls(dev);
      commit('lissajous background', true);
    },
  );
  const crossWrap = document.createElement('label');
  crossWrap.className = 'sw-toggle';
  const crossBox = document.createElement('input');
  crossBox.type = 'checkbox';
  const crossName = document.createElement('span');
  crossName.textContent = 'Crosshair';
  crossWrap.append(crossBox, crossName);
  crossBox.onchange = () => {
    dev.crosshair = crossBox.checked;
    figure.draw(true);
    refreshLissajousControls(dev);
    commit('lissajous crosshair');
  };
  tools.appendChild(crossWrap);
  const resetTools = button('Reset', 'dev-btn');
  resetTools.title = 'Reset colours to the colour grid and theme';
  resetTools.onclick = () => resetLissajousColours(dev);
  tools.appendChild(resetTools);
  el.insertBefore(tools, body);
  let lastRainbow: boolean | null = null;
  const syncTools = (): void => {
    const look = lissajousFields(dev);
    const fg = look.fg ?? traceColour(look.hue, look.level);
    const bg = look.bg ?? hexColour(scopeColors().bg) ?? '#151515';
    setColourControl(fgControl, fg);
    setColourControl(bgControl, bg);
    const rainbow = look.mode === LISSAJOUS_RAINBOW_MODE;
    if (lastRainbow !== rainbow) {
      lastRainbow = rainbow;
      fgControl.input.disabled = rainbow;
      fgControl.input.title = rainbow ? RAINBOW_NOTE : '';
      fgControl.row.classList.toggle('sw-disabled', rainbow);
    }
    if (crossBox.checked !== look.crosshair) crossBox.checked = look.crosshair;
  };
  const controls = trafficLights({
    labels: {
      close: 'Close Lissajous window',
      minimize: 'Minimize Lissajous window',
      restore: 'Restore Lissajous window',
      zoom: 'Zoom Lissajous window',
      unzoom: 'Restore Lissajous window size',
    },
    close: () => {
      figure.dispose();
      el.remove();
      scopeWindows.delete(dev);
    },
    isMinimized: () => el.classList.contains('sw-min'),
    isZoomed: () => el.classList.contains('sw-max'),
    toggleMin: () => {
      el.classList.toggle('sw-min');
      el.classList.remove('sw-max');
    },
    toggleZoom: () => {
      el.classList.remove('sw-min');
      el.classList.toggle('sw-max');
    },
  });
  controls.el.classList.add('sw-lights');
  head.prepend(controls.el);
  scopeWindows.set(dev, { dev, el, liss: figure, sync: controls.sync, syncTools });
  syncTools();

  // Dragging is ours; resizing is the browser's own corner handle (CSS resize),
  // so only the move is written here. Any button in the head is a control, not
  // a grab handle.
  let drag: { x: number; y: number; left: number; top: number } | null = null;
  head.addEventListener('pointerdown', (e) => {
    if ((e.target as HTMLElement).closest('button')) return;
    drag = { x: e.clientX, y: e.clientY, left: el.offsetLeft, top: el.offsetTop };
    try {
      head.setPointerCapture(e.pointerId);
    } catch {
      // Synthetic pointers refuse capture; the drag flag above carries it.
    }
    e.preventDefault();
  });
  head.addEventListener('pointermove', (e) => {
    if (!drag) return;
    const left = Math.min(Math.max(-el.offsetWidth + 90, drag.left + e.clientX - drag.x), window.innerWidth - 90);
    const top = Math.min(Math.max(0, drag.top + e.clientY - drag.y), window.innerHeight - 36);
    el.style.left = `${left}px`;
    el.style.top = `${top}px`;
  });
  for (const done of ['pointerup', 'pointercancel'] as const) {
    head.addEventListener(done, () => {
      drag = null;
    });
  }

  figure.draw(true);
}

/** A device that left every chain takes its window with it. */
function pruneScopeWindows(): void {
  for (const [dev, win] of [...scopeWindows]) {
    const alive = state.song.instruments.some((inst) => chainOf(inst).includes(dev));
    if (alive) continue;
    win.liss.dispose();
    win.el.remove();
    scopeWindows.delete(dev);
  }
}

/** Redraw an open spiral when the sequence cursor or its row's notes change. */
let refreshSpiral: (() => void) | null = null;
/** Open the FX picker for one cell, once the Guide and toolbar are wired. */
let openFxPickerAt: ((row: number, track: number) => void) | null = null;
/** Point an open piano window's record button at the shared switch. */
let syncRecordButtons: (() => void) | null = null;

/** Rebuilds a chosen in-scale chord for the tuning that just loaded. */
let refreshInScaleChord: (() => void) | null = null;

const host: PatternHost = {
  get song() {
    return state.song;
  },
  get patternIndex() {
    return state.patternIndex;
  },
  set patternIndex(v: number) {
    state.patternIndex = v;
  },
  get octave() {
    return state.octave;
  },
  get step() {
    return state.step;
  },
  get currentInstrument() {
    return state.instrument;
  },
  get notation() {
    return state.notation;
  },
  get notations() {
    return state.columns;
  },
  get chord() {
    return state.chord;
  },
  get chordWrite() {
    return state.chordWrite;
  },
  get autoTarget() {
    return state.autoTarget;
  },
  onAutomationChanged() {
    // One drag is one undo step: the history merges edits that share a label.
    commit('automation', true);
    engine.sendSongState(state.song);
    updateStatusLine();
  },
  onEdited() {
    commit('pattern');
    engine.sendSongState(state.song);
    renderSongInfo();
    updateStatusLine();
    refreshSpiral?.();
    cpuPanel?.render();
  },
  onFxPicker(row: number, track: number) {
    openFxPickerAt?.(row, track);
  },
  onTrackVoices(track: number, voices: number) {
    // A chord write raised one track's voice count: tell the engine and the
    // mixer strip now, before the next pattern redraw.
    nativeEngine.setTrackVoices(track, voices);
    renderMixer();
  },
  onCursor() {
    if (!playAt && document.body.classList.contains('arranger')) {
      videoSync?.showAt(state.orderIndex, view.cursor.row);
    }
    updateStatusLine();
    updateBlockBar();
    view.refreshHeads();
    // The mixer's selected strip follows the track the cursor is on. Only a
    // track change can move the highlight, and moving it must not rebuild the
    // whole rack between a keystroke and the grid's redraw.
    if (mixerSel !== view.cursor.track) {
      mixerSel = view.cursor.track;
      syncMixerSelection();
    }
    refreshSpiral?.();
  },
  onStatus(msg: string) {
    setStatus(msg);
  },
  setStep(step: number) {
    const next = Math.max(0, Math.min(16, Math.round(step)));
    if (state.step === next) return;
    state.step = next;
    const input = document.getElementById('in-step') as HTMLInputElement | null;
    if (input) input.value = String(next);
  },
};

/* ----------------------------------------------------------------- history */

/** The last patch read for each insert instance. History snapshots leave the
 *  blobs out (they can be large), but an undo that puts a plugin back in a
 *  different slot still has to bring its sound with it. Keyed by the insert's
 *  `uid`, so two copies of one plugin never swap patches. */
const insertPatches = new Map<string, { pluginId?: string; data: string }>();

function rememberInsertPatch(device: FxDevice, patch: string): void {
  if (!patch) return;
  device.pluginState = patch;
  if (device.uid) insertPatches.set(device.uid, { pluginId: device.pluginId, data: patch });
}

/** Give a restored song the newest patch each of its inserts was holding. */
function hydrateInsertPatches(): void {
  for (const inst of state.song.instruments) {
    for (const device of chainOf(inst)) {
      if (device.kind !== 'plugin' || device.pluginState || !device.uid) continue;
      const known = insertPatches.get(device.uid);
      if (known && (!known.pluginId || known.pluginId === device.pluginId)) {
        device.pluginState = known.data;
      }
    }
  }
}

/** The song as a snapshot, without the plugin patch blobs the host owns. */
function snapshot(): string {
  // Sample audio is left out: a bank can be megabytes, and copying it into every
  // undo step would make each edit cost seconds. The live bank is carried across
  // an undo in restoreSong instead.
  return JSON.stringify(state.song, (key, value) =>
    key === 'pluginState' || key === 'samples' ? undefined : value,
  );
}

/** Send the base BPM when it actually changed, never on an unrelated edit. */
function pushBaseTempo(): void {
  if (state.song.bpm !== committedBpm) {
    committedBpm = state.song.bpm;
    nativeEngine.setTempo(state.song.bpm);
  }
}

function commit(label: string, mergeable = false): void {
  history.commit(snapshot(), label, mergeable);
  updateHistoryButtons();
  // Every edit is also a moment to autosave; the write is debounced.
  sessionDirty = true;
  scheduleAutosave();
}

function updateHistoryButtons(): void {
  const undoBtn = document.getElementById('btn-undo') as HTMLButtonElement | null;
  const redoBtn = document.getElementById('btn-redo') as HTMLButtonElement | null;
  if (undoBtn) undoBtn.disabled = !history.canUndo;
  if (redoBtn) redoBtn.disabled = !history.canRedo;
}

/** Put a snapshot back and rebuild every part of the UI that shows the song. */
/** Rebuild every panel that shows the song, after it has been replaced. */
function refreshSongUI(syncHost = true): void {
  pushBaseTempo();
  invalidateModParams();
  state.instrument = Math.max(0, Math.min(state.instrument, state.song.instruments.length - 1));
  state.patternIndex = Math.max(0, Math.min(state.patternIndex, state.song.patterns.length - 1));
  state.orderIndex = Math.max(0, Math.min(state.orderIndex, state.song.order.length - 1));
  const lines = state.song.patterns[state.patternIndex]?.lines ?? 1;
  view.cursor.row = Math.max(0, Math.min(view.cursor.row, lines - 1));
  view.cursor.track = Math.max(0, Math.min(view.cursor.track, state.song.tracks.length - 1));
  view.setPattern(state.patternIndex);
  // The heads are persistent DOM, not canvas: they keep the previous song's
  // names unless a replacement explicitly refreshes them.
  view.refreshHeads();
  syncPatternSelect();
  syncTransport();
  renderInstrumentList();
  renderInstrumentEditor();
  renderTuningPanel();
  renderOrder();
  renderSongInfo();
  renderLegend();
  updateStatusLine();
  if (syncHost) {
    engine.sendSongState(state.song);
    pushAllChains();
  }
  videoSync?.setTrack(state.song.video);
  renderVideoPanel();
  arranger?.invalidate();
  cpuPanel?.render();
}

/** Replace the session with one of the bundled demo songs. */
function loadDemo(kind: DemoKind): void {
  state.song = demoFor(kind);
  state.instrument = 0;
  state.patternIndex = 0;
  state.orderIndex = 0;
  state.assignments = {};
  view.cursor.row = 0;
  view.cursor.track = 0;
  nativeEngine.forgetLiveState();
  const switching = hostForSong(state.song);
  refreshSongUI(!switching);
  // A demo has no file of its own: Save must ask, never write the demo over the
  // project that was open before it.
  sessionPath = null;
  renderProjectHeader();
  markSessionSaved();
  history.reset(snapshot());
  updateHistoryButtons();
  const tutorial = tutorialFor(kind);
  setStatus(
    tutorial
      ? `${translate(tutorial.title)} — ${translate(tutorial.note)}`
      : `Demo loaded: ${state.song.title} — ${tuningSummary(state.song.tuning)}`,
  );
}

function restoreSong(json: string): void {
  const before = JSON.stringify(state.assignments);
  const bank = state.song.samples ?? {};
  // Undo restores the song, not the audio: give the parser the live bank so
  // clips and frozen tracks are still backed by their samples.
  state.song = normaliseSong(JSON.parse(json), bank);
  // The snapshot has no plugin blobs; put the live ones back by instance id,
  // including when undo has moved an insert to a different slot.
  hydrateInsertPatches();
  state.assignments = {};
  state.song.instruments.forEach((inst, i) => {
    if (inst.plugin) state.assignments[i] = inst.plugin;
  });
  const switching = hostForSong(state.song);
  // A host switch means the old host's sampled patches are for the old song.
  if (switching) nativeEngine.forgetLiveState();
  refreshSongUI(!switching);
  // Undoing past a change of plugin has to re-open what the instrument held.
  if (!switching && JSON.stringify(state.assignments) !== before) {
    void restorePlugins(state.song);
  }
  updateHistoryButtons();
  // Undo/redo is a change from the last write, so it is unsaved work too.
  sessionDirty = true;
  scheduleAutosave();
}

let historyBusy = false;

/**
 * History snapshots carry the song, not plugin state. A patch edited after the
 * edit that is being undone is still on the host, so read every live insert
 * before consuming the entry; `hydrateInsertPatches` can then put the newest
 * sound back by uid instead of a blob captured at the last reorder.
 */
async function captureLiveInsertPatches(): Promise<boolean> {
  if (!nativeEngine.connected) return true;
  const results = await Promise.all(
    state.song.instruments.map((songInst, inst) =>
      captureInsertStates(inst, chainOf(songInst)),
    ),
  );
  return results.every(Boolean);
}

async function undoEdit(): Promise<void> {
  if (historyBusy || fxMoveBusy) return;
  if (!history.canUndo) {
    setStatus('Nothing to undo');
    return;
  }
  historyBusy = true;
  try {
    if (!(await captureLiveInsertPatches())) {
      setStatus('Undo needs the current plugin state; the host did not return it');
      return;
    }
    const json = history.undo();
    if (json === null) return;
    restoreSong(json);
    setStatus('Undo');
  } finally {
    historyBusy = false;
  }
}

async function redoEdit(): Promise<void> {
  if (historyBusy || fxMoveBusy) return;
  if (!history.canRedo) return;
  historyBusy = true;
  try {
    if (!(await captureLiveInsertPatches())) {
      setStatus('Redo needs the current plugin state; the host did not return it');
      return;
    }
    const json = history.redo();
    if (json === null) return;
    restoreSong(json);
    setStatus('Redo');
  } finally {
    historyBusy = false;
  }
}

/** Label for the block bar: what the next block operation will act on. */
function updateBlockBar(): void {
  const label = document.getElementById('block-label');
  if (!label) return;
  const info = view.blockInfo();
  label.textContent = info
    ? `rows ${info.from}–${info.to} · ${info.tracks} track${info.tracks > 1 ? 's' : ''}`
    : 'click a cell to start';
}

function instHex(inst: number): string {
  return inst.toString(16).toUpperCase().padStart(2, '0');
}

/**
 * The browser serves two jobs: choosing an instrument's plugin, and choosing an
 * effect to insert in its chain. In effect mode it lists effects only.
 */
let pluginLoaderFx = false;

function openPluginLoader(fx = false): void {
  pluginLoaderFx = fx;
  $('plugin-target').textContent = fx
    ? `→ effect chain of instrument ${instHex(state.instrument)}`
    : `→ instrument ${instHex(state.instrument)}`;
  $input('plugin-search').value = '';
  // Every format the host can feed audio to is offered as an insert, so the
  // format filter stays live in either mode.
  ($('plugin-format') as HTMLSelectElement).value = '';
  $('plugin-modal').classList.remove('hidden');
  renderPluginList();
  const search = $input('plugin-search');
  // Type, then Enter: loads whatever the filter left on top.
  search.onkeydown = (e) => {
    if (e.key !== 'Enter') return;
    e.preventDefault();
    ($('plugin-list').querySelector('.plugin-row') as HTMLElement | null)?.click();
  };
  search.focus();
}

function closePluginLoader(): void {
  $('plugin-modal').classList.add('hidden');
}

function renderPluginList(): void {
  const list = $('plugin-list');
  list.innerHTML = '';
  const q = $input('plugin-search').value.toLowerCase().trim();
  const fmt = ($('plugin-format') as HTMLSelectElement).value;
  const current = pluginLoaderFx ? '' : state.assignments[state.instrument] ?? '';
  const rows = state.plugins.filter((p) => {
    // An editor the host refuses would be a dead row: the plugin audio is fine
    // but its window crashes inside the plugin, so only the AU entry is offered.
    if (p.editor_unsafe) return false;
    if (pluginLoaderFx && !p.effect) return false;
    if (!pluginLoaderFx && p.effect) return false;
    if (fmt && !p.format.startsWith(fmt)) return false;
    if (!q) return true;
    return `${p.name} ${p.vendor}`.toLowerCase().includes(q);
  });

  for (const p of rows) {
    const row = document.createElement('button');
    row.className = 'plugin-row' + (p.id === current ? ' current' : '');
    const name = document.createElement('span');
    name.className = 'plugin-name';
    name.dataset.noI18n = '';
    name.textContent = p.name;
    const meta = document.createElement('span');
    meta.className = 'plugin-meta';
    meta.textContent = [p.vendor, p.format].filter(Boolean).join(' · ');
    row.append(name, meta);
    if (p.id === current) {
      const badge = document.createElement('span');
      badge.className = 'plugin-badge';
      badge.textContent = 'loaded';
      row.appendChild(badge);
    }
    row.onclick = () => (pluginLoaderFx ? addPluginInsert(p) : loadPluginInto(p.id));
    list.appendChild(row);
  }
  // The two hidden entries are not "missing" rows: the count describes what
  // this picker can offer, not every plugin the scanner found.
  const offerable = state.plugins.filter((p) => !p.editor_unsafe).length;
  if (!rows.length) {
    const empty = document.createElement('div');
    empty.className = 'plugin-empty dim';
    empty.textContent = pluginLoaderFx
      ? 'No effect plugins found on this machine.'
      : offerable
        ? 'No plugin matches that filter.'
        : nativeEngine.connected
          ? 'No plugins found on this machine.'
          : 'No plugins scanned yet — the native host is not connected.';
    list.appendChild(empty);
  }
  $('plugin-count').textContent = `${rows.length} of ${offerable} plugins`;
}

/// Put a hosted effect into the chain, after the devices already there.
function addPluginInsert(p: PluginInfo): void {
  const chain = fxChain();
  if (nativeEngine.crashedPlugins.has(p.id)) {
    setStatus(`${p.name} crashed the audio host earlier in this session — restart Daruma Tauri to try it again`);
    return;
  }
  if (chain.filter((d) => d.kind === 'plugin').length >= MAX_INSERTS) {
    setStatus(`The chain already holds ${MAX_INSERTS} plugins — remove one first`);
    return;
  }
  chain.push(makePluginDevice(p.id, p.name));
  invalidateModParams(state.instrument);
  pushChain();
  commit('add plugin insert');
  renderInstrumentEditor();
  closePluginLoader();
  setStatus(`Loading ${p.name} into the chain…`);
}

/// Drives the ordinary Sound picker so both paths share one code path.
function loadPluginInto(id: string): void {
  const sel = document.querySelector<HTMLSelectElement>('#device-chain .sound-select');
  if (!sel) return;
  invalidateModParams(state.instrument);
  sel.value = id;
  sel.dispatchEvent(new Event('change'));
  closePluginLoader();
}

/** The insert slot a chain position lands in: its place among the plugins. */
function insertSlotOf(chain: FxDevice[], index: number): number {
  return chain.slice(0, index).filter((d) => d.kind === 'plugin').length;
}

/** An editor waiting for the host to come back running under Rosetta. */
let intelRetry: { inst: number; fx?: number; name: string } | null = null;

/**
 * How long an Intel editor gets to answer. Rosetta makes a big plugin's first
 * window slow on its own, and a plugin may put its own first-run dialog in
 * front of it and wait there for as long as the user takes to read it. The
 * native host's six seconds would call that window a failure; this is only a
 * bound, so even a long first run lands on the window and not on an error.
 */
const INTEL_EDITOR_WAIT_MS = 600_000;

function errorText(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

/** What the plugin list calls this instrument's plugin. */
function pluginTitle(inst: number): string {
  const id = state.song.instruments[inst]?.plugin;
  return state.plugins.find((p) => p.id === id)?.name ?? 'Plugin';
}

/** The shell restart that is in flight, shared by everything that asks for it. */
let hostSwitch: Promise<boolean> | null = null;
/** The host backend the plugin list in `state.plugins` belongs to. */
let scannedBackend: string | null = null;
/** Why the last requested host switch did not happen, kept until the editor
 *  fallback can show it instead of replacing it with a parameter count. */
let hostSwitchError: string | null = null;
/** A VST2 song adopted before the host hello named its backend. */
let pendingVst2Switch = false;

/**
 * Restart the audio host: under Rosetta on macOS, under Wine on Linux, or on
 * this machine's own host.
 *
 * macOS hands an Intel-only Audio Unit's editor to an arm64 host as a remote
 * view that does not draw, so an Intel host loads it in-process instead. On
 * Linux the Windows host run through Wine loads Windows VST2 DLLs; the native
 * Linux host keeps CLAP and LADSPA. The patches live in the host being
 * replaced, so they are read into the song first; recovery then puts the
 * session back on the new one. False when the switch did not happen, with the
 * reason left in the status line. `capture` is false when a song is replacing
 * the session in the same breath: the old host's patches belong to the old
 * song and must not be saved into the new one.
 */
async function restartHostArch(
  arch: 'intel' | 'native' | 'wine',
  capture = true,
): Promise<boolean> {
  hostSwitchError = null;
  const bridge = appBridge();
  if (!bridge) return false;
  if (capture && (arch === 'intel' || arch === 'wine' || nativeEngine.hostBackend === 'wine')) {
    await capturePluginState();
  }
  // The close this is about to cause is deliberate. Recovery would otherwise
  // take the plugin that was loaded for the thing that crashed the host and
  // leave it out of the restored session — the very plugin whose window the
  // switch is for.
  nativeEngine.expectRestart();
  try {
    await bridge.invoke<string>('host_arch', { arch });
  } catch (err) {
    nativeEngine.cancelRestart();
    hostSwitchError = errorText(err);
    setStatus(`The audio host was not switched: ${hostSwitchError}`);
    renderEnginePanel();
    return false;
  }
  setStatus(
    arch === 'intel'
      ? 'Audio host restarting under Rosetta…'
      : arch === 'wine'
        ? 'Audio host restarting under Wine…'
        : 'Audio host restarting natively…',
  );
  // The socket to the old host is dead, but WebKit does not always deliver its
  // close after the shell stops that host. Recover here instead of waiting for
  // an event that may never come; a close that did arrive is joined, not
  // restored twice. This is what opens the editor retry on the new host.
  await nativeEngine.reattach();
  return true;
}

/**
 * One restart at a time. A second click while the host is coming back would
 * otherwise stop the new host and start it again, and the shell refuses two at
 * once anyway; joining the first is what the second click meant.
 */
async function switchHostArch(
  arch: 'intel' | 'native' | 'wine',
  capture = true,
): Promise<boolean> {
  if (hostSwitch) return hostSwitch;
  hostSwitch = restartHostArch(arch, capture).finally(() => {
    hostSwitch = null;
  });
  return hostSwitch;
}

/**
 * Choose the Linux Wine host for a song that names Windows VST2 plugins.
 * Returns true when the song must wait for a host switch (or for the hello
 * that will decide it), so the caller must not restore it on this host yet.
 */
function hostForSong(song: Song): boolean {
  if (!songUsesVst2(song)) {
    pendingVst2Switch = false;
    return false;
  }
  if (!appBridge()) return false;
  if (!nativeEngine.connected) {
    pendingVst2Switch = true;
    return true;
  }
  const platform = nativeEngine.hostPlatform;
  const backend = nativeEngine.hostBackend;
  if (platform === 'linux') {
    if (backend === 'wine') {
      pendingVst2Switch = false;
      return false;
    }
    if (backend === 'native') {
      if (hostSwitch) {
        // A switch is already running; check again when its host answers.
        pendingVst2Switch = true;
        return true;
      }
      pendingVst2Switch = false;
      void startWineSwitchForSong();
      return true;
    }
  }
  if (platform === 'macos' || platform === 'windows') {
    pendingVst2Switch = false;
    return false;
  }
  // Connected, but the hello that names the platform and backend has not
  // arrived yet; the connect/restart path checks again after the scan.
  pendingVst2Switch = true;
  return true;
}

/**
 * Ask the shell for the Wine host for the current song. The old host's patches
 * are not captured: the new song is already in state and the old patches belong
 * to the old song.
 */
async function startWineSwitchForSong(): Promise<void> {
  setStatus('Audio host restarting under Wine…');
  const ok = await switchHostArch('wine', false);
  if (!ok && nativeEngine.connected) {
    // The switch was refused before the host was replaced (for example Wine is
    // not installed). Put the whole song back on the host that is still
    // running without trying its VST2 plugins there, then leave the switch
    // error in the status line.
    nativeEngine.sendSongState(state.song);
    pushAllChains(true);
    await restorePlugins(state.song, true);
    if (hostSwitchError) setStatus(`The audio host was not switched: ${hostSwitchError}`);
  }
}

/**
 * Check the pending VST2 song request once the host hello and scan have named
 * the backend. Returns true when a Wine switch has started, so the caller must
 * not restore the song on the current host.
 */
function applyPendingHostForSong(): boolean {
  if (!pendingVst2Switch) return false;
  pendingVst2Switch = false;
  const song = state.song;
  if (!songUsesVst2(song)) return false;
  if (!appBridge()) return false;
  if (nativeEngine.hostPlatform !== 'linux') return false;
  if (nativeEngine.hostBackend === 'wine') return false;
  if (nativeEngine.hostBackend !== 'native') return false;
  if (hostSwitch) {
    pendingVst2Switch = true;
    return true;
  }
  void startWineSwitchForSong();
  return true;
}

/**
 * Ask for the Intel host for an editor this one cannot draw, and let the host
 * restart carry the retry: `onHostRestarted` opens the window once the session
 * is back on the new host. Rosetta being unavailable is not fatal — the
 * parameter sheet still works, which is what the fallback keeps.
 */
async function openEditorOnIntel(inst: number, fx: number | undefined, name: string): Promise<void> {
  intelRetry = { inst, fx, name };
  setStatus(`${name}: its editor needs an Intel host — restarting under Rosetta to open it…`);
  if (await switchHostArch('intel')) return;
  const why = hostSwitchError;
  intelRetry = null;
  await openPluginParams(inst, fx, why ?? undefined);
}

/** The last resort for a window the host cannot draw: the plugin's parameters. */
function openEditorFallback(inst: number, fx: number | undefined, name: string, err: string): void {
  if (/another process|Cocoa editor|no in-process/i.test(err)) {
    const why = appBridge()
      ? `${name}: ${err}`
      : `${name}: ${err} — open Daruma Tauri to use its Rosetta host`;
    setStatus(`${why} — showing its parameters instead`);
    void openPluginParams(inst, fx, why);
  } else {
    setStatus(`${name}: ${err}`);
  }
}

/** A hosted effect's own window, opened by the host on its instrument's plugin. */
async function openInsertEditor(index: number): Promise<void> {
  const chain = fxChain();
  await openInsertEditorSlot(insertSlotOf(chain, index), chain[index]?.pluginName || 'Plugin');
}

/**
 * One plugin's own window, for an instrument's plugin or a hosted insert. Both
 * come through here so the Intel decision and the fallback cannot drift apart.
 */
async function openEditorWindow(
  inst: number,
  fx: number | undefined,
  name: string,
  intelHost = false,
): Promise<void> {
  if (!nativeEngine.connected && !(await nativeEngine.connect())) {
    setStatus('Native host not reachable — start it with "bun run host"');
    return;
  }
  const intel =
    intelHost ||
    (nativeEngine.hostPlatform === 'macos' && nativeEngine.hostArch === 'x86_64');
  setStatus(
    intel
      ? `Opening ${name}… an Intel editor can take a while, and the plugin may open its own first-run window first`
      : `Opening ${name}…`,
  );
  // Right after a switch the hello has not landed yet, so the host's
  // architecture is unknown; either way this may be an Intel open.
  const wait = intel || nativeEngine.hostArch === null ? INTEL_EDITOR_WAIT_MS : undefined;
  const r = await nativeEngine.openEditor(inst, fx, wait);
  if (r.ok) {
    setStatus(r.w && r.h ? `${name} window open (${r.w}×${r.h})` : `${name} window open`);
    return;
  }
  const err = r.error ?? 'no window';
  // An Intel-only editor is not a dead end on a Mac with Rosetta: the host can
  // restart as an Intel process and draw the window in-process. Only a host
  // that has said it is native is switched — an answer before its hello must
  // not start a restart loop.
  if (
    r.intel &&
    nativeEngine.hostPlatform === 'macos' &&
    nativeEngine.hostArch === 'aarch64' &&
    appBridge()
  ) {
    await openEditorOnIntel(inst, fx, name);
    return;
  }
  openEditorFallback(inst, fx, name, err);
}

async function openInsertEditorSlot(slot: number, name: string, intelHost = false): Promise<void> {
  // The await can outlive a change of instrument; the window belongs to the
  // one the click was made on, not to whichever is showing when it answers.
  const inst = state.instrument;
  await openEditorWindow(inst, slot, name, intelHost);
}

async function openPluginEditor(inst: number, intelHost = false): Promise<void> {
  if (!state.assignments[inst]) {
    setStatus('This instrument runs the internal synth — load a plugin first');
    return;
  }
  await openEditorWindow(inst, undefined, pluginTitle(inst), intelHost);
}

/** The editor that asked for the Intel host: open it now the session is back. */
async function reopenAfterHostSwitch(retry: {
  inst: number;
  fx?: number;
  name: string;
}): Promise<void> {
  const inst = state.song.instruments[retry.inst];
  if (!inst) return;
  if (retry.fx === undefined) {
    if (!inst.plugin) return;
    await openPluginEditor(retry.inst, true);
    return;
  }
  // An insert editor belongs to the instrument on screen; the user may have
  // moved to another one, or removed the device, while the host restarted.
  if (state.instrument !== retry.inst) return;
  const device = chainOf(inst).filter((d) => d.kind === 'plugin')[retry.fx];
  if (!device) return;
  await openInsertEditorSlot(retry.fx, retry.name, true);
}

/* -------------------------------------------------------- plugin parameters */

/**
 * A plugin whose editor cannot be embedded still publishes its parameters, so
 * this sheet is what the app puts in the window's place: search, sliders, and
 * the value the plugin reports after each change. Values are the plugin's own
 * (it clamps and quantises), which is why a reply can move the thumb back.
 */
interface ParamSheetState {
  inst: number;
  /** The insert slot when the sheet is for a hosted effect, not an instrument. */
  fx?: number;
  name: string;
  params: PluginParam[];
}

let paramSheet: ParamSheetState | null = null;
/** The pending send per parameter id, so one gesture is one message. */
const paramTimers = new Map<number, number>();

function paramValueText(v: number, min: number, max: number, stepped = false): string {
  if (stepped) return v.toFixed(0);
  const span = Math.abs(max - min);
  if (span >= 100) return v.toFixed(0);
  if (span >= 10) return v.toFixed(2);
  if (span >= 1) return v.toFixed(3);
  return v.toFixed(4);
}

let paramRefreshTimer = 0;

/** Re-read the sheet after a deferred write. CLAP applies a parameter inside
 *  its next process block and may quantise it, so the queued reply is not the
 *  value the plugin holds. Only visible, untouched rows are updated. */
function refreshParamSheetValues(): void {
  const sheet = paramSheet;
  if (!sheet) return;
  void nativeEngine.pluginParams(sheet.inst, sheet.fx).then((res) => {
    if (!res.ok || paramSheet !== sheet) return;
    const fresh = new Map(res.params.map((p) => [p.id, p]));
    for (const p of sheet.params) {
      const got = fresh.get(p.id);
      if (got) p.value = got.value;
    }
    for (const row of document.querySelectorAll<HTMLElement>('#param-list .param-row')) {
      const id = Number(row.dataset.id);
      const got = fresh.get(id);
      const input = row.querySelector('input');
      const out = row.querySelector('output');
      if (!got || !input || !out) continue;
      if (document.activeElement === input || paramTimers.has(id)) continue;
      input.value = String(got.value);
      out.textContent = paramValueText(got.value, got.min, got.max, got.stepped);
    }
  });
}

function scheduleParamRefresh(): void {
  if (paramRefreshTimer) window.clearTimeout(paramRefreshTimer);
  paramRefreshTimer = window.setTimeout(() => {
    paramRefreshTimer = 0;
    refreshParamSheetValues();
  }, 400);
}

/** Draw the sheet: up to 300 rows, filtered by the search box. */
function renderParams(): void {
  const box = $('param-list');
  box.innerHTML = '';
  if (!paramSheet) return;
  const needle = ($input('param-search').value || '').trim().toLowerCase();
  const matches = needle
    ? paramSheet.params.filter((p) => p.name.toLowerCase().includes(needle))
    : paramSheet.params;
  const shown = matches.slice(0, 300);
  for (const p of shown) {
    const row = div('param-row');
    row.dataset.id = String(p.id);
    const label = document.createElement('label');
    label.dataset.noI18n = '';
    label.textContent = p.name;
    label.title = `${p.name} · parameter ${p.id}`;
    const input = document.createElement('input');
    input.type = 'range';
    const span = p.max - p.min;
    input.min = String(p.min);
    input.max = String(p.max);
    input.step = p.stepped ? '1' : String(span > 0 ? span / 1000 : 1);
    input.value = String(p.value);
    const out = document.createElement('output');
    out.textContent = paramValueText(p.value, p.min, p.max, p.stepped);
    input.oninput = () => {
      const v = Number(input.value);
      out.textContent = paramValueText(v, p.min, p.max, p.stepped);
      const pending = paramTimers.get(p.id);
      if (pending) window.clearTimeout(pending);
      paramTimers.set(
        p.id,
        window.setTimeout(() => {
          paramTimers.delete(p.id);
          void nativeEngine.setPluginParam(paramSheet!.inst, p.id, v, paramSheet!.fx).then((res) => {
            if (!res.ok) {
              setStatus(`Parameter ${p.name}: ${res.error ?? 'refused'}`);
              return;
            }
            if (typeof res.v === 'number' && Math.abs(res.v - v) > 1e-7) {
              input.value = String(res.v);
              out.textContent = paramValueText(res.v, p.min, p.max, p.stepped);
            }
            if (res.deferred) scheduleParamRefresh();
          });
        }, 70),
      );
    };
    row.append(label, input, out);
    box.appendChild(row);
  }
  $('param-note').textContent =
    matches.length > shown.length
      ? `showing ${shown.length} of ${matches.length} — narrow the search to reach the rest`
      : `${matches.length} parameter${matches.length === 1 ? '' : 's'}`;
}

async function openPluginParams(inst: number, fx?: number, note?: string): Promise<void> {
  if (!nativeEngine.connected && !(await nativeEngine.connect())) {
    setStatus(`Native host not reachable — start it with "bun run host"${note ? ` (${note})` : ''}`);
    return;
  }
  setStatus('Reading plugin parameters…');
  const r = await nativeEngine.pluginParams(inst, fx);
  if (!r.ok) {
    setStatus(
      `${note ? `${note} — ` : ''}No plugin parameters: ${r.error ?? 'the plugin listed none'}`,
    );
    return;
  }
  paramSheet = { inst, fx, name: r.name ?? '', params: r.params };
  $('param-title').textContent =
    `${r.name ?? ''} · instance ${String(inst).padStart(2, '0')} · ${r.params.length} parameters`;
  $input('param-search').value = '';
  renderParams();
  $('param-modal').classList.remove('hidden');
  setStatus(
    note
      ? `${note} — showing its parameters instead`
      : r.params.length
        ? `${r.name ?? 'Plugin'}: ${r.params.length} parameters`
        : `${r.name ?? 'Plugin'} publishes no host-side parameters`,
  );
}

function closeParams(): void {
  $('param-modal').classList.add('hidden');
  paramSheet = null;
}

/* ------------------------------------------------ plugin-parameter routes */

/** One parameter a matrix route can move. `fx` is the insert slot, or absent
 *  for the instrument's own plugin, so an effect's knobs are reachable from the
 *  same matrix as its sound source. */
interface ModParamChoice {
  fx?: number;
  pluginId?: string;
  /** The insert instance, absent for the instrument's own plugin. */
  uid?: string;
  param: PluginParam;
  label: string;
}

const modParamCache = new Map<number, ModParamChoice[]>();
const modParamLoads = new Map<number, Promise<ModParamChoice[]>>();
/** Bumped for every read, so a slower forced read cannot overwrite a newer
 *  result in the cache. */
const modParamGeneration = new Map<number, number>();
/** Bumped whenever a chain or song change makes a list of parameter choices
 *  stale. A load that started before the bump must not repopulate the cache. */
const modParamRevision = new Map<number, number>();

function invalidateModParams(inst?: number): void {
  if (inst === undefined) {
    for (let i = 0; i < state.song.instruments.length; i++) invalidateModParams(i);
    modParamCache.clear();
    modParamLoads.clear();
    return;
  }
  modParamRevision.set(inst, (modParamRevision.get(inst) ?? 0) + 1);
  modParamCache.delete(inst);
  modParamLoads.delete(inst);
}

/** The parameters of the instrument's plugin and every live plugin insert. */
function loadModParamChoices(inst: number, force = false): Promise<ModParamChoice[]> {
  if (!force) {
    const cached = modParamCache.get(inst);
    if (cached) return Promise.resolve(cached);
    const inFlight = modParamLoads.get(inst);
    if (inFlight) return inFlight;
  }
  const songInst = state.song.instruments[inst];
  if (!songInst || !nativeEngine.connected) return Promise.resolve([]);
  const revision = modParamRevision.get(inst) ?? 0;
  const generation = (modParamGeneration.get(inst) ?? 0) + 1;
  modParamGeneration.set(inst, generation);
  let job!: Promise<ModParamChoice[]>;
  job = (async (): Promise<ModParamChoice[]> => {
    const choices: ModParamChoice[] = [];
    const seen = new Set<string>();
    const add = (
      fx: number | undefined,
      pluginId: string | undefined,
      uid: string | undefined,
      params: PluginParam[],
      prefix: string,
    ): void => {
      for (const param of params) {
        if (!param.writable) continue;
        const key = `${uid ?? 'i'}:${param.id}`;
        if (seen.has(key)) continue;
        seen.add(key);
        choices.push({ fx, pluginId, uid, param, label: prefix ? `${prefix} · ${param.name}` : param.name });
      }
    };
    // Read the instrument and every insert together. A plugin that is slow to
    // publish its list must not make the next pedal wait behind it.
    const targets: { fx?: number; pluginId?: string; uid?: string; name: string; label?: string }[] = [];
    if (songInst.plugin) {
      targets.push({ pluginId: songInst.plugin, name: pluginTitle(inst) });
    }
    const chain = chainOf(songInst);
    // Two inserts of one plugin publish identical parameter names. Only a
    // duplicate needs its slot in the label, so a single insert keeps the name
    // it has always had.
    const copies = new Map<string, number>();
    for (const device of chain) {
      if (device.kind !== 'plugin' || device.active === false || !device.pluginId) continue;
      copies.set(device.pluginId, (copies.get(device.pluginId) ?? 0) + 1);
    }
    for (let index = 0; index < chain.length; index++) {
      const device = chain[index];
      if (device?.kind !== 'plugin' || device.active === false) continue;
      const slot = insertSlotOf(chain, index);
      const name = device.pluginName ?? 'Insert';
      targets.push({
        fx: slot,
        pluginId: device.pluginId,
        uid: device.uid,
        name,
        // The host's own name cannot tell two copies apart, so a duplicate
        // gets a label of our own; a single insert keeps the host's name.
        label:
          (copies.get(device.pluginId ?? '') ?? 0) > 1
            ? `${name} · insert ${slot + 1}`
            : undefined,
      });
    }
    const results = await Promise.all(
      targets.map(async (target) => ({
        target,
        got: await nativeEngine.pluginParams(inst, target.fx),
      })),
    );
    for (const { target, got } of results) {
      if (got.ok) {
        add(target.fx, target.pluginId, target.uid, got.params, target.label ?? got.name ?? target.name);
      }
    }
    choices.sort((a, b) => a.label.localeCompare(b.label));
    if ((modParamRevision.get(inst) ?? 0) !== revision) return [];
    if (modParamGeneration.get(inst) !== generation) return [];
    modParamCache.set(inst, choices);
    adoptModRouteUids(inst, choices);
    if (modParamLoads.get(inst) === job) modParamLoads.delete(inst);
    return choices;
  })().catch(() => {
    if (modParamLoads.get(inst) === job) modParamLoads.delete(inst);
    return [] as ModParamChoice[];
  });
  modParamLoads.set(inst, job);
  return job;
}

/** An older route knows its plugin and slot but not its instance. The first
 *  successful read is the moment to learn the owner's uid, so a duplicate can
 *  be reordered later without the route sliding to the other copy. */
function adoptModRouteUids(inst: number, choices: ModParamChoice[]): void {
  const routes = state.song.instruments[inst]?.mod?.routes ?? [];
  for (const route of routes) {
    if (route.dest !== MOD_PLUGIN_PARAM || route.param === undefined || route.fxUid) continue;
    if (!route.fxPlugin) continue;
    const choice =
      choices.find(
        (c) => c.uid && c.fx === route.fx && c.pluginId === route.fxPlugin && c.param.id === route.param,
      ) ?? choices.find((c) => c.uid && c.pluginId === route.fxPlugin && c.param.id === route.param);
    if (!choice?.uid) continue;
    route.fxUid = choice.uid;
    route.fx = choice.fx;
  }
}

function modParamChoiceKey(choice: ModParamChoice): string {
  return `${choice.uid ?? (choice.fx ?? 'i')}:${choice.param.id}`;
}

function applyModParamChoice(route: ModRoute, choice: ModParamChoice): void {
  route.fx = choice.fx;
  route.fxPlugin = choice.pluginId;
  route.fxUid = choice.uid;
  route.param = choice.param.id;
  route.paramName = choice.label;
  route.paramMin = choice.param.min;
  route.paramMax = choice.param.max;
  route.paramBase = choice.param.value;
}

/** A route's stored target is still in the live parameter list, if the plugin
 *  is loaded. A project can name a parameter while the plugin is absent. */
function findModParamChoice(
  choices: ModParamChoice[],
  route: ModRoute,
): ModParamChoice | undefined {
  if (route.param === undefined) return undefined;
  // An instance id is exact, including when two slots hold the same plugin.
  // A route saved before ids existed falls back to its plugin type, and before
  // that to the slot.
  if (route.fxUid) {
    return choices.find((c) => c.uid === route.fxUid && c.param.id === route.param);
  }
  if (route.fxPlugin) {
    // An older route has no instance id. Its saved slot is the only thing that
    // can tell two copies of the same plugin apart, so try that first.
    const atSlot = choices.find(
      (c) => c.fx === route.fx && c.pluginId === route.fxPlugin && c.param.id === route.param,
    );
    if (atSlot) return atSlot;
    return choices.find((c) => c.pluginId === route.fxPlugin && c.param.id === route.param);
  }
  return choices.find((c) => c.fx === route.fx && c.param.id === route.param);
}

function sameModParamTarget(a: ModRoute, b: ModRoute): boolean {
  if (a.dest !== MOD_PLUGIN_PARAM || b.dest !== MOD_PLUGIN_PARAM) return false;
  if (a.param === undefined || b.param === undefined || a.param !== b.param) return false;
  if (a.fxUid || b.fxUid) return a.fxUid === b.fxUid;
  if (a.fxPlugin || b.fxPlugin) return a.fxPlugin === b.fxPlugin;
  return a.fx === b.fx;
}

/** Put a parameter back when the thing that was moving it goes away. This is
 *  deliberately scoped to the route being removed or retargeted: if another
 *  route still drives the same knob, it keeps the value it just wrote. */
function restorePluginModRoute(inst: number, route: ModRoute): void {
  if (!nativeEngine.connected || route.dest !== MOD_PLUGIN_PARAM || route.param === undefined) {
    return;
  }
  const apply = (choices: ModParamChoice[]): void => {
    const stillRouted = (state.song.instruments[inst]?.mod?.routes ?? []).some((other) =>
      other !== route && sameModParamTarget(other, route),
    );
    if (stillRouted) return;
    const choice = findModParamChoice(choices, route);
    if (!choice) return;
    void nativeEngine.setPluginParam(
      inst,
      choice.param.id,
      route.paramBase ?? choice.param.value,
      choice.fx,
    );
  };
  const choices = modParamCache.get(inst);
  if (choices) {
    apply(choices);
    return;
  }
  void loadModParamChoices(inst).then(apply);
}

function currentModParam(inst: number, route: ModRoute): ModParamChoice | undefined {
  const choices = modParamCache.get(inst) ?? [];
  return findModParamChoice(choices, route);
}

/* --------------------------------------------------- plugin-param movement */

/**
 * The matrix's plugin-parameter routes cannot ride the voice renderer: a hosted
 * plugin owns its own parameters and is driven on the host's main thread. They
 * run here at about 30 Hz while the transport is moving, from the same sources
 * and depths as the voice routes. The per-voice paths stay with the synth; this
 * is the host-side half of the same matrix.
 */
let pluginModRaf = 0;
/** The transport origin for the host-side sources. Before the first row
 *  callback, this is the moment playback was requested, not the epoch. */
let pluginModStart = 0;
let pluginModVelocity = 0.8;
const pluginModLastSent = new Map<string, number>();
/** One outstanding parameter write per plugin/parameter pair. The host answers
 *  a set with the value it accepted, so sending another before that answer
 *  would overwrite the pending promise in NativeEngine. */
const pluginModPending = new Set<string>();

function hasPluginModRoutes(): boolean {
  return state.song.instruments.some((inst) =>
    (inst.mod?.routes ?? []).some((r) => r.dest === MOD_PLUGIN_PARAM && r.param !== undefined),
  );
}

function startPluginMod(): void {
  if (pluginModRaf !== 0 || !engine.playing || !nativeEngine.connected || !hasPluginModRoutes()) return;
  pluginModStart = performance.now();
  const tick = (): void => {
    pluginModRaf = 0;
    if (!engine.playing || !nativeEngine.connected || !hasPluginModRoutes()) return;
    pluginModTick(performance.now());
    pluginModRaf = requestAnimationFrame(tick);
  };
  pluginModRaf = requestAnimationFrame(tick);
}

function stopPluginMod(): void {
  if (pluginModRaf !== 0) cancelAnimationFrame(pluginModRaf);
  pluginModRaf = 0;
  pluginModLastSent.clear();
  pluginModPending.clear();
}

/** A stopped host modulation returns its knobs to the values the routes were
 *  built from. A parameter is a persistent control, unlike a voice's LFO phase:
 *  leaving it at whatever value the last frame happened to produce would make
 *  stopping the transport change the patch. */
function restorePluginModParams(): void {
  if (!nativeEngine.connected) return;
  for (let inst = 0; inst < state.song.instruments.length; inst++) {
    const routes = state.song.instruments[inst]?.mod?.routes ?? [];
    if (!routes.some((r) => r.dest === MOD_PLUGIN_PARAM && r.param !== undefined)) continue;
    const apply = (choices: ModParamChoice[]): void => {
      const done = new Set<string>();
      for (const route of routes) {
        if (route.dest !== MOD_PLUGIN_PARAM || route.param === undefined) continue;
        const choice = findModParamChoice(choices, route);
        if (!choice) continue;
        const key = `${choice.uid ?? (choice.fx ?? 'i')}:${choice.param.id}`;
        if (done.has(key)) continue;
        done.add(key);
        void nativeEngine.setPluginParam(
          inst,
          choice.param.id,
          route.paramBase ?? choice.param.value,
          choice.fx,
        );
      }
    };
    const cached = modParamCache.get(inst);
    if (cached) {
      apply(cached);
      continue;
    }
    // A plugin change can invalidate the cache while a route is still armed.
    // Re-read it, but only put the knob back if the transport is still stopped
    // when the list arrives; otherwise this would fight a new performance.
    void loadModParamChoices(inst).then((choices) => {
      if (!engine.playing) apply(choices);
    });
  }
}

function pluginRandom(seed: number, step: number): number {
  const x = Math.sin((step + 1) * 127.1 + seed * 311.7) * 43758.5453;
  return x - Math.floor(x);
}

function pluginSourceValue(src: ModSource, at: number, seed: number): number {
  if (src.kind === 0 || src.kind === 1) {
    const wave = waveAt(src.wave, at * src.rate);
    return src.bipolar ? wave : (wave + 1) / 2;
  }
  if (src.kind === 2) {
    // A host parameter has no per-note envelope, so this is the matrix
    // envelope read as a transport-locked cycle. It repeats, which makes it a
    // usable motion source instead of a one-shot that dies after the first bar.
    const total = Math.max(0.02, src.a + src.d + 0.22 + src.r);
    const t = at % total;
    let value: number;
    if (t < src.a) value = t / Math.max(0.0001, src.a);
    else if (t < src.a + src.d) {
      value = 1 - (1 - src.s) * ((t - src.a) / Math.max(0.0001, src.d));
    } else if (t < src.a + src.d + 0.22) value = src.s;
    else value = src.s * (1 - (t - src.a - src.d - 0.22) / Math.max(0.0001, src.r));
    return src.bipolar ? value * 2 - 1 : Math.max(0, Math.min(1, value));
  }
  if (src.kind === 3) {
    const step = Math.floor(at * src.rate);
    const frac = at * src.rate - step;
    const smooth = src.smooth * (frac * frac * (3 - 2 * frac));
    const value = pluginRandom(seed, step) * (1 - smooth) + pluginRandom(seed, step + 1) * smooth;
    return src.bipolar ? value * 2 - 1 : value;
  }
  // Velocity is the last note the page heard. The sequencer does not report
  // every note's velocity back over the socket, so a song's velocities cannot
  // drive a plugin parameter per voice; the route still follows live input.
  return src.bipolar ? pluginModVelocity * 2 - 1 : pluginModVelocity;
}

function pluginModTick(now: number): void {
  const origin = playClockAt || pluginModStart || now;
  const elapsed = Math.max(0, (now - origin) / 1000);
  for (let inst = 0; inst < state.song.instruments.length; inst++) {
    const matrix = state.song.instruments[inst]?.mod;
    const routes = matrix?.routes ?? [];
    if (!routes.some((r) => r.dest === MOD_PLUGIN_PARAM && r.param !== undefined)) continue;
    const choices = modParamCache.get(inst);
    if (!choices) {
      void loadModParamChoices(inst);
      continue;
    }
    const targets = new Map<string, {
      choice: ModParamChoice;
      base: number;
      delta: number;
    }>();
    for (let ri = 0; ri < routes.length; ri++) {
      const route = routes[ri]!;
      if (route.dest !== MOD_PLUGIN_PARAM || route.param === undefined) continue;
      const choice = findModParamChoice(choices, route);
      if (!choice) continue;
      const src = route.src >= 0 ? matrix?.sources[route.src] : undefined;
      if (!src) continue;
      let depth = route.amount;
      if (route.by >= 0) {
        const by = matrix?.sources[route.by];
        if (by) depth *= pluginSourceValue(by, elapsed, inst * 31 + route.by);
      }
      const span = Math.abs((route.paramMax ?? choice.param.max) - (route.paramMin ?? choice.param.min));
      const key = `${choice.uid ?? (choice.fx ?? 'i')}:${choice.param.id}`;
      const target = targets.get(key) ?? {
        choice,
        base: route.paramBase ?? choice.param.value,
        delta: 0,
      };
      target.delta += pluginSourceValue(src, elapsed, inst * 31 + route.src) * depth * span;
      targets.set(key, target);
    }
    for (const [key, target] of targets) {
      const last = pluginModLastSent.get(`${inst}:${key}`) ?? 0;
      if (now - last < 32) continue;
      const pendingKey = `${inst}:${key}`;
      if (pluginModPending.has(pendingKey)) continue;
      pluginModLastSent.set(`${inst}:${key}`, now);
      const min = target.choice.param.min;
      const max = target.choice.param.max;
      const value = Math.max(min, Math.min(max, target.base + target.delta));
      pluginModPending.add(pendingKey);
      void nativeEngine
        .setPluginParam(inst, target.choice.param.id, value, target.choice.fx)
        .finally(() => pluginModPending.delete(pendingKey));
    }
  }
}

/* ------------------------------------------------------- euclidean generator */

const euclidLines: EuclidUILine[] = [];
/** The preview element of each line, so typing updates the figure in place. */
let euclidPreviews: HTMLElement[] = [];

/**
 * Remember the lines, the way the note columns are remembered: a shape built in
 * the panel should still be there next launch, not back to the seeded pair.
 */
function saveEuclid(): void {
  try {
    localStorage.setItem('edo.euclid', serializeEuclidLines(euclidLines));
  } catch {
    // Storage may be unavailable; the lines still work for this session.
  }
}

/** A first run (nothing stored) seeds a polyrhythm to start from. */
function euclidSeedLines(): EuclidUILine[] {
  const t = state.song.tuning;
  const root = state.octave * t.divisions;
  const fifth = Math.round((t.divisions * 7) / 12);
  return [
    { track: 0, pulses: 3, steps: 16, rotate: 0, note: noteName(t, root), vol: EUCLID_DEFAULT_VOL },
    { track: 1, pulses: 5, steps: 16, rotate: 0, note: noteName(t, root + fifth), vol: EUCLID_DEFAULT_VOL },
  ];
}

type RhythmTab = 'euclid' | 'gen';
let rhythmTab: RhythmTab = 'gen';

/**
 * Show one section of the shared rhythm window. The window is PolyMetatron's:
 * Euclid lives in the first tab, and both entry points select their own tab.
 */
function selectRhythmTab(tab: RhythmTab): void {
  rhythmTab = tab;
  const euclid = tab === 'euclid';
  $('euclid-panel').classList.toggle('hidden', !euclid);
  $('gen-panel').classList.toggle('hidden', euclid);
  for (const [id, active] of [
    ['tab-euclid', euclid],
    ['tab-gen', !euclid],
  ] as const) {
    const button = $(id);
    button.classList.toggle('on', active);
    button.setAttribute('aria-selected', String(active));
    button.tabIndex = active ? 0 : -1;
  }
  $('rhythm-name').textContent = euclid ? 'Euclidean Generator' : 'PolyMetatron';
  $('rhythm-sub').textContent = euclid ? 'part of PolyMetatron' : 'seeded minimal techno, six voices';
  if (euclid) renderEuclid();
  else {
    seedGenerativeControls();
    refreshGenerative();
  }
}

let rhythmReturnFocus: HTMLElement | null = null;
/// Set once the piano window exists; other pickers and modals close it so
/// only one picker owns the shared audition voices at a time.
let shutPianoKeysHook: () => void = () => {};

function openRhythm(tab: RhythmTab): void {
  shutPianoKeysHook();
  if ($('gen-modal').classList.contains('hidden')) {
    const active = document.activeElement;
    rhythmReturnFocus = active instanceof HTMLElement && active !== document.body ? active : null;
  }
  $('gen-modal').classList.remove('hidden');
  selectRhythmTab(tab);
  $(tab === 'euclid' ? 'tab-euclid' : 'tab-gen').focus();
}

function openEuclid(): void {
  openRhythm('euclid');
}

function closeRhythm(): void {
  if ($('gen-modal').classList.contains('hidden')) return;
  $('gen-modal').classList.add('hidden');
  const back = rhythmReturnFocus;
  rhythmReturnFocus = null;
  const target =
    back && back.isConnected && back.getClientRects().length > 0 && !back.closest('#gen-modal')
      ? back
      : $(rhythmTab === 'euclid' ? 'btn-euclid' : 'btn-generate');
  target.focus();
}

/** The shortcut toggles its own tab: open, switch, or close. */
function toggleRhythmTab(tab: RhythmTab): void {
  if (!$('gen-modal').classList.contains('hidden') && rhythmTab === tab) closeRhythm();
  else openRhythm(tab);
}

function euclidField(
  parent: HTMLElement,
  value: number,
  min: number,
  max: number,
  title: string,
  onChange: (v: number) => void,
): void {
  const input = document.createElement('input');
  input.type = 'number';
  input.min = String(min);
  input.max = String(max);
  input.step = '1';
  input.value = String(value);
  input.title = title;
  input.oninput = () => {
    const v = Number.parseInt(input.value, 10);
    if (Number.isNaN(v)) return;
    onChange(v);
    saveEuclid();
    updateEuclidPreview();
  };
  parent.appendChild(input);
}

function renderEuclid(): void {
  const box = $('euclid-rows');
  box.innerHTML = '';
  euclidPreviews = [];

  const head = div('euclid-head');
  for (const label of ['Track', 'Pulses', 'Steps', 'Rotate', 'Note', 'Vol', '']) {
    const cell = document.createElement('span');
    cell.textContent = label;
    head.appendChild(cell);
  }
  box.appendChild(head);

  euclidLines.forEach((line, i) => {
    const row = div('euclid-line');
    const sel = document.createElement('select');
    state.song.tracks.forEach((tr, ti) => {
      const o = document.createElement('option');
      o.value = String(ti);
      o.textContent = `${trackNum(ti)} ${tr.name}`;
      sel.appendChild(o);
    });
    sel.value = String(Math.max(0, Math.min(state.song.tracks.length - 1, line.track)));
    sel.title = 'The track this line writes into';
    sel.onchange = () => {
      line.track = Number.parseInt(sel.value, 10);
      saveEuclid();
      updateEuclidPreview();
    };
    row.appendChild(sel);

    euclidField(row, line.pulses, 0, 256, 'Onsets in the figure', (v) => (line.pulses = v));
    euclidField(row, line.steps, 1, 256, 'Length of the figure in rows', (v) => (line.steps = v));
    euclidField(row, line.rotate, -256, 256, 'Shift the figure by this many steps', (v) => (line.rotate = v));

    const note = document.createElement('input');
    note.type = 'text';
    note.value = line.note;
    note.title = 'A degree, or a note name in this tuning (C-4, 07.2) — typed into every onset';
    note.oninput = () => {
      line.note = note.value;
      saveEuclid();
      updateEuclidPreview();
    };
    row.appendChild(note);

    // Velocity of every onset this line writes, so a line can sit back in the mix
    // instead of taking the track's current level.
    euclidField(row, line.vol, 1, 64, 'Velocity written into every onset, 1–64 (the pattern shows it in hex)', (v) => {
      line.vol = Math.max(1, Math.min(64, v));
    });

    const remove = document.createElement('button');
    remove.className = 'preset';
    remove.textContent = '×';
    remove.title = 'Remove this line';
    remove.onclick = () => {
      euclidLines.splice(i, 1);
      saveEuclid();
      renderEuclid();
    };
    row.appendChild(remove);

    const preview = div('euclid-preview');
    row.appendChild(preview);
    euclidPreviews.push(preview);
    box.appendChild(row);
  });

  updateEuclidPreview();
}

function updateEuclidPreview(): void {
  const t = state.song.tuning;
  const pat = state.song.patterns[state.patternIndex];
  const rows = pat?.rows.length ?? 64;
  const shown = Math.min(rows, 64);
  euclidLines.forEach((line, i) => {
    const target = euclidPreviews[i];
    if (!target) return;
    const degree = parseDegree(t, line.note);
    const mask = polyrhythmMasks([{ pulses: line.pulses, steps: line.steps, rotation: line.rotate }], shown)[0] ?? [];
    const hits = euclidRows(line.pulses, line.steps, line.rotate, rows).length;
    const shared = euclidLines.filter((l) => l.track === line.track).length > 1;
    const track = `trk ${trackNum(line.track)}`;
    const figure = `${rhythmText(mask)}${rows > shown ? '…' : ''}`;
    if (degree === null) {
      target.classList.add('bad');
      target.textContent = `${track} · "${line.note}" is not a note in this tuning`;
      return;
    }
    target.classList.remove('bad');
    const vol = line.vol.toString(16).toUpperCase().padStart(2, '0');
    target.textContent = `${track}${shared ? ' (shared!)' : ''} · ${noteLabel(t, degree, state.notation)} · v${vol}${rows > shown ? ` · ${hits} notes` : ''} · ${figure}`;
  });
  const count = $('euclid-count');
  if (count) {
    count.textContent = `${euclidLines.length} line${euclidLines.length === 1 ? '' : 's'} · pattern ${pat?.name ?? '—'} · ${rows} rows`;
  }
}

/** Write every line into the current pattern, replacing the notes on its track. */
function fillEuclid(): void {
  const pat = state.song.patterns[state.patternIndex];
  if (!pat) return;
  const t = state.song.tuning;
  const fills: EuclidFill[] = [];
  const summary: string[] = [];

  for (const line of euclidLines) {
    const track = Math.max(0, Math.min(state.song.tracks.length - 1, line.track));
    const degree = parseDegree(t, line.note);
    if (degree === null) continue;
    fills.push({
      track,
      pulses: line.pulses,
      steps: line.steps,
      rotation: line.rotate,
      note: degree,
      inst: state.instrument,
      vol: line.vol,
    });
    summary.push(`${trackNum(track)}:${noteName(t, degree)}@${line.vol.toString(16).toUpperCase().padStart(2, '0')}`);
  }

  if (fills.length === 0) {
    setStatus('Euclid: no line has a note this tuning can play');
    return;
  }
  const placed = fillEuclidRows(pat.rows, fills);
  const tracks = new Set(fills.map((f) => f.track));
  summary.push(`${tracks.size} track${tracks.size === 1 ? '' : 's'}`);
  view.draw();
  engine.sendSongState(state.song);
  updateStatusLine();
  renderSongInfo();
  commit('euclidean fill');
  closeRhythm();
  setStatus(`Euclid → ${pat.name}: ${placed} notes · ${summary.join(' · ')}`);
}

/* ------------------------------------------------------ generative sequencer */

const GENERATIVE_KEY = 'edo.generative';
let generativeResult: GenerativeResult | null = null;
let generativeStarted = false;

/** Control values as the generator reads them; normalization is in the module. */
function generativeOptions(): GenerativeOptions {
  return normalizeGenerativeOptions({
    seed: Number.parseInt($input('gen-seed').value, 10),
    bars: Number.parseInt($input('gen-bars').value, 10),
    density: Number.parseInt($input('gen-density').value, 10) / 100,
    evolution: Number.parseInt($input('gen-evolution').value, 10) / 100,
    intro: $input('gen-intro').checked,
    breakbeats: $input('gen-break').checked,
  });
}

function saveGenerative(options: GenerativeOptions): void {
  try {
    localStorage.setItem(GENERATIVE_KEY, JSON.stringify(options));
  } catch {
    // The panel still works for this session if storage is unavailable.
  }
}

function loadGenerative(): Partial<GenerativeOptions> | null {
  try {
    const raw = localStorage.getItem(GENERATIVE_KEY);
    if (!raw) return null;
    const parsed: unknown = JSON.parse(raw);
    return parsed && typeof parsed === 'object' ? (parsed as Partial<GenerativeOptions>) : null;
  } catch {
    return null;
  }
}

/** The first open seeds the controls; later opens keep what the user chose. */
function seedGenerativeControls(): void {
  if (generativeStarted) return;
  generativeStarted = true;
  const stored = loadGenerative();
  const options = normalizeGenerativeOptions(
    stored ?? {
      seed: Math.floor(Math.random() * 2147483645) + 1,
      bars: 4,
      density: 0.54,
      evolution: 0.65,
    },
  );
  setSeedValue(options.seed);
  $input('gen-bars').value = String(options.bars);
  $input('gen-density').value = String(Math.round(options.density * 100));
  $input('gen-evolution').value = String(Math.round(options.evolution * 100));
  $input('gen-intro').checked = options.intro;
  $input('gen-break').checked = options.breakbeats;
}

function openGenerative(): void {
  openRhythm('gen');
}

/** Keep the exact seed field and the seed scrollbar on the same value. */
function setSeedValue(seed: number): void {
  const text = String(seed);
  $input('gen-seed').value = text;
  $input('gen-seed-scroll').value = text;
}

/** Regenerate the preview from the controls; no song data is touched here. */
function refreshGenerative(): void {
  const options = generativeOptions();
  // A typed seed is clamped here, so the scrollbar follows the same value.
  $input('gen-seed-scroll').value = String(options.seed);
  generativeResult = generatePattern(options);
  $('gen-density-out').textContent = `${Math.round(options.density * 100)}%`;
  $('gen-evolution-out').textContent = `${Math.round(options.evolution * 100)}%`;
  renderGenerativePreview(generativeResult);
  saveGenerative(options);
}

function renderGenerativePreview(result: GenerativeResult): void {
  const box = $('gen-preview');
  box.innerHTML = '';
  const shown = Math.min(result.rows, 96);
  const masks = generativeMasks(result, shown);
  const barText = (mask: boolean[]): string => {
    const bars: string[] = [];
    for (let row = 0; row < mask.length; row += 16) bars.push(rhythmText(mask.slice(row, row + 16)));
    return `${bars.join('│')}${result.rows > shown ? '…' : ''}`;
  };
  result.voices.forEach((voice, i) => {
    const row = div(`gen-voice${voice.active ? '' : ' off'}`);
    const name = document.createElement('span');
    name.className = 'gen-voice-name';
    name.dataset.noI18n = '';
    name.textContent = voice.name;
    const meta = document.createElement('span');
    meta.className = 'gen-voice-meta';
    meta.textContent = voice.active
      ? `${trackNum(voice.track)} · E${voice.pulses}/${voice.length} ÷${voice.division}`
      : `${trackNum(voice.track)} · off`;
    meta.title = `${voice.length}-step cycle, ${voice.pulses} Euclidean pulses, clock division ${voice.division}`;
    const rhythm = document.createElement('span');
    rhythm.className = 'gen-voice-rhythm';
    rhythm.textContent = barText(masks[i] ?? []);
    row.append(name, meta, rhythm);
    box.appendChild(row);
  });

  const s = result.summary;
  const intro = s.introLead ? `intro ${s.introLead} · kick +${s.kickEntryDelay}` : 'straight start';
  const breaks = s.breakBars.length
    ? `breaks at ${s.breakBars.map((bar) => bar + 1).join(', ')}`
    : 'no break bars';
  $('gen-count').textContent =
    `seed ${result.options.seed} · ${result.options.bars} bar${result.options.bars === 1 ? '' : 's'} · ${intro} · ${breaks} · ` +
    `${s.evolutions} evolution${s.evolutions === 1 ? '' : 's'} / ${s.mutations} mutation${s.mutations === 1 ? '' : 's'}`;
}

/** Pick a matched drum for the role, or the instrument under the cursor. */
function generativeInstrument(voice: { name: string }): number {
  const wanted: Record<string, string[]> = {
    Kick: ['kick'],
    'Perc 1': ['pluck', 'perc'],
    Clap: ['snare', 'clap'],
    'Perc 2': ['bell', 'perc'],
    'Hi-hat': ['hat'],
    Texture: ['pad', 'texture'],
  };
  const names = wanted[voice.name] ?? [];
  const exact = state.song.instruments.findIndex((inst) =>
    names.includes(inst.name.toLowerCase()),
  );
  if (exact >= 0) return exact;
  const loose = state.song.instruments.findIndex((inst) =>
    names.some((name) => inst.name.toLowerCase().includes(name)),
  );
  return loose >= 0 ? loose : state.instrument;
}

/** Write the preview as a new pattern, optionally appending it to the order. */
function writeGenerative(): void {
  // The preview is the thing being written; regenerating here could drift if a
  // control event were missed.
  const result = generativeResult ?? generatePattern(generativeOptions());
  const pattern = makePattern(
    state.song.tracks.length,
    result.rows,
    `Poly ${String(result.options.seed).slice(-4)}`,
  );
  const written = writeGenerativeRows(pattern.rows, result, (voice) => generativeInstrument(voice));
  if (written === 0) {
    setStatus('PolyMetatron: no track could take the generated voices');
    return;
  }
  state.song.patterns.push(pattern);
  state.patternIndex = state.song.patterns.length - 1;
  view.setPattern(state.patternIndex);
  syncPatternSelect();
  if ($input('gen-order').checked) {
    state.song.order.push(state.patternIndex);
    state.orderIndex = state.song.order.length - 1;
  }
  renderOrder();
  renderSongInfo();
  updateStatusLine();
  engine.sendSongState(state.song);
  commit('PolyMetatron pattern');
  cpuPanel?.render();
  closeRhythm();
  setStatus(
    `PolyMetatron wrote ${pattern.name}: ${written} notes · ${result.options.bars} bar${result.options.bars === 1 ? '' : 's'}` +
      `${$input('gen-order').checked ? ' · added to order' : ' · use + in Order to play it'}`,
  );
}

function setStatus(msg: string): void {
  $('status-msg').textContent = msg;
  // Long ones (a saved path, a bounce size) are cut by the footer's width.
  $('status-msg').title = msg;
  // The footer's dot follows Daruma Rusty: accent on a problem, green while
  // playing or connected, quiet otherwise.
  const dot = document.getElementById('status-dot');
  if (dot) {
    const bad = /not reachable|failed|Could not|crashed|disconnected/i.test(msg);
    const active = engine.playing || nativeEngine.connected || Boolean(document.getElementById('btn-play')?.classList.contains('on'));
    dot.classList.toggle('bad', bad);
    dot.classList.toggle('ok', !bad && active);
  }
}

/** Master fader readout in dB, as Daruma Rusty prints it. */
function syncMasterDb(): void {
  const el = document.getElementById('master-db');
  if (!el) return;
  const g = state.song.masterGain;
  el.textContent = g <= 0.0001 ? '-∞ dB' : `${(20 * Math.log10(g)).toFixed(1)} dB`;
}

/** m:ss.t clock for the transport's elapsed / total readout. */
function fmtClockTime(seconds: number): string {
  const s = Math.max(0, seconds);
  const m = Math.floor(s / 60);
  return `${m}:${(s - m * 60).toFixed(1).padStart(4, '0')}`;
}

function updateClockTime(): void {
  const elapsed = document.getElementById('clk-elapsed');
  if (elapsed) {
    const running = engine.playing && playClockAt > 0;
    elapsed.textContent = fmtClockTime(running ? (performance.now() - playClockAt) / 1000 : 0);
  }
  const total = document.getElementById('clk-total');
  if (total) total.textContent = fmtClockTime(songDurationSeconds(state.song));
}

/** Footer file name and host state, matching Daruma Rusty's status bar. */
function updateHostBadge(): void {
  const host = document.getElementById('host-status');
  if (host) {
    const online = nativeEngine.connected;
    host.textContent = online ? 'edo-host · online' : 'edo-host · offline';
    host.classList.toggle('online', online);
  }
  const file = document.getElementById('status-file');
  const sep = document.getElementById('status-sep');
  if (file) {
    const name = sessionPath ? baseName(sessionPath) : '';
    file.textContent = name;
    file.hidden = !name;
  }
  if (sep) sep.hidden = !sessionPath;
}

/**
 * The start-up health check: host, audio device, and what it is holding. The
 * plugin count rides on the next audio block, so it is read a beat after the
 * session has landed rather than at the moment the socket opened.
 */
function reportHealth(delay = 120): void {
  window.setTimeout(() => setStatus(nativeEngine.health()), delay);
}

function updateStatusLine(): void {
  const el = $('status-line');
  const t = state.song.tuning;
  const pat = state.song.patterns[state.patternIndex];
  const cell = pat?.rows[view.cursor.row]?.[view.cursor.track];
  const parts: string[] = [];
  parts.push(translate(`row ${view.cursor.row}`));
  parts.push(translate(`trk ${trackNum(view.cursor.track)}`));
  if (cell && cell.note !== null && cell.note >= 0) {
    const hz = hzOf(t, cell.note);
    parts.push(noteName(t, cell.note), `${hz.toFixed(2)} Hz`, `+${centsOf(t, cell.note).toFixed(1)}¢`);
    if (state.chord) {
      // The voices as the writer would lay them down, inversion and spread and
      // all, so the readout matches the chord written under this note.
      const degrees = voiceDegrees(t, cell.note, voicedCents(t, cell.note, state.chord, state.chordWrite));
      parts.push(`${state.chord.name}: ${degrees.map((d) => noteLabel(t, d, state.notation)).join(' ')}`);
    }
  } else if (state.chord) {
    parts.push(translate(`chord ${state.chord.name}`));
  }
  parts.push(tuningSummary(t));
  const line = parts.join('   ·   ');
  el.textContent = line;
  // The readout is long by nature; the tooltip keeps all of it reachable when
  // the toolbar runs out of room and the text is ellipsised.
  el.title = line;
}

function applyTuning(t: Tuning): void {
  const before = state.song.tuning;
  state.song.tuning = t;
  // The in-scale chord belongs to the scale it was built from; the panel keeps
  // it honest once the new tuning is in (assigned during setup).
  refreshInScaleChord?.();
  renderLegend();
  view.resize();
  view.draw();
  refreshSpiral?.();
  renderTuningPanel();
  updateStatusLine();
  renderSongInfo();
  // The host re-pitches notes already in its lookahead queue for the new tuning.
  engine.sendSongState(state.song);
  commit('tuning');
  // A written chord is degrees, not intervals: the new tuning re-pitches it
  // without touching a cell. Say which rows moved, and offer to put them back.
  showTuningDrift(before, t);
}

/* --------------------------------------------------------- drift on a tuning */

/** Rows the current tuning change un-spelled, until the dialog is answered. */
let driftRows: Array<{ pattern: number; drift: RowDrift }> = [];

function ordinal(n: number): string {
  return ['1st', '2nd', '3rd'][n - 1] ?? `${n}th`;
}

/** `1st inversion · open · 4 rows length`, for the status line after a write. */
function writeSummary(w: ChordWrite): string {
  const inv = w.inversion === 0 ? 'root position' : `${ordinal(w.inversion)} inversion`;
  return `${inv} · ${w.spread} · length ${chordLengthLabel(w.length)}`;
}

/**
 * Fill and open the drift sheet: every row whose chord sits at a different
 * interval than it did in `before`, with the offer to re-voice them in `after`.
 * Nothing is written here — the tuning change is already undoed as one step.
 */
function showTuningDrift(before: Tuning, after: Tuning): void {
  const modal = document.getElementById('drift-modal');
  if (!modal) return;
  driftRows = [];
  if (before !== after) {
    state.song.patterns.forEach((pat, i) => {
      for (const drift of rowDrifts(pat.rows, before, after)) driftRows.push({ pattern: i, drift });
    });
  }
  if (driftRows.length === 0) {
    modal.classList.add('hidden');
    return;
  }
  const lead = document.getElementById('drift-lead');
  const list = document.getElementById('drift-list');
  const action = document.getElementById('btn-drift-revoice');
  if (lead) {
    lead.textContent = `${driftRows.length} row${driftRows.length === 1 ? '' : 's'} spelled a chord in ${before.name} that ${after.name} plays at different intervals — the cells hold degrees, and the scale underneath them moved.`;
  }
  if (list) {
    list.innerHTML = '';
    const shown = driftRows.slice(0, 40);
    for (const { pattern, drift } of shown) {
      const li = document.createElement('li');
      const name = state.song.patterns[pattern]?.name ?? `Pattern ${pattern}`;
      const notes = drift.intervals.length;
      li.textContent = `${name} · row ${String(drift.row).padStart(2, '0')} · track ${drift.from + 1} · ${notes} notes · up to ${Math.round(drift.worst)}\u00a2 off`;
      list.appendChild(li);
    }
    if (driftRows.length > shown.length) {
      const li = document.createElement('li');
      li.textContent = `… and ${driftRows.length - shown.length} more`;
      list.appendChild(li);
    }
  }
  if (action) action.textContent = `Re-voice ${driftRows.length} row${driftRows.length === 1 ? '' : 's'}`;
  modal.classList.remove('hidden');
}

function closeDrift(): void {
  driftRows = [];
  document.getElementById('drift-modal')?.classList.add('hidden');
}

/**
 * Put every row in the sheet back on the intervals it had: the root stays where
 * it is in the pattern, and each voice goes to the degree nearest the pitch it
 * used to play. One undo step for the whole sheet.
 */
function revoiceDrifts(): void {
  const pending = driftRows;
  if (pending.length === 0) return;
  closeDrift();
  const t = state.song.tuning;
  let moved = 0;
  let residual = 0;
  for (const { pattern, drift } of pending) {
    const line = state.song.patterns[pattern]?.rows[drift.row];
    if (!line) continue;
    const degrees = voiceDegrees(t, drift.root, drift.intervals);
    // What the new scale can actually give these intervals: a sparse scale has
    // no 1510¢ step, so the nearest one can still be tens of cents away.
    const base = centsOf(t, degrees[0] ?? drift.root);
    degrees.forEach((degree, i) => {
      residual = Math.max(residual, Math.abs(centsOf(t, degree) - base - (drift.intervals[i] ?? 0)));
      const cell = line[drift.from + i];
      if (!cell || cell.note === degree) return;
      cell.note = degree;
      moved++;
    });
  }
  if (moved === 0) return;
  commit('re-voice chords');
  view.draw();
  const closest =
    residual > 1
      ? translate(`· closest this scale allows: up to ${Math.round(residual)}\u00a2 from the old intervals`)
      : '';
  setStatus(
    `Re-voiced ${pending.length} row${pending.length === 1 ? '' : 's'} · ${moved} note${moved === 1 ? '' : 's'} moved${closest} · ⌘Z to undo`,
  );
}

/* ---------------------------------------------------------------- instruments */

function selectInstrument(i: number): void {
  state.instrument = i;
  renderInstrumentList();
  renderInstrumentEditor();
  view.draw();
}

/** The inspector's own instrument picker, as in Daruma Rusty. */
function syncInstPicker(): void {
  const pick = document.getElementById('insp-inst') as HTMLSelectElement | null;
  if (!pick) return;
  pick.innerHTML = '';
  state.song.instruments.forEach((inst, i) => {
    const opt = document.createElement('option');
    opt.value = String(i);
    opt.dataset.noI18n = '';
    const kind = inst.source === 'sample' ? 'SMP' : 'OSC';
    opt.textContent =
      'INST ' + i.toString(16).toUpperCase().padStart(2, '0') + ' · ' + inst.name + ' (' + kind + ')';
    pick.appendChild(opt);
  });
  pick.value = String(state.instrument);
  pick.onchange = () => selectInstrument(Number(pick.value));
}

function renderInstrumentList(): void {
  const box = $('inst-list');
  box.innerHTML = '';
  state.song.instruments.forEach((inst, i) => {
    const b = button('', 'inst-item');
    const idx = document.createElement('span');
    idx.className = 'idx';
    idx.textContent = i.toString(16).toUpperCase().padStart(2, '0');
    const nm = document.createElement('span');
    nm.className = 'nm';
    nm.dataset.noI18n = '';
    nm.textContent = inst.name;
    b.append(idx, waveGlyph(inst.source === 'sample' ? 'sample' : inst.wave), nm);
    // A dot marks the instruments that run a loaded plugin rather than the
    // internal synth, so it is clear where the host is in use.
    const plugin = state.assignments[i];
    if (plugin) {
      const dot = document.createElement('span');
      dot.className = 'plug-dot';
      dot.textContent = '◈';
      dot.title = `Plugin loaded: ${state.plugins.find((p) => p.id === plugin)?.name ?? plugin}`;
      b.appendChild(dot);
      b.title = dot.title;
    }
    if (i === state.instrument) b.classList.add('active');
    // The automation lane shows the selected instrument's curve.
    b.onclick = () => selectInstrument(i);
    box.appendChild(b);
  });
  syncInstPicker();
}

function slider(
  parent: HTMLElement,
  label: string,
  value: number,
  min: number,
  max: number,
  stepv: number,
  fmt: (v: number) => string,
  onInput: (v: number) => void,
  help?: string,
): void {
  const row = div('param');
  const l = document.createElement('label');
  l.textContent = label;
  const input = document.createElement('input');
  input.type = 'range';
  input.min = String(min);
  input.max = String(max);
  input.step = String(stepv);
  input.value = String(value);
  const out = document.createElement('span');
  out.className = 'val';
  out.textContent = fmt(value);
  if (help) {
    row.title = help;
    l.title = help;
    input.title = help;
    input.setAttribute('aria-description', help);
  }
  input.oninput = () => {
    const v = parseFloat(input.value);
    out.textContent = fmt(v);
    onInput(v);
    // A drag emits a stream of inputs; merging turns it into one step.
    commit(`slider ${label}`, true);
  };
  row.append(l, input, out);
  parent.appendChild(row);
}

/**
 * A cutoff slider on a log scale: 20 Hz at the far left, 20 kHz at the far right,
 * so the bass end is not squeezed into the first few pixels.
 */
function hzSlider(parent: HTMLElement, label: string, hz: number, onInput: (hz: number) => void): void {
  const toSlider = (v: number): number => (Math.log(Math.max(20, v) / 20) / Math.log(1000)) * 1000;
  const toHz = (v: number): number => 20 * Math.pow(1000, v / 1000);
  slider(parent, label, toSlider(hz), 0, 1000, 1, (v) => `${Math.round(toHz(v))} Hz`, (v) => onInput(Math.round(toHz(v))));
}

/* ------------------------------------------------------- filtermangler pad */

/**
 * Every pad on screen, with how to place its handle at a row. Automation moves
 * the handle while the transport runs, and the row handler calls these back.
 */
const padPaints = new Set<(row: number | null) => void>();

/**
 * Every gate strip on screen. They read the same clock the native gate does, but
 * at display rate, so the playhead slides between rows instead of jumping once a
 * row callback has arrived.
 */
const gatePaints = new Set<() => void>();
let gateFrame = 0;

function gateAnimation(): void {
  gateFrame = 0;
  for (const paint of gatePaints) paint();
  if (engine.playing && gatePaints.size > 0) gateFrame = requestAnimationFrame(gateAnimation);
}

/** Start the strips' frame loop; a strip created mid-song joins it too. */
function wakeGateStrips(): void {
  if (!gateFrame && gatePaints.size > 0) gateFrame = requestAnimationFrame(gateAnimation);
}

/** Paint the strips once more with a stopped playhead. */
function settleGateStrips(): void {
  if (gateFrame) cancelAnimationFrame(gateFrame);
  gateFrame = 0;
  for (const paint of gatePaints) paint();
}

/** A theme colour, since the pad draws with what the panels draw with. */
function themeColor(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim() || '#888888';
}

/** A colour with an alpha, whatever form the theme handed over. */
function withAlpha(color: string, a: number): string {
  const c = color.trim();
  const hex = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(c);
  if (hex) {
    const body = hex[1]!.length === 3 ? hex[1]!.split('').map((ch) => ch + ch).join('') : hex[1]!;
    const n = parseInt(body, 16);
    return `rgba(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}, ${a})`;
  }
  const rgb = /^rgba?\(([^)]+)\)$/i.exec(c);
  if (rgb) {
    const parts = rgb[1]!.split(',').slice(0, 3).map((s) => s.trim());
    return `rgba(${parts.join(', ')}, ${a})`;
  }
  return c;
}

/** A frequency the way the pad's readout says it. */
function hzText(hz: number): string {
  return hz >= 1000 ? `${(hz / 1000).toFixed(hz >= 9900 ? 1 : 2)} kHz` : `${Math.round(hz)} Hz`;
}

/**
 * The Philtermangler's XY pad: cutoff across, resonance up. A drag moves both
 * knobs at once and is heard on the note that is already sounding.
 *
 * The two axes are lanes of their own (`Filter cut`, `Filter res`), so drawing a
 * curve walks the handle along at the speed the song plays: the pad is a picture
 * of the automation, and the automation is what both engines follow.
 */
function filterPad(parent: HTMLElement, dev: FxDevice, automated: boolean): void {
  const wrap = div('fx-pad');
  const canvas = document.createElement('canvas');
  canvas.className = 'fx-pad-canvas';
  canvas.title =
    'Drag: cutoff across, resonance up. Both axes are automation targets (lane: Filter cut / Filter res).';
  const read = div('fx-pad-read');
  wrap.append(canvas, read);
  parent.appendChild(wrap);

  const inst = state.instrument;
  let following = false;

  /** The pattern on screen, which is where the lanes live. */
  const shownPattern = () => {
    const ord = state.song.order[state.patternIndex];
    return ord === undefined ? undefined : state.song.patterns[ord];
  };

  /** Whether this instrument has either filter lane on the pattern on screen. */
  const hasLanes = (): boolean =>
    !!curveOf(shownPattern(), inst, 'fcut') || !!curveOf(shownPattern(), inst, 'fres');

  /** Where the instrument's lanes put the pad on this row, or null for none. */
  const autoAt = (row: number): { cutoff: number; res: number } | null => {
    const ord = state.song.order[state.patternIndex];
    const pat = ord === undefined ? undefined : state.song.patterns[ord];
    const cut = curveOf(pat, inst, 'fcut');
    const res = curveOf(pat, inst, 'fres');
    if (!automated || (!cut && !res)) return null;
    const cv = cut ? valueAt(cut, row) : null;
    const rv = res ? valueAt(res, row) : null;
    return {
      cutoff: cv === null ? dev.cutoff : cutoffOf(cv),
      res: rv === null ? dev.res : resOf(rv),
    };
  };

  const paint = (row: number | null): void => {
    // A card is built before it is laid out, so the first call can see no size:
    // drawing then would size the backing store wrong. The observer calls back.
    const w = canvas.clientWidth;
    const h = canvas.clientHeight;
    if (w < 20 || h < 20) return;
    const g = canvas.getContext('2d');
    if (!g) return;
    const dpr = Math.min(2, window.devicePixelRatio || 1);
    if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
    }
    g.setTransform(dpr, 0, 0, dpr, 0, 0);

    const auto = row === null ? null : autoAt(row);
    following = auto !== null;
    const cutoff = auto?.cutoff ?? dev.cutoff;
    const res = auto?.res ?? dev.res;

    // The screen a filter is usually drawn on: the input background, which is
    // darker than the card in every shipped theme, so the curve glows off it.
    const well = themeColor('--input-bg');
    const line = themeColor('--line');
    const accent = themeColor('--accent');

    g.fillStyle = well;
    g.fillRect(0, 0, w, h);

    // The cutoff axis is log, so a gridline per decade is where they belong.
    g.strokeStyle = line;
    g.lineWidth = 1;
    for (const f of [100, 1000, 10000]) {
      const x = Math.round(padXOf(f) * w) + 0.5;
      g.beginPath();
      g.moveTo(x, 0);
      g.lineTo(x, h);
      g.stroke();
    }
    for (const p of [0.25, 0.5, 0.75]) {
      const y = Math.round((1 - p) * h) + 0.5;
      g.beginPath();
      g.moveTo(0, y);
      g.lineTo(w, y);
      g.stroke();
    }

    // The response as it is set now: -33 dB at the floor, +27 at the top, which
    // keeps even a nearly self-oscillating peak inside the picture.
    const yOfDb = (db: number): number => {
      const t = (Math.max(-33, Math.min(27, db)) + 33) / 60;
      return h - t * h;
    };
    const pts: Array<[number, number]> = [];
    const steps = Math.max(48, Math.round(w));
    for (let i = 0; i <= steps; i++) {
      const f = i / steps;
      const hz = PAD_MIN_HZ * Math.pow(PAD_MAX_HZ / PAD_MIN_HZ, f);
      const mag = filterMagnitude(dev.type, cutoff, res, hz);
      pts.push([f * w, yOfDb(20 * Math.log10(Math.max(1e-6, mag)))]);
    }
    g.beginPath();
    g.moveTo(0, h);
    for (const [x, y] of pts) g.lineTo(x, y);
    g.lineTo(w, h);
    g.closePath();
    const grad = g.createLinearGradient(0, 0, 0, h);
    grad.addColorStop(0, withAlpha(accent, 0.3));
    grad.addColorStop(1, withAlpha(accent, 0.02));
    g.fillStyle = grad;
    g.fill();

    g.beginPath();
    pts.forEach(([x, y], i) => (i === 0 ? g.moveTo(x, y) : g.lineTo(x, y)));
    g.strokeStyle = accent;
    g.lineWidth = 1.5;
    g.shadowColor = withAlpha(accent, 0.5);
    g.shadowBlur = 6;
    g.stroke();
    g.shadowBlur = 0;

    const at = filterToPad(cutoff, res);
    const px = Math.max(7, Math.min(w - 7, at.x * w));
    const py = Math.max(7, Math.min(h - 7, (1 - at.y) * h));
    g.strokeStyle = withAlpha(accent, 0.4);
    g.lineWidth = 1;
    g.setLineDash([3, 4]);
    g.beginPath();
    g.moveTo(Math.round(px) + 0.5, 0);
    g.lineTo(Math.round(px) + 0.5, h);
    g.moveTo(0, Math.round(py) + 0.5);
    g.lineTo(w, Math.round(py) + 0.5);
    g.stroke();
    g.setLineDash([]);

    g.beginPath();
    g.arc(px, py, 6.5, 0, Math.PI * 2);
    g.fillStyle = well;
    g.fill();
    g.lineWidth = 2;
    g.strokeStyle = accent;
    g.shadowColor = withAlpha(accent, 0.7);
    g.shadowBlur = 8;
    g.stroke();
    g.shadowBlur = 0;
    if (following) {
      // A lane is driving: a ring around the handle says it is not the knob.
      g.beginPath();
      g.arc(px, py, 10.5, 0, Math.PI * 2);
      g.strokeStyle = withAlpha(accent, 0.45);
      g.lineWidth = 1;
      g.stroke();
    }

    read.replaceChildren();
    const kind = document.createElement('span');
    kind.textContent = bandShort(dev.type);
    const hz = document.createElement('span');
    hz.textContent = hzText(cutoff);
    const rs = document.createElement('span');
    rs.className = 'dim';
    rs.textContent = `res ${res.toFixed(2)}`;
    read.append(kind, hz, rs);
    if (!automated && hasLanes()) {
      // Only the first filter in the chain is what the lanes move, and a second
      // one showing the same numbers would promise what the engines do not do.
      const note = document.createElement('span');
      note.className = 'dim';
      note.textContent = 'auto: 1st filter';
      read.appendChild(note);
    }
    if (following) {
      const tag = document.createElement('span');
      tag.className = 'pad-auto';
      tag.textContent = 'AUTO';
      tag.title = 'these axes are being moved by the automation lanes';
      read.appendChild(tag);
    }
  };

  const place = (e: PointerEvent, finish: boolean): void => {
    const r = canvas.getBoundingClientRect();
    const x = Math.min(1, Math.max(0, (e.clientX - r.left) / Math.max(1, r.width)));
    const y = Math.min(1, Math.max(0, 1 - (e.clientY - r.top) / Math.max(1, r.height)));
    const next = padToFilter(x, y);
    dev.cutoff = next.cutoff;
    dev.res = next.res;
    pushChain();
    paint(null);
    if (automated) {
      const at = filterToPad(next.cutoff, next.res);
      recordAutomation('fcut', inst, at.x);
      recordAutomation('fres', inst, at.y);
    }
    if (finish) {
      commit('filter pad');
      // The knobs below the pad show the same two numbers, so they are rebuilt.
      renderInstrumentEditor();
    }
  };

  canvas.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    try {
      canvas.setPointerCapture(e.pointerId);
    } catch {
      // Capture can be refused; the drag then just follows the pointer here.
    }
    place(e, false);
  });
  canvas.addEventListener('pointermove', (e) => {
    if (e.buttons === 0 && !canvas.hasPointerCapture(e.pointerId)) return;
    place(e, false);
  });
  const release = (e: PointerEvent): void => {
    if (canvas.hasPointerCapture(e.pointerId)) canvas.releasePointerCapture(e.pointerId);
    place(e, true);
  };
  canvas.addEventListener('pointerup', release);
  canvas.addEventListener('pointercancel', release);

  padPaints.add(paint);
  new ResizeObserver(() => paint(null)).observe(canvas);
  requestAnimationFrame(() => requestAnimationFrame(() => paint(null)));
}

/** A labelled <select> row. Returns the select, for a title or a later value. */
function selectRow(
  parent: HTMLElement,
  label: string,
  options: ReadonlyArray<readonly [value: string, text: string]>,
  value: string,
  onchange: (v: string) => void,
): HTMLSelectElement {
  const row = div('param');
  const l = document.createElement('label');
  l.textContent = label;
  const sel = document.createElement('select');
  for (const [v, text] of options) {
    const o = document.createElement('option');
    o.value = v;
    o.textContent = text;
    sel.appendChild(o);
  }
  sel.value = value;
  sel.onchange = () => onchange(sel.value);
  row.append(l, sel);
  parent.appendChild(row);
  return sel;
}

/**
 * A heading inside a device card: what the controls under it are for. Sits in the
 * card's own flow, so a card of ten sliders reads as three groups.
 */
function cardSection(parent: HTMLElement, text: string): void {
  const head = div('card-section');
  head.textContent = text;
  parent.appendChild(head);
}

interface ColourControl {
  row: HTMLElement;
  input: HTMLInputElement;
  readout: HTMLElement;
}

function setColourControl(control: ColourControl, hex: string): void {
  if (control.input.value !== hex) control.input.value = hex;
  if (control.readout.textContent !== hex) control.readout.textContent = hex;
}

let checkRowSeq = 0;
/** A labelled checkbox row. The label is linked, so clicking the text toggles it. */
function checkRow(
  parent: HTMLElement,
  label: string,
  checked: boolean,
  onchange: (on: boolean) => void,
  title?: string,
): HTMLInputElement {
  const row = div('param check-row');
  const l = document.createElement('label');
  l.textContent = label;
  if (title) l.title = title;
  const box = document.createElement('input');
  box.type = 'checkbox';
  box.id = `param-check-${++checkRowSeq}`;
  l.htmlFor = box.id;
  box.checked = checked;
  box.onchange = () => onchange(box.checked);
  row.append(l, box);
  parent.appendChild(row);
  return box;
}

/** A labelled colour picker with its hex value beside it. */
function colourRow(
  parent: HTMLElement,
  label: string,
  value: string,
  onInput: (hex: string) => void,
): ColourControl {
  const row = div('liss-colour');
  const l = document.createElement('label');
  l.textContent = label;
  const input = document.createElement('input');
  input.type = 'color';
  const initial = hexColour(value) ?? '#000000';
  input.value = initial;
  input.id = `param-colour-${++checkRowSeq}`;
  l.htmlFor = input.id;
  const readout = document.createElement('span');
  readout.className = 'val';
  readout.dataset.noI18n = '';
  readout.textContent = initial;
  input.oninput = () => {
    const hex = hexColour(input.value) ?? '#000000';
    readout.textContent = hex;
    onInput(hex);
  };
  row.append(l, input, readout);
  parent.appendChild(row);
  return { row, input, readout };
}

/**
 * True when the focused element keeps its own text undo. A text field must not
 * lose Cmd+Z to the song; a checkbox, slider, select or button has no text
 * history of its own, so the song's Undo still has to run there.
 */
function isTextEntry(el: Element | null): boolean {
  if (!el) return false;
  if (el instanceof HTMLTextAreaElement) return true;
  if (el instanceof HTMLElement && el.isContentEditable) return true;
  if (el instanceof HTMLInputElement) {
    return !['checkbox', 'radio', 'range', 'button', 'submit', 'color', 'file'].includes(el.type);
  }
  return false;
}

/**
 * Alligator's three manual gate buttons. Pressing one holds that channel open
 * over its pattern; releasing it returns the channel to the pattern player. The
 * bits are performance state, so they are not part of a saved project.
 */
function manualGateRow(parent: HTMLElement, dev: FxDevice): void {
  const row = div('manual-gates');
  const label = document.createElement('label');
  label.textContent = 'Manual';
  row.appendChild(label);
  const names = ['HP', 'BP', 'LP'];
  names.forEach((name, i) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'manual-gate';
    b.textContent = name;
    b.title = `hold channel ${i + 1} (${name}) open`;
    const press = (e: PointerEvent): void => {
      e.preventDefault();
      b.setPointerCapture?.(e.pointerId);
      dev.manual = (dev.manual | (1 << i)) & 7;
      b.classList.add('lit');
      pushChain();
    };
    const release = (): void => {
      dev.manual &= ~(1 << i);
      b.classList.remove('lit');
      pushChain();
    };
    b.addEventListener('pointerdown', press);
    b.addEventListener('pointerup', release);
    b.addEventListener('pointercancel', release);
    b.addEventListener('pointerleave', release);
    row.appendChild(b);
  });
  parent.appendChild(row);
}

/* ----------------------------------------------------------------- kijambiya */

/**
 * Which preset, if any, the bands' steps are: only when all three carry it, as
 * the Pattern row writes one pattern across the three gates.
 */
function patternOf(dev: FxDevice): number {
  const masks = dev.bands.map((b) => b.steps & 0xffff);
  return masks.every((m) => m === masks[0]) ? GATE_MASKS.indexOf(masks[0]!) : -1;
}

/** The Pattern select's value: a preset's index, or `custom` for drawn steps. */
function patternValue(dev: FxDevice): string {
  const at = patternOf(dev);
  return at < 0 ? 'custom' : String(at);
}

/** The note values a sweep or a gate can lock to, as select options. */
function syncOptions(): Array<[string, string]> {
  return SYNC_RATES.map((r, i) => [String(i), r.label]);
}

/** The filter names as the Type selects and summaries show them. */
const FILTER_LABELS: Record<FilterType, string> = {
  lowpass: 'Lowpass',
  bandpass: 'Bandpass',
  highpass: 'Highpass',
  notch: 'Notch',
  peak: 'Peak',
  'comb+': 'Comb +',
  'comb-': 'Comb −',
  'ladder lowpass': 'Ladder LP',
  'ladder highpass': 'Ladder HP',
};

/** Short filter names, for the one-line summary of a band and the pad readout. */
function bandShort(type: FilterType): string {
  const short: Record<FilterType, string> = {
    ...FILTER_LABELS,
    lowpass: 'LP',
    bandpass: 'BP',
    highpass: 'HP',
    notch: 'notch',
    peak: 'peak',
    'comb+': 'comb +',
    'comb-': 'comb −',
    'ladder lowpass': 'ladder LP',
    'ladder highpass': 'ladder HP',
  };
  return short[type];
}

/** A folded group: a summary line, and a body that opens under it. */
function foldGroup(parent: HTMLElement, summary: string, title: string): HTMLElement {
  const box = document.createElement('details');
  box.className = 'band-group';
  const sum = document.createElement('summary');
  sum.textContent = summary;
  sum.title = title;
  box.appendChild(sum);
  const body = div('band-body');
  box.appendChild(body);
  parent.appendChild(box);
  return body;
}

/** How a device's own sweep is set, for a folded group's summary line. */
function sweepText(dev: FxDevice): string {
  const locked = dev.sweepSync < 0 ? `${dev.rate.toFixed(2)} Hz` : SYNC_RATES[dev.sweepSync]?.label ?? '—';
  return locked;
}

/** `+1.2 oct`, the way both sweeps label their depth. */
function octText(v: number): string {
  return `${v > 0 ? '+' : ''}${(v * 2).toFixed(1)} oct`;
}

/**
 * Philtermangler's sweep: how fast, how far, what shape, and whether it locks to
 * the song. It is the same stage field the kijambiya's bands sweep with, so a
 * filter can breathe without three bands to do it.
 */
function lfoSection(parent: HTMLElement, dev: FxDevice): void {
  const depth = dev.mod === 0 ? 'off' : octText(dev.mod);
  const body = foldGroup(parent, `LFO · ${depth} · ${sweepText(dev)}`, 'the sweep on this filter’s corner');
  // The sweep draws itself: the trace scrolls at the rate it runs, so a slow
  // filter sweep looks slow. Its depth is dragged on the picture and its shape
  // is the pill row, which is one row of controls instead of two.
  const rateNow = (): number => (dev.sweepSync < 0 ? dev.rate : syncHz(state.song.bpm, dev.sweepSync));
  lfoWidget(body, {
    shape: dev.lfoWave,
    depth: dev.mod,
    hz: rateNow,
    labels: LFO_WAVES.map((w) => w.name),
    onShape: (i) => {
      dev.lfoWave = i;
      pushChain();
      commit('lfo wave');
    },
    onDepth: (v) => {
      dev.mod = v;
      pushChain();
    },
    onCommit: () => commit('lfo depth'),
  });
  selectRow(body, 'Lock to', [['-1', 'Free'] as const, ...syncOptions()], String(dev.sweepSync), (v) => {
    dev.sweepSync = Number(v);
    pushChain();
    commit('lfo sync');
    renderInstrumentEditor();
  });
  slider(body, 'Rate', dev.rate, 0.05, 16, 0.05, (v) => `${v.toFixed(2)} Hz`, (v) => {
    dev.rate = v;
    pushChain();
  });
}

/** Philtermangler's filter envelope: a corner that moves on every note. */
function envSection(parent: HTMLElement, dev: FxDevice): void {
  const amt = dev.envAmt === 0 ? 'off' : octText(dev.envAmt);
  const body = foldGroup(parent, `Filter env · ${amt}`, 'an envelope on the corner, fired by each note');
  // The shape is the control, as on the amp envelope; the release is the note's
  // own, so the curve holds at its sustain and stops there.
  adsrWidget(
    body,
    {
      get a() {
        return dev.envA;
      },
      set a(v: number) {
        dev.envA = v;
      },
      get d() {
        return dev.envD;
      },
      set d(v: number) {
        dev.envD = v;
      },
      get s() {
        return dev.envS;
      },
      set s(v: number) {
        dev.envS = v;
      },
      get r() {
        return 0;
      },
      set r(_v: number) {
        // no release of its own: the note lets go
      },
    },
    {
      maxA: 1,
      maxD: 2,
      holdEnd: true,
      title: 'the filter envelope: drag the handles — attack, decay and the level it holds',
      onInput: () => pushChain(),
      onCommit: () => commit('filter envelope'),
    },
  );
  slider(body, 'Amount', dev.envAmt, -1, 1, 0.01, (v) => (v === 0 ? 'off' : octText(v)), (v) => {
    dev.envAmt = v;
    pushChain();
  });
}

/**
 * One band of the kijambiya, folded away. Open it and every part of that band is
 * there — its own response, corner, ring, sweep depth and level, which is the
 * part Reason's Alligator does not give you.
 */
function bandSection(parent: HTMLElement, dev: FxDevice, band: BandSpec, index: number): void {
  const box = document.createElement('details');
  box.className = 'band-group';
  const sum = document.createElement('summary');
  const open = (band.steps & 0xffff) !== 0;
  // The clock and the pattern length only earn a place on the line when they are
  // not the shared one: that is what makes a polyrhythm visible from outside.
  const clock = `${BAND_DIVS[band.div]?.label ?? '1×'}${band.len === 16 ? '' : ` · ${Math.round(band.len)}/16`}`;
  sum.textContent = `Channel ${index + 1} · ${bandShort(band.type)} · ${hzText(band.cutoff)} · ${clock}${band.on ? '' : ' · filter off'}${open ? '' : ' · gate shut'}`;
  sum.title = 'this channel: filter, keytrack, clock, gate, envelopes, pan, effects and level';
  box.appendChild(sum);
  const body = div('band-body');
  checkRow(body, 'Filter', band.on, (on) => {
    band.on = on;
    pushChain();
    commit('band filter');
    renderInstrumentEditor();
  });
        selectRow(
        body,
        'Type',
        FILTER_TYPES.map((ft) => [ft, FILTER_LABELS[ft]] as const),
        band.type,
    (v) => {
      band.type = v as FilterType;
      pushChain();
      commit('band type');
      renderInstrumentEditor();
    },
  );
  hzSlider(body, 'Cutoff', band.cutoff, (hz) => {
    band.cutoff = hz;
    pushChain();
  });
  slider(body, 'Reso', band.res, 0, 0.95, 0.01, (v) => v.toFixed(2), (v) => {
    band.res = v;
    pushChain();
  });
  // Bipolar, as Alligator's LFO Amount is: the sweep can push the corner down
  // as well as up.
  slider(body, 'Sweep', band.mod, -1, 1, 0.01, (v) => (v === 0 ? 'off' : `${v > 0 ? '+' : ''}${(v * 2).toFixed(1)} oct`), (v) => {
    band.mod = v;
    pushChain();
  });
  slider(
    body,
    'Level',
    band.gain,
    0,
    4,
    0.05,
    (v) => (v <= 0 ? 'silent' : `${(20 * Math.log10(v)).toFixed(1)} dB`),
    (v) => {
      band.gain = v;
      pushChain();
    },
  );
  // Alligator's channel strip: where the channel sits and what it feeds.
  slider(body, 'Pan', band.pan, -1, 1, 0.01, (v) => (v === 0 ? 'center' : `${v < 0 ? 'L' : 'R'} ${Math.round(Math.abs(v) * 100)}%`), (v) => {
    band.pan = v;
    pushChain();
  });
  slider(body, 'Phaser', band.phaser, 0, 1, 0.01, (v) => (v === 0 ? 'off' : `${Math.round(v * 100)}%`), (v) => {
    band.phaser = v;
    pushChain();
  });
  slider(body, 'Delay send', band.send, 0, 1, 0.01, (v) => (v === 0 ? 'off' : `${Math.round(v * 100)}%`), (v) => {
    band.send = v;
    pushChain();
  });
  // Keytrack keeps the band on the same relation to the note as it moves; the
  // division and the length are this band's own clock, which is how three bands
  // sharing one pattern become a polyrhythm.
  slider(body, 'Key', band.track, 0, 2, 0.05, (v) => (v === 0 ? 'fixed' : `${Math.round(v * 100)}%`), (v) => {
    band.track = v;
    pushChain();
  });
  selectRow(
    body,
    'Div',
    BAND_DIVS.map((d, i) => [String(i), d.label] as const),
    String(band.div),
    (v) => {
      band.div = Number(v);
      pushChain();
      commit('band div');
      renderInstrumentEditor();
    },
  );
  slider(body, 'Length', band.len, 1, 16, 1, (v) => `${Math.round(v)}/${16}`, (v) => {
    band.len = Math.round(v);
    pushChain();
  });
  slider(body, 'Shift', band.shift, -16, 16, 1, (v) => (v === 0 ? 'none' : `${v > 0 ? '+' : ''}${v}`), (v) => {
    band.shift = Math.round(v);
    pushChain();
  });
  slider(body, 'Drive', band.drive, 0, 1, 0.01, (v) => (v === 0 ? 'off' : `${Math.round(v * 100)}%`), (v) => {
    band.drive = v;
    pushChain();
  });
  // This band's own gate, as Alligator gives each of its three channels one: a
  // pattern of its own, how far a shut step drops, and the amp envelope that
  // gate fires.
  gateStrip(
    body,
    () => band.steps,
    (mask) => {
      band.steps = mask;
      pushChain();
    },
    () => ({
      // The same numbers `filterChain` sends the host: the device's synced step
      // clock, this band's division of it, and the shift, length and swing that
      // decide which of the sixteen cells is sounding.
      // An inactive or switched-off device has no gate in the chain at all, so
      // its strip stays still even while the song plays.
      rate:
        dev.active === false || !dev.on
          ? 0
          : syncHz(state.song.bpm, dev.gateSync) * (BAND_DIVS[band.div]?.mul ?? 1),
      shift: Math.round(dev.gateShift + band.shift),
      len: Math.max(1, Math.min(16, Math.round(band.len))),
      swing: Math.max(0, Math.min(0.6, dev.gateSwing)),
    }),
  );
  slider(body, 'Gate', band.depth, 0, 1, 0.01, (v) => (v === 0 ? 'open' : `${Math.round(v * 100)}%`), (v) => {
    band.depth = v;
    pushChain();
  });
  // The band's amp envelope: the shape is dragged, the hold reads as HOLDS.
  cardSection(body, 'Amp envelope');
  gateEnvWidget(
    body,
    {
      get a() {
        return band.envA;
      },
      set a(v: number) {
        band.envA = v;
      },
      get d() {
        return band.envD;
      },
      set d(v: number) {
        band.envD = v;
      },
      get r() {
        return band.envR;
      },
      set r(v: number) {
        band.envR = v;
      },
    },
    () => pushChain(),
    () => commit('band envelope'),
  );
  // A filter envelope per channel, as Alligator gives each of the three. It has
  // its own release because the stage's gate tells it when the step shuts.
  cardSection(body, 'Filter envelope');
  slider(body, 'Amount', band.fenvAmt, -1, 1, 0.01, (v) => (v === 0 ? 'off' : octText(v)), (v) => {
    band.fenvAmt = v;
    pushChain();
  });
  gateEnvWidget(
    body,
    {
      get a() {
        return band.fenvA;
      },
      set a(v: number) {
        band.fenvA = v;
      },
      get d() {
        return band.fenvD;
      },
      set d(v: number) {
        band.fenvD = v;
      },
      get r() {
        return band.fenvR;
      },
      set r(v: number) {
        band.fenvR = v;
      },
    },
    () => pushChain(),
    () => commit('filter envelope'),
  );
  box.appendChild(body);
  parent.appendChild(box);
}

/**
 * The sweep that walks all three bands: what it locks to, how fast when free,
 * and how far apart the bands are placed in its cycle.
 */
function sweepSection(parent: HTMLElement, dev: FxDevice): void {
  const box = document.createElement('details');
  box.className = 'band-group';
  const sum = document.createElement('summary');
  const locked = dev.sweepSync < 0 ? `${dev.rate.toFixed(2)} Hz` : SYNC_RATES[dev.sweepSync]?.label ?? '—';
  // Each band sits a third of the spread further along the cycle, so the label
  // is the angle from one band to the next: 120° apart is a full spread.
  const spread = dev.spread === 0 ? 'together' : `${Math.round(dev.spread * 120)}°`;
  sum.textContent = `Sweep · ${locked} · ${spread}`;
  sum.title = 'the one sweep that walks all three bands';
  box.appendChild(sum);
  const body = div('band-body');
  selectRow(body, 'Lock to', [['-1', 'Free'] as const, ...syncOptions()], String(dev.sweepSync), (v) => {
    dev.sweepSync = Number(v);
    pushChain();
    commit('sweep sync');
    renderInstrumentEditor();
  });
  slider(body, 'Rate', dev.rate, 0.05, 16, 0.05, (v) => `${v.toFixed(2)} Hz`, (v) => {
    dev.rate = v;
    pushChain();
  });
  slider(body, 'Spread', dev.spread, 0, 1, 0.01, (v) => (v === 0 ? 'together' : `${Math.round(v * 120)}°`), (v) => {
    dev.spread = v;
    pushChain();
  });
  // The shape the sweep walks, which Alligator hides under LFO Waveform.
  selectRow(
    body,
    'Wave',
    LFO_WAVES.map((w, i) => [String(i), w.name] as const),
    String(dev.lfoWave),
    (v) => {
      dev.lfoWave = Number(v);
      pushChain();
      commit('lfo wave');
      renderInstrumentEditor();
    },
  );
  box.appendChild(body);
  parent.appendChild(box);
}

/** kijambiya's output mixer: dry level, dry ducking and master. */
function outputSection(parent: HTMLElement, dev: FxDevice): void {
  const body = foldGroup(
    parent,
    `Output · dry ${Math.round(dev.dry * 100)}% · ${Math.round(dev.master * 100)}%`,
    'the dry signal beside the three channels, and the device master',
  );
  slider(body, 'Dry', dev.dry, 0, 1, 0.01, (v) => (v === 0 ? 'off' : `${Math.round(v * 100)}%`), (v) => {
    dev.dry = v;
    pushChain();
  });
  slider(body, 'Dry duck', dev.dryDuck, 0, 1, 0.01, (v) => (v === 0 ? 'off' : `${Math.round(v * 100)}%`), (v) => {
    dev.dryDuck = v;
    pushChain();
  });
  slider(body, 'Dry pan', dev.dryPan, -1, 1, 0.01, (v) => (v === 0 ? 'center' : `${v < 0 ? 'L' : 'R'} ${Math.round(Math.abs(v) * 100)}%`), (v) => {
    dev.dryPan = v;
    pushChain();
  });
  slider(body, 'Master', dev.master, 0, 1, 0.01, (v) => (v === 0 ? 'silent' : `${Math.round(v * 100)}%`), (v) => {
    dev.master = v;
    pushChain();
  });
}

/** kijambiya's global phaser clock. Each channel has its own amount. */
function phaserSection(parent: HTMLElement, dev: FxDevice): void {
  const body = foldGroup(
    parent,
    `Phaser · ${dev.phaserRate.toFixed(2)} Hz · ${Math.round(dev.phaserFb * 100)}%`,
    'the sweep and feedback shared by the three channel phasers',
  );
  slider(body, 'Rate', dev.phaserRate, 0.02, 12, 0.01, (v) => `${v.toFixed(2)} Hz`, (v) => {
    dev.phaserRate = v;
    pushChain();
  });
  slider(body, 'Feedback', dev.phaserFb, 0, 0.9, 0.01, (v) => (v === 0 ? 'off' : `${Math.round(v * 100)}%`), (v) => {
    dev.phaserFb = v;
    pushChain();
  });
}

/** kijambiya's global delay: the channels decide how much they send. */
function delaySection(parent: HTMLElement, dev: FxDevice): void {
  const locked = dev.delaySync < 0 ? `${dev.delayTime.toFixed(2)} s` : SYNC_RATES[dev.delaySync]?.label ?? '—';
  const body = foldGroup(parent, `Delay · ${locked}`, 'the stereo delay fed by the channel sends');
  selectRow(body, 'Lock to', [['-1', 'Free'] as const, ...syncOptions()], String(dev.delaySync), (v) => {
    dev.delaySync = Number(v);
    pushChain();
    commit('delay sync');
    renderInstrumentEditor();
  });
  slider(body, 'Time', dev.delayTime, 0.001, 2, 0.001, (v) => `${(v * 1000).toFixed(0)} ms`, (v) => {
    dev.delayTime = v;
    pushChain();
  });
  slider(body, 'Feedback', dev.delayFeedback, 0, 0.9, 0.01, (v) => `${Math.round(v * 100)}%`, (v) => {
    dev.delayFeedback = v;
    pushChain();
  });
  slider(body, 'Pan', dev.delayPan, -1, 1, 0.01, (v) => (v === 0 ? 'center' : `${v < 0 ? 'L' : 'R'} ${Math.round(Math.abs(v) * 100)}%`), (v) => {
    dev.delayPan = v;
    pushChain();
  });
}

/**
 * The gate's sixteen steps, drawn and painted with the pointer: click a step to
 * flip it, drag across them to open or close a run. The engines read the same
 * mask, so what is lit is what the gate plays. While the transport runs the
 * strip follows the gate's own clock: the current step lights, and a playhead
 * sweeps across it at the step's rate.
 */
interface GateClock {
  rate: number;
  shift: number;
  len: number;
  swing: number;
}

function gateStrip(
  parent: HTMLElement,
  maskOf: () => number,
  setMask: (mask: number) => void,
  clockOf: () => GateClock,
): void {
  const canvas = document.createElement('canvas');
  canvas.className = 'gate-strip';
  canvas.title =
    'Click or drag across the sixteen steps: lit is open, dark is closed. The playhead follows the gate while the song runs.';
  parent.appendChild(canvas);

  // The gate keeps its own phase here so a tempo or sync change bends the step
  // rate from where it was, rather than teleporting the playhead to a new
  // position calculated from the start of the song.
  let clockAt = 0;
  let clockPos = 0;
  let clockRate = 0;
  let clockTime = 0;

  const paint = (): void => {
    const w = canvas.clientWidth;
    const h = canvas.clientHeight;
    if (w < 20 || h < 6) return;
    const dpr = Math.min(2, window.devicePixelRatio || 1);
    if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
    }
    const g = canvas.getContext('2d');
    if (!g) return;
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    const accent = themeColor('--accent');
    const line = themeColor('--line');
    const well = themeColor('--input-bg');
    g.fillStyle = well;
    g.fillRect(0, 0, w, h);

    const clock = clockOf();
    const running = engine.playing && playAt !== null && playClockAt > 0 && clock.rate > 0;
    let current = -1;
    let within = 0;
    const now = performance.now();
    if (running) {
      // A new run starts at phase zero. After that, advance by the rate that was
      // in force for the time since the last frame, so changing BPM or sync
      // changes the speed without moving the playhead.
      if (clockAt !== playClockAt) {
        clockAt = playClockAt;
        clockPos = 0;
        clockTime = now;
        clockRate = clock.rate;
      } else {
        clockPos += Math.max(0, (now - clockTime) / 1000) * clockRate;
        clockTime = now;
      }
      clockRate = clock.rate;
      const pos = clockPos;
      let tick = Math.floor(pos);
      // The same swing the host's gate uses: an odd step waits for its late
      // fraction before it counts as arrived.
      if (clock.swing > 0 && (tick & 1) === 1 && pos - tick < clock.swing) tick -= 1;
      current = ((tick + clock.shift) % clock.len + clock.len) % clock.len;
      within = pos - Math.floor(pos);
    } else {
      clockAt = 0;
      clockPos = 0;
      clockRate = 0;
    }

    const gap = 2;
    const cw = (w - gap * 15) / 16;
    for (let i = 0; i < 16; i++) {
      const x = i * (cw + gap);
      const open = (maskOf() >> i) & 1;
      const here = i === current;
      // Lit steps stay readable when stopped; the playing step is the one at
      // full strength, with its neighbour's glow subdued.
      g.fillStyle = open ? (here ? accent : withAlpha(accent, 0.62)) : here ? withAlpha(accent, 0.2) : well;
      g.fillRect(x, 1, cw, h - 2);
      if (!open) {
        g.strokeStyle = here ? withAlpha(accent, 0.8) : line;
        g.lineWidth = here ? 1.5 : 1;
        g.strokeRect(x + 0.5, 1.5, cw - 1, h - 3);
      }
      // Every fourth step is a beat, so the pattern can be read against the bar.
      if (i % 4 === 0) {
        g.fillStyle = withAlpha(accent, open ? 0.55 : 0.5);
        g.fillRect(x, h - 2, cw, 1);
      }
    }

    if (running && current >= 0) {
      // The playhead keeps moving inside the step instead of jumping from cell to
      // cell: the gate is a clock, not a row of lamps.
      const x = current * (cw + gap) + Math.max(0, Math.min(1, within)) * cw;
      g.save();
      g.strokeStyle = accent;
      g.lineWidth = 1.5;
      g.shadowColor = withAlpha(accent, 0.8);
      g.shadowBlur = 5;
      g.beginPath();
      g.moveTo(x, 0);
      g.lineTo(x, h);
      g.stroke();
      g.shadowBlur = 0;
      g.fillStyle = accent;
      g.beginPath();
      g.arc(x, 4, 2.2, 0, Math.PI * 2);
      g.fill();
      g.restore();
    }
  };

  /** The step under the pointer, 0..15. */
  const stepAt = (e: PointerEvent): number => {
    const r = canvas.getBoundingClientRect();
    const f = (e.clientX - r.left) / Math.max(1, r.width);
    return Math.max(0, Math.min(15, Math.floor(f * 16)));
  };

  /** Paint one step to `on`, or flip it when `on` is null. */
  const setStep = (step: number, on: boolean | null): void => {
    const bit = 1 << step;
    const was = maskOf();
    const next = on === null ? was ^ bit : on ? was | bit : was & ~bit;
    if (next === was) return;
    setMask(next & 0xffff);
    paint();
  };

  let dragOn: boolean | null = null;
  canvas.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    const step = stepAt(e);
    dragOn = ((maskOf() >> step) & 1) === 0;
    try {
      canvas.setPointerCapture(e.pointerId);
    } catch {
      // A refused capture just means the drag follows the pointer here.
    }
    setStep(step, dragOn);
  });
  canvas.addEventListener('pointermove', (e) => {
    if (dragOn === null) return;
    setStep(stepAt(e), dragOn);
  });
  const done = (): void => {
    if (dragOn === null) return;
    dragOn = null;
    commit('gate steps');
    // The Pattern row says Custom from now on, which is a rebuild.
    renderInstrumentEditor();
  };
  canvas.addEventListener('pointerup', done);
  canvas.addEventListener('pointercancel', done);
  new ResizeObserver(() => paint()).observe(canvas);
  gatePaints.add(paint);
  requestAnimationFrame(() => requestAnimationFrame(paint));
  wakeGateStrips();
}

/**
 * One route's curve: the source's own shape, scaled by the depth and sign of the
 * route. A modulation matrix row is a number in a range input; drawing the shape
 * it sends makes the row read as a connection rather than a list of fields.
 */
function drawModRouteCurve(canvas: HTMLCanvasElement, matrix: ModMatrix, route: ModRoute): void {
  const w = canvas.clientWidth;
  const h = canvas.clientHeight;
  if (w < 10 || h < 8) return;
  const dpr = Math.min(2, window.devicePixelRatio || 1);
  if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
    canvas.width = Math.round(w * dpr);
    canvas.height = Math.round(h * dpr);
  }
  const g = canvas.getContext('2d');
  if (!g) return;
  g.setTransform(dpr, 0, 0, dpr, 0, 0);
  const accent = themeColor('--accent');
  const line = themeColor('--line');
  const well = themeColor('--input-bg');
  g.fillStyle = well;
  g.fillRect(0, 0, w, h);

  const mid = h / 2;
  g.strokeStyle = withAlpha(line, 0.9);
  g.lineWidth = 1;
  g.setLineDash([2, 3]);
  g.beginPath();
  g.moveTo(0, Math.round(mid) + 0.5);
  g.lineTo(w, Math.round(mid) + 0.5);
  g.stroke();
  g.setLineDash([]);

  const source = route.src >= 0 ? matrix.sources[route.src] : undefined;
  const name = source ? MOD_SOURCES[route.src] ?? 'source' : 'no source';
  const dest =
    route.dest === MOD_PLUGIN_PARAM
      ? `Plugin · ${route.paramName ?? 'parameter'}`
      : MOD_DESTS[route.dest] ?? 'parameter';
  const sign = route.amount < 0 ? '−' : '+';
  canvas.title = `${name} → ${dest} · ${sign}${Math.abs(Math.round(route.amount * 100))}%`;

  // The source's shape over two cycles, in the source's own polarity. Each kind
  // has its own contour; a route's depth then turns it into the curve sent to
  // the destination.
  const shapeAt = (u: number): number => {
    if (!source) return 0;
    if (source.kind === 0 || source.kind === 1) {
      const v = waveAt(source.wave, u * 2);
      return source.bipolar ? v : (v + 1) / 2;
    }
    if (source.kind === 2) {
      const a = Math.max(0, source.a);
      const d = Math.max(0, source.d);
      const r = Math.max(0, source.r);
      const total = Math.max(0.001, a + d + 0.22 + r);
      const t = u * total;
      if (t < a) return t / Math.max(0.0001, a);
      if (t < a + d) return 1 - (1 - source.s) * ((t - a) / Math.max(0.0001, d));
      if (t < a + d + 0.22) return source.s;
      return source.s * (1 - (t - a - d - 0.22) / Math.max(0.0001, r));
    }
    if (source.kind === 3) {
      const step = Math.floor(u * 8);
      const hash = Math.sin((step + 1) * 127.1 + 311.7) * 43758.5453;
      const v = hash - Math.floor(hash);
      return source.bipolar ? v * 2 - 1 : v;
    }
    return source.bipolar ? u * 2 - 1 : u;
  };

  const amp = Math.max(-1, Math.min(1, route.amount));
  const pts: Array<[number, number]> = [];
  const steps = Math.max(24, Math.round(w));
  for (let i = 0; i <= steps; i++) {
    const u = i / steps;
    const v = Math.max(-1, Math.min(1, shapeAt(u) * amp));
    pts.push([u * w, mid - v * (h / 2 - 3)]);
  }

  // A filled bed behind the line gives the row a direction at a glance: above
  // the dashed zero line is positive movement, below it is negative.
  g.beginPath();
  g.moveTo(0, mid);
  for (const [x, y] of pts) g.lineTo(x, y);
  g.lineTo(w, mid);
  g.closePath();
  g.fillStyle = withAlpha(accent, 0.12);
  g.fill();

  g.beginPath();
  g.moveTo(pts[0]![0], pts[0]![1]);
  for (let i = 1; i < pts.length; i++) {
    // A quadratic through the midpoints keeps the trace curved instead of a
    // chain of straight segments, while still passing through the shape.
    const [px, py] = pts[i - 1]!;
    const [x, y] = pts[i]!;
    g.quadraticCurveTo(px, py, (px + x) / 2, (py + y) / 2);
  }
  const last = pts[pts.length - 1]!;
  g.lineTo(last[0], last[1]);
  g.strokeStyle = accent;
  g.lineWidth = 1.35;
  g.lineJoin = 'round';
  g.shadowColor = withAlpha(accent, 0.4);
  g.shadowBlur = 4;
  g.stroke();
  g.shadowBlur = 0;
}

/** The matrix's destination name in the loaded instrument's own language. The
 *  six vector slots are one wire order for every figure, but a Kepler polygon
 *  count and a sincos cathetus should not both read "shape 2". */
function modDestLabel(dest: number, inst: Instrument): string {
  if (dest >= MOD_VECTOR_SHAPE && dest < MOD_VECTOR_SHAPE + 6) {
    const shape = inst.vector?.shape ?? 0;
    const label = VECTOR_SHAPES[shape]?.params[dest - MOD_VECTOR_SHAPE]?.label;
    return `Shape · ${label ?? `control ${dest - MOD_VECTOR_SHAPE + 1}`}`;
  }
  if (dest === MOD_PLUGIN_PARAM) return 'Plugin parameter';
  return MOD_DESTS[dest] ?? 'parameter';
}

/**
 * One card in the instrument inspector's chain. The head carries the device
 * name and, when the card is an insert effect (`index` given), the arrows that
 * reorder it and the cross that removes it.
 */
function deviceCard(
  title: string,
  sub: string,
  index?: number,
  icon?: DeviceIcon,
  /** The chain devices' power switch: out of the signal path, or back in. */
  power?: { active: boolean; toggle: () => void },
): { card: HTMLElement; body: HTMLElement } {
  const card = div('device');
  const head = div('device-head');
  // The icon says what the card is before its name is read, so a chain of five
  // cards can be scanned by shape.
  if (icon) head.appendChild(svgGlyph(DEVICE_ICONS[icon], 'device-icon'));
  const name = document.createElement('span');
  name.className = 'device-name';
  name.textContent = title;
  head.appendChild(name);
  if (sub) {
    const s = document.createElement('span');
    s.className = 'device-sub';
    s.textContent = sub;
    head.appendChild(s);
  }
  head.appendChild(div('grow'));
  if (index !== undefined && power) {
    const sw = button('⏻', 'dev-btn');
    sw.title = power.active
      ? 'Deactivate: take this device out of the signal path. It keeps its settings and its automation, and stops costing any CPU'
      : 'Activate: put this device back in the signal path, as it left';
    sw.classList.toggle('dev-power-off', !power.active);
    sw.onclick = power.toggle;
    head.appendChild(sw);
  }
  if (index !== undefined) {
    const up = button('↑', 'dev-btn');
    up.title = 'Move this device earlier in the chain';
    up.disabled = index === 0;
    up.onclick = () => void moveFx(index, -1);
    const dn = button('↓', 'dev-btn');
    dn.title = 'Move this device later in the chain';
    dn.onclick = () => void moveFx(index, 1);
    const rm = button('×', 'dev-btn');
    rm.title = 'Remove this device from the chain';
    rm.onclick = () => void removeFx(index);
    head.append(up, dn, rm);
  }
  const body = div('device-body');
  card.append(head, body);
  return { card, body };
}

/**
 * What a sidechain's key is, in the words the chain shows: a channel by its
 * number and name, a return bus by its own name, or the master.
 */
function keyLabel(key: number, self = -1): string {
  if (key < 0) return 'no key';
  if (key < KEY_RETURN_BASE) {
    const hex = key.toString(16).toUpperCase().padStart(2, '0');
    if (key === self) return `${hex} this channel`;
    const inst = state.song.instruments[key];
    return inst ? `${hex} ${inst.name}` : hex;
  }
  if (key < KEY_MASTER) {
    const bus = state.song.returns?.[key - KEY_RETURN_BASE];
    const letter = 'ABCD'[key - KEY_RETURN_BASE] ?? '?';
    return bus?.name?.trim() || `Return ${letter}`;
  }
  return 'Master';
}

/**
 * The sidechain card: which key it follows, and the ducker itself. The key list
 * is every channel but this one, the four return buses and the master — the
 * engine's tree, which is what a key can be taken from.
 */
function sidechainSection(body: HTMLElement, dev: FxDevice, self: number): void {
  const options: Array<[string, string]> = [[String(KEY_NONE), 'No key']];
  state.song.instruments.forEach((_, i) => {
    // Keying a channel from itself would only duck it against its own level.
    if (i === self) return;
    options.push([String(i), keyLabel(i)]);
  });
  for (let r = 0; r < 4; r++) {
    options.push([String(keyOfReturn(r)), keyLabel(keyOfReturn(r))]);
  }
  options.push([String(KEY_MASTER), 'Master']);
  selectRow(body, 'Key', options, String(Math.max(KEY_NONE, Math.round(dev.key))), (v) => {
    dev.key = Number(v);
    pushChain();
    commit('sidechain key');
    renderInstrumentEditor();
    setStatus(
      dev.key < 0
        ? 'Sidechain has no key — it passes the channel through'
        : `Sidechain keyed from ${keyLabel(dev.key, self)}`,
    );
  });
  // The duck's own response, drawn: threshold and depth are dragged on it, so
  // two sliders become one picture.
  duckWidget(
    body,
    {
      get thresh() {
        return dev.thresh;
      },
      set thresh(v: number) {
        dev.thresh = v;
      },
      get depth() {
        return dev.duckDepth;
      },
      set depth(v: number) {
        dev.duckDepth = v;
      },
      attack: dev.attack,
      release: dev.release,
    },
    () => pushChain(),
    () => commit('sidechain duck'),
  );
  slider(body, 'Attack', dev.attack * 1000, 0.2, 200, 0.1, (v) => `${v.toFixed(1)} ms`, (v) => {
    dev.attack = v / 1000;
    pushChain();
  });
  slider(body, 'Release', dev.release * 1000, 2, 2000, 1, (v) => (v < 1000 ? `${Math.round(v)} ms` : `${(v / 1000).toFixed(2)} s`), (v) => {
    dev.release = v / 1000;
    pushChain();
  });
  const note = div('tune-info');
  note.innerHTML =
    '<div class="dim">ducks this channel by the key’s own output: another channel, a return bus or the master. The key is read one audio block behind, so it reacts within about 10 ms of the source</div>';
  body.appendChild(note);
}

/** The insert chain of the instrument on screen. */
function fxChain(): FxDevice[] {
  return chainOf(state.song.instruments[state.instrument]);
}

/**
 * Send the edited chain to both engines. A knob move is meant to be heard on the
 * note that is already sounding, so each engine re-filters the voices of this
 * instrument in place; notes not started yet pick it up from the next note-on.
 */
function pushChain(): void {
  const inst = state.song.instruments[state.instrument];
  if (!inst) return;
  // The tempo goes with it: an kijambiya's sweep and gate lock to the song, so a
  // tempo change has to reach the stages that are already sounding.
  const chain = filterChain(inst, null, state.song.bpm);
  nativeEngine.setChain(
    state.instrument,
    chain,
    voiceModel(inst),
    ampSpec(inst),
    inst.smpLfo ?? null,
    inst.vector ?? null,
  );
  syncInserts(state.instrument);
  // The Load panel is an explanation of this chain; refresh it with the edit.
  cpuPanel?.render();
}

/**
 * Tell the host which plugins sit in this instrument's insert slots. Slots are
 * filled in chain order, so reordering the chain moves the plugins with it; the
 * host only loads what actually changed.
 */
function syncInserts(instIndex: number, skipVst2 = false): void {
  const chain = chainOf(state.song.instruments[instIndex]);
  const devices = chain.filter((d) => d.kind === 'plugin');
  // A deactivated device sends an empty id, which clears its slot: the host
  // drops the plugin, so it cannot cost CPU or add its latency. The slot is
  // still that device's — every other plugin keeps the slot it had — so parking
  // one never reloads the rest of the chain. `skipVst2` is for a refused
  // Wine switch on the native host, which cannot load Windows VST2 DLLs.
  const ids = devices.map((d) =>
    d.active === false || (skipVst2 && d.pluginId?.startsWith('vst2:'))
      ? ''
      : d.pluginId ?? '',
  );
  const bypass = devices.map((d) => (d.active === false ? false : !d.on));
  // A parked device's patch goes back with it, so it returns on its own sound.
  const patches = devices.map((d) => d.pluginState);
  // Two inserts of one plugin have the same id, so the id array alone cannot
  // say that a reorder swapped them. The instance ids make that visible to the
  // host layer, which forces the two slots to reload in their new order.
  const uids = devices.map((d) => d.uid ?? '');
  // A project may carry patches that were never read this session; remember
  // them too, so an undo after the first reorder can still restore them.
  for (const device of devices) {
    if (device.pluginState) rememberInsertPatch(device, device.pluginState);
  }
  nativeEngine.syncInserts(instIndex, ids, bypass, patches, uids);
}

/** After a song is replaced (undo, project load, demo), every chain is resent. */
function pushAllChains(skipVst2 = false): void {
  // A restored song can point at different plugins in the same slots.
  invalidateModParams();
  state.song.instruments.forEach((inst, i) => {
    const chain = filterChain(inst, null, state.song.bpm);
    nativeEngine.setChain(i, chain, voiceModel(inst), ampSpec(inst), inst.smpLfo ?? null, inst.vector ?? null);
    syncInserts(i, skipVst2);
  });
}

function addFx(kind: FxKind): void {
  // A plugin insert is picked from the machine's installed effects, which is a
  // different flow from adding one of ours.
  if (kind === 'plugin') {
    openPluginLoader(true);
    return;
  }
  // Any device can be added again: two filters in a row is a chain, and the
  // second one processes the first one's output.
  fxChain().push(makeDevice(kind));
  pushChain();
  commit('add device');
  renderInstrumentEditor();
  setStatus(`Added ${fxName(kind)} after the last device`);
}

async function removeFx(index: number): Promise<void> {
  if (fxMoveBusy) return;
  const inst = state.instrument;
  const chain = fxChain();
  const device = chain[index];
  if (!device) return;
  const after = chain.slice();
  after.splice(index, 1);
  fxMoveBusy = true;
  try {
    // A removed plugin closes the gap for every plugin after it. Their host
    // slots change even though their cards did not move, so their patches have
    // to be read before the chain is sent.
    if (pluginSlotsChange(chain, after)) {
      setStatus('Saving insert settings before removing…');
      if (!(await captureInsertStates(inst, chain))) {
        setStatus('Could not save the insert’s settings — it was not removed');
        return;
      }
    }
    if (fxChain() !== chain || chain[index] !== device) return;
    chain.splice(index, 1);
    invalidateModParams(inst);
    pushChain();
    commit('remove device');
    renderInstrumentEditor();
    setStatus(`${fxName(device.kind)} removed`);
  } finally {
    fxMoveBusy = false;
  }
}

function routesToInsert(inst: number, device: FxDevice, slot: number): ModRoute[] {
  return (state.song.instruments[inst]?.mod?.routes ?? []).filter((route) => {
    if (route.dest !== MOD_PLUGIN_PARAM || route.param === undefined) return false;
    if (route.fxUid && device.uid) return route.fxUid === device.uid;
    if (route.fxUid) return false;
    if (route.fx !== undefined) return route.fx === slot;
    return route.fxPlugin === device.pluginId;
  });
}

/** Pause the host-side movement for one insert and put its routed parameters
 *  back on their base values. The caller has stopped the matrix tick, so no
 *  new frame can race these writes; the final one the host sees is the base. */
async function restoreInsertRouteBases(
  inst: number,
  slot: number,
  routes: ModRoute[],
): Promise<void> {
  const choices = modParamCache.get(inst) ?? [];
  for (const route of routes) {
    if (route.param === undefined) continue;
    const base = route.paramBase ?? findModParamChoice(choices, route)?.param.value;
    if (base === undefined) continue;
    await nativeEngine.setPluginParam(inst, route.param, base, slot);
  }
}

/**
 * Take a device out of the signal path, or put it back. This is not the On
 * switch: a deactivated device leaves the chain entirely, and a hosted effect's
 * slot is cleared, so the host unloads the plugin and neither its CPU nor its
 * latency can reach the audio. What stays is everything the device *is* — its
 * place in the chain, every setting, and the lanes that drive this instrument —
 * so it comes back exactly as it left.
 */
async function setDeviceActive(index: number, active: boolean): Promise<void> {
  const chain = fxChain();
  const device = chain[index];
  if (!device) return;
  if ((device.active !== false) === active) return;
  const inst = state.instrument;
  const name = device.kind === 'plugin' ? device.pluginName || 'Plugin' : fxName(device.kind);
  let pausedMod = false;
  try {
    if (!active && device.kind === 'plugin' && device.pluginId && nativeEngine.connected) {
      const slot = insertSlotOf(chain, index);
      const routes = routesToInsert(inst, device, slot);
      // A parameter route keeps the knob where its last frame left it. Parking
      // the plugin must not save that frame as the patch: stop the tick and
      // write the bases first, so a later activation comes back on the sound
      // the route was built from, not on a value the LFO happened to hit.
      if (routes.length > 0) {
        if (engine.playing) {
          stopPluginMod();
          pausedMod = true;
        }
        await restoreInsertRouteBases(inst, slot, routes);
      }
      // Read the patch before the slot is cleared: the host drops the plugin
      // when its slot empties, and a device that came back on the plugin's
      // defaults would not be the device the project had.
      const patch = await nativeEngine.getState(inst, 4000, true, slot);
      if (patch) rememberInsertPatch(device, patch);
      // The await can outlive an undo or a project load: only a device still in
      // this chain is touched.
      if (chainOf(state.song.instruments[inst])[index] !== device) return;
    }
    device.active = active;
    if (device.kind === 'plugin') invalidateModParams(inst);
    pushChain();
    commit(active ? 'activate device' : 'deactivate device');
    renderInstrumentEditor();
    setStatus(
      active
        ? `${name} back in the signal path`
        : `${name} deactivated — out of the chain, settings and automation kept`,
    );
  } finally {
    // Resume the other inserts' routes, and this one's once its slot is empty
    // (it has no choices until it comes back).
    if (pausedMod && engine.playing) startPluginMod();
  }
}

/** Plugin state is held on the host, not in the song. An insert that changes
 *  slot is unloaded and reloaded there, so its patch has to be read while the
 *  current slot still holds it or the move brings it back on its defaults.
 *  False when even a saved patch is missing: the caller leaves the chain
 *  alone rather than silently resetting an effect. */
async function captureInsertStates(inst: number, chain: FxDevice[]): Promise<boolean> {
  if (!nativeEngine.connected) return true;
  let complete = true;
  await Promise.all(
    chain.map(async (device, at) => {
      if (device.kind !== 'plugin' || !device.pluginId || device.active === false) return;
      const patch = await nativeEngine.getState(inst, 4000, true, insertSlotOf(chain, at));
      // A failure is never complete, even when an older saved blob exists: the
      // reorder is about to unload the live effect, and restoring the older
      // patch would silently discard edits made since it was captured.
      if (patch) rememberInsertPatch(device, patch);
      else complete = false;
    }),
  );
  return complete;
}

/** Would this chain edit put any plugin in a different insert slot? */
function pluginSlotsChange(before: FxDevice[], after: FxDevice[]): boolean {
  const was = before.filter((d) => d.kind === 'plugin');
  const now = after.filter((d) => d.kind === 'plugin');
  return was.some((d, at) => d !== now[at]);
}

/** One reorder at a time: reading a patch takes a host round trip, and a second
 *  click while the chain is being captured would move a slot whose patch has
 *  not come back yet. */
let fxMoveBusy = false;

async function moveFx(index: number, delta: number): Promise<void> {
  if (fxMoveBusy) return;
  const inst = state.instrument;
  const chain = fxChain();
  const device = chain[index];
  const target = index + delta;
  if (!device || target < 0 || target >= chain.length) return;
  // Only a move past another plugin changes any insert slot. Moving a scope or
  // filter around does not need a host round trip or a reload.
  const reordered = chain.slice();
  if (!moveDevice(reordered, index, target)) return;
  const slotsChange = pluginSlotsChange(chain, reordered);
  fxMoveBusy = true;
  try {
    if (slotsChange) {
      setStatus('Saving insert settings before the move…');
      if (!(await captureInsertStates(inst, chain))) {
        setStatus('Could not save the insert’s settings — the chain was not moved');
        return;
      }
    }
    // The host round trip gives undo, a project load or another edit time to
    // replace the chain. Only move the device this click started on.
    if (fxChain() !== chain || chain[index] !== device) return;
    if (!moveDevice(chain, index, target)) return;
    // A route follows its insert instance; the cached slot has to be re-read
    // after the chain order changes.
    invalidateModParams(inst);
    pushChain();
    commit('move device', true);
    renderInstrumentEditor();
    setStatus(`Device moved to position ${target + 1}`);
  } finally {
    fxMoveBusy = false;
  }
}

/* ------------------------------------------------------------------ samples */

/**
 * The context samples are decoded in. It is never started and nothing is ever
 * built on it: `decodeAudioData` is the browser's format reader, and this is
 * the cheapest way to borrow it once for the whole session.
 */
let decoder: AudioContext | null = null;
function decodeContext(): AudioContext {
  decoder ??= new AudioContext();
  return decoder;
}

/** Pick an audio file and add it to the instrument as a new zone. */
function addSampleZone(instIndex: number): void {
  const input = document.createElement('input');
  input.type = 'file';
  input.accept = 'audio/*,.wav,.aif,.aiff,.mp3,.flac,.ogg';
  input.onchange = () => {
    const file = input.files?.[0];
    if (!file) return;
    void (async () => {
      setStatus(`Decoding ${file.name}…`);
      try {
        // A context that is never started, here only to decode: it keeps one
        // sample rate for the whole session and lets the browser's resampler do
        // the format work. The host is handed the frames already decoded.
        const buffer = await decodeContext().decodeAudioData(await file.arrayBuffer());
        const sample = sampleFromAudioBuffer(file.name.replace(/\.[^.]+$/, ''), buffer);
        const inst = state.song.instruments[instIndex];
        if (!inst) return;
        const id = newSampleId();
        state.song.samples = { ...(state.song.samples ?? {}), [id]: sample };
        inst.source = 'sample';
        // A new zone answers the whole keyboard, rooted two octaves up.
        const zone = makeZone(id, 24, 0, Math.max(1, state.song.tuning.divisions * 8));
        zone.loop.end = sampleFrames(sample);
        inst.zones = [...(inst.zones ?? []), zone];
        commit('load sample');
        engine.sendSongState(state.song);
        renderInstrumentEditor();
        setStatus(`Loaded ${sample.name}: ${sampleFrames(sample)} frames at ${sample.rate} Hz`);
      } catch (err) {
        console.error(err);
        setStatus(`Could not decode ${file.name}`);
      }
    })();
  };
  input.click();
}

/** Copy a time range out of a decoded take. An AudioBuffer has no slice, so the
 *  punch trim builds the shorter buffer the clip actually owns. */
function sliceAudioBuffer(buffer: AudioBuffer, startSeconds: number, seconds: number): AudioBuffer {
  const sr = buffer.sampleRate;
  const start = Math.max(0, Math.min(buffer.length, Math.round(startSeconds * sr)));
  const length = Math.max(1, Math.min(buffer.length - start, Math.round(seconds * sr)));
  const out = decodeContext().createBuffer(buffer.numberOfChannels, length, sr);
  for (let ch = 0; ch < buffer.numberOfChannels; ch++) {
    out.copyToChannel(buffer.getChannelData(ch).subarray(start, start + length), ch);
  }
  return out;
}

/** Add a sample to the selected instrument without replacing its zones; this is
 *  what a take or an imported file needs before a clip can name it. */
function addClipSample(name: string, buffer: AudioBuffer): string | null {
  const selected = state.song.instruments[state.instrument];
  if (!selected) return null;
  const sample = sampleFromAudioBuffer(name, buffer);
  const id = newSampleId();
  state.song.samples = { ...(state.song.samples ?? {}), [id]: sample };
  // A clip needs an instrument zone to borrow its filter, pan and level. Prefer
  // an instrument that already plays samples; if the selected one is a synth,
  // make a dedicated sample instrument so adding a take never changes the sound
  // of the instrument being edited.
  let target = state.song.instruments.find((i) => i.source === 'sample' && !i.plugin);
  if (!target) {
    target = {
      ...selected,
      name: 'Audio',
      source: 'sample',
      plugin: undefined,
      pluginState: undefined,
      zones: [],
      fx: [],
    };
    state.song.instruments.push(target);
  }
  const zone = makeZone(id, 24, 0, Math.max(1, state.song.tuning.divisions * 8));
  zone.loop.end = sampleFrames(sample);
  target.zones = [...(target.zones ?? []), zone];
  return id;
}

interface AudioTake {
  rec: MediaRecorder;
  stream: MediaStream;
  track: number;
  done: Promise<void>;
}
let audioTake: AudioTake | null = null;

/** Start or stop a microphone take. The second call resolves once the first
 *  has been decoded and placed, so the status line can tell the truth. */
async function recordAudioTake(track: number): Promise<boolean> {
  if (audioTake) {
    audioTake.rec.stop();
    await audioTake.done;
    return true;
  }
  if (!navigator.mediaDevices?.getUserMedia || typeof MediaRecorder === 'undefined') {
    setStatus('This webview has no microphone recording — use Import audio instead');
    return false;
  }
  const cursorRow = orderStartRow(state.song, state.orderIndex) + view.cursor.row;
  const laneAtStart = state.song.audioTracks?.[track];
  if (laneAtStart?.punch && cursorRow >= laneAtStart.punchOut) {
    setStatus(`Punch is on: move the cursor before row ${laneAtStart.punchOut}`);
    return false;
  }
  const startedAtRow = cursorRow;
  let stream: MediaStream;
  try {
    stream = await navigator.mediaDevices.getUserMedia({ audio: true });
  } catch (err) {
    console.warn(err);
    setStatus('Microphone permission was refused; use Import audio instead');
    return false;
  }
  const chunks: Blob[] = [];
  const rec = new MediaRecorder(stream);
  let resolveDone: () => void = () => {};
  const done = new Promise<void>((resolve) => (resolveDone = resolve));
  rec.ondataavailable = (e) => {
    if (e.data.size) chunks.push(e.data);
  };
  rec.onstop = () => {
    void (async () => {
      for (const t of stream.getTracks()) t.stop();
      try {
        const blob = new Blob(chunks, { type: rec.mimeType || 'audio/webm' });
        let buffer = await decodeContext().decodeAudioData(await blob.arrayBuffer());
        const lane = state.song.audioTracks?.[track];
        const row = lane?.punch ? Math.max(startedAtRow, lane.punchIn) : startedAtRow;
        const rows = Math.max(1, Math.round(buffer.duration / rowSeconds(state.song, startedAtRow)));
        const punched = lane?.punch ? Math.max(1, Math.min(rows, lane.punchOut - row)) : rows;
        // Punch is a trim of the captured take, not a placement guard: drop the
        // pre-roll and everything after punch-out, following the tempo map.
        let seconds = 0;
        for (let r = startedAtRow; r < row; r++) seconds += rowSeconds(state.song, r);
        let keep = 0;
        for (let r = row; r < row + punched; r++) keep += rowSeconds(state.song, r);
        if (lane?.punch && (row > startedAtRow || punched < rows)) {
          buffer = sliceAudioBuffer(buffer, seconds, keep);
        }
        const id = addClipSample(`Take ${new Date().toLocaleTimeString()}`, buffer);
        if (id) {
          const target = laneForClip(row, punched, track);
          state.song.clips = [...(state.song.clips ?? []), {
            sampleId: id,
            row,
            rows: punched,
            gain: 0.9,
            track: target,
            mode: 'resample',
            stretch: 1,
            pitch: 0,
            fadeIn: 0,
            fadeOut: 0,
          }];
          commit('record audio');
          engine.sendSongState(state.song);
          renderInstrumentList();
          setStatus(`Recorded ${punched} rows into audio ${target + 1}`);
        }
      } catch (err) {
        console.error(err);
        setStatus('The take could not be decoded');
      } finally {
        audioTake = null;
        resolveDone();
      }
    })();
  };
  rec.start(100);
  // Punch should capture the transport's own time, not wall-clock time from a
  // later button press. If the transport is stopped, start it at the cursor so
  // the pre-roll and punch rows below line up with the take.
  if (laneAtStart?.punch && playAt === null) void startPlayback();
  audioTake = { rec, stream, track, done };
  const lane = state.song.audioTracks?.[track];
  setStatus(`Recording into audio ${track + 1}${lane?.punch ? ` between rows ${lane.punchIn + 1}–${lane.punchOut}` : ''} — click Record take again to stop`);
  return false;
}

/** Pick a file and put it on an audio lane at the cursor. */
function importAudioTake(track: number): void {
  const input = document.createElement('input');
  input.type = 'file';
  input.accept = 'audio/*,.wav,.aif,.aiff,.mp3,.flac,.ogg';
  input.onchange = () => {
    const file = input.files?.[0];
    if (!file) return;
    void (async () => {
      setStatus(`Decoding ${file.name}…`);
      try {
        const buffer = await decodeContext().decodeAudioData(await file.arrayBuffer());
        const id = addClipSample(file.name.replace(/\.[^.]+$/, ''), buffer);
        if (!id) return;
        const rows = Math.max(1, Math.round(buffer.duration / rowSeconds(state.song, view.cursor.row)));
        const lane = laneForClip(view.cursor.row, rows, track);
        const row = orderStartRow(state.song, state.orderIndex) + view.cursor.row;
        state.song.clips = [...(state.song.clips ?? []), {
          sampleId: id,
          row,
          rows,
          gain: 0.9,
          track: lane,
          mode: 'resample',
          stretch: 1,
          pitch: 0,
        }];
        commit('import audio');
        engine.sendSongState(state.song);
        renderInstrumentList();
        renderInstrumentEditor();
        setStatus(`Imported ${file.name}`);
      } catch (err) {
        console.error(err);
        setStatus(`Could not decode ${file.name}`);
      }
    })();
  };
  input.click();
}

/** Put the selected instrument's first sample on an audio lane. */
/** Put an overlapping clip on the other lane, where it can crossfade with the
 *  one already there instead of replacing it. A fully occupied timeline keeps
 *  the preferred lane and lets the newest clip win. */
function laneForClip(row: number, rows: number, preferred: number): number {
  const laneCount = Math.max(1, state.song.audioTracks?.length ?? 1);
  const clips = state.song.clips ?? [];
  const busy = (lane: number) =>
    clips.some((c) => (c.track ?? 0) === lane && c.row < row + rows && c.row + Math.max(1, c.rows) > row);
  const pref = Math.max(0, Math.min(laneCount - 1, preferred));
  if (!busy(pref)) return pref;
  for (let lane = 0; lane < laneCount; lane++) {
    if (!busy(lane)) return lane;
  }
  return pref;
}

function addAudioClipAtCursor(track: number): void {
  const selectedInst = state.song.instruments[state.instrument];
  const sampleId =
    selectedInst?.zones?.find((z) => z.sampleId && !z.mute)?.sampleId ??
    Object.keys(state.song.samples ?? {})[0];
  if (!sampleId) {
    setStatus('No samples yet — record or import a take first');
    return;
  }
  const row = orderStartRow(state.song, state.orderIndex) + view.cursor.row;
  const lane = laneForClip(row, 8, track);
  state.song.clips = [...(state.song.clips ?? []), {
    sampleId,
    row,
    rows: 8,
    gain: 0.9,
    track: lane,
    mode: 'resample',
    stretch: 1,
    pitch: 0,
  }];
  commit('add audio clip');
  engine.sendSongState(state.song);
  setStatus(`Added a clip on audio ${lane + 1} at row ${row + 1}`);
}

function removeAudioClip(index: number): void {
  const clip = state.song.clips?.[index];
  if (!clip) return;
  // Removing a frozen clip through Studio or the arranger is an unfreeze, not
  // a way to leave the source suspended with no audio. The owner is found by
  // sample, so a clip moved across lanes still restores the right track.
  const frozenTrack = frozenTrackForClip(state.song, clip);
  if (frozenTrack >= 0) {
    unfreezeTrack(frozenTrack);
    return;
  }
  state.song.clips = (state.song.clips ?? []).filter((_, i) => i !== index);
  commit('remove audio clip');
  engine.sendSongState(state.song);
}

/* --------------------------------------------------------------------- freeze */

let freezeBusy = false;

/** The clean sampler instrument every frozen clip plays through. */
function frozenAudioInstrument(song: Song): number {
  const at = song.instruments.findIndex(
    (inst) => inst.frozen === true && inst.source === 'sample' && !inst.plugin && !(inst.fx?.length),
  );
  if (at >= 0) return at;
  // A clean sampler: no zones, no inserts, and no plugin that a frozen clip
  // could accidentally inherit from a track.
  const inst = {
    ...defaultInstrument(),
    name: 'Frozen audio',
    frozen: true,
    source: 'sample' as const,
    plugin: undefined,
    pluginState: undefined,
    zones: [],
    fx: [],
    gain: 1,
    pan: 0.5,
  };
  song.instruments.push(inst);
  return song.instruments.length - 1;
}

/**
 * Commit one track to audio. The render is the same offline bounce the export
 * path uses, but without the master fader, because the frozen clip is still
 * summed through the live master. Sends stay open so the frozen track keeps the
 * space it had in the mix. The source track is muted rather than removed, and
 * the whole operation is one undo step.
 */
/// Drop zones no current clip uses. Unfreeze removes the zone it made, but a
/// song saved before that cleanup can still hold a stale one; keeping it would
/// make the next freeze pick an old sample instead of its own.
function pruneFrozenZones(song: Song, alsoDrop?: string): void {
  const live = new Set((song.clips ?? []).map((clip) => clip.sampleId));
  for (const inst of song.instruments) {
    if (inst.frozen !== true || inst.source !== 'sample') continue;
    inst.zones = (inst.zones ?? []).filter(
      (zone) => zone.sampleId !== alsoDrop && live.has(zone.sampleId),
    );
  }
}

async function freezeTrack(index: number): Promise<boolean> {
  const song = state.song;
  const track = song.tracks[index];
  if (!track) return false;
  if (track.freeze) {
    unfreezeTrack(index);
    return true;
  }
  if (freezeBusy) return false;
  const lane = chooseFreezeLane(song);
  if (lane === null) {
    setStatus('Freeze needs an empty audio lane — move or remove its clips first');
    return false;
  }
  freezeBusy = true;
  setStatus(`Freezing ${track.name}…`);
  try {
    const bounced = await bounceWav(index, { master: 1, keepSends: true, keepTrackGain: false }, song);
    if (!bounced) return false;
    if (state.song !== song || song.tracks[index] !== track) {
      setStatus('The song changed while it was freezing — nothing was committed');
      return false;
    }
    const buffer = await decodeContext().decodeAudioData(await bounced.blob.arrayBuffer());
    if (state.song !== song || song.tracks[index] !== track) {
      setStatus('The song changed while it was freezing — nothing was committed');
      return false;
    }
    // Another clip could have landed on the chosen lane during the render.
    if (chooseFreezeLane(song) !== lane) {
      setStatus('An audio lane filled while it was freezing — nothing was committed');
      return false;
    }
    const sample = sampleFromAudioBuffer(`${track.name} frozen`, buffer);
    const sampleId = newSampleId();
    song.samples = { ...(song.samples ?? {}), [sampleId]: sample };
    pruneFrozenZones(song);
    const instrument = frozenAudioInstrument(song);
    const target = song.instruments[instrument]!;
    const zone = makeZone(sampleId, 24, 0, Math.max(1, song.tuning.divisions * 8));
    zone.loop.end = sampleFrames(sample);
    target.zones = [...(target.zones ?? []), zone];

    const rows = rowsForSeconds(song, buffer.duration);
    const audioLane = song.audioTracks?.[lane];
    if (!audioLane) {
      setStatus('That audio lane disappeared — nothing was committed');
      return false;
    }
    // A plugin only costs CPU while its instrument slot renders. Every
    // instrument this track had to itself is faded out, which makes the host
    // skip the slot entirely; unfreeze puts the saved gain back. A shared
    // instrument stays live because another track still needs it.
    const suspended = exclusiveTrackInstruments(song, index).map((id) => ({
      instrument: id,
      gain: song.instruments[id]!.gain,
    }));
    for (const item of suspended) song.instruments[item.instrument]!.gain = 0;
    track.freeze = {
      lane,
      sampleId,
      instrument,
      row: 0,
      rows,
      laneGain: audioLane.gain,
      laneMute: Boolean(audioLane.mute),
      wasMuted: Boolean(track.mute),
      suspended,
    };
    track.mute = true;
    // The WAV was rendered with the track fader at unity, so the audio lane is
    // the source strip's fader from now on.
    audioLane.gain = Math.max(0, Math.min(1, track.gain));
    audioLane.mute = false;
    audioLane.freezeOf = index;
    song.clips = [
      ...(song.clips ?? []),
      { sampleId, row: 0, rows, gain: 1, track: lane, mode: 'resample', stretch: 1, pitch: 0 },
    ];
    commit(`freeze ${track.name}`);
    engine.sendSongState(song);
    refreshSongUI();
    setStatus(`Froze ${track.name} to audio ${lane + 1} — ${rows} rows, source muted`);
    return true;
  } catch (err) {
    console.error(err);
    setStatus(`Freeze failed: ${err instanceof Error ? err.message : String(err)}`);
    return false;
  } finally {
    freezeBusy = false;
    cpuPanel?.render();
  }
}

function unfreezeTrack(index: number): void {
  const song = state.song;
  const track = song.tracks[index];
  const frozen = track?.freeze;
  if (!track || !frozen) return;
  // The zone is the clip's voice. Leaving it in the shared sampler makes a
  // later freeze choose it as the nearest zone, so remove this one now. The
  // saved instrument id also cleans a zone made before the role marker existed.
  const frozenInstrument = song.instruments[frozen.instrument];
  if (frozenInstrument) {
    frozenInstrument.zones = (frozenInstrument.zones ?? []).filter(
      (zone) => zone.sampleId !== frozen.sampleId,
    );
  }
  pruneFrozenZones(song, frozen.sampleId);
  song.clips = (song.clips ?? []).filter((clip) => clip.sampleId !== frozen.sampleId);
  // Restore the lane that was frozen, even when a hand-edited file lost its
  // freezeOf marker. Then clear the marker from every lane, so a copy or a
  // moved clip cannot leave a stale freezeOf behind.
  const frozenLane = song.audioTracks?.[frozen.lane];
  if (frozenLane) {
    frozenLane.gain = frozen.laneGain;
    frozenLane.mute = frozen.laneMute;
  }
  for (const lane of song.audioTracks ?? []) {
    if (lane.freezeOf === index) delete lane.freezeOf;
  }
  for (const item of frozen.suspended ?? []) {
    const suspended = song.instruments[item.instrument];
    if (suspended) suspended.gain = item.gain;
  }
  track.mute = frozen.wasMuted;
  track.freeze = undefined;
  commit(`unfreeze ${track.name}`);
  engine.sendSongState(song);
  refreshSongUI();
  setStatus(`Unfroze ${track.name} — its notes and plugin chain are live again`);
}


/** Play a zone at its root degree, through the instrument and its chain. */
/**
 * Sound a wheel shape at the root the cursor would build it on, with the voicing
 * the writer is set to — so what is heard is what a click would write, not the
 * shape in some other inversion.
 */
function auditionChord(shape: ChordShape, root: number, record: boolean): void {
  const t = state.song.tuning;
  const inst = state.song.instruments[state.instrument];
  if (!inst) return;
  // A plugin only sounds inside the host, and an instrument set to one has no
  // sample or oscillator of its own. Say what is missing rather than leaving
  // the wheel silent.
  if (inst.plugin && !nativeEngine.connected) {
    setStatus(`Chord ${shape.name}: ${inst.name} is a plugin — the audio host is not connected`);
    return;
  }
  const degrees = voiceDegrees(t, root, voicedCents(t, root, shape, state.chordWrite));
  engine.chordOn(
    degrees.map((d) => hzOf(t, d)),
    state.instrument,
    inst,
    0.85,
  );
  if (record && recordHover) recordHoveredChord(shape, root);
}

/**
 * Sound a held set of keys together on the audition voices — Snail Keys' Hold
 * latch, up to four degrees at once, so resting on or clicking another key
 * adds it to the group instead of releasing the keys already held. The set is
 * also the chord Selection that Return writes to the pattern at the cursor.
 */
function auditionHeldNotes(degrees: number[], fresh: number | null): void {
  if (degrees.length === 0) {
    engine.chordOff(state.instrument);
    return;
  }
  const t = state.song.tuning;
  const inst = state.song.instruments[state.instrument];
  if (!inst) return;
  if (inst.plugin && !nativeEngine.connected) {
    setStatus(`${inst.name} is a plugin — the audio host is not connected`);
    return;
  }
  engine.chordOn(
    degrees.map((d) => hzOf(t, d)),
    state.instrument,
    inst,
    0.85,
  );
  if (fresh !== null && recordHover) recordHoveredNote(fresh);
}

/**
 * The pickers' record switch. Armed, whatever the pointer rests on long enough
 * to be auditioned is also written on the row the transport is sounding, so a
 * sweep of the ring or the spiral builds the pattern in time instead of only
 * previewing it. With the transport stopped there is no playhead to land on, so
 * nothing is written and the cursor is left where it is.
 */
let recordHover = false;

/** Release both pickers' Hold latches; set once the pickers exist. */
let hushPickers: () => void = () => {};

function setRecordHover(on: boolean): void {
  recordHover = on;
  syncRecordButtons?.();
  setStatus(
    on
      ? 'Record armed — what the pickers rest on is written at the playhead while the transport runs'
      : 'Record off — the pickers audition only again',
  );
}

function recordHoveredChord(shape: ChordShape, root: number): void {
  const row = view.playingRow;
  if (row === null) return;
  const res = view.recordChordAt(row, shape, root);
  if (res.written === 0) return;
  setStatus(
    `Recorded ${shape.name} · row ${row} · ${res.written} voice${res.written === 1 ? '' : 's'} · ⌘Z to undo`,
  );
}

function recordHoveredNote(degree: number): void {
  const row = view.playingRow;
  if (row === null) return;
  const len = noteLengthTicks(state.chordWrite.length, state.song.speed) ?? null;
  if (!view.recordNoteAt(row, degree, len)) return;
  setStatus(`Recorded ${noteLabel(state.song.tuning, degree, state.notation)} · row ${row} · ⌘Z to undo`);
}

/* ---------------------------------------------------- automation recording */

/** The last row/target announced, so a drag does not flood the status line. */
let lastAutoRecord = '';

function autoTargetLabel(target: AutoTarget): string {
  return AUTO_TARGETS.find((t) => t.id === target)?.label ?? target;
}

/** Open one automation lane and keep the lane select in step with it. */
function setAutomationLane(target: AutoTarget | null): void {
  state.autoTarget = target;
  const select = document.getElementById('sel-auto') as HTMLSelectElement | null;
  if (select) select.value = target ?? '';
  view.draw();
}

/**
 * Arm the control surface: while the transport runs, the controls that own an
 * automation lane write their value on the playing row. The pattern that is
 * playing receives the point, not whichever pattern the editor happens to show,
 * so follow-off editing cannot put a curve in the wrong block.
 */
function setAutoRecord(on: boolean): void {
  state.autoRecord = on;
  lastAutoRecord = '';
  const b = document.getElementById('btn-auto-rec');
  b?.classList.toggle('on', on);
  b?.setAttribute('aria-pressed', on ? 'true' : 'false');
  setStatus(
    on
      ? 'Automation record armed — play, then move Gain or Cutoff, the first filter, a track fader, a send or a sample-window control'
      : 'Automation record off — curves can still be drawn by hand',
  );
}

/**
 * One recorded value. The lane is created on demand, and an existing point on
 * the same row is moved rather than duplicated, so a drag writes a curve instead
 * of a pile of coincident handles.
 */
function recordAutomation(target: AutoTarget, owner: number, raw: number): void {
  if (!state.autoRecord) return;
  const at = playAt;
  if (!at) {
    if (lastAutoRecord !== 'stopped') {
      lastAutoRecord = 'stopped';
      setStatus('Automation is armed — press Space and move the control while the song plays');
    }
    return;
  }
  const patIndex = state.song.order[at.order];
  const pat = patIndex === undefined ? undefined : state.song.patterns[patIndex];
  if (!pat || !Number.isFinite(raw)) return;
  const row = Math.max(0, Math.min(pat.lines - 1, at.row));
  const value = Math.max(0, Math.min(1, raw));
  const curve = curveFor(pat, Math.max(0, Math.round(owner)), target);
  const point = curve.points.find((p) => p.row === row);
  if (point) {
    if (Math.abs(point.value - value) < 1e-6) return;
    point.value = value;
  } else {
    curve.points.push({ row, value });
    curve.points.sort((a, b) => a.row - b.row);
  }
  commit('automation record', true);
  // The sequencer samples curves from the song it is already running, but the
  // host also needs the edited state now so a held note and the next row use the
  // point that was just written. The linear view is the other reader of it.
  engine.sendSongState(state.song);
  arranger.invalidate();
  if (patIndex === state.patternIndex) view.draw();
  const key = `${patIndex}:${row}:${owner}:${target}`;
  if (key !== lastAutoRecord) {
    lastAutoRecord = key;
    setStatus(`Auto · ${autoTargetLabel(target)} · row ${row}`);
  }
}

  /**
   * One degree, heard on its own: the spiral keyboard's audition, through the
   * cursor's instrument, on the same held-note path a typed key uses.
   */
function auditionNote(degree: number): void {
  const inst = state.song.instruments[state.instrument];
  if (!inst) return;
  if (inst.plugin && !nativeEngine.connected) {
    setStatus(`${inst.name} is a plugin — the audio host is not connected`);
    return;
  }
  void engine.noteOn(hzOf(state.song.tuning, degree), state.instrument, inst, 0.85);
  if (recordHover) recordHoveredNote(degree);
}

function previewZone(instIndex: number, zoneIndex: number): void {
  const inst = state.song.instruments[instIndex];
  const zone = inst?.zones?.[zoneIndex];
  if (!inst || !zone) return;
  void engine.noteOn(hzOf(state.song.tuning, zone.root), instIndex, inst, 1);
  window.setTimeout(() => engine.noteOff(instIndex), 800);
}

function openZoneEditor(instIndex: number, zoneIndex: number): void {
  const inst = state.song.instruments[instIndex];
  const zone = inst?.zones?.[zoneIndex];
  const sample = zone ? state.song.samples?.[zone.sampleId] : undefined;
  if (!inst || !zone || !sample) {
    setStatus('That zone has no sample to edit');
    return;
  }
  const frames = Math.max(1, sampleFrames(sample));
  new SampleEditor({
    sample,
    zone,
    onApply: (next) => {
      // A new object tells the engine to resend the buffer, so notes started
      // after an edit read the edited audio.
      state.song.samples = { ...(state.song.samples ?? {}), [zone.sampleId]: next };
      commit('sample edit');
      engine.sendSongState(state.song);
      renderInstrumentEditor();
    },
    onLoop: (start, end, on) => {
      const target = inst.zones?.[zoneIndex];
      if (!target) return;
      target.loop = { on, start, end };
      recordAutomation('sloop0', instIndex, start / frames);
      recordAutomation('sloop1', instIndex, end / frames);
      commit('sample loop', true);
    },
    onWindow: (start, end) => {
      const target = inst.zones?.[zoneIndex];
      if (!target) return;
      target.start = start;
      target.end = end;
      recordAutomation('sstart', instIndex, start / frames);
      recordAutomation('send', instIndex, end / frames);
      commit('sample window', true);
    },
    onPreview: () => previewZone(instIndex, zoneIndex),
    onSlice: (spans) => {
      // Start at the octave the keyboard is on, so the first key row plays the
      // slices immediately. The zone roots are the same degrees, which keeps
      // every slice at the sample's recorded pitch.
      const first = Math.max(0, Math.round(state.octave * state.song.tuning.divisions));
      state.song.instruments.push(sliceInstrument(zone.sampleId, sample.name, spans, first));
      state.instrument = state.song.instruments.length - 1;
      commit('slice sample');
      engine.sendSongState(state.song);
      renderInstrumentList();
      renderInstrumentEditor();
      cpuPanel?.render();
      setStatus(
        `Sliced ${sample.name} into ${spans.length} zones — play degrees ${first}–${first + spans.length - 1} from this octave`,
      );
    },
  }).show();
}

/** A small whole-number field for a zone's degrees. */
function zoneDegree(row: HTMLElement, label: string, value: number, onchange: (v: number) => void): void {
  const wrap = document.createElement('label');
  wrap.className = 'zone-num';
  wrap.append(document.createTextNode(label));
  const input = document.createElement('input');
  input.type = 'number';
  input.step = '1';
  input.value = String(value);
  input.onchange = () => {
    const v = Math.round(Number(input.value));
    if (!Number.isFinite(v)) {
      input.value = String(value);
      return;
    }
    input.value = String(v);
    onchange(v);
  };
  wrap.appendChild(input);
  row.appendChild(wrap);
}

/** The zone table on a sample instrument's Sound card. */
function renderSampleZones(parent: HTMLElement, inst: Instrument, instIndex: number): void {
  const zones = inst.zones ?? [];
  const head = div('zone-head');
  head.textContent = zones.length ? `Zones · ${zones.length}` : 'No zones yet';
  parent.appendChild(head);

  zones.forEach((zone, i) => {
    const sample = state.song.samples?.[zone.sampleId];
    const row = div('zone-row' + (zone.mute ? ' muted' : ''));
    const top = div('zone-line');
    const sub = div('zone-line zone-sub');

    // Mute is a switch, not a fader pushed to the floor: the zone keeps its
    // range, its window and its trim, and comes back exactly as it was. A muted
    // zone is skipped when a note looks for its sample, so the next zone over
    // the same degrees answers instead of the note going silent under it.
    const muteBox = document.createElement('input');
    muteBox.type = 'checkbox';
    muteBox.checked = !zone.mute;
    muteBox.className = 'zone-mute';
    muteBox.title = zone.mute
      ? 'Muted — tick to let this zone sound again'
      : 'Mute this zone (the zone over it answers instead)';
    muteBox.onchange = () => {
      zone.mute = !muteBox.checked;
      commit('zone mute');
      renderInstrumentEditor();
      setStatus(
        zone.mute
          ? `${inst.name}: zone ${i + 1} muted — a zone over the same degrees answers instead`
          : `${inst.name}: zone ${i + 1} live`,
      );
    };
    top.appendChild(muteBox);

    const name = document.createElement('span');
    name.className = 'zone-name';
    name.dataset.noI18n = '';
    name.textContent = sample?.name ?? translate('(missing sample)');
    name.title = sample
      ? `${sampleFrames(sample)} frames · ${sample.rate} Hz`
      : 'the bank has no audio under this zone’s id';
    top.appendChild(name);

    zoneDegree(top, 'Lo', zone.lo, (v) => {
      zone.lo = v;
      commit('zone range', true);
    });
    zoneDegree(top, 'Root', zone.root, (v) => {
      zone.root = v;
      commit('zone root', true);
    });
    zoneDegree(top, 'Hi', zone.hi, (v) => {
      zone.hi = v;
      commit('zone range', true);
    });

    const play = button('▶', 'preset');
    play.title = 'Preview at the root degree';
    play.onclick = () => previewZone(instIndex, i);
    const edit = button('Edit', 'preset');
    edit.title = 'Open the sample editor';
    edit.onclick = () => openZoneEditor(instIndex, i);
    const del = button('×', 'preset');
    del.title = 'Remove this zone';
    del.onclick = () => {
      inst.zones = (inst.zones ?? []).filter((_, n) => n !== i);
      commit('remove zone');
      renderInstrumentEditor();
    };
    top.append(play, edit, del);

    // The second line: what the zone does when a note lands in it. A velocity
    // range is what lets a soft layer and a hard layer share these degrees.
    zoneDegree(sub, 'Vel', zone.velLo, (v) => {
      zone.velLo = Math.max(0, Math.min(127, v));
      if (zone.velHi < zone.velLo) zone.velHi = zone.velLo;
      commit('zone velocity', true);
      renderInstrumentEditor();
    });
    zoneDegree(sub, '–', zone.velHi, (v) => {
      zone.velHi = Math.max(0, Math.min(127, v));
      if (zone.velLo > zone.velHi) zone.velLo = zone.velHi;
      commit('zone velocity', true);
      renderInstrumentEditor();
    });
    const gainField = document.createElement('label');
    gainField.className = 'zone-num';
    gainField.append(document.createTextNode('Gain'));
    const gainInput = document.createElement('input');
    gainInput.type = 'number';
    gainInput.step = '0.5';
    gainInput.min = '-60';
    gainInput.max = '12';
    gainInput.value = String(zone.gain ?? 0);
    gainInput.title = 'This zone’s trim in dB, read when a note starts';
    gainInput.onchange = () => {
      const v = Math.max(-60, Math.min(12, Number(gainInput.value)));
      zone.gain = Number.isFinite(v) ? v : 0;
      gainInput.value = String(zone.gain);
      commit('zone gain', true);
    };
    gainField.appendChild(gainInput);
    sub.appendChild(gainField);

    const tuneField = document.createElement('label');
    tuneField.className = 'zone-num';
    tuneField.append(document.createTextNode('Tune'));
    const tuneInput = document.createElement('input');
    tuneInput.type = 'number';
    tuneInput.step = '1';
    tuneInput.min = '-2400';
    tuneInput.max = '2400';
    tuneInput.value = String(zone.tune ?? 0);
    tuneInput.title = 'Fine tune in cents, added to the playback ratio';
    tuneInput.onchange = () => {
      const v = Math.max(-2400, Math.min(2400, Number(tuneInput.value)));
      zone.tune = Number.isFinite(v) ? v : 0;
      tuneInput.value = String(zone.tune);
      commit('zone tune', true);
    };
    tuneField.appendChild(tuneInput);
    sub.appendChild(tuneField);

    // The window, in frames: what a lane, a command byte or the scan moves.
    const win = document.createElement('span');
    win.className = 'dim zone-window';
    const frames = sample ? sampleFrames(sample) : 0;
    win.textContent = `${zone.start || 0}–${zone.end || frames}`;
    win.title = 'the frames this zone plays; FX 09/07/08/0D and the sample lanes move them';
    sub.appendChild(win);

    const loop = document.createElement('label');
    loop.className = 'zone-loop';
    const box = document.createElement('input');
    box.type = 'checkbox';
    box.checked = zone.loop.on;
    box.onchange = () => {
      zone.loop.on = box.checked;
      commit('zone loop');
    };
    loop.append(box, document.createTextNode(' Loop'));
    sub.appendChild(loop);

    // PaulStretch is opt-in per zone: its settings are only created when the
    // panel is first opened, so an ordinary sampler zone keeps the plain read
    // head and sends no spectral settings in its notes.
    const psWrap = div('zone-ps');
    const psDetails = document.createElement('details');
    psDetails.className = 'zone-ps-details';
    const psSummary = document.createElement('summary');
    psSummary.textContent = 'PaulStretch';
    psDetails.appendChild(psSummary);
    psDetails.appendChild(psWrap);
    // A zone edit reaches the voice this zone already owns, so a held note
    // follows the new settings and Freeze without waiting for the next note.
    const pushZonePs = (): void => {
      if (i < 0 || !inst.zones) return;
      nativeEngine.setPaulStretch(
        instIndex,
        `zone:${i}`,
        zone.ps ? normalisePaulStretch(zone.ps) : null,
      );
    };
    let psBuilt = false;
    psDetails.addEventListener('toggle', () => {
      if (!psDetails.open || psBuilt) return;
      if (!zone.ps) zone.ps = defaultPaulStretch();
      psBuilt = true;
      psWrap.replaceChildren();
      if (zone.ps)
        renderPaulStretchControls(psWrap, zone.ps, (label) => {
          commit(label, true);
          pushZonePs();
        });
      const clear = button('Clear PaulStretch', 'preset');
      clear.onclick = () => {
        zone.ps = undefined;
        psBuilt = false;
        psWrap.replaceChildren();
        psDetails.open = false;
        commit('zone paulstretch off', true);
        pushZonePs();
      };
      psWrap.appendChild(clear);
      commit('zone paulstretch', true);
      pushZonePs();
    });
    row.append(psDetails);
    parent.appendChild(row);
  });

  const buttons = div('preset-row');
  const add = button('Load sample…', 'preset');
  add.onclick = () => addSampleZone(instIndex);
  buttons.appendChild(add);
  parent.appendChild(buttons);

  sampleScanCard(parent, inst, instIndex);
}

/**
 * The scan: the instrument's own LFO over the sample window. A lane or a command
 * moves a window on a row; this moves it every block, which is the only way a
 * start point can be swept rather than stepped.
 */
function sampleScanCard(parent: HTMLElement, inst: Instrument, instIndex: number): void {
  cardSection(parent, 'Scan');
  const lfo: SmpLfo = inst.smpLfo ?? defaultSmpLfo();
  const push = (): void => {
    inst.smpLfo = lfo;
    const chain = filterChain(inst, null, state.song.bpm);
    nativeEngine.setChain(instIndex, chain, voiceModel(inst), ampSpec(inst), lfo, inst.vector ?? null);
  };
  selectRow(
    parent,
    'Wave',
    LFO_WAVES.map((w, i) => [String(i), w.name] as const),
    String(lfo.wave),
    (v) => {
      lfo.wave = Number(v);
      push();
      commit('scan wave');
    },
  );
  slider(
    parent,
    'Rate',
    lfo.rate,
    0.02,
    20,
    0.02,
    (v) => `${v.toFixed(2)} Hz`,
    (v) => {
      lfo.rate = v;
      push();
    },
  );
  slider(
    parent,
    'Depth',
    lfo.depth,
    0,
    0.9,
    0.01,
    (v) => (v === 0 ? 'off' : `${Math.round(v * 100)}%`),
    (v) => {
      lfo.depth = v;
      push();
    },
  );
  selectRow(
    parent,
    'Dest',
    SMP_LFO_DESTS.map((d, i) => [String(i), d] as const),
    String(lfo.dest),
    (v) => {
      lfo.dest = Number(v);
      push();
      commit('scan dest');
    },
  );
  const note = div('tune-info');
  note.innerHTML =
    '<div class="dim">the scan moves the window every audio block, so a start or a loop point sweeps while the note sounds. Depth 0 leaves the window still; a lane or a command byte moves the same four numbers a row at a time</div>';
  parent.appendChild(note);
}

/* ------------------------------------------------------ panel graphics */

/** The trace a waveform draws in the list: 24 × 12 units of SVG. */
function wavePath(wave: string): string {
  switch (wave) {
    case 'sine':
      return 'M0 6 C2 0 4 0 6 6 S10 12 12 6 S16 0 18 6 S22 12 24 6';
    case 'square':
      return 'M0 9 V3 H6 V9 H12 V3 H18 V9 H24';
    case 'pulse':
      return 'M0 9 V3 H4 V9 H12 V3 H16 V9 H24';
    case 'triangle':
      return 'M0 9 L3 3 L6 9 L9 3 L12 9 L15 3 L18 9 L21 3 L24 9';
    case 'noise': {
      // A fixed zigzag rather than random: the list must not flicker on a redraw.
      let d = 'M0 6';
      for (let i = 1; i <= 24; i++) d += ` L${i} ${((i * 37) % 9) + 1.5}`;
      return d;
    }
    case 'fm':
      return 'M0 6 C1 1 3 1 4 6 S7 11 8 6 S11 1 12 6 S15 11 16 6 S19 1 20 6 S23 11 24 6';
    case 'super':
      return 'M0 7 C4 1 8 13 12 7 S20 1 24 7 M0 9 C4 3 8 13 12 9 S20 3 24 9';
    case 'sample':
      return 'M0 9 V3 H2 V9 H4 V5 H6 V9 H8 V2 H10 V9 H12 V4 H14 V9 H16 V6 H18 V9 H20 V3 H22 V9 H24';
    case 'saw':
    default:
      return 'M0 9 L6 3 V9 L12 3 V9 L18 3 V9 L24 3 V9';
  }
}

/** A 24 × 12 stroked trace, the shape every small picture in the panel uses. */
function svgGlyph(d: string, cls: string): SVGSVGElement {
  const ns = 'http://www.w3.org/2000/svg';
  const svg = document.createElementNS(ns, 'svg') as SVGSVGElement;
  svg.setAttribute('viewBox', '0 0 24 12');
  svg.setAttribute('class', cls);
  svg.setAttribute('aria-hidden', 'true');
  const path = document.createElementNS(ns, 'path') as SVGPathElement;
  path.setAttribute('d', d);
  svg.appendChild(path);
  return svg;
}

/** The instrument list's picture of what a row plays. */
function waveGlyph(wave: string): SVGSVGElement {
  return svgGlyph(wavePath(wave), 'glyph');
}

/** What each card in the chain is, drawn at the left of its head. */
type DeviceIcon = 'sound' | 'voice' | 'filter' | 'gate' | 'scopes' | 'plugin' | 'effect' | 'sample';

const DEVICE_ICONS: Record<DeviceIcon, string> = {
  sound: 'M0 6 C3 1 5 11 8 6 S14 1 16 6 S21 11 24 6',
  voice: 'M2 10 V7 M8 10 V2 M14 10 V5 M20 10 V3',
  filter: 'M0 2 H9 C13 2 14 10 24 10',
  gate: 'M0 10 V4 H7 V10 H14 V4 H21 V10',
  scopes: 'M0 6 C3 1 5 11 8 6 S14 1 16 6 S21 11 24 6',
  plugin: 'M12 2 L22 6 L12 10 L2 6 Z',
  effect: 'M0 9 L6 5 L12 8 L18 3 L24 6',
  sample: wavePath('sample'),
};

/** A small picture in a card, drawn by the caller once it has a width. */
function cardGraph(parent: HTMLElement, height: number | undefined, title?: string): HTMLCanvasElement {
  const canvas = document.createElement('canvas');
  // Without a height the picture fills the box it is given: that is how the
  // split groups put one beside their sliders instead of above them.
  canvas.className = height === undefined ? 'card-graph fill' : 'card-graph';
  if (height !== undefined) canvas.style.height = `${height}px`;
  if (title) canvas.title = title;
  parent.appendChild(canvas);
  return canvas;
}

/** A card group with its picture on the left and its controls beside it. */
function cardSplit(parent: HTMLElement): { graph: HTMLElement; controls: HTMLElement } {
  const row = div('card-split');
  const graph = div('card-split-graph');
  const controls = div('card-split-controls');
  row.append(graph, controls);
  parent.appendChild(row);
  return { graph, controls };
}

/** Context for a crisp canvas at the current size, or null before layout. */
function graphContext(canvas: HTMLCanvasElement): CanvasRenderingContext2D | null {
  const w = canvas.clientWidth;
  const h = canvas.clientHeight;
  if (w < 2 || h < 2) return null;
  const dpr = Math.min(2, window.devicePixelRatio || 1);
  const pw = Math.round(w * dpr);
  const ph = Math.round(h * dpr);
  if (canvas.width !== pw || canvas.height !== ph) {
    canvas.width = pw;
    canvas.height = ph;
  }
  const g = canvas.getContext('2d');
  if (!g) return null;
  g.setTransform(dpr, 0, 0, dpr, 0, 0);
  g.clearRect(0, 0, w, h);
  return g;
}

/** The Sound card's filter as a response curve, 20 Hz to 20 kHz. */
function drawFilterCurve(canvas: HTMLCanvasElement, inst: Instrument): void {
  const g = graphContext(canvas);
  if (!g) return;
  const w = canvas.clientWidth;
  const h = canvas.clientHeight;
  const accent = themeColor('--accent');
  // -54 dB at the floor and +16 at the top holds even a sharp resonance peak.
  const yOfDb = (db: number) => {
    const t = (Math.max(-54, Math.min(16, db)) + 54) / 70;
    return h - 1 - t * (h - 2);
  };
  const steps = Math.max(48, Math.round(w));
  const pts: Array<[number, number]> = [];
  for (let i = 0; i <= steps; i++) {
    const f = i / steps;
    const hz = 20 * Math.pow(1000, f);
    const mag = filterMagnitude('lowpass', inst.cutoff, inst.res, hz);
    pts.push([f * w, yOfDb(20 * Math.log10(Math.max(1e-6, mag)))]);
  }

  g.beginPath();
  g.moveTo(0, h);
  for (const [px, py] of pts) g.lineTo(px, py);
  g.lineTo(w, h);
  g.closePath();
  const fill = g.createLinearGradient(0, 0, 0, h);
  fill.addColorStop(0, withAlpha(accent, 0.28));
  fill.addColorStop(1, withAlpha(accent, 0.02));
  g.fillStyle = fill;
  g.fill();

  g.beginPath();
  pts.forEach(([px, py], i) => (i === 0 ? g.moveTo(px, py) : g.lineTo(px, py)));
  g.strokeStyle = accent;
  g.lineWidth = 1.5;
  g.shadowColor = withAlpha(accent, 0.45);
  g.shadowBlur = 5;
  g.stroke();
  g.shadowBlur = 0;

  // Where the corner is set, on the same log axis as the curve.
  const cf = Math.log(Math.max(20, Math.min(20000, inst.cutoff)) / 20) / Math.log(1000);
  const cx = Math.round(cf * w) + 0.5;
  g.strokeStyle = withAlpha(accent, 0.35);
  g.lineWidth = 1;
  g.setLineDash([2, 3]);
  g.beginPath();
  g.moveTo(cx, 0);
  g.lineTo(cx, h);
  g.stroke();
  g.setLineDash([]);
}

/* ------------------------------------------- rails, inspector tabs and header */

type InstTab = 'sound' | 'fx' | 'mod' | 'sampler';
const INST_TABS: readonly InstTab[] = ['sound', 'fx', 'mod', 'sampler'];
const FOLD_KEY = 'edo.folds';

/** Fold state of both side rails and the left cards, shared with the DOM. */
function readPanelFolds(): Record<string, boolean> {
  try {
    const raw = localStorage.getItem(FOLD_KEY);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    return parsed && typeof parsed === 'object'
      ? (parsed as Record<string, boolean>)
      : {};
  } catch {
    return {};
  }
}

function writePanelFold(key: string, folded: boolean): void {
  const folds = readPanelFolds();
  folds[key] = folded;
  try {
    localStorage.setItem(FOLD_KEY, JSON.stringify(folds));
  } catch {
    // Private browsing can refuse storage; the fold still works this session.
  }
}

function redrawForRail(): void {
  if (typeof view !== 'undefined' && view) {
    view.resize();
    view.draw();
  }
}

/** Fold or restore the whole left rail: its cards give their width back. */
function setLeftRailCollapsed(collapsed: boolean, persist = true): void {
  const rail = document.getElementById('left');
  if (!rail) return;
  rail.classList.toggle('rail-collapsed', collapsed);
  if (persist) writePanelFold('left', collapsed);
  redrawForRail();
}

/** Fold or restore the whole right instrument inspector. */
function setInspectorCollapsed(collapsed: boolean, persist = true): void {
  const rail = document.getElementById('right');
  if (!rail) return;
  rail.classList.toggle('rail-collapsed', collapsed);
  if (persist) writePanelFold('right', collapsed);
  redrawForRail();
}

/** Show one right-inspector page: Sound, FX, Mod or Sampler. */
function selectInstTab(tab: InstTab, persist = true): void {
  if (!INST_TABS.includes(tab)) return;
  const rail = document.getElementById('right');
  if (rail) rail.dataset.instTab = tab;
  document.querySelectorAll<HTMLButtonElement>('.inspector-tabs .inst-tab').forEach((btn) => {
    const on = btn.dataset.instTab === tab;
    btn.classList.toggle('on', on);
    btn.setAttribute('aria-selected', String(on));
    btn.tabIndex = on ? 0 : -1;
  });
  if (persist) {
    try {
      localStorage.setItem('edo.instTab', tab);
    } catch {
      // Storage can be unavailable; the tab still switches this session.
    }
  }
}

/** Title, file name and workspace meta in the top bar and view tabs. */
function renderProjectHeader(): void {
  const title = state.song.title.trim() || translate('Untitled');
  const titleEl = document.getElementById('project-title');
  if (titleEl) {
    titleEl.textContent = title;
    titleEl.dataset.noI18n = '';
  }
  const fileEl = document.getElementById('project-file');
  if (fileEl) {
    fileEl.textContent = sessionPath ? baseName(sessionPath) : translate('unsaved project');
    fileEl.title = sessionPath ?? '';
  }
  updateWorkspaceMeta();
  updateHostBadge();
  document.title = `${title} — Daruma Tauri`;
}

function updateWorkspaceMeta(): void {
  const el = document.getElementById('workspace-meta');
  if (!el) return;
  const title = state.song.title.trim() || translate('Untitled');
  const pat = state.song.patterns[state.patternIndex];
  el.dataset.noI18n = '';
  el.textContent = pat ? `${title}  /  ${String(state.patternIndex).padStart(2, '0')} · ${pat.name}` : title;
  // READY / PLAYING pill at the right of the workspace tabs, as in the native app.
  const ready = document.getElementById('workspace-ready');
  if (ready) {
    const playing = Boolean(document.getElementById('btn-play')?.classList.contains('on'));
    ready.textContent = playing ? 'PLAYING' : 'READY';
    ready.classList.toggle('playing', playing);
  }
}

/** The instrument panel as a chain: the sound source, then the insert effects. */
function renderInstrumentEditor(): void {
  const inst = state.song.instruments[state.instrument];
  const box = $('device-chain');
  // The cards are about to be thrown away, and with them the pads and gate
  // strips that would otherwise keep being asked to paint into detached
  // canvases.
  padPaints.clear();
  gatePaints.clear();
  // The Lissajous cards' figures live and die with the cards: their observers
  // would otherwise keep watching canvases that are no longer in the page.
  for (const figure of lissFigures) figure.dispose();
  lissFigures.length = 0;
  vectorScope?.dispose();
  vectorScope = null;
  voiceFace?.dispose();
  voiceFace = null;
  pruneScopeWindows();
  const picker = document.getElementById('insp-inst') as HTMLSelectElement | null;
  const zonesLabel = document.getElementById('inst-zones');
  const nameInput = document.getElementById('inst-name-input') as HTMLInputElement | null;
  const colorDot = document.getElementById('inst-color-dot');

  // The scopes' canvases are one node that the chain moves into its card. It has
  // to be parked back on the body before the chain is cleared, or emptying the
  // chain would detach it with its card and the next render could not find it.
  const scopeHost = document.getElementById('scopes-host');
  if (scopeHost) {
    scopeHost.classList.add('hidden');
    document.body.appendChild(scopeHost);
  }

  box.innerHTML = '';
  const badge = document.getElementById('inst-badge');
  if (!inst) {
    if (picker) picker.value = '';
    if (badge) badge.hidden = true;
    if (zonesLabel) zonesLabel.textContent = '';
    if (nameInput) {
      nameInput.value = '';
      nameInput.disabled = true;
    }
    if (colorDot) colorDot.style.background = 'var(--dim-2)';
    return;
  }
  const plugin = state.assignments[state.instrument] ?? '';
  const pluginInfo = plugin ? state.plugins.find((p) => p.id === plugin) : undefined;
  const pluginLabel = plugin ? `${pluginInfo?.name ?? plugin}${pluginInfo ? ` · ${pluginInfo.format}` : ''}` : '';
  if (picker) picker.value = String(state.instrument);
  if (nameInput) {
    if (document.activeElement !== nameInput) nameInput.value = inst.name;
    nameInput.disabled = false;
  }
  if (colorDot) colorDot.style.background = instrumentColor(state.instrument);
  if (badge) {
    badge.hidden = false;
    if (plugin) {
      badge.textContent = pluginInfo?.format ?? translate('Plugin');
      badge.setAttribute('data-no-i18n', '');
      badge.className = 'badge ' + 'plugin';
    } else {
      badge.removeAttribute('data-no-i18n');
      badge.textContent = inst.source === 'sample' ? 'SAMPLER' : 'OSCILLATOR';
      badge.className = 'badge ' + (inst.source === 'sample' ? 'sampler' : 'osc');
    }
  }
  if (zonesLabel) {
    const zones = inst.zones?.length ?? 0;
    zonesLabel.textContent = `${zones} zone${zones === 1 ? '' : 's'}`;
  }

  // One page per inspector tab. CSS shows only the page the rail's
  // data-inst-tab names, so a tab switch costs no rebuild.
  const page = (tab: InstTab): HTMLElement => {
    const el = div('insp-page');
    el.dataset.tab = tab;
    box.appendChild(el);
    return el;
  };
  const soundPage = page('sound');
  const fxPage = page('fx');
  const modPage = page('mod');
  const samplerPage = page('sampler');

  /* --------------------------------------------------------------- sampler */
  if (plugin) {
    const note = div('insp-empty');
    note.textContent = 'A plugin renders this instrument. Sample zones apply to sampler instruments only.';
    samplerPage.appendChild(note);
  } else if (inst.source === 'sample') {
    renderSampleZones(samplerPage, inst, state.instrument);
  } else {
    const note = div('insp-empty');
    note.textContent = 'No zones yet — choose “Samples (zones)” as the sound source to start a sampler instrument.';
    samplerPage.appendChild(note);
  }

  /* ---------------------------------------------------------- sound source */
  const sound = deviceCard(
    'Sound',
    plugin ? pluginLabel : 'Internal synth',
    undefined,
    plugin ? 'plugin' : inst.source === 'sample' ? 'sample' : 'sound',
  );
  // The Sound card is the widest in the chain: it carries the two pictures
  // beside their sliders, and those rows need the room to stay usable.
  sound.card.classList.add('device-wide');

  const soundRow = div('param');
  const soundLabel = document.createElement('label');
  soundLabel.textContent = 'Source';
  const soundSel = document.createElement('select');
  const internal = document.createElement('option');
  internal.value = '';
  internal.textContent = 'Internal synth';
  soundSel.appendChild(internal);
  const samplesOpt = document.createElement('option');
  samplesOpt.value = '#samples';
  samplesOpt.textContent = 'Samples (zones)';
  soundSel.appendChild(samplesOpt);
  for (const plug of state.plugins) {
    // A song that already holds an unofferable plugin keeps it visible and
    // selected so the source is not silently shown as the internal synth, but
    // it cannot be picked again; the AU entry beside it loads and opens.
    if (plug.editor_unsafe && plug.id !== plugin) continue;
    const o = document.createElement('option');
    o.value = plug.id;
    o.textContent = plug.editor_unsafe
      ? `${plug.name} (${plug.format} — editor unavailable, use the AU)`
      : `${plug.name} (${plug.format})`;
    if (plug.editor_unsafe) o.disabled = true;
    soundSel.appendChild(o);
  }
  soundSel.value = inst.source === 'sample' && !plugin ? '#samples' : plugin;
  soundSel.onchange = () => {
    const id = soundSel.value;
    const picked = state.song.instruments[state.instrument];
    // Samples are another internal source, not a plugin: the host has nothing
    // to load, so this never touches the backend.
    if (picked && id === '#samples') {
      picked.source = 'sample';
      picked.plugin = undefined;
      picked.pluginState = undefined;
      state.assignments[state.instrument] = '';
      commit('instrument sound');
      renderInstrumentList();
      renderInstrumentEditor();
      cpuPanel?.render();
      if (!(picked.zones ?? []).length) addSampleZone(state.instrument);
      else setStatus('Sample instrument — zones below, insert effects still apply');
      return;
    }
    if (picked) picked.source = 'osc';
    state.assignments[state.instrument] = id;
    // The song owns the assignment, so a saved project can reload it; the
    // patch itself is captured from the plugin when the project is saved.
    const target = state.song.instruments[state.instrument];
    if (target) {
      target.plugin = id || undefined;
      target.pluginState = undefined;
    }
    // Picking a plugin again is how the user overrides a crash quarantine.
    if (id) nativeEngine.crashedPlugins.delete(id);
    commit('instrument sound');
    renderInstrumentList();
    // Picking a plugin is a request to hear it, so a host that is not up is
    // asked for once before the choice is handed over.
    if (!nativeEngine.connected) void nativeEngine.connect();
    nativeEngine.assign(state.instrument, id, inst.gain, inst.pan);
    renderInstrumentEditor();
    cpuPanel?.render();
    setStatus(id ? `Loading plugin into instrument ${state.instrument}` : 'Instrument set to internal synth');
  };
  soundSel.className = 'sound-select';
  soundRow.append(soundLabel, soundSel);
  sound.body.appendChild(soundRow);
  // Plugin browser and test note sit under the source, as in Daruma Rusty.
  const sourceTools = div('insp-tools');
  const browseBtn = button('Plugins…', 'preset');
  browseBtn.title = 'Browse AU, CLAP, VST3, VST2 and LADSPA plugins for this instrument (⌘P)';
  browseBtn.onclick = () => openPluginLoader();
  const testBtn = button('Test', 'preset');
  testBtn.title = 'Play a C4 with this instrument, to hear what the panel is set to';
  testBtn.onclick = () => testInstrument();
  sourceTools.append(browseBtn, testBtn);
  sound.body.appendChild(sourceTools);

  if (plugin) {
    // A plugin instrument says nothing about the internal synth: the oscillator,
    // envelope and filter settings are not what is being heard.
    const info = div('tune-info');
    info.innerHTML = `<div>${pluginLabel}</div><div class="dim">the plugin renders this instrument; the internal synth settings are not in the signal path</div>`;
    sound.body.appendChild(info);
    const btnRow = div('preset-row');
    const editor = button('Plugin window', 'preset');
    editor.title = 'Open the plugin’s own editor';
    editor.onclick = () => void openPluginEditor(state.instrument);
    const paramsBtn = button('Parameters', 'preset');
    paramsBtn.title = 'List and edit this plugin’s parameters inside the app (the way in when its own window lives in another process)';
    paramsBtn.onclick = () => void openPluginParams(state.instrument);
    const change = button('Change plugin…', 'preset');
    change.onclick = () => openPluginLoader();
    const internalBtn = button('Back to internal synth', 'preset');
    internalBtn.onclick = () => {
      if (soundSel.value === '') return;
      soundSel.value = '';
      soundSel.dispatchEvent(new Event('change'));
    };
    btnRow.append(editor, paramsBtn, change, internalBtn);
    sound.body.appendChild(btnRow);
  } else {
    // Ten controls in one column read as an undifferentiated list, so the card
    // says which of them shape the note, which shape its tone, and which set the
    // level. Glide and Mono stay with the envelope: both are how a note is
    // played, not what it sounds like.
    cardSection(sound.body, 'Envelope');
    // The envelope is its own control now: the curve is the shape the host's
    // synth plays and the handles on it are the four times. Every move is heard
    // on the note that is already sounding, so the chain is pushed as it drags.
    adsrWidget(
      sound.body,
      {
        get a() {
          return inst.attack;
        },
        set a(v: number) {
          inst.attack = v;
        },
        get d() {
          return inst.decay;
        },
        set d(v: number) {
          inst.decay = v;
        },
        get s() {
          return inst.sustain;
        },
        set s(v: number) {
          inst.sustain = v;
        },
        get r() {
          return inst.release;
        },
        set r(v: number) {
          inst.release = v;
        },
      },
      {
        maxA: 2,
        maxD: 4,
        maxR: 4,
        title: 'the amp envelope: drag the handles — attack, decay, sustain and release',
        onInput: () => pushChain(),
        onCommit: () => commit('amp envelope'),
      },
    );
    // Glide and Mono share a line: a tick count and a switch are the two
    // shortest readings in the card, so neither needs a row of its own.
    const glidePair = div('param-inline');
    slider(glidePair, 'Glide', inst.glide, 0, 12, 1, (v) => `${v} ticks`, (v) => (inst.glide = v));
    checkRow(glidePair, 'Mono', inst.mono, (on) => {
      inst.mono = on;
      commit('instrument mono');
    });
    sound.body.appendChild(glidePair);

    cardSection(sound.body, 'Filter');
    const filtSplit = cardSplit(sound.body);
    const filtGraph = cardGraph(filtSplit.graph, undefined, 'the filter’s response: cutoff and resonance, 20 Hz to 20 kHz');
    const graphPaint = (): void => drawFilterCurve(filtGraph, inst);
    slider(filtSplit.controls, 'Cutoff', inst.cutoff, 100, 16000, 10, (v) => `${v.toFixed(0)} Hz`, (v) => {
      inst.cutoff = v;
      graphPaint();
      pushChain();
      recordAutomation('cutoff', state.instrument, cutoffValue(v));
    });
    slider(filtSplit.controls, 'Reso', inst.res, 0, 0.95, 0.01, (v) => v.toFixed(2), (v) => {
      inst.res = v;
      graphPaint();
      pushChain();
    });
    // A card has no width until the render returns, so the first paint waits a
    // frame; a rail resize repaints at the new width.
    requestAnimationFrame(() => graphPaint());
    new ResizeObserver(() => graphPaint()).observe(sound.body);
  }

  // Level and position belong to the instrument either way, plugin or not.
  cardSection(sound.body, 'Output');
  const outPair = div('param-pair');
  slider(outPair, 'Gain', inst.gain, 0, 1.2, 0.01, (v) => v.toFixed(2), (v) => {
    inst.gain = v;
    pushMix();
    recordAutomation('gain', state.instrument, Math.min(1, v));
  });
  slider(outPair, 'Pan', inst.pan, 0, 1, 0.01, (v) => (v < 0.45 ? 'L' : v > 0.55 ? 'R' : 'C'), (v) => {
    inst.pan = v;
    pushMix();
  });
  sound.body.appendChild(outPair);

  soundPage.appendChild(sound.card);

  // The voice: what makes the pitch. A Plaits engine and a vector figure — a
  // stereo oscillator whose two outputs draw the shape — are both voices, so
  // they share this card. A song written before the Model control stores no
  // model, so the controls show the one its waveform implies and the note says
  // so, until any of them is touched.
  if (!plugin && inst.source !== 'sample') {
    const vm = inst.vector ? clampVector(inst.vector) : null;
    if (vm) inst.vector = vm;
    const voice = deviceCard(
      'Voice',
      vm ? 'vector figure' : nativeEngine.connected ? 'Plaits' : 'host not running',
      undefined,
      'voice',
    );
    voice.card.classList.add('device-wide', 'voice-card');

    // The engine's name is the card's headline, and the macros below show their
    // own readings — so the line that repeats them as "H 50% · T 0% · M 66%" is
    // gone; what is left is the one thing the select cannot say: whether this
    // voice is stored in the song or still following the old waveform name.
    const read = div('voice-read');
    const engineName = document.createElement('span');
    engineName.className = 'voice-name';
    const voiceState = document.createElement('span');
    voiceState.className = 'voice-state';
    read.append(engineName, voiceState);
    voice.body.appendChild(read);
    const paint = () => {
      if (vm) {
        engineName.textContent = vectorName(vm);
        voiceState.textContent = 'stored with this song';
        read.title =
          'A vector figure: the left and right channels are its X and Y. Add an Oscilloscope or Lissajous after the voice for a larger view.';
        return;
      }
      const m = voiceModel(inst);
      engineName.textContent = voiceModelName(m);
      voiceState.textContent = inst.model
        ? 'stored with this song'
        : `follows the “${inst.wave}” waveform — touch a control to store it`;
      read.title = inst.model
        ? 'HARMONICS, TIMBRE and MORPH, plus the module’s AUX output and low-pass gate.'
        : 'This song predates the Model control: its waveform names the voice. Take any control here and the voice is stored with the song.';
    };
    paint();

    // One Model row for every voice: any Plaits engine, or a vector figure. The
    // two groups give each kind its own heading, so the figure names do not sit
    // in the engine numbering and the closed select is not cut to "Vector · K…".
    const modelRow = div('param');
    const modelLabel = document.createElement('label');
    modelLabel.textContent = 'Model';
    const modelSel = document.createElement('select');
    const engines = document.createElement('optgroup');
    engines.label = 'Plaits engines';
    PLAITS_ENGINES.forEach((name, i) => {
      const o = document.createElement('option');
      o.value = String(i);
      o.textContent = `${i} · ${name}`;
      engines.appendChild(o);
    });
    const figures = document.createElement('optgroup');
    figures.label = 'Vector figures';
    VECTOR_SHAPES.forEach((s, i) => {
      const o = document.createElement('option');
      o.value = `figure:${i}`;
      o.dataset.noI18n = '';
      o.textContent = s.name;
      figures.appendChild(o);
    });
    modelSel.append(engines, figures);
    modelSel.value = vm ? `figure:${vm.shape}` : String(voiceModel(inst).engine);
    modelSel.onchange = () => {
      const target = state.song.instruments[state.instrument];
      if (!target) return;
      if (modelSel.value.startsWith('figure:')) {
        target.vector = defaultVector(Number(modelSel.value.slice('figure:'.length)));
      } else {
        target.vector = undefined;
        target.model = { ...voiceModel(target), engine: Number(modelSel.value) };
      }
      commit('instrument model');
      // The host holds the chain; this is what changes the voice of a note that
      // is already sounding.
      pushChain();
      renderInstrumentEditor();
    };
    modelRow.append(modelLabel, modelSel);
    voice.body.appendChild(modelRow);

    if (vm) {
      const spec = VECTOR_SHAPES[vm.shape]!;
      const screen = div('scope scope-lissa voice-figure');
      const screenCanvas = document.createElement('canvas');
      screen.appendChild(screenCanvas);
      voice.body.appendChild(screen);
      // Each figure brings its own ink and trail, so the live scope reads as the
      // shape it is drawing rather than as a generic oscilloscope.
      const look = spec.scope;
      vectorScope = new Lissajous(screenCanvas, () => ({
        hue: look.hue,
        level: 0.82,
        mode: look.mode,
        trail: look.trail,
        scale: look.scale,
        swap: false,
        on: true,
      }));
      // One control per row: the readings with long labels do not fit in a pair
      // of columns here — “Circles”, “Rotate” and “Triangle” were cut to stubs.
      // Line horizon's seventh Shape slot simply adds a row; the card scrolls.
      const params = document.createElement('div');
      const readout = spec.readout ? div('voice-hint') : null;
      const paintReadout = (): void => {
        if (!readout || !spec.readout) return;
        const target = state.song.instruments[state.instrument];
        readout.textContent = spec.readout((target?.vector ?? vm).params);
      };
      spec.params.forEach((p, i) => {
        slider(
          params,
          p.label,
          vm.params[i] ?? p.def,
          p.min,
          p.max,
          p.step,
          p.fmt,
          (value) => {
            const target = state.song.instruments[state.instrument];
            if (!target?.vector) return;
            while (target.vector.params.length <= i) target.vector.params.push(p.def);
            target.vector.params[i] = value;
            pushChain();
            commit(`vector ${p.label}`, true);
            paintReadout();
          },
          p.help,
        );
      });
      voice.body.appendChild(params);
      if (readout) {
        voice.body.appendChild(readout);
        paintReadout();
      }
      if (spec.hint) {
        // Shape-owned, so the explanation of a deliberate port difference lives
        // beside the shape it belongs to rather than in the card builder.
        const hint = div('voice-hint');
        hint.textContent = spec.hint;
        voice.body.appendChild(hint);
      }
    } else {
      // The engine's own face: one figure per engine, above the macros that
      // change it. The screen is also a control on the wavetable — dragging it
      // scans MORPH across and sets TIMBRE up — so it is a picture of the table,
      // not an ornament beside it.
      const editVoice = (
        key: 'harmonics' | 'timbre' | 'morph' | 'aux' | 'decay' | 'colour',
        v: number,
      ): void => {
        inst.model = { ...voiceModel(inst), [key]: v };
        paint();
        voiceFace?.paint();
        pushChain();
        commit(`voice ${key}`, true);
      };
      voiceFace = voiceWidget(voice.body, () => voiceModel(inst), {
        name: voiceModelName(voiceModel(inst)),
        onScan: ({ morph, timbre }) => {
          inst.model = { ...voiceModel(inst), morph, timbre };
          paint();
          voiceFace?.paint();
          pushChain();
          commit('voice wavetable scan', true);
        },
      });

      // Three dials rather than three sliders: on the module these are the three
      // knobs that matter, so they are drawn as knobs. The second row is the rest
      // of the module's voice: its second output and the low-pass gate, which are
      // what make an engine sit in a mix rather than just choose its spectrum.
      const dial = (
        label: string,
        key: 'harmonics' | 'timbre' | 'morph' | 'aux' | 'decay' | 'colour',
        fallback: number,
      ): KnobSpec => ({
        label,
        value: voiceModel(inst)[key] ?? fallback,
        min: 0,
        max: 1,
        step: 0.01,
        fmt: (v) => `${Math.round(v * 100)}%`,
        onInput: (v) => editVoice(key, v),
      });
      knobRow(voice.body, [
        dial('Harm', 'harmonics', 0.5),
        dial('Timbre', 'timbre', 0),
        dial('Morph', 'morph', 0.66),
      ]);
      knobRow(voice.body, [
        dial('Aux', 'aux', 0),
        dial('Decay', 'decay', 0.5),
        dial('Colour', 'colour', 0.5),
      ]);
      const gateHint = div('voice-hint');
      gateHint.textContent = 'Aux blends the second output; Decay and Colour shape the low-pass gate.';
      voice.body.appendChild(gateHint);
    }
    soundPage.appendChild(voice.card);
  }

  /* -------------------------------------------------------- insert devices */
  const chain = fxChain();
  /** The chain's power switch, the same for every kind of device. */
  const powerOf = (dev: FxDevice, at: number) => ({
    active: dev.active !== false,
    toggle: () => void setDeviceActive(at, dev.active === false),
  });
  chain.forEach((dev, i) => {
    if (dev.kind === 'scopes') {
      const card = deviceCard(
        'Oscilloscope',
        dev.active === false ? 'inactive' : 'wave · l / r',
        i,
        'scopes',
        powerOf(dev, i),
      );
      if (dev.active === false) card.card.classList.add('device-inactive');
      if (scopeHost) {
        scopeHost.classList.remove('hidden');
        card.body.appendChild(scopeHost);
      } else {
        const missing = div('tune-info');
        missing.innerHTML = '<div class="dim">the scope canvases are missing from this page</div>';
        card.body.appendChild(missing);
      }
      fxPage.appendChild(card.card);
      // The card opens on the scales its device stores, and the pad writes them
      // back here, so a reopened song shows the picture it was left with. Read
      // after the card is in the document: the readout lives inside it.
      if (scopeHost) {
        scopeScales.span = scopeSpan(dev);
        scopeScales.gain = scopeGain(dev);
        paintScopeReadout();
        scopes?.drawPad();
      }
      return;
    }

    if (dev.kind === 'lissajous') {
      // sternmull's Oscilloscope 2.0: a lissajous display whose ink is a point on
      // a colour grid, whose presets set colour and drawing mode at once, and
      // whose screen keeps what it drew for as long as the trail lasts.
      const fields = lissajousFields(dev);
      const fgValue = fields.fg ?? traceColour(fields.hue, fields.level);
      const bgValue = fields.bg ?? hexColour(scopeColors().bg) ?? '#151515';
      const card = deviceCard(
        'Lissajous',
        dev.active === false ? 'inactive' : LISSAJOUS_MODES[fields.mode]?.toLowerCase() ?? 'line',
        i,
        'scopes',
        powerOf(dev, i),
      );
      if (dev.active === false) card.card.classList.add('device-inactive');
      // Wide like the Sound card: a figure wants the room, and the extra width
      // buys the rows back that the screen would otherwise cost in height.
      card.card.classList.add('device-wide');
      // The card's figure can also be pulled out into a window of its own.
      const detach = button('⤢', 'dev-btn');
      detach.title = 'Detach the figure into a window you can resize';
      detach.onclick = () => openScopeWindow(dev);
      const cardHead = card.card.firstElementChild;
      cardHead?.insertBefore(detach, cardHead.querySelector('.dev-btn'));
      // A deactivated device keeps its screen but drops its trace, like its
      // Oscilloscope sibling.
      const screen = div('scope scope-lissa');
      const screenCanvas = document.createElement('canvas');
      screen.appendChild(screenCanvas);
      card.body.appendChild(screen);
      const figure = new Lissajous(screenCanvas, () => ({
        ...lissajousFields(dev),
        on: dev.active !== false && dev.on,
      }));
      lissFigures.push(figure);

      // The colour grid: hue across, brightness up, and the handle where this
      // device's ink sits. Dragged, its ink follows the handle.
      const grid = div('scope-pad colour-grid');
      const gridCanvas = document.createElement('canvas');
      grid.appendChild(gridCanvas);
      card.body.appendChild(grid);
      let draggingGrid = false;
      const dragGrid = (e: PointerEvent): void => {
        const r = grid.getBoundingClientRect();
        if (!r.width || !r.height) return;
        const hue = Math.min(1, Math.max(0, (e.clientX - r.left) / r.width));
        const level = Math.min(1, Math.max(0, 1 - (e.clientY - r.top) / r.height));
        dev.hue = hue;
        dev.level = level;
        dev.fg = traceColour(hue, level);
        paintColourGrid(gridCanvas, lissajousFields(dev));
        figure.draw(true);
        refreshLissajousControls(dev);
        // A hand-picked colour is no longer a preset: the first select in the
        // card is the Preset one, and it says so straight away.
        const presetSelect = card.body.querySelector('select');
        if (presetSelect) presetSelect.value = 'custom';
        commit('lissajous colour', true);
      };
      grid.addEventListener('pointerdown', (e) => {
        draggingGrid = true;
        try {
          grid.setPointerCapture(e.pointerId);
        } catch {
          // Nothing to capture; the flag above carries the drag.
        }
        dragGrid(e);
      });
      grid.addEventListener('pointermove', (e) => {
        if (draggingGrid) dragGrid(e);
      });
      for (const done of ['pointerup', 'pointercancel'] as const) {
        grid.addEventListener(done, () => {
          draggingGrid = false;
        });
      }

      // Direct colours for the trace and the screen, separate from the colour
      // grid. Both are saved with the device and the detached window follows.
      const colours = div('liss-colours');
      const foreground = colourRow(colours, 'Foreground', fgValue, (hex) => {
        dev.fg = hex;
        figure.draw(true);
        refreshLissajousControls(dev);
        const presetSelect = card.body.querySelector('select');
        if (presetSelect) presetSelect.value = 'custom';
        commit('lissajous foreground', true);
      });
      const background = colourRow(colours, 'Background', bgValue, (hex) => {
        dev.bg = hex;
        figure.draw(true);
        refreshLissajousControls(dev);
        commit('lissajous background', true);
      });
      const reset = button('↺', 'dev-btn');
      reset.classList.add('liss-reset');
      reset.title = 'Reset colours to the colour grid and theme';
      reset.setAttribute('aria-label', reset.title);
      reset.onclick = () => resetLissajousColours(dev);
      colours.appendChild(reset);
      card.body.appendChild(colours);

      // A preset is a colour and a mode together, as on the device. Once the
      // colour is dragged off one, it reads Custom.
      const presetAt = LISSAJOUS_PRESETS.findIndex(
        (p) =>
          Math.abs(fields.hue - p.values.hue) < 0.003 &&
          Math.abs(fields.level - p.values.level) < 0.003 &&
          fields.mode === p.values.drawMode &&
          fgValue === traceColour(p.values.hue, p.values.level),
      );
      selectRow(
        card.body,
        'Preset',
        [...LISSAJOUS_PRESETS.map((p, n) => [String(n), p.name] as const), ['custom', 'Custom'] as const],
        presetAt >= 0 ? String(presetAt) : 'custom',
        (v) => {
          const p = LISSAJOUS_PRESETS[Number(v)];
          if (!p) return;
          dev.hue = p.values.hue;
          dev.level = p.values.level;
          dev.fg = traceColour(p.values.hue, p.values.level);
          dev.drawMode = p.values.drawMode;
          dev.trail = p.values.trail;
          commit('lissajous preset');
          refreshLissajousControls(dev);
          renderInstrumentEditor();
        },
      );
      selectRow(
        card.body,
        'Mode',
        LISSAJOUS_MODES.map((m, n) => [String(n), m] as const),
        String(fields.mode),
        (v) => {
          dev.drawMode = Number(v);
          commit('lissajous mode');
          refreshLissajousControls(dev);
          renderInstrumentEditor();
        },
      );
      const shape = div('param-pair');
      slider(shape, 'Scale', fields.scale, 0.3, 2.4, 0.01, (v) => `${v.toFixed(2)}×`, (v) => {
        dev.scale = v;
        commit('lissajous scale', true);
      });
      slider(shape, 'Trail', fields.trail, 0, 0.92, 0.01, (v) => (v < 0.02 ? 'off' : `${Math.round(v * 100)}%`), (v) => {
        dev.trail = v;
        commit('lissajous trail', true);
      });
      card.body.appendChild(shape);
      const switches = div('param-inline');
      switches.classList.add('liss-switches');
      checkRow(switches, 'Swap', fields.swap, (on) => {
        dev.swapXY = on;
        figure.draw(true);
        commit('lissajous swap');
      });
      const crosshairBox = checkRow(switches, 'Crosshair', fields.crosshair, (on) => {
        dev.crosshair = on;
        figure.draw(true);
        refreshLissajousControls(dev);
        commit('lissajous crosshair');
      });
      checkRow(switches, 'On', dev.on, (on) => {
        dev.on = on;
        figure.draw(true);
        commit('lissajous on');
      });
      card.body.appendChild(switches);
      let cardRainbow: boolean | null = null;
      lissajousCardSync.set(dev, (look) => {
        setColourControl(foreground, look.fg);
        const rainbow = look.mode === LISSAJOUS_RAINBOW_MODE;
        if (cardRainbow !== rainbow) {
          cardRainbow = rainbow;
          foreground.input.disabled = rainbow;
          foreground.input.title = rainbow ? RAINBOW_NOTE : '';
          foreground.row.classList.toggle('sw-disabled', rainbow);
        }
        setColourControl(background, look.bg);
        if (crosshairBox.checked !== look.crosshair) crosshairBox.checked = look.crosshair;
      });
      fxPage.appendChild(card.card);
      // The grid has no width until its card is in the page, so it is painted
      // once the card is, and again on every drag.
      refreshLissajousControls(dev);
      paintColourGrid(gridCanvas, lissajousFields(dev));
      figure.draw(true);
      return;
    }

    if (dev.kind === 'plugin') {
      // A hosted effect: the host owns its state and its window, so the card is
      // just its name, what it does here, and the way into its editor.
      const off = dev.active === false;
      const card = deviceCard(
        dev.pluginName || 'Plugin',
        off ? 'inactive' : 'host effect',
        i,
        'plugin',
        powerOf(dev, i),
      );
      if (off) card.card.classList.add('device-inactive');
      const note = div('tune-info');
      const crashed = Boolean(dev.pluginId && nativeEngine.crashedPlugins.has(dev.pluginId));
      note.innerHTML = crashed
        ? '<div class="dim">this plugin crashed the audio host and is left unloaded until Daruma Tauri restarts — remove it, or reload the project later</div>'
        : off
          ? '<div class="dim">deactivated: unloaded from the audio host, so it costs no CPU and adds no latency. Its settings and automation stay — activate it to hear it again</div>'
          : '<div class="dim">a hosted effect: it runs on this instrument’s audio, ahead of the built-in filters below it</div>';
      card.body.appendChild(note);
      const row = div('preset-row');
      const open = button('Plugin window', 'preset');
      open.disabled = !nativeEngine.connected || off;
      open.title = 'Open the effect’s own editor';
      open.onclick = () => void openInsertEditor(i);
      const paramsBtn = button('Parameters', 'preset');
      paramsBtn.disabled = !nativeEngine.connected || off;
      paramsBtn.title = 'List and edit this effect’s parameters inside the app';
      paramsBtn.onclick = () => void openPluginParams(state.instrument, insertSlotOf(fxChain(), i));
      row.append(open, paramsBtn);
      card.body.appendChild(row);
      fxPage.appendChild(card.card);
      return;
    }

    // The Philtermangler's card says its type on the pad and in the Type row, so
    // its head only has room for the one thing those cannot say: that it is off.
    const sub =
      dev.kind === 'filtermangler'
        ? dev.on
          ? ''
          : 'off'
        : dev.kind === 'kijambiya'
          ? GATE_PATTERNS[patternOf(dev)]?.name ?? 'custom'
          : dev.kind === 'sidechain'
            ? keyLabel(dev.key, i)
            : dev.type;
    const icon: DeviceIcon = dev.kind === 'filtermangler' ? 'filter' : dev.kind === 'kijambiya' ? 'gate' : 'effect';
    const card = deviceCard(
      fxName(dev.kind),
      dev.active === false ? 'inactive' : dev.on ? sub : 'off',
      i,
      icon,
      powerOf(dev, i),
    );
    if (dev.active === false) card.card.classList.add('device-inactive');
    // The pad and the gate strip are useless at knob-card size: those two cards
    // carry their kind so the sheet can give them a wider, taller body.
    if (dev.kind === 'filtermangler' || dev.kind === 'kijambiya') {
      card.card.classList.add(`device-${dev.kind}`);
    }

    if (dev.kind === 'filtermangler') {
      const automated = firstFilter(inst) === dev;
      filterPad(card.body, dev, automated);
      selectRow(
        card.body,
        'Type',
        FILTER_TYPES.map((ft) => [ft, FILTER_LABELS[ft]] as const),
        dev.type,
        (v) => {
          dev.type = v as FilterType;
          pushChain();
          commit('filter type');
          renderInstrumentEditor();
        },
      );
      // A comb's corner is the spacing of its teeth, so the same slider reads as
      // a pitch there; a ladder still has a corner like every other shape.
      hzSlider(card.body, dev.type.startsWith('comb') ? 'Comb' : 'Cutoff', dev.cutoff, (hz) => {
        dev.cutoff = hz;
        pushChain();
        if (automated) recordAutomation('fcut', state.instrument, cutoffValue(hz));
      });
      slider(card.body, 'Reso', dev.res, 0, 0.95, 0.01, (v) => v.toFixed(2), (v) => {
        dev.res = v;
        pushChain();
        if (automated) recordAutomation('fres', state.instrument, resValue(v));
      });
      // Drive runs the filter into its own soft clip; Mix puts it beside the dry
      // signal instead of only after it.
      slider(card.body, 'Drive', dev.drive, 0, 1, 0.01, (v) => (v === 0 ? 'off' : `${Math.round(v * 100)}%`), (v) => {
        dev.drive = v;
        pushChain();
      });
      slider(card.body, 'Mix', dev.mix, 0, 1, 0.01, (v) => `${Math.round(v * 100)}%`, (v) => {
        dev.mix = v;
        pushChain();
      });
      slider(card.body, 'Key', dev.track, 0, 2, 0.05, (v) => (v === 0 ? 'fixed' : `${Math.round(v * 100)}%`), (v) => {
        dev.track = v;
        pushChain();
      });
      // The corner's sweep and its envelope, folded away so the card is still
      // one screen: the pad and the five knobs are what get touched most.
      lfoSection(card.body, dev);
      envSection(card.body, dev);
    } else if (dev.kind === 'kijambiya') {
      // kijambiya: the pattern player and manual gates, then one folded group
      // per channel, the global effects and the output mixer. Alligator's front
      // panel, channel by channel.
      checkRow(card.body, 'Pattern on', dev.patternOn !== false, (on) => {
        dev.patternOn = on;
        pushChain();
        commit('pattern on');
      });
      selectRow(
        card.body,
        'Pattern',
        [
          ...GATE_PATTERNS.map((p, n) => [String(n), p.name] as const),
          ...(patternOf(dev) < 0 ? ([['custom', 'Custom'] as const] as const) : []),
        ],
        patternValue(dev),
        (v) => {
          // Custom is the state the three bands reach after they are drawn
          // apart; it is a label for those steps, not a figure to load.
          if (v === 'custom') return;
          const mask = GATE_MASKS[Number(v)];
          if (mask === undefined) return;
          // One pattern across the three gates, as a starting point: each band's
          // own strip can then be drawn away from it.
          dev.bands.forEach((b) => {
            b.steps = mask;
          });
          pushChain();
          commit('gate pattern');
          renderInstrumentEditor();
        },
      );
      selectRow(card.body, 'Resolution', syncOptions(), String(dev.gateSync), (v) => {
        dev.gateSync = Number(v);
        pushChain();
        commit('pattern resolution');
      });
      slider(card.body, 'Shuffle', dev.gateSwing, 0, 0.6, 0.01, (v) => (v === 0 ? 'straight' : `${Math.round(v * 100)}%`), (v) => {
        dev.gateSwing = v;
        pushChain();
      });
      slider(card.body, 'Shift', dev.gateShift, -16, 16, 1, (v) => (v === 0 ? 'none' : `${v > 0 ? '+' : ''}${v} step${Math.abs(v) === 1 ? '' : 's'}`), (v) => {
        dev.gateShift = Math.round(v);
        pushChain();
      });
      manualGateRow(card.body, dev);
      // One picture of the whole device: three waves on one sweep, their lamps
      // showing where each band is, and the spread dragged across it.
      sweepWidget(
        card.body,
        {
          shape: dev.lfoWave,
          hz: () => (dev.sweepSync < 0 ? dev.rate : syncHz(state.song.bpm, dev.sweepSync)),
          get spread() {
            return dev.spread;
          },
          bands: dev.bands.map((band, bi) => ({ depth: band.mod, hue: bi / 2 })),
        },
        (v) => {
          dev.spread = v;
          pushChain();
        },
        () => commit('sweep spread'),
      );
      dev.bands.forEach((band, bi) => bandSection(card.body, dev, band, bi));
      sweepSection(card.body, dev);
      phaserSection(card.body, dev);
      delaySection(card.body, dev);
      outputSection(card.body, dev);
    } else if (dev.kind === 'sidechain') {
      sidechainSection(card.body, dev, i);
    }

    checkRow(card.body, 'On', dev.on, (on) => {
      dev.on = on;
      pushChain();
      commit('device on');
      renderInstrumentEditor();
    });

    if (dev.kind === 'sidechain') {
      // The sidechain card has said what it does and from where; the filter
      // cards' note about which engine runs them would only argue with it.
    } else if (plugin) {
      // A plugin renders its own audio, so no filter of ours is in that path.
      const note = div('tune-info');
      note.innerHTML =
        '<div class="dim">inert: this instrument’s audio comes from the plugin host, so it never reaches this device</div>';
      card.body.appendChild(note);
    } else {
      const note = div('tune-info');
      note.innerHTML =
        '<div class="dim">the host’s own synth runs this chain — the same stages, so what you set above is what you hear</div>';
      card.body.appendChild(note);
    }
    fxPage.appendChild(card.card);
  });

  const add = document.createElement('select');
  add.className = 'device-add';
  add.title = 'Add an effect after the last device';
  const ph = document.createElement('option');
  ph.value = '';
  ph.textContent = '+ effect';
  add.appendChild(ph);
  for (const info of FX_KINDS) {
    const o = document.createElement('option');
    o.value = info.kind;
    o.textContent = info.name;
    add.appendChild(o);
  }
  add.onchange = () => {
    const kind = add.value as FxKind | '';
    add.value = '';
    if (kind) addFx(kind);
  };
  fxPage.appendChild(add);

  /* ------------------------------------------------------ modulation matrix */
  const modCard = deviceCard(
    'Modulation',
    'Any source to any parameter',
    undefined,
    'sound',
  );
  modCard.card.classList.add('device-wide');
  modCard.card.id = 'mod-card';
  const matrix = (inst.mod = normalizeMod(inst.mod));
  const destLabels = MOD_DESTS.map((_, i) => modDestLabel(i, inst));
  /** The curve previews in this card, so a source change redraws every route. */
  const routeCurves = new Set<() => void>();
  /** Bumped whenever the route rows are rebuilt, so a slow parameter read
   *  started from an old row cannot apply its answer to the new one. */
  let routeEditEpoch = 0;
  // One place every edit reports through, so the host is told before the undo
  // step is recorded and a held note follows the move.
  const pushMod = (label: string, merge = true): void => {
    engine.setMod(state.instrument, inst.mod);
    if (engine.playing) startPluginMod();
    commit(label, merge);
    for (const paint of routeCurves) paint();
  };
  /** Read plugin parameters when a route needs them, then redraw that route.
   *  The request is asynchronous because a plugin publishes its list on the
   *  host's main thread, and the matrix must not block the editor waiting. */
  const requestParamChoices = (): void => {
    // Force a read: a CLAP plugin can rescan its parameters after a preset,
    // and a cached destination list would keep retired ids in the matrix.
    // The values matter too, not only the ids: a route records the value it
    // found as its base, and restoring a stale one would move a knob the
    // plugin had been set to since the list was cached.
    void loadModParamChoices(state.instrument, true).then((choices) => {
      if (state.song.instruments[state.instrument] !== inst || !routesBox.isConnected) return;
      let assigned = false;
      for (const route of matrix.routes) {
        if (route.dest !== MOD_PLUGIN_PARAM || route.param !== undefined) continue;
        const first = choices[0];
        if (!first) break;
        applyModParamChoice(route, first);
        assigned = true;
      }
      if (assigned) pushMod('mod plugin parameter', false);
      drawRoutes();
    });
  };

  cardSection(modCard.body, 'Sources');
  const sourceHeading = (i: number): void => {
    const head = div('mod-source');
    head.textContent = MOD_SOURCES[i] ?? `Source ${i + 1}`;
    modCard.body.appendChild(head);
  };
  const shapeRow = (i: number): void => {
    const row = div('param');
    const l = document.createElement('label');
    l.textContent = 'Shape';
    const sel = document.createElement('select');
    sel.className = 'mix-select';
    LFO_WAVES.forEach((w, n) => {
      const o = document.createElement('option');
      o.value = String(n);
      o.textContent = w.name;
      sel.appendChild(o);
    });
    sel.value = String(matrix.sources[i]!.wave);
    sel.onchange = () => {
      matrix.sources[i]!.wave = Number(sel.value);
      pushMod(`mod ${MOD_SOURCES[i]} shape`, false);
    };
    row.append(l, sel);
    modCard.body.appendChild(row);
  };

  for (let i = 0; i < 2; i++) {
    sourceHeading(i);
    shapeRow(i);
    slider(
      modCard.body,
      'Rate',
      matrix.sources[i]!.rate,
      0.01,
      20,
      0.01,
      (v) => `${v.toFixed(2)} Hz`,
      (v) => {
        matrix.sources[i]!.rate = v;
        pushMod(`mod ${MOD_SOURCES[i]} rate`);
      },
    );
    checkRow(modCard.body, 'Bipolar', matrix.sources[i]!.bipolar, (on) => {
      matrix.sources[i]!.bipolar = on;
      pushMod(`mod ${MOD_SOURCES[i]} bipolar`, false);
    });
  }

  sourceHeading(2);
  for (const [field, label, max] of [
    ['a', 'Attack', 4],
    ['d', 'Decay', 4],
    ['s', 'Sustain', 1],
    ['r', 'Release', 4],
  ] as const) {
    slider(
      modCard.body,
      label,
      matrix.sources[2]![field],
      field === 's' ? 0 : 0.001,
      max,
      0.001,
      (v) => (field === 's' ? v.toFixed(2) : `${(v * 1000).toFixed(0)} ms`),
      (v) => {
        matrix.sources[2]![field] = v;
        pushMod(`mod envelope ${label.toLowerCase()}`);
      },
    );
  }
  checkRow(modCard.body, 'Bipolar', matrix.sources[2]!.bipolar, (on) => {
    matrix.sources[2]!.bipolar = on;
    pushMod('mod envelope bipolar', false);
  });

  sourceHeading(3);
  slider(
    modCard.body,
    'Steps',
    matrix.sources[3]!.rate,
    0.1,
    30,
    0.1,
    (v) => `${v.toFixed(1)} /s`,
    (v) => {
      matrix.sources[3]!.rate = v;
      pushMod('mod random rate');
    },
  );
  slider(
    modCard.body,
    'Glide',
    matrix.sources[3]!.smooth,
    0,
    1,
    0.01,
    (v) => `${Math.round(v * 100)}%`,
    (v) => {
      matrix.sources[3]!.smooth = v;
      pushMod('mod random glide');
    },
  );
  checkRow(modCard.body, 'Bipolar', matrix.sources[3]!.bipolar, (on) => {
    matrix.sources[3]!.bipolar = on;
    pushMod('mod random bipolar', false);
  });

  sourceHeading(4);
  const velNote = div('tune-info');
  velNote.innerHTML =
    '<div class="dim">follows each note’s velocity, 0 to 1 — route it at Level, Filter cutoff or anything else</div>';
  modCard.body.appendChild(velNote);

  cardSection(modCard.body, 'Routes');
  const routesBox = div('mod-routes');
  const drawRoutes = (): void => {
    routeEditEpoch += 1;
    routesBox.innerHTML = '';
    routeCurves.clear();
    if (matrix.routes.length === 0) {
      const empty = div('tune-info');
      empty.innerHTML = '<div class="dim">nothing routed — add a route to move a parameter</div>';
      routesBox.appendChild(empty);
    }
    matrix.routes.forEach((route, i) => {
      const row = div('mod-route');
      const pick = (items: readonly string[], value: number, none: string, onPick: (n: number) => void) => {
        const sel = document.createElement('select');
        sel.className = 'mix-select';
        const off = document.createElement('option');
        off.value = String(none);
        off.textContent = none === '-1' && items === MOD_SOURCES ? '—' : none;
        sel.appendChild(off);
        items.forEach((name, n) => {
          const o = document.createElement('option');
          o.value = String(n);
          o.textContent = name;
          sel.appendChild(o);
        });
        sel.value = String(value);
        sel.onchange = () => onPick(Number(sel.value));
        return sel;
      };
      const srcSel = pick(MOD_SOURCES, route.src, '-1', (n) => {
        route.src = n;
        pushMod('mod route source', false);
      });
      srcSel.title = 'What moves the parameter';
      const arrow = document.createElement('span');
      arrow.className = 'mod-arrow';
      arrow.textContent = '→';
      const dstSel = pick(destLabels, route.dest, '-1', (n) => {
        const previous = { ...route };
        route.dest = Math.max(0, n);
        if (previous.dest === MOD_PLUGIN_PARAM && route.dest !== MOD_PLUGIN_PARAM) {
          restorePluginModRoute(state.instrument, previous);
        }
        if (route.dest === MOD_PLUGIN_PARAM && route.param === undefined) {
          // Read fresh values before the route is armed: the selected
          // parameter's current value is the base a stop has to restore.
          requestParamChoices();
        }
        pushMod('mod route destination', false);
        drawRoutes();
      });
      dstSel.title = 'The parameter it moves';
      dstSel.value = String(route.dest);
      // The destination select has no "none", so drop the placeholder it got.
      const ph = dstSel.querySelector('option[value="-1"]');
      if (ph) ph.remove();

      let paramSel: HTMLSelectElement | null = null;
      if (route.dest === MOD_PLUGIN_PARAM) {
        paramSel = document.createElement('select');
        paramSel.className = 'mix-select mod-param';
        paramSel.title = 'The plugin parameter this route moves';
        const choices = modParamCache.get(state.instrument) ?? [];
        const none = document.createElement('option');
        none.value = '';
        none.textContent = choices.length
          ? 'choose parameter…'
          : modParamCache.has(state.instrument)
            ? 'no plugin parameters'
            : 'reading parameters…';
        paramSel.appendChild(none);
        const live = currentModParam(state.instrument, route);
        if (!live && route.param !== undefined) {
          const gone = document.createElement('option');
          gone.value = '';
          gone.textContent = `${route.paramName ?? 'missing parameter'} · absent`;
          paramSel.appendChild(gone);
        }
        choices.forEach((choice) => {
          const o = document.createElement('option');
          o.value = modParamChoiceKey(choice);
          o.textContent = choice.label;
          paramSel!.appendChild(o);
        });
        if (live) paramSel.value = modParamChoiceKey(live);
        paramSel.disabled = choices.length === 0;
        let paramChoiceRead = 0;
        paramSel.onchange = () => {
          const choice = choices.find((c) => modParamChoiceKey(c) === paramSel!.value);
          if (!choice) return;
          const key = modParamChoiceKey(choice);
          const read = ++paramChoiceRead;
          const epoch = routeEditEpoch;
          // The list may have been cached for a while and the plugin's editor
          // or sheet may have moved this knob since. Read it again before the
          // route takes its base, so removing the route restores what the
          // plugin actually holds now, not what it held at cache time.
          void loadModParamChoices(state.instrument, true).then((fresh) => {
            if (read !== paramChoiceRead || epoch !== routeEditEpoch) return;
            if (!matrix.routes.includes(route) || route.dest !== MOD_PLUGIN_PARAM) return;
            const next =
              fresh.find((c) => modParamChoiceKey(c) === key) ??
              fresh.find((c) => c.uid === choice.uid && c.param.id === choice.param.id) ??
              fresh.find((c) => c.pluginId === choice.pluginId && c.param.id === choice.param.id);
            if (!next) {
              setStatus(`${choice.label} is no longer published by the plugin`);
              drawRoutes();
              return;
            }
            const previous = { ...route };
            applyModParamChoice(route, next);
            if (!sameModParamTarget(previous, route)) {
              restorePluginModRoute(state.instrument, previous);
            }
            pushMod('mod plugin parameter', false);
            drawRoutes();
          });
        };
        if (!modParamCache.has(state.instrument)) requestParamChoices();
      }

      const depth = document.createElement('input');
      depth.type = 'range';
      depth.min = '-100';
      depth.max = '100';
      depth.step = '1';
      depth.value = String(Math.round(route.amount * 100));
      depth.title = 'How far it moves the parameter, as a percentage of its range';
      const depthOut = document.createElement('span');
      depthOut.className = 'val';
      const showDepth = (): void => {
        depthOut.textContent = `${route.amount > 0 ? '+' : ''}${Math.round(route.amount * 100)}`;
      };
      showDepth();
      depth.oninput = () => {
        route.amount = Number(depth.value) / 100;
        showDepth();
        pushMod('mod depth');
      };

      const bySel = pick(MOD_SOURCES, route.by, '-1', (n) => {
        route.by = n;
        pushMod('mod route by', false);
      });
      bySel.title = 'Scale this route’s depth with another source: a modulator of a modulator';
      // The row's curve is the route in one picture: source shape, depth and
      // polarity, drawn on the same dark well as the filter responses.
      const curve = document.createElement('canvas');
      curve.className = 'mod-curve';
      const paintCurve = (): void => drawModRouteCurve(curve, matrix, route);
      routeCurves.add(paintCurve);
      requestAnimationFrame(() => requestAnimationFrame(paintCurve));
      const del = document.createElement('button');
      del.className = 'mod-del';
      del.textContent = '×';
      del.title = 'Remove this route';
      del.onclick = () => {
        const [removed] = matrix.routes.splice(i, 1);
        if (removed) restorePluginModRoute(state.instrument, removed);
        pushMod('remove route', false);
        drawRoutes();
      };
      row.append(srcSel, arrow, dstSel);
      if (paramSel) row.appendChild(paramSel);
      row.append(depth, depthOut, bySel, curve, del);
      routesBox.appendChild(row);
    });
    const addRow = div('mod-add-row');
    const addBtn = document.createElement('button');
    addBtn.className = 'mod-add';
    addBtn.textContent = '+ route';
    addBtn.onclick = () => {
      if (matrix.routes.length >= MAX_MOD_ROUTES) {
        setStatus(`${MAX_MOD_ROUTES} routes is the limit for one instrument`);
        return;
      }
      matrix.routes.push({ src: 0, dest: 0, amount: 0.5, by: -1 });
      pushMod('add route', false);
      drawRoutes();
    };
    addRow.appendChild(addBtn);
    if (matrix.routes.length > 0) {
      const clearBtn = document.createElement('button');
      clearBtn.className = 'mod-add';
      clearBtn.textContent = 'clear';
      clearBtn.title = 'Remove every route, keeping the sources';
      clearBtn.onclick = () => {
        const removed = matrix.routes.slice();
        matrix.routes = [];
        for (const route of removed) restorePluginModRoute(state.instrument, route);
        pushMod('clear routes', false);
        drawRoutes();
      };
      addRow.appendChild(clearBtn);
    }
    routesBox.appendChild(addRow);
  };
  modCard.body.appendChild(routesBox);
  const modHint = div('tune-info');
  modHint.innerHTML =
    '<div class="dim">Shape routes move the vector figure per voice. Plugin-parameter routes move a knob on the host at about 30 Hz while the transport runs; the same source and depth, no modal window, and no waiting for the next note. Audio Units, VST3 controllers, CLAP plugins and VST2 plugins publish their lists here.</div>';
  modCard.body.appendChild(modHint);
  drawRoutes();
  if (matrix.routes.some((r) => r.dest === MOD_PLUGIN_PARAM) && !modParamCache.has(state.instrument)) {
    requestParamChoices();
  }
  modPage.appendChild(modCard.card);
}

/* -------------------------------------------------------------------- tuning */

/**
 * Rebuild the note columns, the chosen spelling first and the rest in the order
 * NOTATIONS lists them, then redraw the grid and remember the choice.
 */
function applyColumns(): void {
  const order = NOTATIONS.map((n) => n.id);
  state.columns = [state.notation, ...order.filter((n) => n !== state.notation && state.columns.includes(n))];
  try {
    localStorage.setItem('edo.columns', JSON.stringify(state.columns));
  } catch {
    // Storage may be unavailable; the columns still apply.
  }
  // Resize rather than redraw: the note block is a column wider or narrower,
  // and its width is measured in layout().
  view.resize();
  view.draw();
  updateStatusLine();
  renderLegend();
}

/**
 * Set the spelling of the first column. The other columns stay beside it, and
 * the choice is remembered the way every other tuning setting is.
 */
function setNotation(n: Notation): void {
  state.notation = n;
  try {
    localStorage.setItem('edo.notation', n);
  } catch {
    // Storage may be unavailable; the notation still applies.
  }
  applyColumns();
  renderTuningPanel();
}

/** Add or remove one note column. The first column always follows First column. */
function toggleColumn(n: Notation): void {
  if (n === state.notation) return;
  const on = state.columns.includes(n);
  state.columns = on ? state.columns.filter((c) => c !== n) : [...state.columns, n];
  applyColumns();
  renderTuningPanel();
  const label = NOTATIONS.find((c) => c.id === n)?.label ?? n;
  setStatus(on ? `${label} column removed` : `${label} column added`);
}

/* ----------------------------------------------------------- scale explorer */

/** Signed cents, as the table prints them: the minus is the typographic one. */
function signedCents(x: number): string {
  return `${x < 0 ? '\u2212' : '+'}${Math.abs(x).toFixed(1)}\u00a2`;
}

/**
 * Hear the instrument on screen: a C4 in the song's own tuning, held for a beat.
 * The panel is where a voice is built, so it is also where it is checked — the
 * button plays the settings as they stand, without writing a note to try them.
 */
function testInstrument(): void {
  const inst = state.song.instruments[state.instrument];
  if (!inst) return;
  if (inst.plugin && !nativeEngine.connected) {
    setStatus(`${inst.name} is a plugin — the audio host is not connected`);
    return;
  }
  const t = state.song.tuning;
  // A sample's first unmuted zone is its natural audition: its root plays at
  // the recorded pitch, and for a slice instrument that is the first slice.
  const zone = inst.source === 'sample' ? inst.zones?.find((z) => !z.mute) : undefined;
  if (inst.source === 'sample' && !zone) {
    setStatus(`${inst.name} has no unmuted zones to hear`);
    return;
  }
  const degree = zone ? zone.root : Math.round((60 * t.divisions) / 12);
  previewDegree(degree);
  const voice = inst.vector ? vectorName(inst.vector) : voiceModelName(voiceModel(inst));
  setStatus(`Heard ${inst.name} — ${zone ? `zone at degree ${zone.root}` : voice}`);
}

/** Sound one degree of the loaded tuning in the selected instrument. */
let previewTimer = 0;
let previewInst = -1;
function previewDegree(degree: number): void {
  const instIndex = state.instrument;
  const inst = state.song.instruments[instIndex];
  if (!inst) return;
  if (inst.plugin && !nativeEngine.connected) {
    setStatus(`${inst.name} is a plugin — the audio host is not connected`);
    return;
  }
  window.clearTimeout(previewTimer);
  previewInst = instIndex;
  void engine.noteOn(hzOf(state.song.tuning, degree), instIndex, inst, 1);
  // Each click gets its own full gate: an earlier click's timer must not cut
  // off the note the latest click started.
  previewTimer = window.setTimeout(() => {
    previewTimer = 0;
    engine.noteOff(instIndex);
  }, 900);
}

/** Redraw the explorer when it is open, so it follows a tuning or notation change. */
function refreshScaleExplorer(): void {
  if ($('scale-modal').classList.contains('hidden')) return;
  renderScaleExplorer();
}

function openScaleExplorer(): void {
  shutPianoKeysHook();
  renderScaleExplorer();
  $('scale-modal').classList.remove('hidden');
}

function closeScaleExplorer(): void {
  if (previewTimer) {
    window.clearTimeout(previewTimer);
    previewTimer = 0;
    engine.noteOff(previewInst);
  }
  $('scale-modal').classList.add('hidden');
}

/**
 * The whole period of the loaded tuning, one row per degree: what the tuning
 * itself plays, the small ratio nearest to it, the 12-TET note it is nearest to
 * and how far off that is, and the maqam degree when the tuning names one. A
 * sparse scale shows its gaps here as empty 12-TET matches, which is the point:
 * you can see there is no major third before a chord is written.
 */
function renderScaleExplorer(): void {
  const t = state.song.tuning;
  const rows = scaleRows(t, { notation: state.notation });
  $('scale-title').textContent = `${t.name} \u00b7 ${t.divisions} degree${t.divisions === 1 ? '' : 's'}`;

  const lead = $('scale-lead');
  const missing = missingTetNotes(rows);
  const gapLine =
    missing.length === 0
      ? `every 12-TET note is within ${TET12_TOLERANCE_CENTS}\u00a2 of a degree`
      : `no degree within ${TET12_TOLERANCE_CENTS}\u00a2 of ${missing.join(', ')}`;
  lead.innerHTML = '';
  const line1 = document.createElement('div');
  line1.textContent = `step ${stepCents(t).toFixed(3)}\u00a2 \u00b7 root ${t.rootHz.toFixed(3)} Hz \u00b7 A4 \u2248 ${a4Hz(t).toFixed(2)} Hz \u00b7 click a row to hear it`;
  const line2 = document.createElement('div');
  line2.className = missing.length === 0 ? 'scale-miss ok' : 'scale-miss';
  line2.textContent = gapLine;
  lead.append(line1, line2);

  const grid = $('scale-grid');
  grid.innerHTML = '';
  const table = document.createElement('table');
  const head = document.createElement('tr');
  for (const [label, cls] of [
    ['deg', 'num'],
    ['name', 'name'],
    ['cents', 'num'],
    ['ratio', 'num'],
    ['12-TET', 'num'],
    ['maqam', 'num'],
  ] as const) {
    const th = document.createElement('th');
    th.textContent = label;
    th.className = cls;
    head.appendChild(th);
  }
  const thead = document.createElement('thead');
  thead.appendChild(head);
  table.appendChild(thead);
  const body = document.createElement('tbody');

  const cell = (text: string, cls = ''): HTMLTableCellElement => {
    const td = document.createElement('td');
    td.className = cls;
    td.textContent = text;
    return td;
  };
  /** A name with the distance from it, so "near" is never a bare claim. */
  const named = (name: string, gap: number, ok: boolean): HTMLTableCellElement => {
    const td = document.createElement('td');
    td.className = 'num';
    td.append(document.createTextNode(name));
    const span = document.createElement('span');
    span.className = ok ? 'gap near' : 'gap';
    span.textContent = signedCents(gap);
    td.appendChild(span);
    return td;
  };

  for (const row of rows) {
    const tr = document.createElement('tr');
    tr.title = `${row.label} · degree ${row.degree} · ${row.hz.toFixed(2)} Hz · ${signedCents(row.cents)} into the period · ×${(row.hz / t.rootHz).toFixed(4)} of the root`;
    const ratioOk = Math.abs(row.ratioGap) <= 5;
    const tetOk = Math.abs(row.tet.gap) <= TET12_TOLERANCE_CENTS;
    const maqamCell = row.maqam
      ? named(row.maqam.degree.label, row.maqam.gap, Math.abs(row.maqam.gap) <= 5)
      : cell('\u2014', 'num dim');
    if (row.maqam) maqamCell.title = `${row.maqam.degree.latin} ${row.maqam.degree.arabic}`;
    tr.append(
      cell(String(row.step), 'num dim'),
      cell(row.label, 'name'),
      cell(row.cents.toFixed(1), 'num'),
      named(`${row.ratio.n}/${row.ratio.d}`, row.ratioGap, ratioOk),
      named(row.tet.name, row.tet.gap, tetOk),
      maqamCell,
    );
    tr.onclick = () => {
      previewDegree(row.degree);
      for (const other of grid.querySelectorAll('tr.on')) other.classList.remove('on');
      tr.classList.add('on');
      setStatus(
        `${row.label} \u00b7 ${row.hz.toFixed(2)} Hz \u00b7 ${signedCents(row.cents)} \u00b7 ${row.ratio.n}/${row.ratio.d} ${signedCents(row.ratioGap)} \u00b7 12-TET ${row.tet.name} ${signedCents(row.tet.gap)}`,
      );
    };
    body.appendChild(tr);
  }
  table.appendChild(body);
  grid.appendChild(table);

  $('scale-count').textContent =
    `${rows.length} degree${rows.length === 1 ? '' : 's'} · ${missing.length === 0 ? 'all twelve 12-TET notes present' : `${missing.length} of 12 12-TET notes missing`}`;
}

function renderTuningPanel(): void {
  const box = $('tuning-ui');
  const t = state.song.tuning;
  box.innerHTML = '';
  // What is loaded, first: a closed group must never hide which tuning the song
  // is in, so the name, step and A4 sit above every group.
  const info = div('tune-info');
  info.innerHTML = `<div class="tune-name">${t.name}</div><div class="dim">step ${stepCents(t).toFixed(3)}¢ · A4 ≈ ${a4Hz(t).toFixed(2)} Hz · ${t.divisions} keys / period</div>`;
  const tuneName = info.querySelector('.tune-name');
  if (tuneName) (tuneName as HTMLElement).dataset.noI18n = '';
  box.appendChild(info);

  // Each family of presets is one collapsible group whose label names the one in
  // use: the panel was ~55 buttons tall, and the pattern needs that room more.
  const group = (label: string, open: boolean): { root: HTMLDetailsElement; body: HTMLDivElement } => {
    const root = document.createElement('details');
    root.className = 'tune-group';
    root.open = open;
    const summary = document.createElement('summary');
    summary.textContent = label;
    const body = div('preset-row');
    root.append(summary, body);
    return { root, body };
  };

  const activeSystem = TUNING_SYSTEMS.find((s) => t.name === systemTuning(s.id, t.rootHz).name);
  const activeMaqam = MAQAMAT.find((m) => t.type === 'scale' && t.name === `Maqam ${m.name}`);
  const isEdo = t.type === 'edo';

  const edos = group(`Equal division · ${isEdo ? t.divisions : '—'}`, isEdo);
  for (const n of EDO_PRESETS) {
    const active = isEdo && t.divisions === n;
    const b = button(String(n), active ? 'preset active' : 'preset');
    b.title = `${n} equal divisions of the octave`;
    b.onclick = () => applyTuning(edoTuning(n, { rootHz: t.rootHz, periodCents: t.periodCents }));
    edos.body.appendChild(b);
  }
  box.appendChild(edos.root);

  const systems = group(`Temperament · ${activeSystem?.name ?? '—'}`, !!activeSystem);
  for (const s of TUNING_SYSTEMS) {
    const active = t.name === systemTuning(s.id, t.rootHz).name;
    const b = button(s.name, active ? 'preset active' : 'preset');
    b.title = s.title;
    b.onclick = () => applyTuning(systemTuning(s.id, t.rootHz));
    systems.body.appendChild(b);
  }
  box.appendChild(systems.root);

  const maqamat = group(`Maqam · ${activeMaqam?.name ?? '—'}`, !!activeMaqam);
  for (const m of MAQAMAT) {
    const active = activeMaqam?.id === m.id;
    const b = button(m.name, active ? 'preset active' : 'preset');
    b.title = `Maqam ${m.name} as a seven-note scale, degrees in 24-EDO (50¢ steps)`;
    b.onclick = () => applyTuning(maqamTuning(m, t.rootHz));
    maqamat.body.appendChild(b);
  }
  box.appendChild(maqamat.root);

  // The user's own shelf. It is separate from the factory families: these are
  // tunings authored here and kept outside the song, so one can be reused in a
  // different project without carrying the whole project along.
  const bank: SavedTuning[] = loadTuningBank();
  const mine = group(`My tunings · ${bank.length}`, false);
  if (bank.length === 0) {
    const empty = div('te-hint');
    empty.textContent = 'Save a tuning here to reuse it across songs.';
    mine.body.appendChild(empty);
  } else {
    for (const saved of bank) {
      const row = div('preset-row tune-bank-row');
      const active = t.name === saved.tuning.name;
      const load = button(saved.tuning.name, active ? 'preset active' : 'preset');
      load.dataset.noI18n = '';
      load.title = `${tuningSummary(saved.tuning)} — click to load`;
      load.onclick = () => applyTuning(saved.tuning);
      const remove = button('×', 'preset');
      remove.title = `Remove ${saved.tuning.name} from My tunings`;
      remove.onclick = () => {
        if (deleteSavedTuning(saved.id)) {
          renderTuningPanel();
          setStatus(`Removed ${saved.tuning.name} from My tunings`);
        } else {
          setStatus('Could not update My tunings — browser storage is unavailable');
        }
      };
      row.append(load, remove);
      mine.body.appendChild(row);
    }
  }
  const newTuning = button('New tuning…', 'preset');
  newTuning.title = 'Start a fresh 12-EDO tuning in the editor';
  newTuning.onclick = () => tuningEditor.open(edoTuning(12, { name: 'Untitled tuning' }));
  mine.body.appendChild(newTuning);
  const saveCurrent = button('Save current tuning…', 'preset');
  saveCurrent.title = 'Open the tuning editor with the current tuning';
  saveCurrent.onclick = () => tuningEditor.open(state.song.tuning);
  mine.body.appendChild(saveCurrent);
  box.appendChild(mine.root);

  // Note columns. This panel is the only place the spelling is chosen: the
  // first column follows the First list, and every chip adds another spelling
  // beside it, so two notations can be read against each other in one row.
  const firstColumn = selectRow(
    box,
    'First column',
    NOTATIONS.map((n) => [n.id, n.label]),
    state.notation,
    (v) => setNotation(v as Notation),
  );
  firstColumn.title = 'The spelling in the first note column';
  // Same label column as the number fields below it, so the panel reads as one
  // form instead of three slightly different ones. (`selectRow` hands back the
  // select; the row it sits in is what carries the label.)
  firstColumn.parentElement?.classList.add('tune-field');

  const columns = group(`More note columns · ${state.columns.length}`, false);
  for (const choice of NOTATIONS) {
    if (choice.id === state.notation) continue;
    const on = state.columns.includes(choice.id);
    const b = button(choice.label, on ? 'preset active' : 'preset');
    b.title = `${on ? 'Remove' : 'Add'} a ${choice.label} column beside the first`;
    b.onclick = () => toggleColumn(choice.id);
    columns.body.appendChild(b);
  }
  box.appendChild(columns.root);

  const wrap = div('tune-grid');

  const divRow = div('param');
  const divLabel = document.createElement('label');
  divLabel.textContent = 'Divisions';
  const divInput = document.createElement('input');
  divInput.type = 'number';
  divInput.min = '1';
  // Equal divisions stop at 64; a Scala scale may still have as many notes as
  // it likes, so the field only tightens for EDOs.
  divInput.max = t.type === 'edo' ? String(MAX_EDO) : '1024';
  divInput.title = t.type === 'edo' ? `1 to ${MAX_EDO} equal divisions` : 'Notes in this scale';
  divInput.value = String(t.divisions);
  divInput.onchange = () => {
    const n =
      t.type === 'edo'
        ? Math.max(1, Math.min(MAX_EDO, parseInt(divInput.value, 10) || 12))
        : Math.max(1, Math.min(1024, parseInt(divInput.value, 10) || 12));
    if (t.type === 'edo') {
      applyTuning(edoTuning(n, { rootHz: t.rootHz, periodCents: t.periodCents }));
    } else {
      applyTuning({ ...t, divisions: n });
    }
  };
  divRow.append(divLabel, divInput);

  const perRow = div('param');
  const perLabel = document.createElement('label');
  perLabel.textContent = 'Period';
  const perInput = document.createElement('input');
  perInput.type = 'number';
  perInput.min = '1.01';
  perInput.max = '8';
  perInput.step = '0.01';
  perInput.value = Math.pow(2, t.periodCents / 1200).toFixed(3);
  perInput.onchange = () => {
    const ratio = Math.max(1.01, Math.min(8, parseFloat(perInput.value) || 2));
    applyTuning({ ...t, periodCents: 1200 * Math.log2(ratio) });
  };
  perRow.append(perLabel, perInput);

  const rootRow = div('param');
  const rootLabel = document.createElement('label');
  rootLabel.textContent = 'Root Hz';
  const rootInput = document.createElement('input');
  rootInput.type = 'number';
  rootInput.min = '1';
  rootInput.max = '2000';
  rootInput.step = '0.001';
  rootInput.value = t.rootHz.toFixed(3);
  rootInput.onchange = () => {
    const hz = Math.max(1, parseFloat(rootInput.value) || 16.35);
    applyTuning({ ...t, rootHz: hz });
  };
  rootRow.append(rootLabel, rootInput);

  wrap.append(divRow, perRow, rootRow);
  box.appendChild(wrap);

  // Two file loads and the explorer, side by side: the panel's actions should be
  // one row, not three full-width bars.
  const files = div('preset-row');
  const sclBtn = button('Load .scl', 'preset');
  sclBtn.title = 'Load a Scala scale file: any number of notes, in cents or ratios';
  sclBtn.onclick = () => $input('scl-input').click();
  files.appendChild(sclBtn);
  const kbmBtn = button('Load .kbm', 'preset');
  kbmBtn.title = 'Scala keyboard mapping: which MIDI key plays which degree';
  kbmBtn.onclick = () => $input('kbm-input').click();
  files.appendChild(kbmBtn);
  if (t.kbm) {
    const clear = button('✕ map', 'preset');
    clear.title = 'Forget the keyboard mapping';
    clear.onclick = () => applyTuning({ ...t, kbm: null });
    files.appendChild(clear);
  }
  const edit = button('Edit tuning…', 'preset');
  edit.title = 'Author steps, period, root and a keyboard map; save or export .scl and .kbm';
  edit.onclick = () => tuningEditor.open(state.song.tuning);
  files.appendChild(edit);
  box.appendChild(files);
  if (t.kbm) {
    const mapInfo = div('tune-info');
    mapInfo.innerHTML = `<div class="dim">${kbmSummary(t.kbm)}</div>`;
    box.appendChild(mapInfo);
  }

  const explore = button('Scale explorer…', 'preset wide');
  explore.title =
    'Every degree of this tuning: cents, the nearest simple ratio, the nearest 12-TET note and the gap to it, and the maqam degree where one names the pitch — click a row to hear it';
  explore.onclick = () => openScaleExplorer();
  box.appendChild(explore);

  // The explorer is a view of the tuning, so it follows any change that redraws
  // this panel — a new tuning, a new notation, a loaded song.
  refreshScaleExplorer();
}

/* --------------------------------------------------------------------- order */

/** Pick an order slot: the pattern editor follows, so both views read one song. */
function selectOrder(order: number): void {
  const slot = Math.max(0, Math.min(order, state.song.order.length - 1));
  state.orderIndex = slot;
  const target = Math.min(state.song.order[slot] ?? 0, state.song.patterns.length - 1);
  state.patternIndex = target;
  view.setPattern(target);
  syncPatternSelect();
  renderOrder();
  if (!playAt && document.body.classList.contains('arranger')) {
    videoSync?.showAt(slot, 0);
  }
  updateStatusLine();
}

/** Step through the song order, wrapping at both ends. */
function stepOrderSlot(delta: number): void {
  const len = state.song.order.length;
  if (len < 2) {
    setStatus('Keep at least one order slot');
    return;
  }
  const next = (state.orderIndex + delta + len) % len;
  selectOrder(next);
  setStatus(`Order ${next + 1}/${len} · pattern ${String(state.patternIndex + 1).padStart(2, '0')}`);
}

/**
 * The workspaces in the centre: the pattern editor, the vertical piano roll,
 * the linear arranger and the mixer. Switching keeps the transport, the
 * selection and the song untouched; only the centre changes. The roll is not
 * a second editor with its own notes — it edits the same cells the grid draws.
 */
function setViewMode(mode: 'pattern' | 'arranger' | 'roll' | 'mixer'): void {
  const linear = mode === 'arranger';
  const rolling = mode === 'roll';
  const mixing = mode === 'mixer';
  const wasLinear = document.body.classList.contains('arranger');
  const wasRoll = document.body.classList.contains('roll');
  const wasMixer = document.body.classList.contains('mixer-view');
  document.body.classList.toggle('arranger', linear);
  document.body.classList.toggle('roll', rolling);
  document.body.classList.toggle('mixer-view', mixing);
  const pat = $('pattern-canvas') as HTMLElement;
  const lin = $('arranger-canvas') as HTMLElement;
  const rollCanvas = $('roll-canvas') as HTMLElement;
  pat.hidden = linear || rolling || mixing;
  ($('track-heads') as HTMLElement).hidden = linear || rolling || mixing;
  lin.hidden = !linear;
  rollCanvas.hidden = !rolling;
  const videoDock = document.getElementById('video-dock');
  if (videoDock) videoDock.hidden = !linear;
  const mixerBoard = document.getElementById('mixer-board');
  if (mixerBoard) mixerBoard.hidden = !mixing;
  $('btn-view-pattern').classList.toggle('on', !linear && !rolling && !mixing);
  $('btn-view-roll').classList.toggle('on', rolling);
  $('btn-view-arranger').classList.toggle('on', linear);
  $('btn-view-mixer').classList.toggle('on', mixing);
  if (mixing) {
    roll.hide();
    arranger.hide();
    renderMixer();
    setStatus('Mixer — master, track faders, sends, returns and VCA groups');
  } else if (linear) {
    roll.hide();
    arranger.show();
    arranger.fit();
    // The keyboard belongs to the visible surface. Without this, the hidden
    // pattern grid can keep focus and start receiving notes again.
    ($('arranger-canvas') as HTMLCanvasElement).focus({ preventScroll: true });
    if (!playAt) videoSync?.showAt(state.orderIndex, view.cursor.row);
    renderVideoPanel();
    setStatus(
      `Arranger — ${arranger.isVertical ? 'time runs down; the lanes are columns' : 'time runs across'} · wheel scrolls, ⌘-wheel or +/− zooms, 0 fits, double-click appends a block, Alt-click removes one`,
    );
  } else if (rolling) {
    arranger.hide();
    roll.show();
    ($('roll-canvas') as HTMLCanvasElement).focus({ preventScroll: true });
    setStatus(
      'Piano scroll — click writes, drag sets the gate · drag a bar moves · edges resize · ⌥click adds an attack · ⇧/right-drag erases · ⌘click selects',
    );
  } else {
    arranger.hide();
    roll.hide();
    view.draw();
    if (wasLinear || wasRoll || wasMixer) {
      ($('pattern-canvas') as HTMLCanvasElement).focus({ preventScroll: true });
      setStatus('Pattern — arrows move, keys write');
    }
  }
}

/**
 * The arranger's orientation is a view preference, not part of the song: the
 * same order, curves and clips are drawn either way. It is remembered per app.
 */
function setArrangerVertical(vertical: boolean, reveal = true): void {
  arranger.setOrientation(vertical);
  const button = document.getElementById('btn-arranger-vertical');
  button?.classList.toggle('on', vertical);
  button?.setAttribute('aria-pressed', vertical ? 'true' : 'false');
  try {
    localStorage.setItem('edo.arrangerVertical', vertical ? '1' : '0');
  } catch {
    // Storage may be unavailable; the view still changes.
  }
  if (reveal) setViewMode('arranger');
  setStatus(
    vertical
      ? 'Arranger vertical — time runs down, lanes are columns · ⌘⌥V toggles'
      : 'Arranger horizontal — time runs across · ⌘⌥V makes it vertical',
  );
}

function toggleArrangerVertical(): void {
  setArrangerVertical(!arranger.isVertical);
}

/** Bring the matrix into view without opening a window over the grid. */
function showModMatrix(): void {
  setInspectorCollapsed(false);
  selectInstTab('mod');
  const focus = (): void => {
    const card = document.getElementById('mod-card');
    if (!card) return;
    card.scrollIntoView({ block: 'nearest' });
    card.classList.add('mod-focus');
    window.setTimeout(() => card.classList.remove('mod-focus'), 900);
    // Deliberately no focus change: the menu brings the matrix into view and
    // the pattern grid keeps the keyboard. That is what makes the command safe
    // to use in the middle of writing.
    setStatus('Modulation in view — the pattern grid keeps the keyboard; Space still runs the transport');
  };
  // A song load can replace the editor in the same tick; wait for its cards.
  requestAnimationFrame(() => requestAnimationFrame(focus));
}

function renderOrder(): void {
  const box = $('order-list');
  box.innerHTML = '';
  state.song.order.forEach((patIdx, i) => {
    const b = button(String(patIdx).padStart(2, '0'), 'order-item');
    if (i === state.orderIndex) b.classList.add('active');
    b.title = `order ${i} → pattern ${patIdx}`;
    b.onclick = () => {
      state.orderIndex = i;
      const target = Math.min(patIdx, state.song.patterns.length - 1);
      state.patternIndex = target;
      view.setPattern(target);
      syncPatternSelect();
      renderOrder();
      updateStatusLine();
    };
    box.appendChild(b);
  });

  // The progression shelf sits beside the order, not in a modal: a chip is
  // meant to be dragged straight into the list. Clicking is the keyboard-safe
  // fallback for the same append action.
  const shelf = document.getElementById('order-progressions');
  if (shelf) {
    shelf.innerHTML = '';
    const progressions = loadChordLibrary().progressions;
    if (progressions.length === 0) {
      const hint = div('hint');
      hint.textContent = 'Save a progression in the chord library.';
      shelf.appendChild(hint);
    } else {
      for (const progression of progressions) {
        const chip = button(progression.name, 'preset order-prog');
        chip.draggable = true;
        chip.title = `Drag ${progression.name} into the order, or click to append its ${progression.steps.length} step${progression.steps.length === 1 ? '' : 's'}`;
        chip.onclick = () => {
          addProgressionToOrder(progression);
        };
        chip.ondragstart = (event) => {
          event.dataTransfer?.setData(PROGRESSION_DRAG, progression.id);
          if (event.dataTransfer) event.dataTransfer.effectAllowed = 'copy';
          chip.classList.add('dragging');
        };
        chip.ondragend = () => chip.classList.remove('dragging');
        shelf.appendChild(chip);
      }
    }
  }
}

function syncPatternSelect(): void {
  const sel = $('sel-pattern') as HTMLSelectElement;
  sel.innerHTML = '';
  state.song.patterns.forEach((p, i) => {
    const o = document.createElement('option');
    o.value = String(i);
    o.textContent = `${String(i).padStart(2, '0')} · ${p.name} · ${p.lines} rows`;
    sel.appendChild(o);
  });
  sel.value = String(state.patternIndex);
  syncPatternLength();
  updateWorkspaceMeta();
}

/** Keep the Rows field on the selected pattern, including after an undo/load. */
function syncPatternLength(): void {
  const input = document.getElementById('in-pat-lines') as HTMLInputElement | null;
  if (!input) return;
  const pat = state.song.patterns[state.patternIndex];
  input.value = String(pat?.lines ?? 64);
}

/**
 * Grow or shrink the selected pattern in place. The row array and its curves are
 * the same objects the order plays, so every order slot pointing here follows.
 */
function setPatternLines(lines: number): void {
  const pat = state.song.patterns[state.patternIndex];
  if (!pat) return;
  if (!Number.isFinite(lines) || lines < 1) {
    syncPatternLength();
    return;
  }
  const next = Math.min(1024, Math.round(lines));
  if (next === pat.lines) {
    syncPatternLength();
    return;
  }
  if (next > pat.lines) {
    while (pat.rows.length < next) {
      pat.rows.push(
        Array.from({ length: state.song.tracks.length }, () => ({
          note: null,
          inst: null,
          vol: null,
          fx: null,
        })),
      );
    }
  } else {
    pat.rows.length = next;
    for (const curve of pat.automation ?? []) {
      curve.points = curve.points.filter((point) => point.row < next);
    }
    pruneAutomation(pat);
  }
  pat.lines = next;
  view.cursor.row = Math.min(view.cursor.row, next - 1);
  view.setPattern(state.patternIndex);
  syncPatternSelect();
  renderSongInfo();
  updateStatusLine();
  commit('pattern length');
  // Rows changes the order's row map and the CPU density: the host and the
  // arranger must see the new length before the next block is scheduled.
  engine.sendSongState(state.song);
  arranger.invalidate();
  cpuPanel?.render();
  setStatus(`Pattern ${pat.name}: ${next} rows`);
}

/** A fresh pattern, selected but not yet in the order. */
function newPattern(): void {
  const p = makePattern(
    state.song.tracks.length,
    64,
    `Pattern ${String(state.song.patterns.length).padStart(2, '0')}`,
  );
  state.song.patterns.push(p);
  state.patternIndex = state.song.patterns.length - 1;
  view.setPattern(state.patternIndex);
  syncPatternSelect();
  renderSongInfo();
  updateStatusLine();
  commit('pattern add');
  setStatus(`New pattern ${p.name} — use + in Order to add it to the song`);
}

/** Copy notes, cells and curves, so the copy can diverge without touching the source. */
function duplicatePattern(): void {
  const src = state.song.patterns[state.patternIndex];
  if (!src) return;
  const copy = {
    name: `${src.name} copy`,
    lines: src.lines,
    rows: src.rows.map((row) =>
      row.map((cell) => ({
        note: cell.note,
        chord: cell.chord ? [...cell.chord] : undefined,
        inst: cell.inst,
        vol: cell.vol,
        fx: cell.fx ? { ...cell.fx } : null,
      })),
    ),
    automation: src.automation?.map((curve) => ({
      inst: curve.inst,
      target: curve.target,
      points: curve.points.map((point) => ({ ...point })),
    })),
  };
  state.song.patterns.push(copy);
  state.patternIndex = state.song.patterns.length - 1;
  view.setPattern(state.patternIndex);
  syncPatternSelect();
  renderSongInfo();
  updateStatusLine();
  commit('pattern duplicate');
  setStatus(`Duplicated ${src.name} — use + in Order to place it`);
}

/**
 * Turn a saved progression into order slots: each step gets its own copy of
 * the current pattern with one chord written at row 0. The copy keeps the
 * groove, effects and automation of the pattern the drop started from, while
 * the chord and its root motion live in that step's pattern. One commit covers
 * the whole progression, so Undo removes the full phrase.
 */
function addProgressionToOrder(progression: SavedProgression): boolean {
  const source = state.song.patterns[state.patternIndex];
  if (!source) {
    setStatus('No pattern is selected for the progression');
    return false;
  }
  const t = state.song.tuning;
  const result = writeProgression(source, progression, {
    tuning: t,
    baseRoot: view.chordRoot(),
    startTrack: view.cursor.track,
    instrument: state.instrument,
    chordWrite: state.chordWrite,
    speed: state.song.speed,
    trackVoices: state.song.tracks.map((track) => trackVoices(track)),
  });
  const skipped = result.skipped;
  if (result.patterns.length === 0) {
    setStatus(`Progression ${progression.name}: no step fits this tuning or these tracks`);
    return false;
  }
  // Every step lands on the selected track, so raise its voice count to fit
  // the largest chord written and let the engine and mixer follow.
  const targetTrack = Math.max(0, Math.min(state.song.tracks.length - 1, view.cursor.track));
  const target = state.song.tracks[targetTrack];
  let raisedVoices = false;
  if (target && result.voices > trackVoices(target)) {
    target.voices = Math.min(MAX_VOICES, result.voices);
    nativeEngine.setTrackVoices(targetTrack, trackVoices(target));
    raisedVoices = true;
  }
  const created = result.patterns.map((pattern) => {
    const index = state.song.patterns.length;
    state.song.patterns.push(pattern);
    return index;
  });
  state.song.order.push(...created);
  state.patternIndex = created[created.length - 1]!;
  state.orderIndex = state.song.order.length - 1;
  view.setPattern(state.patternIndex);
  syncPatternSelect();
  renderOrder();
  if (raisedVoices) renderMixer();
  renderSongInfo();
  updateStatusLine();
  engine.sendSongState(state.song);
  arranger?.invalidate();
  commit('progression to order');
  cpuPanel?.render();
  setStatus(
    `Progression ${progression.name} → ${created.length} order slot${created.length === 1 ? '' : 's'} · track ${trackNum(targetTrack)}` +
      (skipped > 0 ? ` · ${skipped} step${skipped === 1 ? '' : 's'} could not be placed` : ''),
  );
  return true;
}

/** Drop target for progression chips, and the click fallback for the same action. */
const PROGRESSION_DRAG = 'application/x-daruma-progression';
function bindProgressionDrop(): void {
  const box = $('order-list');
  box.addEventListener('dragover', (event) => {
    if (!Array.from(event.dataTransfer?.types ?? []).includes(PROGRESSION_DRAG)) return;
    event.preventDefault();
    if (event.dataTransfer) event.dataTransfer.dropEffect = 'copy';
    box.classList.add('drop-target');
  });
  box.addEventListener('dragleave', (event) => {
    if (!box.contains(event.relatedTarget as Node | null)) box.classList.remove('drop-target');
  });
  box.addEventListener('drop', (event) => {
    box.classList.remove('drop-target');
    const id = event.dataTransfer?.getData(PROGRESSION_DRAG) ?? '';
    if (!id) return;
    event.preventDefault();
    const progression = loadChordLibrary().progressions.find((entry) => entry.id === id);
    if (progression) addProgressionToOrder(progression);
  });
}

const TUTORIAL_VIEW_LABEL: Record<TutorialView, string> = {
  pattern: 'Pattern',
  arranger: 'Arranger',
  roll: 'Scroll',
  studio: 'Studio',
  mixer: 'Mixer',
};

let tutorialMixerTimer = 0;
let tutorialGuideKey = '';
let tutorialGuideCollapsed = false;
let tutorialGuideManual = false;

/**
 * Put the guide on the view it names. The studio always opens on Timing: the
 * edit it is used for is a cell's Start/Length values, not whichever tab was
 * last visited.
 */
function openTutorialView(target: TutorialView): void {
  switch (target) {
    case 'arranger':
      setViewMode('arranger');
      break;
    case 'roll':
      setViewMode('roll');
      break;
    case 'studio':
      studio.show('timing');
      break;
    case 'mixer': {
      setViewMode('mixer');
      const list = document.getElementById('vca-list');
      const rack = document.getElementById('mixer-rack');
      if (list && rack) {
        // Center the VCA bank in the mixer's own scroller. scrollIntoView can
        // leave this nested panel where it was in some webviews; the explicit
        // offset puts the bank under the eye on every host.
        const left =
          rack.scrollLeft +
          list.getBoundingClientRect().left -
          rack.getBoundingClientRect().left -
          (rack.clientWidth - list.offsetWidth) / 2;
        // Instant, not smooth: some webviews pause smooth scrolling when the
        // window is not focused, leaving this step apparently dead.
        rack.scrollTo({ left: Math.max(0, left), behavior: 'auto' });
        list.classList.remove('tutorial-focus');
        // Restart the highlight when the button is pressed again.
        void list.offsetWidth;
        list.classList.add('tutorial-focus');
        window.clearTimeout(tutorialMixerTimer);
        tutorialMixerTimer = window.setTimeout(() => list.classList.remove('tutorial-focus'), 1800);
      }
      setStatus('Mixer — master, track faders, sends, returns and VCA groups');
      break;
    }
    default:
      setViewMode('pattern');
      break;
  }
}

/** Select the tutorial's pattern and cell before opening the edit view. */
function applyTutorialFocus(focus: TutorialInfo['guide']['focus']): void {
  const slot = state.song.order.indexOf(focus.pattern);
  if (slot >= 0) {
    selectOrder(slot);
  } else {
    const pattern = Math.max(0, Math.min(focus.pattern, state.song.patterns.length - 1));
    state.patternIndex = pattern;
    view.setPattern(pattern);
    syncPatternSelect();
    renderOrder();
  }
  // An instrument lane belongs to the instrument the cell sounds through, not
  // whichever instrument happened to be selected before the guide was opened.
  const cell = state.song.patterns[state.patternIndex]?.rows[focus.row]?.[focus.track];
  const fallback = state.song.tracks[focus.track]?.inst ?? focus.track;
  const instrument = cell?.inst ?? fallback;
  if (state.song.instruments[instrument]) {
    state.instrument = instrument;
    renderInstrumentList();
    renderInstrumentEditor();
  }
  view.placeCursor(focus.row, focus.track);
  if (focus.auto) setAutomationLane(focus.auto);
}

/** Keep the header toggle and the step list in one collapsed/expanded state. */
function syncTutorialGuideToggle(): void {
  const steps = document.getElementById('tutorial-guide-steps') as HTMLElement | null;
  const toggle = document.querySelector<HTMLButtonElement>('#tutorial-guide .tutorial-path-toggle');
  if (steps) steps.hidden = tutorialGuideCollapsed;
  if (!toggle) return;
  toggle.textContent = tutorialGuideCollapsed ? 'Show' : 'Hide';
  toggle.title = tutorialGuideCollapsed ? 'Show the guided sequence' : 'Hide the guided sequence';
  toggle.setAttribute('aria-label', toggle.title);
  toggle.setAttribute('aria-expanded', String(!tutorialGuideCollapsed));
}


/**
 * The visible three-step path attached to the active tutorial song. It is
 * rebuilt only when the active tutorial changes, so editing the song does not
 * throw away focus or collapse state.
 */
function renderTutorialGuide(tutorial?: TutorialInfo): void {
  const host = document.getElementById('tutorial-guide');
  if (!host) return;
  const key = tutorial?.kind ?? '';
  if (key === tutorialGuideKey) return;
  tutorialGuideKey = key;
  tutorialGuideManual = false;
  // At the app's smallest window the editor needs the height more than the
  // three cards do; the heading and Show control still keep the guide visible.
  tutorialGuideCollapsed = window.innerHeight < 760;
  host.replaceChildren();
  host.hidden = !tutorial;
  if (!tutorial) {
    host.removeAttribute('aria-labelledby');
    host.setAttribute('aria-label', 'Tutorial guide');
    return;
  }
  host.removeAttribute('aria-label');
  host.setAttribute('aria-labelledby', 'tutorial-guide-title tutorial-guide-song');

  const guide = tutorial.guide;
  const viewLabel = (view: TutorialView) => translate(TUTORIAL_VIEW_LABEL[view]);
  const head = div('tutorial-path-head');
  const heading = document.createElement('h2');
  heading.id = 'tutorial-guide-title';
  heading.className = 'tutorial-path-title';
  heading.textContent = 'Guided sequence';
  const songTitle = document.createElement('span');
  songTitle.id = 'tutorial-guide-song';
  songTitle.className = 'tutorial-path-song';
  songTitle.dataset.noI18n = '';
  songTitle.textContent = translate(tutorial.title);
  const count = document.createElement('span');
  count.className = 'tutorial-path-count';
  count.textContent = '3 steps';
  const toggle = button(tutorialGuideCollapsed ? 'Show' : 'Hide', 'tutorial-path-toggle');
  toggle.type = 'button';
  toggle.setAttribute('aria-controls', 'tutorial-guide-steps');
  head.append(heading, songTitle, count, toggle);
  host.appendChild(head);

  const stepsBox = document.createElement('ol');
  stepsBox.id = 'tutorial-guide-steps';
  stepsBox.className = 'tutorial-path-steps';
  toggle.onclick = () => {
    tutorialGuideManual = true;
    tutorialGuideCollapsed = !tutorialGuideCollapsed;
    syncTutorialGuideToggle();
    setStatus(tutorialGuideCollapsed ? 'Tutorial guide hidden' : 'Tutorial guide shown');
  };
  syncTutorialGuideToggle();

  const steps: Array<{
    label: string;
    text: string;
    action: string;
    title: string;
    aria: string;
    run: () => void;
  }> = [
    {
      label: 'Listen for',
      text: guide.listen,
      action: 'Play A',
      title: 'Play from the opening A block, or stop the transport',
      aria: translate(`Play ${translate(tutorial.title)} from the opening A block, or stop`),
      run: () => {
        if (engine.playing) {
          stopPlayback();
          return;
        }
        // A listen step starts at the lesson's first block, not at whatever
        // part of the song the cursor was left on.
        selectOrder(0);
        view.placeCursor(0, view.cursor.track);
        void togglePlay();
      },
    },
    {
      label: 'Open',
      text: guide.view,
      action: 'Open',
      title: translate(`Open ${viewLabel(guide.openView)}`),
      aria: translate(`Open ${viewLabel(guide.openView)} for ${translate(tutorial.title)}`),
      run: () => {
        if (guide.openFocus) applyTutorialFocus(guide.openFocus);
        openTutorialView(guide.openView);
      },
    },
    {
      label: 'Edit to try',
      text: guide.edit,
      action: 'Set up',
      title: translate(`Select the tutorial cell and open ${viewLabel(guide.editView)}`),
      aria: translate(`Set up the tutorial edit in ${viewLabel(guide.editView)}`),
      run: () => {
        applyTutorialFocus(guide.focus);
        openTutorialView(guide.editView);
        setStatus(translate(`Tutorial edit — ${translate(guide.edit)}`));
      },
    },
  ];

  for (const [index, step] of steps.entries()) {
    const row = document.createElement('li');
    row.className = 'tutorial-step';
    const number = document.createElement('span');
    number.className = 'tutorial-step-num';
    number.textContent = String(index + 1);
    const body = div('tutorial-step-body');
    const label = div('tutorial-step-label');
    label.textContent = step.label;
    const text = document.createElement('p');
    text.className = 'tutorial-step-text';
    text.textContent = step.text;
    const action = button(step.action, 'preset tutorial-step-action');
    action.type = 'button';
    action.title = step.title;
    action.setAttribute('aria-label', step.aria);
    action.onclick = step.run;
    body.append(label, text, action);
    row.append(number, body);
    stepsBox.appendChild(row);
  }
  host.appendChild(stepsBox);
  syncTutorialGuideToggle();
}

// A live window needs no reload to regain the editor's height when it gets
// short. A manual Hide/Show is respected until the next tutorial.
window.addEventListener('resize', () => {
  if (!tutorialGuideKey || tutorialGuideManual) return;
  const collapsed = window.innerHeight < 760;
  if (collapsed === tutorialGuideCollapsed) return;
  tutorialGuideCollapsed = collapsed;
  syncTutorialGuideToggle();
});

function renderSongInfo(): void {
  const box = $('song-info');
  box.innerHTML = '';
  const titleRow = div('param');
  const label = document.createElement('label');
  label.textContent = 'Title';
  const input = document.createElement('input');
  input.type = 'text';
  input.className = 'wide-input';
  input.value = state.song.title;
  input.oninput = () => {
    state.song.title = input.value;
    renderProjectHeader();
  };
  titleRow.append(label, input);
  box.appendChild(titleRow);

  const dur = songDurationSeconds(state.song);
  const info = div('song-stats');
  info.innerHTML = `
    <div><span>Length</span><b>${dur.toFixed(1)}s</b></div>
    <div><span>Order</span><b>${state.song.order.length}</b></div>
    <div><span>Patterns</span><b>${state.song.patterns.length}</b></div>`;
  box.appendChild(info);

  const demos = div('preset-row');
  const demoTitle = document.createElement('span');
  demoTitle.className = 'hint';
  demoTitle.textContent = 'Demo';
  demos.appendChild(demoTitle);
  // A tutorial is a song, not a tuning preset: while one is open, do not also
  // light up the EDO demo chip that happens to share its division.
  const activeTutorial = TUTORIALS.find((tutorial) => state.song.title === tutorial.title);
  const onTutorial = activeTutorial !== undefined;
  for (const kind of ['12', '31', '53'] as const) {
    const active =
      !onTutorial && state.song.tuning.type === 'edo' && state.song.tuning.divisions === Number(kind);
    const b = button(`${kind}-EDO`, active ? 'preset active' : 'preset');
    b.title = `Load the ${kind}-EDO demo song`;
    b.onclick = () => loadDemo(kind);
    demos.appendChild(b);
  }
  box.appendChild(demos);

  // Short complete songs for learning the instrument. They live beside the
  // tuning demos because they are songs, not a separate guided mode: every
  // track, curve and mixer setting can be inspected and changed in place.
  const tutorials = div('preset-row');
  const tutorialTitle = document.createElement('span');
  tutorialTitle.className = 'hint';
  tutorialTitle.textContent = 'Tutorial';
  tutorials.appendChild(tutorialTitle);
  for (const tutorial of TUTORIALS) {
    const active = activeTutorial?.kind === tutorial.kind;
    const b = button(tutorial.label, active ? 'preset active' : 'preset');
    b.title = `${translate(tutorial.title)} — ${translate(tutorial.note)}`;
    b.onclick = () => loadDemo(tutorial.kind);
    tutorials.appendChild(b);
  }
  box.appendChild(tutorials);
  // The load status scrolls away; the strip above the editor keeps the lesson
  // attached to the song while the user opens patterns and mixer strips.
  renderTutorialGuide(activeTutorial);

  // The step-effect rule belongs to the song. A project written before it
  // starts with one-row effects, and ticking this switches it over; Undo puts
  // the song back. New songs start with the rule on.
  checkRow(
    box,
    'Hold step effects',
    state.song.fxHold !== false,
    (on) => {
      state.song.fxHold = on;
      commit('step FX hold');
    },
    'Hold step effects until the next note',
  );

  const clear = button('Clear pattern', 'preset wide');
  clear.onclick = () => {
    const p = state.song.patterns[state.patternIndex];
    if (!p) return;
    for (let r = 0; r < p.lines; r++) {
      for (let tr = 0; tr < state.song.tracks.length; tr++) {
        p.rows[r]![tr] = { note: null, inst: null, vol: null, fx: null };
      }
    }
    commit('clear pattern');
    view.draw();
    setStatus('Pattern cleared');
  };
  box.appendChild(clear);
  // The mixer is part of the song too, so it is rebuilt wherever the song
  // panel is: a load, an undo and an edit all go through here.
  renderMixer();
  renderProjectHeader();
}

/**
 * The mixer rack in the centre tab: a master strip, a strip for every track and
 * VCA, and the four return buses, as Daruma Rusty lays them out. A track's
 * fader and VCA scale every note on that track — exactly on the internal synth,
 * and on a hosted plugin's single bus by the newest note's track — and they are
 * applied where the voices are summed, so a note that is already sounding
 * follows the drag.
 */
let mixerSel = 0;

/** Move the selected-strip border without rebuilding the rack. */
function syncMixerSelection(): void {
  const list = $('mixer-list');
  if (!list) return;
  const sel = Math.max(0, Math.min(mixerSel, list.children.length - 1));
  Array.from(list.children).forEach((strip, i) => strip.classList.toggle('sel', i === sel));
}

/** Keep the master strip in step when the top bar or a learned control changes master gain. */
function syncMasterStrip(): void {
  const strip = $('master-strip');
  if (!strip) return;
  const input = strip.querySelector<HTMLInputElement>('input[type=range]');
  const out = strip.querySelector<HTMLElement>('.mix-val');
  const v = Math.round(state.song.masterGain * 100);
  if (input) input.value = String(v);
  if (out) out.textContent = dbText(v / 100);
}

const dbText = (g: number): string => (g <= 0.001 ? '−∞' : (20 * Math.log10(g)).toFixed(1));

/** Strip colours, in the order Daruma Rusty draws its track and instrument strips. */
const STRIP_COLORS = [
  'var(--accent)',
  'var(--accent-2)',
  'var(--pat-inst)',
  'var(--pat-vol)',
  'var(--code)',
  'var(--meter-c)',
  'var(--ok)',
  'var(--meter-b)',
];

function trackStripColor(index: number): string {
  return STRIP_COLORS[index % STRIP_COLORS.length]!;
}

/** Same colour order as Daruma Rusty's instrument dot and track strips. */
function instrumentColor(index: number): string {
  return trackStripColor(index * 3 + 1);
}

/** One mixer strip card: colour bar, title, controls. */
function mixStrip(parent: HTMLElement, title: string, color: string, extra = ''): HTMLElement {
  const strip = div(`mix-strip${extra ? ` ${extra}` : ''}`);
  const head = div('mix-strip-head');
  const bar = document.createElement('i');
  bar.className = 'mix-strip-bar';
  bar.style.background = color;
  const name = document.createElement('span');
  name.className = 'mix-strip-title';
  name.textContent = title;
  name.title = title;
  head.append(bar, name);
  const body = div('mix-strip-body');
  strip.append(head, body);
  parent.appendChild(strip);
  return body;
}

/** A labelled select row inside a strip. */
function mixSelectRow(parent: HTMLElement, label: string, select: HTMLSelectElement): void {
  const row = div('mix-row');
  row.classList.add('mix-select-row');
  const name = document.createElement('span');
  name.className = 'mix-name';
  name.textContent = label;
  row.append(name, select);
  parent.appendChild(row);
}

/**
 * A compact fader row: a short label, the range, and its value. Every strip in
 * the mixer (master, tracks, returns and VCAs) uses this one shape.
 */
function mixRow(
  parent: HTMLElement,
  label: string,
  min: number,
  max: number,
  step: number,
  value: number,
  fmt: (v: number) => string,
  title: string,
  onInput: (v: number) => void,
  onDone: () => void,
): void {
  const row = div('mix-row');
  const name = document.createElement('span');
  name.className = 'mix-name';
  name.textContent = label;
  name.title = title;
  const input = document.createElement('input');
  input.type = 'range';
  input.min = String(min);
  input.max = String(max);
  input.step = String(step);
  input.value = String(value);
  input.title = title;
  const val = document.createElement('span');
  val.className = 'mix-val';
  val.textContent = fmt(value);
  input.oninput = () => {
    const v = parseFloat(input.value);
    val.textContent = fmt(v);
    onInput(v);
  };
  input.onchange = onDone;
  row.append(name, input, val);
  parent.appendChild(row);
}

function renderMixer(): void {
  const tracks = state.song.tracks;
  const buses = state.song.returns ?? [];
  const vcaList = state.song.vcas ?? [];
  const counts = document.getElementById('mixer-counts');
  if (counts) {
    counts.textContent = `${tracks.length} tracks · ${buses.length} returns · ${vcaList.length} VCA groups`;
  }
  const soloBadge = document.getElementById('mixer-solo-badge');
  if (soloBadge) soloBadge.hidden = !tracks.some((t) => t.solo);

  // Master strip.
  const master = $('master-strip');
  master.textContent = '';
  const masterBody = mixStrip(master, 'Master', 'var(--accent)', 'mix-strip--master');
  mixRow(
    masterBody,
    'Level',
    0,
    140,
    1,
    Math.round(state.song.masterGain * 100),
    (v) => dbText(v / 100),
    'Master level',
    (v) => {
      state.song.masterGain = Math.max(0, Math.min(1.4, v / 100));
      nativeEngine.setMaster(state.song.masterGain);
      const top = document.getElementById('in-master') as HTMLInputElement | null;
      if (top) top.value = String(Math.round(state.song.masterGain * 100));
    },
    () => commit('master'),
  );

  // Track strips. Each strip carries the controls the narrow side panel had
  // (VCA, voices, solo-safe, sends) beside its fader, as Daruma Rusty does.
  const list = $('mixer-list');
  list.textContent = '';
  const sel = Math.max(0, Math.min(mixerSel, tracks.length - 1));
  tracks.forEach((t, i) => {
    const body = mixStrip(list, `${trackNum(i)} ${t.name}`, trackStripColor(i), i === sel ? 'sel' : '');
    const pills = div('mix-pills');
    const mute = button('M', 'mix-pill');
    mute.classList.add('mute');
    if (t.freeze ? t.freeze.wasMuted : t.mute) mute.classList.add('on');
    mute.title = 'Mute this track';
    mute.setAttribute('aria-pressed', String(t.freeze ? Boolean(t.freeze.wasMuted) : Boolean(t.mute)));
    mute.onclick = () => {
      if (t.freeze) t.freeze.wasMuted = !t.freeze.wasMuted;
      else t.mute = !t.mute;
      commit(`track ${trackNum(i)} mute`);
      engine.sendSongState(state.song);
      view.refreshHeads();
      renderMixer();
      cpuPanel?.render();
    };
    const solo = button('S', 'mix-pill');
    solo.classList.add('solo');
    if (t.solo) solo.classList.add('on');
    solo.title = 'Solo this track';
    solo.setAttribute('aria-pressed', String(Boolean(t.solo)));
    solo.onclick = () => {
      t.solo = !t.solo;
      commit(`track ${trackNum(i)} solo`);
      engine.sendSongState(state.song);
      view.refreshHeads();
      renderMixer();
      cpuPanel?.render();
    };
    pills.append(mute, solo);
    body.appendChild(pills);

    // VCA assignment.
    const vcaSel = document.createElement('select');
    vcaSel.className = 'mix-select';
    vcaSel.title = 'Route this track through a VCA, so one fader moves every track in the group';
    const none = document.createElement('option');
    none.value = '';
    none.textContent = '—';
    vcaSel.appendChild(none);
    vcaList.forEach((v, vi) => {
      const o = document.createElement('option');
      o.value = String(vi);
      o.dataset.noI18n = '';
      o.textContent = v.name;
      vcaSel.appendChild(o);
    });
    vcaSel.value = t.vca === null || t.vca === undefined ? '' : String(t.vca);
    vcaSel.onchange = () => {
      t.vca = vcaSel.value === '' ? null : Number(vcaSel.value);
      engine.setVca(i, t.vca);
      nativeEngine.setVca(i, t.vca);
      commit(`track ${trackNum(i)} vca`);
    };
    mixSelectRow(body, 'VCA', vcaSel);

    // Voice count.
    const voiceSel = document.createElement('select');
    voiceSel.className = 'mix-select';
    voiceSel.title =
      'How many notes this track sounds at once. 1 is a classic tracker track; more lets one cell hold a chord.';
    for (let n = 1; n <= MAX_VOICES; n++) {
      const o = document.createElement('option');
      o.value = String(n);
      o.textContent = n === 1 ? '1 · mono' : `${n} · chord`;
      voiceSel.appendChild(o);
    }
    voiceSel.value = String(trackVoices(t));
    voiceSel.onchange = () => {
      t.voices = Number(voiceSel.value);
      engine.sendSongState(state.song);
      nativeEngine.sendSongState(state.song);
      commit(`track ${trackNum(i)} voices`);
    };
    mixSelectRow(body, 'Voices', voiceSel);

    // Sends to the four return buses.
    const sendHead = div('mix-section-label');
    sendHead.textContent = 'Sends';
    body.appendChild(sendHead);
    buses.forEach((bus, r) => {
      mixRow(
        body,
        bus.name,
        0,
        100,
        1,
        Math.round((t.sends?.[r] ?? 0) * 100),
        (v) => `${Math.round(v)}%`,
        `Send from ${t.name} to return ${bus.name}, post-fader`,
        (v) => {
          setSend(i, r, v / 100);
          const target = (['tsnd0', 'tsnd1', 'tsnd2', 'tsnd3'] as const)[r];
          if (target) recordAutomation(target, i, v / 100);
        },
        () => commit(`track ${trackNum(i)} send ${bus.name}`),
      );
    });

    // Solo-safe.
    const safeBox = document.createElement('input');
    safeBox.type = 'checkbox';
    safeBox.checked = Boolean(t.soloSafe);
    safeBox.title = 'Solo-safe: this track stays audible when another is soloed';
    safeBox.onchange = () => {
      t.soloSafe = safeBox.checked;
      engine.sendSongState(state.song);
      nativeEngine.sendSongState(state.song);
      commit(`solo-safe ${trackNum(i)}`);
    };
    const safeLabel = document.createElement('label');
    safeLabel.className = 'mix-check';
    safeLabel.append(safeBox, document.createTextNode('Solo-safe'));
    body.appendChild(safeLabel);

    // Fader, pushed to the bottom of the strip.
    const fader = div('mix-fader');
    body.appendChild(fader);
    mixRow(
      fader,
      'Level',
      0,
      120,
      1,
      Math.round(t.gain * 100),
      (v) => dbText(v / 100),
      `${t.name} volume`,
      (v) => {
        setTrackGain(i, v / 100);
        recordAutomation('tvol', i, v / 100);
      },
      () => commit(`track ${trackNum(i)} volume`),
    );
  });

  // Return strips.
  const returns = $('returns-list');
  returns.textContent = '';
  buses.forEach((bus, i) => {
    const body = mixStrip(returns, `Return ${bus.name}`, 'var(--accent-2)', 'mix-strip--return');
    const type = document.createElement('select');
    type.className = 'mix-select';
    for (const t of FILTER_TYPES) {
      const o = document.createElement('option');
      o.value = t;
      o.textContent = FILTER_LABELS[t];
      type.appendChild(o);
    }
    type.value = bus.type;
    type.title = `Return ${bus.name} filter type`;
    type.onchange = () => {
      bus.type = type.value as FilterType;
      pushReturn(i);
      commit(`return ${bus.name} filter`);
    };
    mixSelectRow(body, 'Type', type);
    mixRow(
      body,
      'Gain',
      0,
      120,
      1,
      Math.round(bus.gain * 100),
      (v) => dbText(v / 100),
      `Return ${bus.name} level`,
      (v) => {
        bus.gain = Math.max(0, Math.min(1.2, v / 100));
        pushReturn(i);
      },
      () => commit(`return ${bus.name} gain`),
    );
    mixRow(
      body,
      'Pan',
      0,
      100,
      1,
      Math.round(bus.pan * 100),
      (v) => (Math.abs(v - 50) < 2 ? 'C' : `${v < 50 ? 'L' : 'R'} ${Math.abs(Math.round(v) - 50) * 2}`),
      `Return ${bus.name} pan`,
      (v) => {
        bus.pan = Math.max(0, Math.min(1, v / 100));
        pushReturn(i);
      },
      () => commit(`return ${bus.name} pan`),
    );
    const toSlider = (hz: number): number => (Math.log(Math.max(20, hz) / 20) / Math.log(1000)) * 1000;
    const toHz = (v: number): number => 20 * Math.pow(1000, v / 1000);
    mixRow(
      body,
      'Cut',
      0,
      1000,
      1,
      toSlider(bus.cutoff),
      (v) => (toHz(v) >= 1000 ? `${(toHz(v) / 1000).toFixed(1)}k` : `${Math.round(toHz(v))}`),
      `Return ${bus.name} corner`,
      (v) => {
        bus.cutoff = Math.round(toHz(v));
        pushReturn(i);
      },
      () => commit(`return ${bus.name} cutoff`),
    );
    mixRow(
      body,
      'Res',
      0,
      97,
      1,
      Math.round(bus.res * 100),
      (v) => (v / 100).toFixed(2),
      `Return ${bus.name} resonance`,
      (v) => {
        bus.res = v / 100;
        pushReturn(i);
      },
      () => commit(`return ${bus.name} resonance`),
    );
  });

  // VCA group strips.
  const vcas = $('vca-list');
  vcas.textContent = '';
  vcaList.forEach((v, i) => {
    const slot = `VCA ${i + 1}`;
    const title = v.name && v.name !== slot ? `${slot} · ${v.name}` : slot;
    const body = mixStrip(vcas, title, 'var(--meter-b)', 'mix-strip--vca');
    mixRow(
      body,
      'Gain',
      0,
      120,
      1,
      Math.round(v.gain * 100),
      (x) => dbText(x / 100),
      `${v.name && v.name !== slot ? `${slot} · ${v.name}` : slot} — one fader for every track assigned to it`,
      (x) => {
        v.gain = Math.max(0, Math.min(1.2, x / 100));
        engine.setVcaGain(i, v.gain);
        nativeEngine.setVcaGain(i, v.gain);
      },
      () => commit(`vca ${i + 1}`),
    );
  });

  // Ardour's "clear solos": one button, because a solo left on in a track you
  // cannot see is the classic reason a mix "does not work".
  ($('btn-clear-solos') as HTMLButtonElement).onclick = () => {
    let n = 0;
    for (const t of state.song.tracks) {
      if (!t.solo) continue;
      t.solo = false;
      n++;
    }
    if (!n) return;
    engine.sendSongState(state.song);
    nativeEngine.sendSongState(state.song);
    commit('clear solos');
    view.refreshHeads();
    renderMixer();
    cpuPanel?.render();
    setStatus(`Cleared ${n} solo${n === 1 ? '' : 's'}`);
  };
  cpuPanel?.render();
}

/** Set a track's fader on both engines, and show it in the track heads. */
function setTrackGain(index: number, gain: number): void {
  const t = state.song.tracks[index];
  if (!t) return;
  t.gain = Math.max(0, Math.min(1.2, gain));
  engine.setTrackMix(index, t.gain);
  nativeEngine.setTrackMix(index, t.gain);
  // While frozen, the audio lane is the source strip's fader. The WAV was
  // rendered at unity, so this is the one level control that still matches.
  if (t.freeze) {
    const lane = state.song.audioTracks?.[t.freeze.lane];
    if (lane) {
      lane.gain = Math.max(0, Math.min(1, t.gain));
      nativeEngine.setTrackMix(18 + t.freeze.lane, lane.gain);
    }
  }
  view.refreshHeads();
}

/** One track's send into one return, on both engines. */
function setSend(index: number, ret: number, level: number): void {
  const t = state.song.tracks[index];
  if (!t) return;
  if (!t.sends) t.sends = new Array(MAX_RETURN).fill(0) as number[];
  while (t.sends.length < MAX_RETURN) t.sends.push(0);
  t.sends[ret] = Math.max(0, Math.min(1, level));
  engine.setSend(index, ret, t.sends[ret]!);
  nativeEngine.setSend(index, ret, t.sends[ret]!);
}

/** A return bus's level, pan and filter, on both engines. */
function pushReturn(index: number): void {
  const bus = state.song.returns?.[index];
  if (!bus) return;
  engine.setReturn(index, bus);
  nativeEngine.setReturn(index, bus);
}

/* ------------------------------------------------------------------ transport */

function syncTransport(): void {
  $input('in-bpm').value = String(state.song.bpm);
  $input('in-speed').value = String(state.song.speed);
  $input('in-octave').value = String(state.octave);
  $input('in-step').value = String(state.step);
  $input('in-master').value = String(Math.round(state.song.masterGain * 100));
  syncMasterStrip();
  syncMasterDb();
  $('btn-edit')?.classList.toggle('on', editArmed);
  $('btn-follow').classList.toggle('on', state.followOn);
  $('btn-loop-song').classList.toggle('on', state.song.loopSong);
  $('btn-loop-pat').classList.toggle('on', state.song.loopPattern);
  $('clk-tempo').textContent = String(state.song.bpm);
  updateClockTime();
  updateWorkspaceMeta();
  updateHostBadge();
}

/**
 * Whether the transport should be running. It lives here rather than in the
 * host: when the host restarts, the playhead it was running is gone, and what is
 * left in the page is the intent — a button class that would otherwise say
 * "playing" over a host with nothing to play.
 */
let transportWanted = false;
/** EDIT pill: lit, note keys and hex digits write cells; dark, they do not. */
let editArmed = true;

/** Start the transport at the cursor row; the one place that lights the button. */
async function startPlayback(): Promise<boolean> {
  try {
    const started = await engine.play(state.song, state.orderIndex, view.cursor.row);
    if (!started) {
      // The same put-down a stop does, so a start that never started leaves
      // nothing lit behind it.
      clearTransport();
      setStatus('The audio host is not running — the transport needs it');
      return false;
    }
    transportWanted = true;
    $('btn-play').classList.add('on');
    $('btn-play').textContent = 'Stop';
    updateWorkspaceMeta();
    startPluginMod();
    // If the first row already landed while the host was starting, use it;
    // otherwise the cursor is still the right place for the picture to wait.
    if (playAt) videoSync?.onRow(playAt.order, playAt.row);
    else videoSync?.startAt(state.orderIndex, view.cursor.row);
    setMascot(true);
    setStatus('Playing');
    return true;
  } catch (err) {
    console.error(err);
    clearTransport();
    setStatus(`Audio unavailable: ${err instanceof Error ? err.message : String(err)}`);
    return false;
  }
}

async function togglePlay(): Promise<void> {
  // The engine, not the button, says whether it is running: after a host restart
  // the two disagree, and a press that only stops what is stopped looks dead.
  if (engine.playing) {
    stopPlayback();
    return;
  }
  $('btn-play').classList.remove('on');
  await startPlayback();
}

function stopPlayback(): void {
  // The intent and the button are cleared here rather than left to `onStop`: a
  // press has to cancel a resume that has not happened yet, and once the host is
  // gone the engine is already stopped, so `onStop` never fires. `handleStop`
  // only writes the stopped state, so running it over a stop that did fire is a
  // no-op rather than a second transition.
  hushPickers();
  engine.stop();
  handleStop();
}

/* ---------------------------------------------------------------- files / io */

function download(blob: Blob, name: string): void {
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = name;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 2000);
}

function slug(s: string): string {
  return (s || 'song').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'song';
}

/** The shell's IPC bridge. Present only when the page runs in the desktop window. */
interface TauriBridge {
  invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T>;
}

function appBridge(): TauriBridge | null {
  const g = globalThis as { __TAURI_INTERNALS__?: TauriBridge };
  return g.__TAURI_INTERNALS__ ?? null;
}

/**
 * The Dock wears the same face as the sheet's mark: one eye while a goal is open,
 * both once a write has landed, back to one when the sheet closes. The shell owns
 * the art — the bundle's own 1024 px icon, not the sheet's 128 px mark — so the
 * Dock shows the doll Finder shows. Outside the desktop window there is no Dock
 * and no bridge, so this is a no-op.
 */
function paintDock(achieved: boolean): void {
  const bridge = appBridge();
  if (!bridge) return;
  void bridge.invoke('dock_face', { state: achieved ? 'achieved' : 'idle' }).catch(() => {});
}

/** Standard base64 of a byte array, in slices small enough for `fromCharCode`. */
function toBase64(bytes: Uint8Array): string {
  let text = '';
  const step = 0x8000;
  for (let i = 0; i < bytes.length; i += step) {
    text += String.fromCharCode(...bytes.subarray(i, i + step));
  }
  return btoa(text);
}

/** What the file is: the name to offer, and the types the panel should allow. */
interface SaveTarget {
  name: string;
  filter: string;
  extensions: string[];
}

interface SaveResult {
  outcome: 'saved' | 'cancelled' | 'downloaded';
  /** The path the user chose, when there was a panel to choose one. */
  path?: string;
}

/**
 * Write a file where the user says. In the desktop app that is the system save
 * panel — name, folder, the lot — and the bytes follow in one-megabyte chunks so
 * a bounce of tens of megabytes is never a single IPC message. In a browser
 * there is no panel to show, so the file downloads as it always did.
 */
type SaveChoice = { path: string } | { cancelled: true } | { download: true };

/**
 * Ask where a file should go, before anything is produced: a long bounce should
 * not be rendered for a save the user has already cancelled.
 */
async function chooseSaveTarget(target: SaveTarget): Promise<SaveChoice> {
  const bridge = appBridge();
  if (!bridge) return { download: true };
  const path = await bridge.invoke<string | null>('save_begin', {
    defaultName: target.name,
    filterName: target.filter,
    extensions: target.extensions,
  });
  return path ? { path } : { cancelled: true };
}

/** Send a blob to a path the user chose, a megabyte at a time. */
async function writeFileAt(path: string, blob: Blob): Promise<void> {
  const bridge = appBridge();
  if (!bridge) throw new Error('no desktop shell to write through');
  const CHUNK = 1 << 20;
  let offset = 0;
  // A `do` so that even an empty file is created: the first chunk truncates.
  do {
    const slice = blob.slice(offset, Math.min(offset + CHUNK, blob.size));
    const bytes = new Uint8Array(await slice.arrayBuffer());
    await bridge.invoke('save_chunk', { path, base64: toBase64(bytes), append: offset > 0 });
    offset += CHUNK;
  } while (offset < blob.size);
  const written = await bridge.invoke<number>('save_end', { path });
  if (written !== blob.size) throw new Error(`wrote ${written} of ${blob.size} bytes to ${path}`);
}

/** Choose and write in one step, for files that exist already. */
async function saveFile(blob: Blob, target: SaveTarget): Promise<SaveResult> {
  const choice = await chooseSaveTarget(target);
  if ('cancelled' in choice) return { outcome: 'cancelled' };
  if ('download' in choice) {
    download(blob, target.name);
    return { outcome: 'downloaded' };
  }
  await writeFileAt(choice.path, blob);
  return { outcome: 'saved', path: choice.path };
}

/**
 * Each save is a native sheet. AppKit can drop a second sheet that is begun in
 * the same turn as the first one's dismissal, which would leave Export hanging
 * after the project file; give the old sheet time to leave the window first.
 */
function settleSavePanel(): Promise<void> {
  if (!appBridge()) return Promise.resolve();
  return new Promise((resolve) => window.setTimeout(resolve, 250));
}

/** The file name at the end of a path, for saying where something went. */
function baseName(path: string): string {
  return path.split(/[/\\]/).pop() || path;
}

/* ---------------------------------------------------------------- export sheet */

/**
 * The bounce, through the native host — the only thing that can play the song,
 * so the file holds the instruments you hear, plugins included. Returns null
 * when there is no audio, so the caller can say so instead of writing an empty
 * file.
 */
async function bounceWav(
  onlyTrack?: number,
  options: { master?: number; keepSends?: boolean; keepTrackGain?: boolean } = {},
  sourceSong: Song = state.song,
): Promise<{ blob: Blob } | null> {
  if (!nativeEngine.connected && !(await nativeEngine.connect())) {
    setStatus('The audio host is not running — the bounce needs it');
    return null;
  }
  try {
    const blob = await nativeEngine.renderSong(sourceSong, onlyTrack, options);
    if (blob && blob.size > 1024) return { blob };
    setStatus('The bounce produced no audio');
  } catch (err) {
    console.error(err);
    setStatus(`Bounce failed: ${err instanceof Error ? err.message : String(err)}`);
  }
  return null;
}

/**
 * Whether something already sits at that path, through the desktop shell.
 * `null` means the shell could not answer, which Save As treats as "ask" rather
 * than "free": an unchecked target must not be truncated silently.
 */
async function pathExists(path: string): Promise<boolean | null> {
  const bridge = appBridge();
  if (!bridge) return false;
  try {
    return await bridge.invoke<boolean>('path_exists', { path });
  } catch {
    return null;
  }
}

/** The folder a stem set goes into, or null when the shell is unavailable. */
async function pickFolder(): Promise<string | null> {
  const bridge = appBridge();
  if (!bridge) return null;
  try {
    return await bridge.invoke<string | null>('pick_folder');
  } catch (err) {
    console.error(err);
    return null;
  }
}

async function capturePluginState(): Promise<void> {
  // Only the native host holds plugin state, so ask it for each patch before
  // writing the file; that is what makes a reloaded project sound the same.
  if (!nativeEngine.connected) return;
  for (let i = 0; i < state.song.instruments.length; i++) {
    const inst = state.song.instruments[i];
    if (!inst?.plugin) continue;
    const b64 = await nativeEngine.getState(i);
    if (b64) inst.pluginState = b64;
    // The chain's hosted effects too: an active one has to be read while the
    // host still holds it, or a reloaded project loses what the effect was set
    // to. A deactivated one already carries the patch it left with.
    const chain = chainOf(inst);
    for (let at = 0; at < chain.length; at++) {
      const dev = chain[at]!;
      if (dev.kind !== 'plugin' || !dev.pluginId || dev.active === false) continue;
      const patch = await nativeEngine.getState(i, 4000, false, insertSlotOf(chain, at));
      if (patch) rememberInsertPatch(dev, patch);
    }
  }
}

/**
 * Where ⌘S writes without asking again, set by Save As. A song that has never
 * been written has no home, so Save opens the Save As sheet instead of guessing
 * one.
 */
let sessionPath: string | null = null;
/** One write at a time: two Saves would truncate and append into one file. */
let saveWriteBusy = false;
/** Set by every edit, cleared by a save or by adopting another project. */
let sessionDirty = false;
/** One document transition at a time: Save cannot land in a song being replaced. */
let openBusy = false;
/** The folder Save As opens on: the last one used, remembered across launches. */
const SAVE_DIR_KEY = 'edo.save.dir';
/** Paths, not copies: a recent project opens the file where it lives. */
const RECENT_KEY = 'edo.recent.projects';
const RECENT_LIMIT = 6;

interface RecentProject {
  path: string;
  title: string;
  at: number;
}

/** The last few projects the shell opened or wrote, newest first. */
function recentProjects(): RecentProject[] {
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(RECENT_KEY) ?? '[]');
    if (!Array.isArray(raw)) return [];
    const seen = new Set<string>();
    const found: RecentProject[] = [];
    for (const item of raw) {
      if (!item || typeof item !== 'object') continue;
      const path = (item as { path?: unknown }).path;
      if (typeof path !== 'string' || !path || seen.has(path)) continue;
      seen.add(path);
      const title = (item as { title?: unknown }).title;
      const at = Number((item as { at?: unknown }).at);
      found.push({
        path,
        title: typeof title === 'string' && title.trim() ? title : baseName(path),
        at: Number.isFinite(at) ? at : 0,
      });
    }
    return found.sort((a, b) => b.at - a.at).slice(0, RECENT_LIMIT);
  } catch {
    // Storage can be unavailable; no history is better than a failed start.
    return [];
  }
}

/** Remember a file by path, so the welcome can offer it next launch. */
function rememberRecentProject(path: string, title: string): void {
  // A browser download has no path to reopen, so only the shell can remember one.
  if (!path || !appBridge()) return;
  const entry: RecentProject = {
    path,
    title: title.trim() || baseName(path),
    at: Date.now(),
  };
  const next = [entry, ...recentProjects().filter((rec) => rec.path !== path)].slice(0, RECENT_LIMIT);
  try {
    localStorage.setItem(RECENT_KEY, JSON.stringify(next));
  } catch {
    // Private-mode storage can refuse; the welcome simply has no history.
  }
}

function rememberedSaveDir(): string | null {
  try {
    return localStorage.getItem(SAVE_DIR_KEY);
  } catch {
    return null;
  }
}

/** The folder a path sits in, or null when it is only a file name. */
function dirOf(path: string): string | null {
  const cut = path.replace(/[/\\][^/\\]*$/, '');
  if (cut === path) return null;
  // `/song.json` sits in `/`, not in an empty path: the root is a folder too.
  return cut === '' ? '/' : cut;
}

/** The folder the next Save As opens on, kept across launches. */
function rememberSaveDir(dir: string): void {
  try {
    localStorage.setItem(SAVE_DIR_KEY, dir);
  } catch {
    // Private-mode storage can refuse; the folder still works this session.
  }
}

/** A write remembers its file for ⌘S, the welcome and the next Save As. */
function rememberSavePath(path: string): void {
  sessionPath = path;
  const dir = dirOf(path);
  if (dir) rememberSaveDir(dir);
  rememberRecentProject(path, state.song.title);
  renderProjectHeader();
}

/** `My Song` → `My song.drmi`; a typed project extension is kept, a path is not. */
function projectFileName(raw: string): string {
  const cleaned = raw.trim().replace(/[/\\:]/g, '-').replace(/^\.+/, '');
  const base = cleaned || slug(state.song.title) || 'daruma';
  return /\.(drmi|drma|json)$/i.test(base) ? base : `${base}.drmi`;
}

function joinSaveDir(dir: string, name: string): string {
  return `${dir.replace(/[/\\]+$/, '')}/${name}`;
}

/** The project as Save writes it: plugin state captured, samples inside. */
async function projectBlob(): Promise<Blob> {
  await capturePluginState();
  return new Blob([projectJSON()], { type: 'application/x-daruma-project' });
}

/**
 * ⌘S. A project that already has a home is written straight there; one that has
 * never been saved opens the Save As sheet, which is the only place a name and a
 * folder are chosen. That is what separates Save from Save As in the File menu.
 */
async function saveProject(): Promise<void> {
  const sheet = document.getElementById('saveas-modal');
  if (saveWriteBusy || openBusy || (sheet && !sheet.classList.contains('hidden'))) return;
  const path = sessionPath;
  if (!path) {
    openSaveAs();
    return;
  }
  const button = document.getElementById('btn-save') as HTMLButtonElement | null;
  saveWriteBusy = true;
  if (button) button.disabled = true;
  setStatus('Capturing plugin state…');
  try {
    // The file carries its samples inline, encoded from the Float32 bank the app
    // works with; the live song keeps the decoded form.
    const blob = await projectBlob();
    if (!appBridge()) {
      download(blob, baseName(path));
      markSessionSaved();
      setStatus(`Project saved to Downloads · ${baseName(path)}`);
      return;
    }
    await writeFileAt(path, blob);
    markSessionSaved();
    setStatus(`Project saved · ${path}`);
  } catch (err) {
    console.error(err);
    setStatus(`Save failed: ${err instanceof Error ? err.message : String(err)}`);
  } finally {
    saveWriteBusy = false;
    if (button) button.disabled = false;
  }
}

/* ------------------------------------------------------------- save as sheet */

let saveAsBusy = false;
let saveAsDir: string | null = null;
/** The path the user has already agreed to replace in this sheet. */
let saveAsReplace: string | null = null;

/** The Dock keeps both eyes only while a written sheet still shows them. */
function refreshDockFace(): void {
  if (!document.querySelector('.export-mark.painted')) paintDock(false);
}

function resetSaveAsMark(): void {
  document.getElementById('saveas-mark')?.classList.remove('painted');
  refreshDockFace();
}

function setSaveAsProgress(fraction: number, note?: string): void {
  const bar = document.getElementById('saveas-prog');
  const percent = Math.round(Math.max(0, Math.min(1, fraction)) * 100);
  if (bar) {
    bar.style.width = `${percent}%`;
    bar.parentElement?.setAttribute('aria-valuenow', String(percent));
  }
  if (note === undefined) return;
  const line = document.getElementById('saveas-note');
  if (line) line.textContent = note;
}

function setSaveAsFolder(dir: string | null): void {
  saveAsDir = dir;
  // Another folder is another question: a replace confirmed elsewhere does not
  // carry over.
  saveAsReplace = null;
  const label = document.getElementById('saveas-folder');
  if (!label) return;
  label.textContent = dir ?? 'Ask for a folder when you save';
  label.title = dir ?? '';
}

/** The sheet: the export sheet's bones with a name and a destination on them. */
function openSaveAs(): void {
  if (saveAsBusy || saveWriteBusy || openBusy) return;
  const modal = document.getElementById('saveas-modal');
  if (!modal) return;
  if (!modal.classList.contains('hidden')) {
    (document.getElementById('saveas-name') as HTMLInputElement | null)?.focus();
    return;
  }
  saveAsReplace = null;
  const title = state.song.title.trim() || 'Untitled';
  const heading = document.getElementById('saveas-title');
  if (heading) heading.textContent = `Save As ${title}`;
  const meta = document.getElementById('saveas-meta');
  if (meta) {
    const ext = sessionPath?.match(/\.([a-z0-9]+)$/i)?.[1]?.toLowerCase() ?? 'drmi';
    meta.textContent = `${state.song.tuning.name} · ${state.song.tracks.length} tracks · one .${ext} document, samples inside`;
  }
  const input = document.getElementById('saveas-name') as HTMLInputElement | null;
  if (input) {
    input.disabled = false;
    input.value = sessionPath ? baseName(sessionPath) : `${slug(state.song.title)}.drmi`;
  }
  const choose = document.getElementById('btn-saveas-folder') as HTMLButtonElement | null;
  if (choose) choose.disabled = false;
  const closeBtn = document.getElementById('btn-saveas-close') as HTMLButtonElement | null;
  if (closeBtn) closeBtn.disabled = false;
  // Where the project already lives wins over the last folder used elsewhere.
  setSaveAsFolder((sessionPath ? dirOf(sessionPath) : null) ?? rememberedSaveDir());
  resetSaveAsMark();
  setSaveAsProgress(
    0,
    sessionPath ? `This project already lives at ${sessionPath}.` : 'Nothing is written until you press Save.',
  );
  const go = document.getElementById('btn-saveas-go') as HTMLButtonElement | null;
  if (go) {
    go.disabled = false;
    go.textContent = 'Save';
  }
  const cancel = document.getElementById('btn-saveas-cancel');
  if (cancel) cancel.textContent = 'Cancel';
  modal.classList.remove('hidden');
  input?.focus();
  input?.select();
}

function closeSaveAs(): void {
  if (saveAsBusy) return;
  resetSaveAsMark();
  document.getElementById('saveas-modal')?.classList.add('hidden');
}

/**
 * What to ask before writing: `exists` when a file is there, `unchecked` when the
 * shell could not answer, null when the path is free or already confirmed.
 */
async function needsReplaceConfirm(path: string): Promise<'exists' | 'unchecked' | null> {
  if (saveAsReplace === path) return null;
  const there = await pathExists(path);
  if (there === false) return null;
  saveAsReplace = path;
  return there ? 'exists' : 'unchecked';
}

async function runSaveAs(): Promise<void> {
  if (saveAsBusy || saveWriteBusy || openBusy) return;
  const nameInput = document.getElementById('saveas-name') as HTMLInputElement | null;
  const go = document.getElementById('btn-saveas-go') as HTMLButtonElement | null;
  const cancel = document.getElementById('btn-saveas-cancel') as HTMLButtonElement | null;
  const choose = document.getElementById('btn-saveas-folder') as HTMLButtonElement | null;
  const closeBtn = document.getElementById('btn-saveas-close') as HTMLButtonElement | null;
  const name = projectFileName(nameInput?.value ?? '');
  if (nameInput) nameInput.value = name;
  saveAsBusy = true;
  saveWriteBusy = true;
  if (go) go.disabled = true;
  if (cancel) cancel.disabled = true;
  if (choose) choose.disabled = true;
  if (nameInput) nameInput.disabled = true;
  if (closeBtn) closeBtn.disabled = true;
  let written: string | null = null;
  try {
    // A first save asks for a folder, not for the name again: the sheet has
    // already named the file. Once a folder is known the write goes straight
    // there, and a name that is taken is confirmed before anything is touched.
    if (!saveAsDir && appBridge()) {
      setSaveAsProgress(0.04, 'Choose a folder for the project…');
      const picked = await pickFolder();
      if (!picked) {
        setSaveAsProgress(0, 'Save cancelled — nothing was written.');
        setStatus('Save cancelled — nothing was written');
        return;
      }
      setSaveAsFolder(picked);
      rememberSaveDir(picked);
    }
    let directPath: string | null = null;
    if (saveAsDir && appBridge()) {
      directPath = joinSaveDir(saveAsDir, name);
      const check = await needsReplaceConfirm(directPath);
      if (check) {
        const note =
          check === 'exists'
            ? `${name} already exists in ${saveAsDir}. Press Save again to replace it.`
            : `Could not check ${saveAsDir} for an existing ${name}. Press Save again to write anyway.`;
        setSaveAsProgress(0.06, note);
        setStatus(
          check === 'exists'
            ? 'Save As: that file exists — press Save again to replace it'
            : 'Save As: could not check the folder — press Save again to write anyway',
        );
        return;
      }
    }
    setSaveAsProgress(0.15, 'Capturing plugin state…');
    const blob = await projectBlob();
    setSaveAsProgress(0.4, `Writing ${name}…`);
    if (directPath) {
      await writeFileAt(directPath, blob);
      written = directPath;
    } else {
      // No shell to write through: the browser download has no folder.
      download(blob, name);
      written = name;
    }
    rememberSavePath(written);
    markSessionSaved();
    setSaveAsProgress(1, `Saved · ${written}`);
    setStatus(`Project saved · ${written}`);
    const mark = document.getElementById('saveas-mark');
    mark?.classList.remove('painted');
    void mark?.offsetWidth; // restart the stroke if Save is pressed twice
    mark?.classList.add('painted');
    paintDock(true);
    if (go) {
      go.textContent = 'Saved';
      go.disabled = true;
    }
    if (cancel) cancel.textContent = 'Done';
    if (nameInput) nameInput.disabled = true;
    if (choose) choose.disabled = true;
  } catch (err) {
    console.error(err);
    const message = err instanceof Error ? err.message : String(err);
    setSaveAsProgress(0, `Save failed: ${message}`);
    setStatus(`Save failed: ${message}`);
  } finally {
    saveAsBusy = false;
    saveWriteBusy = false;
    if (cancel) cancel.disabled = false;
    if (closeBtn) closeBtn.disabled = false;
    if (written === null) {
      if (nameInput) nameInput.disabled = false;
      if (choose) choose.disabled = false;
      if (go) go.disabled = false;
    }
  }
}

/**
 * The daruma mark beside the export title: one eye until the last file is written.
 * The second eye is then painted on — the two-eye sheet is wiped in inside a circle
 * over that eye (`.export-eye` in style.css) — and it stays painted while the sheet
 * is open, because the write is the thing that just happened.
 */
function resetMark(): void {
  $('export-mark').classList.remove('painted');
  refreshDockFace();
}

/**
 * Called only once the last file has actually gone out: an eye painted before the
 * write lands would mean nothing. Nothing un-paints it later; `resetMark()` runs
 * when the sheet closes.
 */
function paintAchieved(): void {
  const mark = $('export-mark');
  mark.classList.remove('painted');
  void mark.offsetWidth; // restart the stroke if a second export finishes on the open sheet
  mark.classList.add('painted');
  paintDock(true);
}

interface ExportRow {
  /** `wav`, `mid`, `json`, or `stem-<track>` for a stem export. */
  key: string;
  name: string;
  note: string;
  size: number | null;
}

let exportRows: ExportRow[] = [];
let exportBusy = false;

function formatBytes(n: number | null): string {
  if (n === null || !Number.isFinite(n) || n <= 0) return '—';
  if (n >= 1048576) return `${(n / 1048576).toFixed(1)} MB`;
  if (n >= 1024) return `${Math.round(n / 1024)} KB`;
  return `${n} B`;
}

/** The shared name the sheet writes under, without an extension. */
function exportBaseName(raw: string): string {
  const cleaned = raw.trim().replace(/[/\\:]/g, '-').replace(/^\.+/, '');
  return (
    cleaned.replace(/\.(drmi|drma|json|mid|midi|wav)$/i, '').trim() || slug(state.song.title)
  );
}

/**
 * What the sheet will write: the project, the MIDI file, and either the whole
 * bounce or — with stems on — one WAV per track, Ardour's stem export.
 */
function planExport(base: string): ExportRow[] {
  const root = exportBaseName(base);
  const native = nativeEngine.connected;
  const stems = ($('export-stems') as HTMLInputElement | null)?.checked ?? false;
  let midi: number | null = null;
  try {
    midi = encodeMidi(state.song).length;
  } catch {
    midi = null;
  }
  const wavRows: ExportRow[] = stems
    ? state.song.tracks.map((t, i) => ({
        key: `stem-${i}`,
        name: `${root}-${trackNum(i)}-${slug(t.name)}.wav`,
        note: `stem: ${t.name} alone, its sends closed`,
        size: null,
      }))
    : [
        {
          key: 'wav',
          name: `${root}.wav`,
          note: native
            ? 'bounce through the native host, plugins included'
            : 'bounce through the native host — start it to write audio',
          size: null,
        },
      ];
  return [
    ...wavRows,
    { key: 'mid', name: `${root}.mid`, note: 'Standard MIDI File, tuning as pitch bends', size: midi },
    { key: 'json', name: `${root}.drmi`, note: 'the project, samples inside', size: null },
  ];
}

function renderExport(): void {
  const list = $('export-files');
  list.textContent = '';
  for (const row of exportRows) {
    const line = document.createElement('div');
    line.className = 'file';
    line.dataset.key = row.key;
    const name = document.createElement('span');
    name.className = 'name';
    name.textContent = row.name;
    name.title = row.note;
    const size = document.createElement('span');
    size.className = 'size';
    size.textContent = formatBytes(row.size);
    line.append(name, size);
    list.append(line);
  }
}

function setExportProgress(fraction: number, note?: string): void {
  $('export-prog').style.width = `${Math.round(Math.max(0, Math.min(1, fraction)) * 100)}%`;
  if (note !== undefined) $('export-note').textContent = note;
}

function setExportRow(key: string, stateName: 'idle' | 'busy' | 'done' | 'skip', size?: number): void {
  const line = document.querySelector(`#export-files .file[data-key="${key}"]`);
  if (!(line instanceof HTMLElement)) return;
  line.classList.toggle('busy', stateName === 'busy');
  line.classList.toggle('done', stateName === 'done');
  line.classList.toggle('skip', stateName === 'skip');
  const sizeEl = line.querySelector('.size');
  if (sizeEl) {
    sizeEl.textContent = stateName === 'skip' ? 'skipped' : size !== undefined ? formatBytes(size) : '—';
  }
}

/** The row says where the file actually went, even if a native panel renamed it. */
function renameExportRow(key: string, name: string): void {
  const row = exportRows.find((item) => item.key === key);
  if (!row) return;
  row.name = name;
  const nameEl = document.querySelector(`#export-files .file[data-key="${key}"] .name`);
  if (nameEl) nameEl.textContent = name;
}

function openExport(): void {
  if (exportBusy) return;
  const native = nativeEngine.connected;
  const patterns = state.song.order.length;
  const base = slug(state.song.title);
  const baseInput = $('export-base') as HTMLInputElement;
  baseInput.disabled = false;
  baseInput.value = base;
  $('export-title').textContent = `Export ${state.song.title.trim() || 'Untitled'}`;
  $('export-meta').textContent =
    `${patterns} pattern${patterns === 1 ? '' : 's'} · ${state.song.tracks.length} tracks · ` +
    `${state.song.tuning.name} · ${native ? 'native host' : 'host not connected'}`;
  exportRows = planExport(base);
  renderExport();
  setExportProgress(0, 'Nothing is written until you press Export.');
  resetMark();
  ($('btn-export-go') as HTMLButtonElement).disabled = false;
  $('export-modal').classList.remove('hidden');
  baseInput.focus();
  baseInput.select();
}

function closeExport(): void {
  if (exportBusy) return;
  resetMark();
  $('export-modal').classList.add('hidden');
}

async function runExport(): Promise<void> {
  if (exportBusy) return;
  exportBusy = true;
  const go = $('btn-export-go') as HTMLButtonElement;
  const baseInput = $('export-base') as HTMLInputElement;
  go.disabled = true;
  baseInput.disabled = true;
  const base = exportBaseName(baseInput.value);
  // The sheet's names are the defaults every save panel opens with. Rebuild
  // them here so an uncommitted input event cannot leave a stale name behind.
  exportRows = planExport(base);
  renderExport();
  const rowName = (key: string, fallback: string): string =>
    exportRows.find((row) => row.key === key)?.name || fallback;
  const written: Array<{ path: string; size: number }> = [];
  let skipped = 0;
  try {
    // Each file asks where it goes, and a cancelled panel skips that file alone:
    // wanting only the bounce should not mean writing a project you did not ask
    // for. The dialogue comes before the work, so no long bounce is wasted.
    setExportRow('json', 'busy');
    setExportProgress(0.05, 'Project — choose a name and folder…');
    await capturePluginState();
    const json = projectJSON();
    const projectName = rowName('json', `${base}.drmi`);
    const project = await saveFile(new Blob([json], { type: 'application/x-daruma-project' }), {
      name: projectName,
      filter: 'Daruma project',
      extensions: ['drmi', 'drma'],
    });
    if (project.outcome === 'cancelled') {
      skipped++;
      setExportRow('json', 'skip');
    } else {
      markSessionSaved();
      setExportRow('json', 'done', json.length);
      if (project.path) renameExportRow('json', baseName(project.path));
      written.push({ path: project.path ?? projectName, size: json.length });
    }

    await settleSavePanel();
    setExportRow('mid', 'busy');
    setExportProgress(0.25, 'MIDI file — choose a name and folder…');
    let bytes: Uint8Array | null = null;
    try {
      bytes = encodeMidi(state.song);
    } catch (err) {
      console.error(err);
    }
    if (!bytes) {
      skipped++;
      setExportRow('mid', 'skip');
    } else {
      const midName = rowName('mid', `${base}.mid`);
      const mid = await saveFile(new Blob([bytes as BlobPart], { type: 'audio/midi' }), {
        name: midName,
        filter: 'MIDI file',
        extensions: ['mid'],
      });
      if (mid.outcome === 'cancelled') {
        skipped++;
        setExportRow('mid', 'skip');
      } else {
        setExportRow('mid', 'done', bytes.length);
        if (mid.path) renameExportRow('mid', baseName(mid.path));
        written.push({ path: mid.path ?? midName, size: bytes.length });
      }
    }

    await settleSavePanel();
    const stems = ($('export-stems') as HTMLInputElement).checked;
    if (!stems) {
      setExportRow('wav', 'busy');
      setExportProgress(0.4, 'Bounce — choose a name and folder…');
      const target: SaveTarget = { name: rowName('wav', `${base}.wav`), filter: 'WAV audio', extensions: ['wav'] };
      const where = await chooseSaveTarget(target);
      if ('cancelled' in where) {
        skipped++;
        setExportRow('wav', 'skip');
      } else {
        setExportProgress(0.66, 'Bouncing through the native host…');
        const bounced = await bounceWav();
        if (!bounced) throw new Error('the bounce produced no audio');
        if ('download' in where) {
          download(bounced.blob, target.name);
          written.push({ path: target.name, size: bounced.blob.size });
        } else {
          await writeFileAt(where.path, bounced.blob);
          renameExportRow('wav', baseName(where.path));
          written.push({ path: where.path, size: bounced.blob.size });
        }
        setExportRow('wav', 'done', bounced.blob.size);
      }
    } else {
      // Stems: one folder, then each track bounced on its own. A stem is the
      // track's channel — its fader, VCA and pan, without the return buses,
      // which would copy the same send into every file.
      const tracks = state.song.tracks.length;
      const shell = Boolean(appBridge());
      const folder = shell ? await pickFolder() : null;
      if (shell && !folder) {
        skipped += tracks;
        for (let i = 0; i < tracks; i++) setExportRow(`stem-${i}`, 'skip');
        setExportProgress(0.66, 'Stems skipped — no folder chosen.');
      } else {
        for (let i = 0; i < tracks; i++) {
          const t = state.song.tracks[i];
          if (!t) continue;
          const key = `stem-${i}`;
          setExportRow(key, 'busy');
          setExportProgress(0.4 + (0.55 * i) / Math.max(1, tracks), `Stem ${trackNum(i)} · ${t.name}…`);
          const bounced = await bounceWav(i);
          if (!bounced) throw new Error(`track ${trackNum(i)} produced no audio`);
          const name = rowName(key, `${base}-${trackNum(i)}-${slug(t.name)}.wav`);
          if (folder) {
            const path = `${folder}/${name}`;
            await writeFileAt(path, bounced.blob);
            renameExportRow(key, name);
            written.push({ path, size: bounced.blob.size });
          } else {
            download(bounced.blob, name);
            written.push({ path: name, size: bounced.blob.size });
          }
          setExportRow(key, 'done', bounced.blob.size);
        }
      }
    }

    if (written.length === 0) {
      setExportProgress(0, 'Every save was cancelled — nothing was written.');
      setStatus('Export cancelled — no files written');
      return;
    }
    const names = written.map((file) => baseName(file.path)).join(' · ');
    const total = written.reduce((sum, file) => sum + file.size, 0);
    const tail = skipped ? ` · ${skipped} skipped` : '';
    setExportProgress(1, `Exported ${names}${tail}`);
    setStatus(`Exported ${names} (${formatBytes(total)})${tail}`);
    paintAchieved();
  } catch (err) {
    console.error(err);
    const message = err instanceof Error ? err.message : String(err);
    setExportProgress(0, `Export failed: ${message}`);
    setStatus(`Export failed: ${message}`);
  } finally {
    exportBusy = false;
    go.disabled = false;
    baseInput.disabled = false;
  }
}

/**
 * The session is on disk: nothing to recover, and no pending autosave should
 * put an identical copy back. The next edit arms it again.
 */
function markSessionSaved(): void {
  sessionDirty = false;
  if (autosaveTimer !== null) {
    window.clearTimeout(autosaveTimer);
    autosaveTimer = null;
  }
  if (sessionPath) rememberRecentProject(sessionPath, state.song.title);
  void clearRecovery();
}

/** The project as Save writes it: one JSON document, samples inside it. */
function projectJSON(): string {
  const file: Record<string, unknown> = { ...state.song, samples: encodeBank(state.song.samples) };
  return JSON.stringify(file, null, 2);
}

/* ------------------------------------------------------------ midi in / out */

/**
 * Write the song as a Standard MIDI File. Degrees that are not 12-EDO semitones
 * go out as a note plus a pitch bend on that track's channel, so a DAW or a
 * synth plays the tuning you wrote rather than the nearest piano key.
 */
async function exportMidi(): Promise<void> {
  try {
    const bytes = encodeMidi(state.song);
    const saved = await saveFile(new Blob([bytes as BlobPart], { type: 'audio/midi' }), {
      name: `${slug(state.song.title)}.mid`,
      filter: 'MIDI file',
      extensions: ['mid'],
    });
    if (saved.outcome === 'cancelled') {
      setStatus('MIDI export cancelled');
      return;
    }
    const where = saved.path ? ` · ${baseName(saved.path)}` : '';
    setStatus(
      `Exported MIDI${where}: ${state.song.tracks.length} tracks, ${state.song.tuning.name} as pitch bends (±2 semitones)`,
    );
  } catch (err) {
    console.error(err);
    setStatus(`MIDI export failed: ${err instanceof Error ? err.message : String(err)}`);
  }
}

/** Read a MIDI file into a new pattern, on the degrees of the current tuning. */
function importMidi(file: File): void {
  const reader = new FileReader();
  reader.onload = () => {
    try {
      const bytes = new Uint8Array(reader.result as ArrayBuffer);
      const imported = decodeMidi(bytes, state.song.tuning);
      if (!imported.notes.length) {
        setStatus(`${file.name}: no notes in the file`);
        return;
      }
      const tracks = state.song.tracks.length;
      const maxRow = Math.max(...imported.notes.map((n) => n.row));
      const lines = Math.max(64, Math.min(1024, Math.ceil((maxRow + 1) / 16) * 16));
      const name = file.name.replace(/\.[^.]+$/, '').slice(0, 20);
      const pattern = makePattern(tracks, lines, `MIDI ${name}`);
      let placed = 0;
      for (const n of imported.notes) {
        if (n.track < 0 || n.track >= tracks || n.row < 0 || n.row >= lines) continue;
        const cell = pattern.rows[n.row]?.[n.track];
        // A note may take the place of an off written for the note before it,
        // but never of another note: a tracker track holds one per row.
        if (!cell || (cell.note !== null && cell.note !== NOTE_OFF)) continue;
        cell.note = n.degree;
        cell.inst = state.instrument;
        cell.vol = n.vol > 0 ? n.vol : null;
        // The MIDI file's own start and gate are kept as ticks instead of being
        // rounded into an off cell: importing a micro-timed file should not
        // quietly quantise it.
        if (n.atTicks) cell.at = Math.max(0, Math.round(n.atTicks));
        if (n.lenTicks) cell.len = Math.max(1, Math.min(lines * 64, Math.round(n.lenTicks)));
        placed++;
        // Older files with no exact gate still get a released note where the
        // following row is free.
        if (!n.lenTicks) {
          const endRow = n.row + Math.max(1, n.lengthRows);
          const end = pattern.rows[endRow]?.[n.track];
          if (endRow < lines && end && end.note === null) end.note = NOTE_OFF;
        }
      }
      const importRow = state.song.order.reduce(
        (rows, pi) => rows + (state.song.patterns[pi]?.lines ?? 0),
        0,
      );
      const keptTempo = (state.song.tempoLane ?? []).filter((p) => p.row < importRow);
      state.song.tempoLane = [
        ...keptTempo,
        ...(imported.tempoLane ?? []).map((p) => ({ row: p.row + importRow, bpm: p.bpm })),
      ].sort((a, b) => a.row - b.row);
      state.song.bpm = Math.max(20, Math.min(999, imported.bpm || state.song.bpm));
      state.song.speed = Math.max(1, Math.min(32, imported.speed || state.song.speed));
      state.song.patterns.push(pattern);
      state.song.order.push(state.song.patterns.length - 1);
      state.patternIndex = state.song.patterns.length - 1;
      state.orderIndex = state.song.order.length - 1;
      view.setPattern(state.patternIndex);
      refreshSongUI();
      commit('import MIDI');
      setStatus(
        `Imported ${placed} notes from ${file.name} — ${state.song.bpm} bpm, ${state.song.speed} ticks/row, ${lines}-row pattern`,
      );
    } catch (err) {
      console.error(err);
      setStatus(`MIDI import failed: ${err instanceof Error ? err.message : String(err)}`);
    }
  };
  reader.readAsArrayBuffer(file);
}

/* ----------------------------------------------------------------- clear ask */

/**
 * The mascot, drawn the way the export sheet draws it: the second eye is painted
 * only once the clear has really happened, and never before.
 */
function mascotMark(): HTMLElement {
  const mark = div('export-mark');
  const idle = document.createElement('img');
  idle.src = '/daruma-idle.png';
  idle.alt = '';
  const eye = document.createElement('img');
  eye.className = 'export-eye';
  eye.src = '/daruma-achieved.png';
  eye.alt = '';
  mark.append(idle, eye);
  return mark;
}

/**
 * Ask what a clear should take. Clear used to flatten the whole pattern from one
 * click; it now names the lane and the track under the cursor, and offers the
 * rest of that track's lanes only as a second, explicit answer.
 */
function askClearLane(): void {
  if (document.querySelector('.clear-ask')) return;
  const previousFocus = document.activeElement as HTMLElement | null;
  const target = view.clearTarget();
  if (!target) {
    setStatus('Put the cursor in a track first');
    return;
  }
  const modal = div('modal clear-ask');
  const box = div('modal-box clear-box');
  const head = div('clear-head');
  const titles = div('clear-titles');
  const title = document.createElement('h2');
  title.textContent = `Clear the ${target.laneName} lane?`;
  const sub = div('clear-sub');
  sub.textContent = `${target.pattern} · ${target.trackName}`;
  titles.append(title, sub);
  const mark = mascotMark();
  head.append(mark, titles);

  const line = document.createElement('p');
  line.textContent = `All ${target.rows} rows of the ${target.laneName} lane in this track are wiped. ⌘Z undoes it.`;
  const question = document.createElement('p');
  question.className = 'clear-q';
  question.textContent = 'Do you want to clear also the other lanes of this track?';

  const close = button('×', 'modal-close');
  close.title = 'Cancel';
  const row = div('export-btns');
  const cancel = button('Cancel', 'tbtn');
  const all = button('Clear all lanes', 'tbtn');
  const one = button(`Clear ${target.laneName} lane`, 'tbtn primary');
  row.append(cancel, all, one);
  box.append(close, head, line, question, row);
  modal.appendChild(box);

  function dismiss(): void {
    window.removeEventListener('keydown', onKey, true);
    modal.remove();
    // The ask is opened from the grid or the menu while the grid owns the
    // keyboard; closing it must not leave focus on a detached button.
    if (previousFocus?.isConnected) previousFocus.focus({ preventScroll: true });
  }
  function onKey(e: KeyboardEvent): void {
    if (e.key !== 'Escape') return;
    e.preventDefault();
    e.stopPropagation();
    dismiss();
  }
  function run(lane: 'all' | 0 | 1 | 2 | 3): void {
    const wiped = view.clearLane(lane);
    if (wiped === 0) {
      dismiss();
      return;
    }
    for (const b of [cancel, all, one, close]) b.disabled = true;
    mark.classList.add('painted');
    window.setTimeout(dismiss, 460);
  }

  cancel.onclick = dismiss;
  close.onclick = dismiss;
  all.onclick = () => run('all');
  one.onclick = () => run(target.lane);
  modal.addEventListener('mousedown', (e) => {
    if (e.target === modal) dismiss();
  });
  window.addEventListener('keydown', onKey, true);
  document.body.appendChild(modal);
  one.focus();
}

/* ------------------------------------------------------------------ autosave */

let autosaveTimer: number | null = null;
/** Off until the welcome is answered, so boot cannot overwrite its recovery. */
let autosaveReady = false;
/** A real project replaced the session the welcome was about. */
let projectOpenedFromShell = false;
/** The Escape handler belongs to the welcome sheet that is open now. */
let welcomeEscape: ((e: KeyboardEvent) => void) | null = null;

/** Write the session a moment after the last edit, so a crash costs nothing. */
function scheduleAutosave(): void {
  if (!autosaveReady) return;
  if (autosaveTimer !== null) window.clearTimeout(autosaveTimer);
  autosaveTimer = window.setTimeout(() => {
    autosaveTimer = null;
    void (async () => {
      const json = projectJSON();
      // A large bank would turn every pause in typing into a tens-of-megabytes
      // write; a saved project on disk is still the durable copy.
      if (json.length > 24_000_000) return;
      await writeRecovery({ json, savedAt: Date.now(), title: state.song.title });
    })();
  }, 1200);
}

/** Take down the welcome sheet and let autosave follow the session from here. */
function dismissWelcome(): void {
  if (welcomeEscape) {
    window.removeEventListener('keydown', welcomeEscape, true);
    welcomeEscape = null;
  }
  document.getElementById('welcome-modal')?.remove();
  autosaveReady = true;
}

/**
 * The first thing the app says: a way into a session, rather than a question
 * about one. The crash copy is offered as a card here; it is still autosave,
 * still kept until a project replaces it, but it no longer owns the window.
 * File → New opens the same start screen over the current session without the
 * crash-recovery card.
 */
async function showWelcome(includeRecovery = true): Promise<void> {
  let rec: Recovery | null = null;
  if (includeRecovery) {
    try {
      rec = await readRecovery();
    } catch {
      rec = null;
    }
    // A file opened while this read was in flight is the session now; a welcome
    // over it would offer to replace the thing the user just asked for.
    if (projectOpenedFromShell) {
      autosaveReady = true;
      return;
    }
  }
  if (welcomeEscape) {
    window.removeEventListener('keydown', welcomeEscape, true);
    welcomeEscape = null;
  }
  document.getElementById('welcome-modal')?.remove();

  const modal = div('modal');
  modal.id = 'welcome-modal';
  modal.setAttribute('role', 'dialog');
  modal.setAttribute('aria-modal', 'true');
  modal.setAttribute('aria-labelledby', 'welcome-title');

  const box = div('modal-box welcome-box');
  const close = button('Close', 'modal-close welcome-close');
  close.title = 'Close the start screen (Esc)';
  close.onclick = () => dismissWelcome();

  // The doll alone, as on the splash and the icon: no plate behind him.
  const head = div('welcome-head');
  const mark = div('welcome-mark');
  const face = document.createElement('img');
  face.src = darumaIdle;
  face.alt = '';
  mark.append(face);
  const copy = div('welcome-copy');
  const kicker = div('welcome-kicker');
  kicker.textContent = 'Welcome to';
  const title = document.createElement('h2');
  title.id = 'welcome-title';
  title.textContent = 'DARUMA';
  title.dataset.noI18n = '';
  const sub = div('welcome-sub');
  sub.textContent = 'Microtonal tracker';
  const lead = document.createElement('p');
  lead.textContent =
    'Write notes in any tuning, shape chords in the wheel, and mix through sends, VCAs and returns. Every song is a .drmi file you can reopen here or in the browser app.';
  const chips = div('welcome-chips');
  for (const [cls, text] of [
    ['chip-accent', 'Any EDO tuning'],
    ['chip-ok', 'Piano roll + chords'],
    ['chip-solo', 'Mixer + FX + PaulStretch'],
  ] as const) {
    const chip = document.createElement('span');
    chip.className = `welcome-chip ${cls}`;
    chip.textContent = text;
    chips.append(chip);
  }
  copy.append(kicker, title, sub, lead, chips);
  head.append(mark, copy);
  box.append(close, head);

  let resume: HTMLButtonElement | null = null;
  const saved = rec;
  if (saved) {
    resume = button('', 'welcome-recover');
    resume.type = 'button';
    const resumeCopy = div('welcome-recover-copy');
    const resumeLabel = document.createElement('span');
    resumeLabel.className = 'recover-label';
    resumeLabel.textContent = 'Pick up where you left off';
    const resumeName = document.createElement('b');
    resumeName.dataset.noI18n = '';
    resumeName.textContent = saved.title.trim() || translate('Untitled');
    const resumeWhen = document.createElement('small');
    resumeWhen.textContent = `Autosaved ${new Date(saved.savedAt).toLocaleString()}`;
    resumeCopy.append(resumeLabel, resumeName, resumeWhen);
    const arrow = document.createElement('span');
    arrow.className = 'recover-go';
    arrow.textContent = '→';
    arrow.setAttribute('aria-hidden', 'true');
    resume.append(resumeCopy, arrow);
    resume.onclick = () => {
      try {
        const song = normaliseSong(JSON.parse(saved.json));
        dismissWelcome();
        adoptSong(song, `Restored session — “${song.title}”`);
        // It exists only in memory until a Save: keep the record and the dirty
        // flag so opening another project asks first and a crash still recovers.
        sessionDirty = true;
        void writeRecovery(saved);
        scheduleAutosave();
      } catch (err) {
        console.error(err);
        setStatus('The recovered session could not be read');
      }
    };
    box.append(resume);
  }

  // The start screen mirrors Daruma Rusty: a rule, three start cards in one
  // row (new song, file from disk, the built-in Techno 01 demo) and a hint.
  const rule = div('welcome-rule');
  box.append(rule);
  const cards = div('welcome-cards');
  let fresh: HTMLButtonElement;
  const startCard = (
    badgeClass: string,
    badgeText: string,
    cardTitle: string,
    description: string,
    actionLabel: string,
    primary: boolean,
    onPick: () => void,
  ): HTMLButtonElement => {
    const cardBox = div('welcome-card');
    const badge = document.createElement('span');
    badge.className = `welcome-badge ${badgeClass}`;
    badge.textContent = badgeText;
    const name = document.createElement('b');
    name.className = 'welcome-card-title';
    name.textContent = cardTitle;
    const desc = document.createElement('span');
    desc.className = 'welcome-card-desc';
    desc.textContent = description;
    const go = button(actionLabel, primary ? 'tbtn primary' : 'tbtn');
    go.type = 'button';
    go.onclick = onPick;
    cardBox.append(badge, name, desc, go);
    cards.append(cardBox);
    return go;
  };

  fresh = startCard(
    'badge-ok',
    'New song',
    'New project',
    'A clean 12-EDO song with one track and one synth.',
    'New project',
    true,
    () => {
      void (async () => {
        if (!(await askOpenReplacingSession())) return;
        dismissWelcome();
        const song = blankSong();
        adoptSong(song, `New project — “${song.title}”`);
      })();
    },
  );

  startCard(
    'badge-solo',
    'From disk',
    'Open project',
    'Choose a .drmi song from disk and keep editing.',
    'Open project…',
    false,
    () => {
      void (async () => {
        const path = await chooseProjectPath();
        if (path && !(await openProjectPath(path))) {
          const note = document.getElementById('welcome-hint');
          if (note) note.textContent = `Could not open ${baseName(path)}.`;
        }
      })();
    },
  );

  let demoFacts = '132 BPM · 8 tracks · 8 instruments · 4 patterns.';
  try {
    const demo = demoFor('tutorial-techno');
    demoFacts = `${Math.round(demo.bpm)} BPM · ${demo.tracks.length} tracks · ${demo.instruments.length} instruments · ${demo.patterns.length} patterns.`;
  } catch {
    // Keep the known facts if the demo song cannot be built.
  }
  startCard(
    'badge-accent',
    'Built-in demo',
    'Techno 01',
    demoFacts,
    'Load Techno 01',
    false,
    () => {
      void (async () => {
        if (!(await askOpenReplacingSession())) return;
        dismissWelcome();
        loadDemo('tutorial-techno');
      })();
    },
  );
  box.append(cards);

  const foot = div('welcome-foot');
  const hint = document.createElement('span');
  hint.id = 'welcome-hint';
  hint.textContent = 'Esc closes this screen · your current song stays open until you choose above';
  foot.append(hint);
  box.append(foot);

  modal.append(box);
  document.body.append(modal);
  welcomeEscape = (e: KeyboardEvent): void => {
    if (e.key !== 'Escape') return;
    // A discard question raised from the start screen owns Escape first.
    if (document.querySelector('.over-welcome')) return;
    e.preventDefault();
    e.stopPropagation();
    dismissWelcome();
  };
  window.addEventListener('keydown', welcomeEscape, true);
  (resume ?? fresh)?.focus();
}

/** File → New: open the start screen over the current session. */
function openNewProjectDialog(): void {
  // Another sheet owns the window until it closes; do not stack the start
  // screen on top of it. This matches File → Open.
  if (document.querySelector('.modal:not(#welcome-modal):not(.hidden), .clear-ask')) {
    setStatus('Close the open window before starting a new project.');
    return;
  }
  void showWelcome(false);
}

/** Re-load each instrument's plugin and hand it back its saved patch. */
async function restorePlugins(song: Song, skipVst2 = false): Promise<void> {
  if (!nativeEngine.connected) return;
  for (let i = 0; i < song.instruments.length; i++) {
    const inst = song.instruments[i];
    if (!inst?.plugin) continue;
    if (skipVst2 && inst.plugin.startsWith('vst2:')) continue;
    if (nativeEngine.crashedPlugins.has(inst.plugin)) {
      setStatus(`${inst.plugin} crashed the audio host — left on the internal synth`);
      continue;
    }
    // What the host held before it went down beats what the file holds: a patch
    // is only captured when the project is written, so the file's copy is the
    // last save, not the patch the session was actually sounding.
    const live = nativeEngine.liveStateFor(i);
    nativeEngine.assign(i, inst.plugin, inst.gain, inst.pan);
    const patch = live || inst.pluginState;
    if (!patch) continue;
    const ok = await nativeEngine.putState(i, patch);
    setStatus(
      ok
        ? `Restored ${inst.name} (${inst.plugin}) on instrument ${i}`
        : `${inst.plugin} rejected the saved state on instrument ${i}`,
    );
  }
  // A project saved while a parameter route was running holds the last frame
  // the LFO wrote. With the transport stopped the route's base is the value
  // the song means, so apply it once the inserts have loaded their patches.
  if (!engine.playing) restorePluginModParams();
}

/** A video reference from a project: a path, a place in the song, and a trim. */
function normaliseVideo(raw: unknown): VideoTrack | null {
  if (!raw || typeof raw !== 'object') return null;
  const v = raw as Partial<VideoTrack>;
  const path = typeof v.path === 'string' ? v.path : '';
  const fallback = path.split(/[/\\]/).pop() ?? '';
  const name = typeof v.name === 'string' && v.name.trim() ? v.name.trim() : fallback;
  if (!path && !name) return null;
  const startRow = Number(v.startRow);
  const offset = Number(v.offset);
  return {
    path,
    name: name || 'Video',
    startRow: Number.isFinite(startRow) ? Math.max(0, Math.round(startRow)) : 0,
    offset: Number.isFinite(offset) ? Math.max(-86400, Math.min(86400, offset)) : 0,
    audio: Boolean(v.audio),
  };
}

function normaliseSong(raw: unknown, liveBank?: Record<string, SampleData>): Song {
  const base = blankSong();
  const src = (raw ?? {}) as Partial<Song> & { samples?: unknown };
  const song: Song = {
    ...base,
    ...src,
    // A file written before the hold rule has no flag: it keeps the one-row
    // effects it was written with. New songs carry true from blankSong.
    fxHold: src.fxHold === true,
    tuning: { ...base.tuning, ...(src.tuning ?? {}) },
    tracks: Array.isArray(src.tracks) && src.tracks.length ? src.tracks : base.tracks,
    instruments: Array.isArray(src.instruments) && src.instruments.length ? src.instruments : base.instruments,
    patterns: Array.isArray(src.patterns) && src.patterns.length ? src.patterns : base.patterns,
    order: Array.isArray(src.order) && src.order.length ? src.order : base.order,
    // Samples are stored as base64 PCM in the file and decoded here, so the
    // rest of the app only ever handles Float32 channels. An undo snapshot
    // leaves the bank out; the live bank fills it so clips and freezes survive.
    samples: liveBank ?? normaliseBank(src.samples),
  };
  // Tracks used to be named from one while the instrument list counts from
  // zero. A name that is only the old default is renumbered in place, so track
  // 03 is the one whose notes default to instrument 03; a name the user typed
  // is left alone.
  // The mixer writes these, so a file that never had them must not arrive at a
  // fader as NaN: every track is filled in with the numbers a new song uses.
  song.tracks = song.tracks.map((tr, i) => {
    const sends = Array.from({ length: MAX_RETURN }, (_, r) => {
      const v = tr.sends?.[r];
      return Number.isFinite(v) ? Math.max(0, Math.min(1, v as number)) : 0;
    });
    const vca = Number.isInteger(tr.vca) && (tr.vca as number) >= 0 && (tr.vca as number) < MAX_VCA
      ? (tr.vca as number)
      : null;
    return {
      name: /^Track \d{2}$/.test(tr.name ?? '') || !tr.name ? trackName(i) : tr.name,
      // A file written before tracks had a voice count is a mono track, which is
      // what every classic tracker is.
      voices: trackVoices(tr),
      inst: Number.isInteger(tr.inst) ? Math.max(0, tr.inst as number) : undefined,
      defaultInst: Number.isInteger(tr.defaultInst) ? Math.max(0, tr.defaultInst as number) : undefined,
      swing: Number.isFinite(tr.swing) ? Math.max(0, Math.min(0.75, tr.swing as number)) : undefined,
      gain: Number.isFinite(tr.gain) ? tr.gain : 0.85,
      pan: Number.isFinite(tr.pan) ? tr.pan : 0.5,
      mute: Boolean(tr.mute),
      solo: Boolean(tr.solo),
      soloSafe: Boolean(tr.soloSafe),
      vca,
      sends,
      // A frozen track keeps its placement, but the table below checks the
      // clip and sample actually exist before trusting it.
      freeze: tr.freeze,
    };
  });
  const returnBases = defaultReturns();
  song.returns = Array.from({ length: MAX_RETURN }, (_, i) => {
    const bus = song.returns?.[i];
    const base = returnBases[i]!;
    if (!bus) return base;
    return {
      name: bus.name || base.name,
      gain: Number.isFinite(bus.gain) ? bus.gain : base.gain,
      pan: Number.isFinite(bus.pan) ? bus.pan : base.pan,
      type: FILTER_TYPES.includes(bus.type as FilterType) ? (bus.type as FilterType) : base.type,
      cutoff: Number.isFinite(bus.cutoff) ? Math.max(20, Math.min(20000, bus.cutoff)) : base.cutoff,
      res: Number.isFinite(bus.res) ? Math.max(0, Math.min(0.97, bus.res)) : base.res,
    };
  });
  const vcaBases = defaultVcas();
  song.vcas = Array.from({ length: MAX_VCA }, (_, i) => {
    const v = song.vcas?.[i];
    if (!v) return vcaBases[i]!;
    return { name: v.name || vcaBases[i]!.name, gain: Number.isFinite(v.gain) ? v.gain : 1 };
  });
  song.swing = Math.max(0, Math.min(0.75, Number.isFinite(song.swing) ? (song.swing as number) : 0));
  song.chase = src.chase !== false;
  song.tempoLane = (Array.isArray(src.tempoLane) ? src.tempoLane : [])
    .map((p) => ({ row: Math.max(0, Math.round(Number(p?.row) || 0)), bpm: Math.max(20, Math.min(999, Number(p?.bpm) || 125)) }))
    .filter((p, i, all) => all.findIndex((q) => q.row === p.row) === i)
    .sort((a, b) => a.row - b.row);
  song.audioTracks = Array.from({ length: 2 }, (_, i) => {
    const base = { name: `Audio ${i + 1}`, gain: 0.9, mute: false, punch: false, punchIn: 0, punchOut: 64 };
    const t = song.audioTracks?.[i];
    return t ? {
      name: typeof t.name === 'string' && t.name ? t.name : base.name,
      gain: Number.isFinite(t.gain) ? Math.max(0, Math.min(1, t.gain)) : base.gain,
      mute: Boolean(t.mute),
      ...(Number.isInteger(t.freezeOf) && (t.freezeOf as number) >= 0 && (t.freezeOf as number) < song.tracks.length
        ? { freezeOf: t.freezeOf as number }
        : {}),
      punch: Boolean(t.punch),
      punchIn: Math.max(0, Math.round(Number(t.punchIn) || 0)),
      punchOut: Math.max(1, Math.round(Number(t.punchOut) || 64)),
    } : base;
  });
  song.midiLearn = (Array.isArray(src.midiLearn) ? src.midiLearn : [])
    .filter((b) => b && Number.isFinite(b.cc) && typeof b.target === 'string')
    .map((b) => ({
      cc: Math.max(0, Math.min(127, Math.round(b.cc))),
      channel: Number.isFinite(b.channel) ? Math.max(-1, Math.min(15, Math.round(b.channel))) : -1,
      target: String(b.target).slice(0, 120),
      label: typeof b.label === 'string' ? b.label.slice(0, 120) : undefined,
    }));
  song.patch = normalisePatch(src.patch);
  if (song.patch) applyPatchToMixer(song, song.patch);
  song.patterns = song.patterns.map((p, i) => {
    const lines = p.lines ?? 64;
    const rows =
      Array.isArray(p.rows) && p.rows.length ? p.rows : makePattern(song.tracks.length, lines, p.name).rows;
    return {
      name: p.name ?? `Pattern ${i}`,
      lines,
      rows: rows.map((line) =>
        line.map((cell) => normaliseCell(cell, lines, song.speed)),
      ),
      automation: normaliseCurves((p as { automation?: unknown }).automation, lines),
    };
  });
  // A saved duplicate stack needs voices on its track even when the file says
  // the track was mono: otherwise the host's mono limit releases each attack as
  // the next starts, although the MIDI and score contain the whole stack.
  song.patterns.forEach((pat) => {
    pat.rows.forEach((row) => {
      row.forEach((cell, tr) => {
        const count = cell.dup?.count ?? 0;
        const track = song.tracks[tr];
        if (track && count > 0) track.voices = Math.max(trackVoices(track), Math.min(8, count + 1));
      });
    });
  });
  // Every instrument gets a chain, even one loaded from a project that predates
  // them, so the inspector always has something to show; and every project from
  // before samples gets the oscillator source and no zones.
  song.instruments = song.instruments.map((inst) => ({
    ...inst,
    // A voice from a file is clamped to the engines and macros that exist; a
    // song with no model keeps none and falls back to its waveform.
    model: inst.model ? clampVoice(inst.model) : undefined,
    // A vector figure is clamped to a shape this build can render.
    // A project without one keeps the Plaits voice it has always played.
    vector: inst.vector ? clampVector(inst.vector) : undefined,
    fx: parseChain((inst as { fx?: unknown }).fx),
    source: inst.source === 'sample' ? 'sample' : 'osc',
    frozen: inst.frozen === true ? true : undefined,
    zones: normaliseZones((inst as { zones?: unknown }).zones),
    smpLfo: normaliseSmpLfo((inst as { smpLfo?: unknown }).smpLfo),
  }));
  song.tracks.forEach((track) => {
    if (track.inst !== undefined) {
      track.inst = Math.max(0, Math.min(song.instruments.length - 1, Math.round(track.inst)));
    }
    if (track.defaultInst !== undefined) {
      track.defaultInst = Math.max(0, Math.min(song.instruments.length - 1, Math.round(track.defaultInst)));
    }
  });
  song.order = song.order.map((v) => Math.max(0, Math.min(song.patterns.length - 1, v | 0)));
  // Timeline clips: a row and a length in rows, a level in 0..1, and a sample the
  // song still holds. A clip whose sample is gone would only be a silent hole.
  song.clips = (Array.isArray(src.clips) ? src.clips : [])
    .filter((c) => c && typeof c.sampleId === 'string' && song.samples && song.samples[c.sampleId])
    .map((c) => {
      const row = Number((c as { row?: unknown }).row);
      const rows = Number((c as { rows?: unknown }).rows);
      const gain = Number((c as { gain?: unknown }).gain);
      const raw = c as unknown as Record<string, unknown>;
      const num = (key: string, lo: number, hi: number, fallback: number): number => {
        const n = Number(raw[key]);
        return Number.isFinite(n) ? Math.max(lo, Math.min(hi, n)) : fallback;
      };
      const track = Number(raw.track);
      return {
        sampleId: (c as { sampleId: string }).sampleId,
        row: Number.isFinite(row) ? Math.max(0, Math.round(row)) : 0,
        rows: Number.isFinite(rows) ? Math.max(1, Math.round(rows)) : 16,
        gain: Number.isFinite(gain) ? Math.max(0, Math.min(1, gain)) : 0.9,
        track: Number.isFinite(track) ? Math.max(0, Math.min(1, Math.round(track))) : undefined,
        offset: Math.max(0, Math.round(num('offset', 0, 65536, 0))),
        fadeIn: Math.round(num('fadeIn', 0, 4096, 0)),
        fadeOut: Math.round(num('fadeOut', 0, 4096, 0)),
        crossfade: Math.round(num('crossfade', 0, 4096, 0)),
        pitch: num('pitch', -4800, 4800, 0),
        stretch: num('stretch', 0.125, 8, 1),
        mode: raw.mode === 'granular' ? 'granular' : raw.mode === 'paulstretch' ? 'paulstretch' : 'resample',
        grain: num('grain', 5, 500, 60),
        ...(raw.ps || raw.mode === 'paulstretch' ? { ps: normalisePaulStretch(raw.ps) } : {}),
      } as NonNullable<Song['clips']>[number];
    });
  // A freeze is only usable while both its sample and its whole-song clip are
  // present. A file edited outside Daruma can name a missing one; restoring the
  // source mute is better than leaving a silent frozen track behind.
  song.tracks.forEach((track, trackIndex) => {
    const frozen = track.freeze;
    if (!frozen) return;
    const lane = Math.max(0, Math.min(1, Math.round(Number(frozen.lane) || 0)));
    const sampleId = typeof frozen.sampleId === 'string' ? frozen.sampleId : '';
    // The sample id is the clip's identity. A saved file can have a clip on a
    // newer lane than the freeze record names; adopt that lane below.
    const clip = (song.clips ?? []).find((c) => c.sampleId === sampleId);
    const playable = clip ? clipVoice(song, clip) : null;
    const suspended = (Array.isArray(frozen.suspended) ? frozen.suspended : [])
      .filter((item) => Number.isInteger(item?.instrument))
      .map((item) => ({
        instrument: Math.max(0, Math.min(song.instruments.length - 1, item.instrument)),
        gain: Number.isFinite(item.gain) ? Math.max(0, Math.min(1.2, item.gain)) : 0.85,
      }));
    if (!sampleId || !song.samples?.[sampleId] || !clip || !playable) {
      for (const item of suspended) {
        const inst = song.instruments[item.instrument];
        if (inst) inst.gain = item.gain;
      }
      if (typeof frozen.wasMuted === 'boolean') track.mute = frozen.wasMuted;
      track.freeze = undefined;
      return;
    }
    track.freeze = {
      lane,
      sampleId,
      instrument: Number.isInteger(frozen.instrument)
        ? Math.max(0, Math.min(song.instruments.length - 1, frozen.instrument))
        : 0,
      row: Math.max(0, Math.round(Number(frozen.row) || 0)),
      rows: Math.max(1, Math.round(Number(frozen.rows) || 1)),
      laneGain: Number.isFinite(frozen.laneGain) ? Math.max(0, Math.min(1, frozen.laneGain)) : 0.9,
      laneMute: Boolean(frozen.laneMute),
      wasMuted: Boolean(frozen.wasMuted),
      suspended,
    };
    // A clip moved while frozen is still the same audio. Move the lane marker
    // and the source fader with it; if that lane is owned by another freeze,
    // restore the source instead of leaving it muted and suspended.
    if (
      Math.max(0, Math.round(clip.track ?? 0)) !== lane &&
      !adoptFrozenLane(song, trackIndex, clip)
    ) {
      for (const item of suspended) {
        const inst = song.instruments[item.instrument];
        if (inst) inst.gain = item.gain;
      }
      if (typeof frozen.wasMuted === 'boolean') track.mute = frozen.wasMuted;
      track.freeze = undefined;
      return;
    }
    // A loaded freeze is already committed; keep its source instruments out of
    // the render path even if the saved gain was stale.
    for (const item of suspended) {
      const inst = song.instruments[item.instrument];
      if (inst) inst.gain = 0;
    }
  });
  (song.audioTracks ?? []).forEach((lane) => {
    if (lane.freezeOf !== undefined && !song.tracks[lane.freezeOf]?.freeze) delete lane.freezeOf;
  });
  // The video is a reference, not a sample: a file that has moved is still
  // named here, and the arranger offers Relink rather than failing the load.
  song.video = normaliseVideo((src as { video?: unknown }).video);
  return song;
}

/** A scan from a project file: every number inside the range the engine takes. */
function normaliseSmpLfo(raw: unknown): SmpLfo | undefined {
  if (!raw || typeof raw !== 'object') return undefined;
  const l = raw as Partial<SmpLfo>;
  const num = (v: unknown, lo: number, hi: number, fallback: number): number => {
    const n = Number(v);
    return Number.isFinite(n) ? Math.max(lo, Math.min(hi, n)) : fallback;
  };
  return {
    wave: Math.round(num(l.wave, 0, 7, 0)),
    rate: num(l.rate, 0.01, 40, 0.5),
    depth: num(l.depth, 0, 1, 0.25),
    dest: Math.round(num(l.dest, 0, 4, 4)),
  };
}

/** Swap the session for a song from a file, a recovery or an import. */
function adoptSong(song: Song, message: string): void {
  // A different song has no file yet: Save must ask before it writes, never
  // overwrite the project the previous song came from.
  sessionPath = null;
  state.song = song;
  // Patches sampled from the old song's plugins must not be applied to the new
  // song's VST2 plugin at the same index after the host switches to Wine.
  nativeEngine.forgetLiveState();
  state.assignments = {};
  song.instruments.forEach((inst, i) => {
    if (inst.plugin) state.assignments[i] = inst.plugin;
  });
  state.patternIndex = 0;
  state.orderIndex = 0;
  state.instrument = 0;
  view.resize();
  view.setPattern(0);
  syncPatternSelect();
  renderOrder();
  renderInstrumentList();
  renderInstrumentEditor();
  renderTuningPanel();
  renderSongInfo();
  syncTransport();
  view.draw();
  videoSync?.setTrack(song.video);
  renderVideoPanel();
  arranger?.invalidate();
  setStatus(message);
  invalidateModParams();
  history.reset(snapshot());
  updateHistoryButtons();
  // Whatever was open before is now replaced, so an older recovery would be a
  // session from a different song.
  markSessionSaved();
  // On Linux a native host cannot load Windows VST2 plugins: switch to Wine
  // first and let the host-restart path restore the song on the new host.
  const switching = hostForSong(song);
  if (!switching) {
    // The host still holds the previous song's instrument chains and insert
    // slots; an opened project has to send its own before its plugins load.
    pushAllChains();
    void restorePlugins(song);
  }
  cpuPanel?.render();
}

async function loadProject(file: File): Promise<void> {
  try {
    const text = await new Promise<string>((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result));
      reader.onerror = () => reject(reader.error ?? new Error('could not read the file'));
      reader.readAsText(file);
    });
    const song = normaliseSong(JSON.parse(text));
    // The browser's file input is its Open dialog: same replacement question.
    if (!(await askOpenReplacingSession())) return;
    adoptSong(song, `Loaded ${file.name}`);
    dismissWelcome();
  } catch (err) {
    console.error(err);
    setStatus(`Load failed: ${err instanceof Error ? err.message : String(err)}`);
  }
}

/** Ask the shell for a project; null when the panel is cancelled. */
async function chooseProjectPath(): Promise<string | null> {
  const bridge = appBridge();
  if (!bridge) return null;
  try {
    return await bridge.invoke<string | null>('open_begin');
  } catch (err) {
    console.error(err);
    setStatus(`Open failed: ${err instanceof Error ? err.message : String(err)}`);
    return null;
  }
}

/** Ask before another song replaces work that is not on disk. */
async function askOpenReplacingSession(): Promise<boolean> {
  // The launch welcome is itself the decision point: a project picked there is
  // already the answer to what replaces the session it named. A start screen
  // opened from File → New over an edited session still asks first.
  if (document.getElementById('welcome-modal') && !sessionDirty) return true;
  let recovered: string | null = null;
  try {
    const rec = await readRecovery();
    if (rec) recovered = rec.title || 'Untitled';
  } catch {
    recovered = null;
  }
  if (!sessionDirty && !recovered) return true;
  const which = recovered ?? (state.song.title.trim() || 'Untitled');
  return await new Promise<boolean>((resolve) => {
    const modal = document.createElement('div');
    modal.className = 'modal';
    if (document.getElementById('welcome-modal')) modal.classList.add('over-welcome');
    const box = document.createElement('div');
    box.className = 'modal-box recovery-box';
    const title = document.createElement('h2');
    title.textContent = 'Unsaved session';
    const text = document.createElement('p');
    text.textContent = `“${which}” has unsaved changes. Discard them and continue?`;
    const row = div('export-btns');
    const cancel = button('Cancel', 'tbtn');
    const go = button('Discard & continue', 'tbtn primary');
    const close = button('×', 'modal-close');
    close.title = 'Cancel';
    const finish = (ok: boolean): void => {
      window.removeEventListener('keydown', onKey, true);
      modal.remove();
      resolve(ok);
    };
    const onKey = (e: KeyboardEvent): void => {
      if (e.key !== 'Escape') return;
      e.preventDefault();
      e.stopPropagation();
      finish(false);
    };
    cancel.onclick = () => finish(false);
    close.onclick = () => finish(false);
    go.onclick = () => finish(true);
    row.append(cancel, go);
    box.append(close, title, text, row);
    modal.append(box);
    document.body.append(modal);
    window.addEventListener('keydown', onKey, true);
    go.focus();
  });
}

/** Read a project from disk, adopt it, and make it the file Save writes. */
async function openProjectPath(path: string): Promise<boolean> {
  const bridge = appBridge();
  if (!bridge) return false;
  if (openBusy || saveWriteBusy || saveAsBusy || exportBusy) {
    setStatus('A write is in progress — try opening again when it finishes');
    return false;
  }
  openBusy = true;
  try {
    const text = await bridge.invoke<string>('read_text_file', { path });
    // Parse before asking: a damaged file must not replace a session for nothing.
    const song = normaliseSong(JSON.parse(text));
    if (!(await askOpenReplacingSession())) return false;
    if (!document.getElementById('saveas-modal')?.classList.contains('hidden')) closeSaveAs();
    if (!document.getElementById('export-modal')?.classList.contains('hidden')) closeExport();
    adoptSong(song, `Opened ${baseName(path)}`);
    projectOpenedFromShell = true;
    rememberSavePath(path);
    // The opened project is the session now: close the welcome for the old one
    // and make autosave ready for the next edit. Opening alone writes no
    // recovery record for a project that is already on disk.
    dismissWelcome();
    autosaveReady = true;
    return true;
  } catch (err) {
    console.error(err);
    setStatus(`Open failed: ${err instanceof Error ? err.message : String(err)}`);
    return false;
  } finally {
    openBusy = false;
  }
}

/** File → Open…, and the Load button in the desktop app. */
async function openProject(): Promise<void> {
  const sheet = document.querySelector<HTMLElement>('.modal:not(.hidden)');
  // The menu's Open still works over the welcome; any other sheet owns the
  // window until it closes.
  if (sheet && sheet.id !== 'welcome-modal') return;
  if (!appBridge()) {
    // A browser has no shell picker; the file input is its Open dialog.
    $input('file-input').click();
    return;
  }
  const path = await chooseProjectPath();
  if (path) await openProjectPath(path);
}

/** Finder's opens arrive as paths; the shell queues them until this runs. */
async function takeOpenedFiles(): Promise<boolean> {
  const bridge = appBridge();
  if (!bridge) return false;
  try {
    const paths = await bridge.invoke<string[]>('take_open_files');
    if (paths.length === 0) return false;
    return await openProjectPath(paths[0]!);
  } catch (err) {
    console.error(err);
    setStatus(`Open failed: ${err instanceof Error ? err.message : String(err)}`);
    return false;
  }
}

function loadScale(file: File): void {
  const reader = new FileReader();
  reader.onload = () => {
    try {
      const tuning = parseScl(String(reader.result), file.name);
      applyTuning(tuning);
      setStatus(`Loaded scale: ${tuning.name} (${tuning.divisions} steps)`);
    } catch (err) {
      setStatus(`Scale load failed: ${err instanceof Error ? err.message : String(err)}`);
    }
  };
  reader.readAsText(file);
}

function loadKbm(file: File): void {
  const reader = new FileReader();
  reader.onload = () => {
    try {
      const kbm = parseKbm(String(reader.result), file.name);
      applyTuning(withKbm(state.song.tuning, kbm));
      setStatus(`Keyboard map: ${kbmSummary(kbm)}`);
    } catch (err) {
      setStatus(`Keyboard map failed: ${err instanceof Error ? err.message : String(err)}`);
    }
  };
  reader.readAsText(file);
}

/**
 * Braille legend for the keys modal: the glyphs of the tuning that is loaded
 * now, so the notation can be read without leaving the app.
 */
/**
 * The key map at the top of the keys sheet: the computer keyboard laid out the way
 * it sits on the desk, every key that writes a note carrying the degree it writes
 * and the note that degree is in the loaded tuning — so the same sheet is right for
 * 12-EDO and for 31. The octave row comes from NOTE_KEYS in pattern.ts, the table
 * the editor itself reads, so the map cannot drift from what typing does.
 */
const KEYMAP_ROWS: ReadonlyArray<{ shift: number; keys: string[] }> = [
  { shift: 0, keys: ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'] },
  { shift: 14, keys: ['q', 'w', 'e', 'r', 't', 'y', 'u', 'i', 'o', 'p'] },
  { shift: 24, keys: ['a', 's', 'd', 'f', 'g', 'h', 'j', 'k', 'l', ';'] },
  { shift: 36, keys: ['z', 'x', 'c', 'v', 'b', 'n', 'm', ',', '.', '/'] },
];

/** The degrees that land where a piano's black keys do in the 12-step layout. */
const SHARP_STEPS = new Set([1, 3, 6, 8, 10]);

function renderKeymap(): void {
  const box = $('keymap');
  const t = state.song.tuning;
  const octave = state.octave;
  box.textContent = '';

  for (const { shift, keys } of KEYMAP_ROWS) {
    const row = div('keymap-row');
    row.style.paddingLeft = `${shift}px`;
    for (const key of keys) {
      const cap = div('keymap-key');
      const glyph = document.createElement('b');
      glyph.textContent = key.toUpperCase();
      cap.appendChild(glyph);

      if (key === '0' || key === '1') {
        cap.classList.add('cmd');
        const tag = document.createElement('span');
        tag.className = 'keymap-tag';
        tag.textContent = key === '0' ? 'cut' : 'off';
        cap.appendChild(tag);
      } else {
        const off = NOTE_KEYS[key];
        if (off === undefined) {
          cap.classList.add('blank');
        } else {
          const degree = octave * t.divisions + off;
          cap.classList.add('note');
          if (SHARP_STEPS.has(off % 12)) cap.classList.add('sharp');
          cap.title =
            `degree ${off} of the octave · ${centsOf(t, degree).toFixed(1)}¢ above the tuning root`;
          const name = document.createElement('span');
          name.className = 'keymap-note';
          name.textContent = noteLabel(t, degree, state.notation);
          cap.appendChild(name);
        }
      }
      row.appendChild(cap);
    }
    box.appendChild(row);
  }

  const caption = div('keymap-caption');
  caption.textContent =
    translate(`${t.name} · octave ${octave} · ${t.divisions} degrees to the octave —`) +
    ' ' +
    translate('each named key writes one degree, bottom row first (0–11, then 12–23).') +
    ' ' +
    translate('Darkened keys are the ones a piano would call black; hover a key for its cents.');
  box.appendChild(caption);
}

function renderLegend(): void {
  const box = document.getElementById('glyph-legend');
  if (!box) return;
  const t = state.song.tuning;
  // Every naming system the note column can write, in one shape, so the legend
  // needs no branch per tradition. The tables themselves come from the tuning
  // module; the maqam degrees are the one table that also carries an Arabic
  // spelling, which the legend shows beside the Latin code.
  const named: Partial<Record<Notation, Array<{ label: string; latin: string; cents: number; script?: string }>>> = {
    ...NAMED_TABLES,
    maqam: MAQAM_DEGREES.map((d) => ({ label: d.label, latin: d.latin, cents: d.cents, script: d.arabic })),
  };
  const table = named[state.notation];
  if (table) {
    const rows = table.map((d) => {
      // Which step of the loaded tuning carries this name, if any. The label is
      // followed only by the period (with its sign, and after Jianpu's middle
      // dot), so a numbered name such as Jianpu's 1 cannot be mistaken for a
      // digit inside a longer number.
      let here = -1;
      for (let s = 0; s < Math.min(t.divisions, MAX_EDO); s++) {
        const full = noteLabel(t, s, state.notation);
        if (full.startsWith(d.label) && /^(?:\/)?-?\d+$/.test(full.slice(d.label.length))) {
          here = s;
          break;
        }
      }
      const where = here >= 0 ? `step ${here} · ${centsOf(t, here).toFixed(0)}¢` : 'not in this tuning';
      // Arabic is written as Arabic practice writes it, beside the Latin code
      // and romanisation, never instead of them.
      const script = d.script ? `<span class="ar">${d.script}</span>` : '';
      return `<span class="cell"><b>${d.label}</b>${script}<i>${d.latin} · ${d.cents}¢ · ${where}</i></span>`;
    });
    box.innerHTML =
      rows.join('') +
      `<div class="dim">${
        state.notation === 'inuit'
          ? 'solfège syllables in Inuktitut syllabics: seven diatonic names, so the raised steps keep their numeric label'
          : state.notation === 'sargam'
            ? "Sa Re Ga Ma Pa Dha Ni are the shuddha degrees; lower case is komal, Ma' is tivra · these name the 12-EDO grid; a step off it takes a name only within a third of a step and 20 cents, otherwise it keeps its numeric label"
            : state.notation === 'jianpu'
              ? 'numbers 1–7 are the degrees, and ♯ marks the raised step · the slash is the tracker’s period separator, not Jianpu’s duration dot; the names sit on the 12-EDO grid and a step off it takes a name only within a third of a step and 20 cents'
              : 'the names sit at their traditional pitches; a step between them keeps its numeric label'
      }</div>`;
    return;
  }
  const script = SCRIPT_TABLES[state.notation];
  if (script) {
    const cells = script.map((letter, i) => {
      const inPeriod = i < t.divisions;
      return `<span class="cell"><b>${i}</b><span>${letter.glyph}</span><i>${letter.name}${
        inPeriod ? ` · ${centsOf(t, i).toFixed(0)}¢` : ' · past this period'
      }</i></span>`;
    });
    const oldHungarian =
      state.notation === 'oldhungarian'
        ? ' These are the Unicode block forms, including historical variants, not the 41-letter modern alphabet. Old Hungarian runs right to left in text, but one cell is one glyph, so the column is not reversed.'
        : '';
    box.innerHTML =
      cells.join('') +
      `<div class="dim">one glyph per degree, in the script's order · ${script.length} glyphs; this period uses the first ${Math.min(t.divisions, script.length)}, and a longer period keeps hex past the last letter.${oldHungarian}</div>`;
    return;
  }
  if (state.notation === 'trigram') {
    const rows: string[] = [];
    for (let i = 0; i < 8; i++) {
      rows.push(
        `<span class="cell"><b>${i}</b><span>${TRIGRAMS[i]}</span><i>${TRIGRAM_NAMES[i]} ${TRIGRAM_HANZI[i]} ${TRIGRAM_LINES[i]} · ${centsOf(t, i).toFixed(0)}¢</i></span>`,
      );
    }
    box.innerHTML =
      rows.join('') +
      `<div class="dim">${t.divisions > 64 ? `${t.divisions} steps in a period: past 64 the column uses hex` : 'upper trigram = step ÷ 8 · lower = step mod 8'}</div>`;
    return;
  }
  const steps = Math.min(t.divisions, 31);
  const cells: string[] = [];
  for (let i = 0; i < steps; i++) {
    cells.push(
      `<span class="cell"><b>${i}</b><span>${brailleStep(i) || '·'}</span><i>${centsOf(t, i).toFixed(0)}¢</i></span>`,
    );
  }
  const more = t.divisions > steps ? `<div class="dim">first ${steps} of ${t.divisions} steps</div>` : '';
  box.innerHTML = cells.join('') + more;
}

/* ------------------------------------------------------------------- midi */

/** A controller note: audition it, and write it into the pattern as typed. */
let midiRec = false;
let midiTake: MidiTakeNote[] = [];
let pendingTake: MidiTakeNote[] = [];
/** When the row under the playhead started, for a take note's in-row timing. */
let rowStartedAt = performance.now();

function setMidiRec(on: boolean): void {
  midiRec = on;
  const b = $('btn-midi-rec') as HTMLButtonElement | null;
  if (b) b.classList.toggle('on', on);
  if (on) {
    setStatus('MIDI record armed — start playback and play notes; stop to review the take');
  } else if (midiTake.length > 0) {
    finishMidiTake();
  } else {
    setStatus('MIDI record off');
  }
}

/** Hand the captured notes to the post-MIDI-record window, when there are any. */
function finishMidiTake(): void {
  const take = midiTake;
  midiTake = [];
  midiRec = false;
  const b = $('btn-midi-rec') as HTMLButtonElement | null;
  if (b) b.classList.remove('on');
  if (take.length === 0) return;
  pendingTake = take;
  showTakeWindow();
}

function showTakeWindow(): void {
  const summary = $('midi-take-summary');
  const quant = $('midi-take-quantize') as HTMLInputElement;
  const mono = $('midi-take-mono') as HTMLInputElement;
  const list = $('midi-take-list');
  const paint = (): void => {
    const settled = settleTake(
      pendingTake,
      (p) => state.song.patterns[p]?.lines ?? 1,
      { quantize: quant.checked, monophonic: mono.checked },
    );
    summary.textContent = `${pendingTake.length} recorded note${pendingTake.length === 1 ? '' : 's'} → ${settled.length} to write`;
    list.replaceChildren();
    for (const n of settled) {
      const chip = document.createElement('span');
      chip.className = 'chip';
      chip.textContent = takeNoteLine(
        n,
        state.song.patterns[n.pattern]?.name ?? `Pattern ${n.pattern}`,
        state.song.tracks[n.track]?.name ?? `Track ${n.track}`,
      );
      list.append(chip);
    }
  };
  quant.onchange = paint;
  mono.onchange = paint;
  paint();
  $('midi-take-modal').classList.remove('hidden');
  setStatus(`Recorded ${pendingTake.length} MIDI note${pendingTake.length === 1 ? '' : 's'} — review the take`);
}

function closeTakeWindow(): void {
  $('midi-take-modal').classList.add('hidden');
  pendingTake = [];
}

function applyPendingTake(): void {
  if (pendingTake.length === 0) {
    closeTakeWindow();
    return;
  }
  const quant = ($('midi-take-quantize') as HTMLInputElement).checked;
  const mono = ($('midi-take-mono') as HTMLInputElement).checked;
  const settled = settleTake(
    pendingTake,
    (p) => state.song.patterns[p]?.lines ?? 1,
    { quantize: quant, monophonic: mono },
  );
  let written = 0;
  for (const n of settled) {
    const cell = state.song.patterns[n.pattern]?.rows[n.row]?.[n.track];
    if (!cell) continue;
    cell.note = Math.round(n.degree);
    cell.chord = undefined;
    cell.inst = n.inst;
    cell.vol = Math.max(0, Math.min(64, Math.round(n.vel * 64)));
    written += 1;
  }
  closeTakeWindow();
  if (written === 0) {
    setStatus('The take had no row to write to');
    return;
  }
  commit('MIDI take');
  engine.sendSongState(state.song);
  nativeEngine.sendSongState(state.song);
  view.setPattern(state.patternIndex);
  setStatus(`Wrote ${written} recorded note${written === 1 ? '' : 's'} to the pattern`);
}

function handleMidiNote(note: number, vel: number, on: boolean): void {
  if (!on) {
    engine.noteOff(state.instrument);
    return;
  }
  pluginModVelocity = Math.max(0.05, Math.min(1, vel));
  const t = state.song.tuning;
  const degree = noteToDegree(t, note);
  // Null: the map leaves this key silent. Below zero: under the tuning's root,
  // which the pattern stores as a sentinel rather than a pitch.
  if (degree === null || degree < 0) return;
  const inst = state.song.instruments[state.instrument] ?? state.song.instruments[0];
  if (!inst) return;
  const hz = hzOf(t, degree);
  engine.noteOn(hz, state.instrument, inst, Math.max(0.05, vel));
  if (midiRec && playAt) {
    const patIdx = state.song.order[playAt.order];
    if (patIdx !== undefined && state.song.patterns[patIdx] && midiTake.length < 4096) {
      const track = Math.max(0, Math.min(state.song.tracks.length - 1, view.cursor.track));
      const absRow = orderStartRow(state.song, playAt.order) + playAt.row;
      const rowMs = Math.max(1, rowSeconds(state.song, absRow) * 1000);
      const frac = Math.max(0, Math.min(0.999, (performance.now() - rowStartedAt) / rowMs));
      midiTake.push({ pattern: patIdx, row: playAt.row, frac, track, degree, vel: Math.max(0.05, vel), inst: state.instrument });
      setStatus(`MIDI recording: ${midiTake.length} note${midiTake.length === 1 ? '' : 's'} — stop to review the take`);
      return;
    }
  }
  view.insertNote(degree);
  setStatus(`MIDI key ${note} → ${noteLabel(t, degree, state.notation)} · ${hz.toFixed(2)} Hz`);
}

/* --------------------------------------------------------------- playheads */

function bindEngine(e: TrackerEngine): void {
  e.onRow = handleRow;
  e.onMeters = handleMeters;
  e.onStop = handleStop;
}

function handleRow(order: number, row: number): void {
  rowStartedAt = performance.now();
  // The first row of a run is where the strips' clock starts. Later rows leave
  // it alone: a gate's own clock runs through a pattern loop, as the host's does.
  if (playAt === null) playClockAt = performance.now();
  playAt = { order, row };
  videoSync?.onRow(order, row);
  wakeGateStrips();
  $('clk-order').textContent = order.toString(16).toUpperCase().padStart(2, '0');
  $('clk-row').textContent = row.toString(16).toUpperCase().padStart(2, '0');
  for (const paint of padPaints) paint(row);
  const patIdx = state.song.order[order];
  if (patIdx === state.patternIndex) view.setPlayRow(row);
  if (state.followOn && patIdx !== state.patternIndex) {
    // keep the editor on the pattern that is sounding
    state.patternIndex = patIdx ?? 0;
    view.setPattern(state.patternIndex);
    syncPatternSelect();
    view.setPlayRow(row);
  }
}

/** The mascot opens its eye while the transport runs. */
function setMascot(playing: boolean): void {
  const img = document.getElementById('mascot') as HTMLImageElement | null;
  if (img) img.src = playing ? darumaPlaying : darumaIdle;
}

function handleMeters({ peaks, master }: MeterState): void {
  view.setMeters(peaks);
  const bar = $('master-meter').firstElementChild as HTMLElement | null;
  if (bar) bar.style.width = `${Math.min(100, master * 190).toFixed(1)}%`;
  updateClockTime();
  updateHostBadge();
  cpuPanel?.setPeak(master);
}

/**
 * Put the page's transport back to stopped: intent, button, mascot and readouts.
 * The status line is left to the caller, because a stop has more than one reason
 * and "Stopped" is not always the true one.
 */
function clearTransport(): void {
  hushPickers();
  videoSync?.stop();
  restorePluginModParams();
  stopPluginMod();
  transportWanted = false;
  $('btn-play').classList.remove('on');
  $('btn-play').textContent = 'Play';
  setMascot(false);
  playAt = null;
  playClockAt = 0;
  lastAutoRecord = '';
  view.setPlayRow(null);
  view.setMeters(null);
  $('clk-order').textContent = '--';
  $('clk-row').textContent = '--';
  updateClockTime();
  updateWorkspaceMeta();
  for (const paint of padPaints) paint(null);
  settleGateStrips();
}

function handleStop(): void {
  clearTransport();
  finishMidiTake();
  if ($('midi-take-modal').classList.contains('hidden')) setStatus('Stopped');
}

/* -------------------------------------------------------------- native host */

function pushMix(): void {
  if (!nativeEngine.connected) return;
  const inst = state.song.instruments[state.instrument];
  if (!inst) return;
  nativeEngine.setPluginGain(state.instrument, inst.gain, inst.pan);
}

function renderEnginePanel(): void {
  const box = $('engine-ui');
  box.innerHTML = '';

  const info = div('tune-info');
  const status = nativeEngine.connected
    ? `host connected · ${nativeEngine.sr} Hz · ${state.plugins.length} plugins`
    : 'host not connected — start it with: bun run host';
  const assigned = Object.values(state.assignments).filter((v) => v).length;
  const log = nativeEngine.lastLog ? ` · ${nativeEngine.lastLog}` : '';
  info.innerHTML = `<div>${status}</div><div class="dim">${assigned} instrument(s) on plugins${log}</div>`;
  box.appendChild(info);

  const row = div('preset-row');
  const hostBtn = button(nativeEngine.connected ? 'Reconnect host' : 'Connect host', 'preset');
  hostBtn.title = 'Start, or re-attach, the audio process that plays the song';
  hostBtn.onclick = () => void connectHost();
  row.appendChild(hostBtn);
  box.appendChild(row);

  const scanBtn = button('Scan plugins', 'preset wide');
  scanBtn.onclick = () => void doScan();
  box.appendChild(scanBtn);

  // Which host is running and how to switch it. macOS has the Rosetta switch
  // for Intel-only editors; Linux has the Wine switch for Windows VST2 DLLs.
  const arch = nativeEngine.hostArch;
  const platform = nativeEngine.hostPlatform;
  const backend = nativeEngine.hostBackend;
  let archLine = 'plugin host: not connected';
  if (backend === 'wine') {
    archLine =
      'plugin host: Windows under Wine — loads Windows VST2 DLLs; Linux CLAP and LADSPA plugins are not loaded in this mode';
    if (nativeEngine.connected && appBridge()) {
      const btn = button('Use the Linux plugin host', 'preset wide');
      btn.title = 'Restart the audio host natively to load Linux CLAP and LADSPA plugins';
      btn.onclick = () => {
        btn.disabled = true;
        void switchHostArch('native');
      };
      box.appendChild(btn);
    }
  } else if (platform === 'linux') {
    archLine =
      'plugin host: Linux — loads CLAP and LADSPA plugins; switch to Wine for Windows VST2 plugins';
    if (nativeEngine.connected && appBridge()) {
      const btn = button('Use Windows plugins (Wine)', 'preset wide');
      btn.title =
        'Restart the audio host under Wine to load Windows VST2 DLLs (Wine must be installed)';
      btn.onclick = () => {
        btn.disabled = true;
        void switchHostArch('wine');
      };
      box.appendChild(btn);
    }
  } else if (platform === 'windows') {
    archLine = 'plugin host: Windows — loads CLAP, VST2 and LADSPA plugins';
  } else if (platform === 'macos') {
    // An Intel-only plugin's editor can only be drawn by an Intel host, so this
    // is the switch that makes those windows possible — and the way back, since
    // a plugin with no Intel slice cannot load under it.
    const intel = arch === 'x86_64';
    const archBtn = button(
      intel ? 'Use the native plugin host' : 'Use the Rosetta plugin host',
      'preset wide',
    );
    archBtn.disabled = !nativeEngine.connected || arch === null;
    archBtn.title = intel
      ? 'Restart the audio host on this Mac’s own architecture'
      : 'Restart the audio host under Rosetta so Intel-only plugins load and their editors open in their own window';
    archBtn.onclick = () => {
      // The restart rebuilds this panel; until then one click is the whole request,
      // not a second one asking for the opposite host.
      archBtn.disabled = true;
      void switchHostArch(intel ? 'native' : 'intel');
    };
    box.appendChild(archBtn);
    archLine =
      arch === 'x86_64'
        ? 'plugin host: Intel (Rosetta) — Intel-only plugins load here; plugins with no Intel slice cannot load'
        : arch
          ? 'plugin host: native — Intel-only plugins and their editors load by switching this host to Rosetta'
          : 'plugin host: not connected';
  }
  const archInfo = div('tune-info');
  archInfo.innerHTML = `<div class="dim">${archLine}</div>`;
  box.appendChild(archInfo);

  const midiInfo = div('tune-info');
  const names = Array.from(
    new Set([...midi.devices, ...(nativeEngine.connected ? nativeEngine.midiDevices : [])]),
  );
  let line: string;
  if (names.length) line = `MIDI in · ${names.join(', ')}`;
  else if (nativeEngine.connected) line = 'MIDI: the host has no controller open';
  else if (midi.problem === 'no Web MIDI in this window') {
    line = 'MIDI: this window has no Web MIDI — open the native host for controllers';
  } else if (midi.problem) line = `MIDI: ${midi.problem}`;
  else line = 'MIDI: no controller connected';
  midiInfo.innerHTML = `<div class="dim">${line}</div>`;
  box.appendChild(midiInfo);
}

/**
 * Preferences (menu bar → Edit → Preferences…). The host's state and the theme
 * live here rather than on the main surface: neither is something a session
 * changes mid-phrase.
 */
let prefsReturnFocus: HTMLElement | null = null;

function openPreferences(): void {
  const modal = $('prefs-modal');
  if (!modal.classList.contains('hidden')) return;
  prefsReturnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  // The engine status is worth refreshing on every open — it is where the host
  // is chosen, and a host can come or go between visits.
  renderEnginePanel();
  modal.classList.remove('hidden');
  // Bring the current palette card into view and focus it, so the theme
  // picker answers arrow keys as soon as the sheet opens.
  const currentTheme = document.querySelector<HTMLElement>(
    '#theme-picker .theme-card.selected',
  );
  currentTheme?.scrollIntoView({ block: 'nearest' });
  currentTheme?.focus({ preventScroll: true });
}

function closePreferences(): void {
  $('prefs-modal').classList.add('hidden');
  const back = prefsReturnFocus;
  prefsReturnFocus = null;
  if (back?.isConnected) back.focus({ preventScroll: true });
}

/**
 * Bring the host up and put the session on it: its plugins scanned, their
 * patches reloaded, every chain resent. False when it does not answer, so the
 * caller can say why instead of leaving a silent app.
 */
async function connectHost(): Promise<boolean> {
  if (!nativeEngine.connected && !(await nativeEngine.connect())) {
    setStatus('Native host not reachable — start it with: bun run host');
    renderEnginePanel();
    return false;
  }
  nativeEngine.setScopeStream(true);
  // The scan can take a few seconds and is the only step that talks back; it
  // must not stop the chains from being sent if a plugin misbehaves.
  await doScan();
  // A song opened before the host answered may need the Linux Wine host.
  if (applyPendingHostForSong()) {
    renderEnginePanel();
    return true;
  }
  // The chains go out at once (they are what makes the session audible), while
  // the plugins and their patches load in the background of this wait.
  const restored = restorePlugins(state.song);
  pushAllChains();
  renderEnginePanel();
  renderInstrumentEditor();
  await restored;
  reportHealth();
  return true;
}

/**
 * The desktop app ships with the native host, so it is the engine that comes up.
 * Five quiet attempts cover a host that is still starting with the window; after
 * that the app says so and keeps asking in the background rather than quitting
 * into silence.
 */
async function startNative(attempts = 5): Promise<void> {
  for (let i = 0; i < attempts; i++) {
    // Quiet: a failed attempt must not overwrite what the UI is saying, and the
    // note below is the one message that matters.
    if (await nativeEngine.connect(undefined, 1500, true)) {
      // connectHost ends by reporting the host's health in the status line, so a
      // host that came up on the internal synth says so, with a reason.
      await connectHost();
      return;
    }
    await new Promise((resolve) => window.setTimeout(resolve, 300));
  }
  renderEnginePanel();
  setStatus('Native host not reachable — start it with: bun run host');
  void awaitNativeHost();
}

/**
 * Keep asking for the host after the startup wait, and again once recovery has
 * given up, so a host that is slow to come up, is started by hand later, or is
 * restarted while the app runs, is picked up instead of the session staying
 * silent. A transport that is playing is left alone until it stops: the song
 * cannot move to a host mid-phrase.
 */
let hostWatchOn = false;

async function awaitNativeHost(): Promise<void> {
  // One loop is enough, and two would each restore the whole session.
  if (hostWatchOn) return;
  hostWatchOn = true;
  try {
    for (;;) {
      await new Promise((resolve) => window.setTimeout(resolve, 2500));
      if (nativeEngine.connected) return;
      if (!(await nativeEngine.connect(undefined, 1500, true))) continue;
      // A host that answers is worth telling the user about even if the rest of
      // the session could not be sent, so the two are reported apart.
      try {
        await connectHost();
      } catch (err) {
        console.error(err);
        setStatus(
          `The host answered, but the session could not be sent: ${err instanceof Error ? err.message : String(err)}`,
        );
        renderEnginePanel();
      }
      return;
    }
  } finally {
    hostWatchOn = false;
  }
}

async function doScan(): Promise<void> {
  if (!nativeEngine.connected) {
    const ok = await nativeEngine.connect();
    if (!ok) {
      setStatus('Native host not reachable — start it with: bun run host');
      return;
    }
  }
  setStatus('Scanning plugins…');
  try {
    state.plugins = await nativeEngine.scan();
    scannedBackend = nativeEngine.hostBackend;
    setStatus(`${state.plugins.length} plugins found`);
  } catch (err) {
    console.error(err);
    setStatus('The plugin scan failed — the session still plays');
  }
  renderEnginePanel();
  renderInstrumentEditor();
}

/* ---------------------------------------------------------------------- init */

interface WindowLightLabels {
  close: string;
  minimize: string;
  restore: string;
  zoom: string;
  unzoom: string;
}

interface TrafficLightOptions {
  labels: WindowLightLabels;
  close: () => void;
  isMinimized: () => boolean;
  isZoomed: () => boolean;
  toggleMin: () => void;
  toggleZoom: () => void;
  /** Sheets and scopes are toggles; the app window's yellow is one-way. */
  pressed?: boolean;
}

interface TrafficLights {
  el: HTMLDivElement;
  /** Refresh pressed state, labels and titles after a state change. */
  sync: () => void;
}

/** One traffic-light cluster, shared by sheets and detached scope windows. */
function trafficLights(opts: TrafficLightOptions): TrafficLights {
  const el = document.createElement('div');
  el.className = 'sheet-lights';
  const light = (kind: string, label: string): HTMLButtonElement => {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = `sheet-light ${kind}`;
    b.setAttribute('aria-label', label);
    b.title = label;
    el.append(b);
    return b;
  };
  const close = light('close', opts.labels.close);
  const min = light('min', opts.labels.minimize);
  const max = light('max', opts.labels.zoom);

  const sync = (): void => {
    const minimized = opts.isMinimized();
    const zoomed = opts.isZoomed();
    const minLabel = minimized ? opts.labels.restore : opts.labels.minimize;
    const maxLabel = zoomed ? opts.labels.unzoom : opts.labels.zoom;
    if (opts.pressed === false) {
      min.removeAttribute('aria-pressed');
      max.removeAttribute('aria-pressed');
    } else {
      min.setAttribute('aria-pressed', String(minimized));
      max.setAttribute('aria-pressed', String(zoomed));
    }
    min.setAttribute('aria-label', minLabel);
    min.title = minLabel;
    max.setAttribute('aria-label', maxLabel);
    max.title = maxLabel;
  };

  close.addEventListener('click', opts.close);
  min.addEventListener('click', () => {
    opts.toggleMin();
    sync();
  });
  max.addEventListener('click', () => {
    opts.toggleZoom();
    sync();
  });
  sync();
  return { el, sync };
}

/** One traffic-light cluster per sheet: close, collapse, zoom. */
function decorateSheet(box: HTMLElement): void {
  // The start screen follows Daruma Rusty: a plain card with its own Close
  // button and an accent bar, not the traffic-light cluster the sheets use.
  if (box.classList.contains('welcome-box')) return;
  if (box.dataset.sheetLights === '1') return;
  box.dataset.sheetLights = '1';
  box.classList.add('has-lights');

  const minTitle = document.createElement('div');
  minTitle.className = 'sheet-min-title';
  minTitle.textContent = box.querySelector('h2')?.textContent?.trim() || 'Daruma Tauri';
  box.prepend(minTitle);

  const controls = trafficLights({
    labels: {
      close: 'Close',
      minimize: 'Collapse',
      restore: 'Expand',
      zoom: 'Zoom',
      unzoom: 'Restore size',
    },
    close: () => {
      const btn = box.querySelector<HTMLElement>(':scope > .modal-close');
      if (btn) btn.click();
      else box.closest('.modal')?.remove();
    },
    isMinimized: () => box.classList.contains('sheet-min'),
    isZoomed: () => box.classList.contains('sheet-max'),
    toggleMin: () => {
      box.classList.toggle('sheet-min');
      box.classList.remove('sheet-max');
      minTitle.textContent = box.querySelector('h2')?.textContent?.trim() || 'Daruma Tauri';
    },
    toggleZoom: () => {
      box.classList.remove('sheet-min');
      box.classList.toggle('sheet-max');
    },
  });
  box.prepend(controls.el);

  // A sheet opens at its normal size; collapsing or zooming is per visit.
  const modal = box.closest('.modal');
  if (modal) {
    new MutationObserver(() => {
      if (modal.classList.contains('hidden')) return;
      box.classList.remove('sheet-min', 'sheet-max');
      controls.sync();
    }).observe(modal, { attributes: true, attributeFilter: ['class'] });
  }
}

/** The three lights over the app window's overlay titlebar. */
function addMainWindowLights(): void {
  const bridge = appBridge();
  if (!bridge) return;
  let zoomed = false;
  let controls: TrafficLights | null = null;
  controls = trafficLights({
    labels: {
      close: 'Close Daruma Tauri',
      minimize: 'Minimize Daruma Tauri',
      restore: 'Restore Daruma Tauri',
      zoom: 'Zoom Daruma Tauri',
      unzoom: 'Restore Daruma Tauri size',
    },
    pressed: false,
    close: () => {
      void bridge.invoke('window_control', { action: 'close' }).catch(() => {});
    },
    isMinimized: () => false,
    isZoomed: () => zoomed,
    toggleMin: () => {
      void bridge.invoke('window_control', { action: 'minimize' }).catch(() => {});
    },
    toggleZoom: () => {
      void bridge
        .invoke<boolean>('window_control', { action: 'zoom' })
        .then((isZoomed) => {
          zoomed = isZoomed;
          controls?.sync();
        })
        .catch(() => {});
    },
  });
  controls.el.classList.add('main-lights');
  $('transport').prepend(controls.el);

  // Native double-click zoom and the green light are two paths to the same
  // window state. Query after a resize so the label follows either one.
  const syncZoom = (): void => {
    void bridge
      .invoke<boolean>('window_control', { action: 'state' })
      .then((isZoomed) => {
        zoomed = isZoomed;
        controls?.sync();
      })
      .catch(() => {});
  };
  let zoomCheck = 0;
  window.addEventListener('resize', () => {
    window.clearTimeout(zoomCheck);
    zoomCheck = window.setTimeout(syncZoom, 100);
  });
  syncZoom();
}

/** Decorate the sheets in the document, and any sheet created later. */
function decorateSheets(): void {
  const decorate = (box: HTMLElement): void => decorateSheet(box);
  document.querySelectorAll<HTMLElement>('.modal-box').forEach(decorate);
  const observer = new MutationObserver((records) => {
    for (const record of records) {
      for (const node of record.addedNodes) {
        if (!(node instanceof HTMLElement)) continue;
        if (node.classList.contains('modal-box')) decorate(node);
        node.querySelectorAll<HTMLElement>('.modal-box').forEach(decorate);
      }
    }
  });
  observer.observe(document.body, { childList: true, subtree: true });
}

/* -------------------------------------------------------------------- video */

/** Paint the dock from the song and the video element's own state. */
function renderVideoPanel(): void {
  if (!document.getElementById('video-dock')) return;
  const track = state.song.video;
  const status = document.getElementById('video-state');
  const empty = document.getElementById('video-empty');
  const title = document.getElementById('video-title');
  const note = document.getElementById('video-note');
  const load = document.getElementById('btn-video-load') as HTMLButtonElement | null;
  const relink = document.getElementById('btn-video-relink') as HTMLButtonElement | null;
  const remove = document.getElementById('btn-video-remove') as HTMLButtonElement | null;
  const start = document.getElementById('in-video-start') as HTMLInputElement | null;
  const offset = document.getElementById('in-video-offset') as HTMLInputElement | null;
  const audio = document.getElementById('in-video-audio') as HTMLInputElement | null;
  const picture = document.getElementById('video-el') as HTMLVideoElement | null;
  const error = videoSync?.error ?? null;
  const ready = Boolean(track && videoSync?.ready && !error);

  if (status) status.textContent = !track ? 'no clip' : error ? 'missing' : ready ? 'ready' : 'loading…';
  if (empty) {
    empty.hidden = ready;
    empty.textContent = error ?? (track ? 'Loading video…' : 'No reference video. Load a clip to score against it.');
  }
  if (picture) picture.hidden = !ready;
  if (title) {
    title.dataset.noI18n = '';
    title.textContent = track?.name || translate('No video');
  }
  if (note) {
    note.textContent = track
      ? track.path || 'Browser preview only — this path is not stored in the project'
      : 'The song keeps the video\u2019s path, not the film itself.';
  }
  if (load) load.textContent = track ? 'Change…' : 'Load video…';
  if (relink) relink.hidden = !track;
  if (remove) remove.hidden = !track;
  for (const input of [start, offset, audio]) if (input) input.disabled = !track;
  if (track && start && document.activeElement !== start) start.value = String(track.startRow);
  if (track && offset && document.activeElement !== offset) offset.value = String(track.offset);
  if (track && audio) audio.checked = track.audio;
  updateVideoTime();
}

function updateVideoTime(): void {
  const time = document.getElementById('video-time');
  const length = document.getElementById('video-length');
  if (time) time.textContent = videoClock(videoSync?.el.currentTime ?? 0);
  if (length) length.textContent = videoSync?.duration ? videoClock(videoSync.duration) : '';
}

function initVideoPanel(): void {
  const load = document.getElementById('btn-video-load');
  if (!load) return;
  load.addEventListener('click', () => void chooseVideo());
  document.getElementById('btn-video-relink')?.addEventListener('click', () => void chooseVideo());
  document.getElementById('btn-video-remove')?.addEventListener('click', () => removeVideo());

  const start = $input('in-video-start');
  start.addEventListener('change', () => {
    const track = state.song.video;
    if (!track) return;
    const value = Number(start.value);
    track.startRow = Number.isFinite(value) ? Math.max(0, Math.round(value)) : 0;
    start.value = String(track.startRow);
    commit('video start row');
    if (!playAt) videoSync?.showAt(state.orderIndex, view.cursor.row);
    renderVideoPanel();
    arranger.invalidate();
  });

  const offset = $input('in-video-offset');
  offset.addEventListener('change', () => {
    const track = state.song.video;
    if (!track) return;
    const value = Number(offset.value);
    track.offset = Number.isFinite(value) ? Math.max(-86400, Math.min(86400, value)) : 0;
    offset.value = String(track.offset);
    commit('video offset');
    videoSync?.resync();
    if (!playAt) videoSync?.showAt(state.orderIndex, view.cursor.row);
    renderVideoPanel();
  });

  const audio = $input('in-video-audio');
  audio.addEventListener('change', () => {
    const track = state.song.video;
    if (!track) return;
    track.audio = audio.checked;
    commit('video audio');
    videoSync?.setTrack(track);
  });

  const file = $input('video-file');
  file.addEventListener('change', () => {
    const picked = file.files?.[0];
    file.value = '';
    if (picked) useVideoFile(picked);
  });
  renderVideoPanel();
}

/** Choose or relink the reference video in the desktop shell. */
async function chooseVideo(): Promise<void> {
  const bridge = appBridge();
  if (!bridge) {
    $input('video-file').click();
    return;
  }
  try {
    const path = await bridge.invoke<string | null>('pick_video');
    if (!path) return;
    const name = path.split(/[/\\]/).pop() || 'Video';
    const previous = state.song.video;
    state.song.video = previous
      ? { ...previous, path, name }
      : { path, name, startRow: 0, offset: 0, audio: false };
    commit(previous ? 'relink video' : 'load video');
    videoSync?.setTrack(state.song.video, true);
    if (!playAt) videoSync?.showAt(state.orderIndex, view.cursor.row);
    renderVideoPanel();
    arranger.invalidate();
    setStatus(`${previous ? 'Relinked' : 'Loaded'} video · ${name}`);
  } catch (err) {
    console.error(err);
    setStatus(`Video pick failed: ${err instanceof Error ? err.message : String(err)}`);
    // An older shell without the command can still load a session preview
    // through the browser's file input.
    $input('video-file').click();
  }
}

/** The browser's fallback path: a blob URL, good for this session only. */
function useVideoFile(file: File): void {
  const previous = state.song.video;
  const track: VideoTrack = previous
    ? { ...previous, path: '', name: file.name }
    : { path: '', name: file.name, startRow: 0, offset: 0, audio: false };
  state.song.video = track;
  videoSync?.loadFile(file);
  videoSync?.setTrack(track);
  if (!playAt) videoSync?.showAt(state.orderIndex, view.cursor.row);
  commit(previous ? 'relink video' : 'load video');
  renderVideoPanel();
  arranger.invalidate();
  setStatus('Browser preview loaded — the desktop app stores the video path');
}

function removeVideo(): void {
  if (!state.song.video) return;
  state.song.video = null;
  commit('remove video');
  videoSync?.setTrack(null);
  renderVideoPanel();
  arranger.invalidate();
  setStatus('Video removed');
}

function init(): void {
  initI18n();
  initTheme();

  // The bundle and an open window both wear the one-eyed face. The shell does
  // this at launch as well — this covers a reload of the page inside the app.
  paintDock(false);
  // The macOS titlebar is an overlay: draw the same lights as the sheets over
  // its left edge, and leave them their room in the transport.
  const macApp = appBridge() && /Mac/i.test(`${navigator.platform} ${navigator.userAgent}`);
  // The desktop shell has the real menu bar. Buttons that duplicate it stay
  // available in the browser, where there is no native menu, but leave the
  // writing surface in the app.
  if (appBridge()) document.body.classList.add('native-shell');
  if (macApp) {
    document.body.classList.add('tauri');
    addMainWindowLights();
  }
  decorateSheets();

  const canvas = $('pattern-canvas') as HTMLCanvasElement;
  view = new PatternView(canvas, $('track-heads'), host);

  // The piano scroll reads and writes the same rows the grid does. It has no
  // song of its own: time down the page, the tuning across, and note lengths
  // read from the next event on each track, which is how a tracker sounds.
  const rollHost: PianoRollHost = {
    song: () => state.song,
    pattern: () => state.song.patterns[state.patternIndex] ?? null,
    patternIndex: () => state.patternIndex,
    primaryNoteLabel: (degree) => view.primaryNoteLabel(degree),
    view: () => view,
    octave: () => state.octave,
    write: (row, track, degree, len) => {
      const before = trackVoices(state.song.tracks[track]);
      const wrote = view.writeNoteAt(row, track, degree, len);
      // A chord can raise the track's voice limit. The strip shows that limit,
      // so rebuild it when the number changes rather than leave a stale "mono".
      if (trackVoices(state.song.tracks[track]) !== before) renderMixer();
      return wrote;
    },
    erase: (row, track, degree) => view.removeNoteAt(row, track, degree),
    eraseMany: (notes) => view.removeNotesAt(notes),
    transposeMany: (notes, delta) => view.transposeNotesAt(notes, delta),
    move: (from, to) => view.moveNoteAt(from.row, from.track, from.degree, to.row, to.track, to.degree),
    setTiming: (row, track, atTicks, lenTicks, atRow) => {
      const pat = state.song.patterns[state.patternIndex];
      const cell = pat?.rows[row]?.[track];
      if (!pat || !cell || (cell.note === null && !(cell.chord && cell.chord.length))) return false;
      const speed = Math.max(1, state.song.speed);
      const nextAt = atTicks > 0 ? Math.max(0, Math.min(speed - 1, Math.round(atTicks))) : 0;
      const relocating = atRow !== undefined && atRow !== row;
      // Moving a note's head changes where the previous event ends. Hold that
      // neighbour at its current end first; a tail resize leaves the head and
      // every neighbour alone.
      const movesHead = relocating || nextAt !== cellStartTicks(cell, speed);
      const restore = movesHead
        ? pinHolds(pat, startResizeHolds(pat, row, track, relocating ? atRow! : row, state.song))
        : () => {};
      // A head dragged to another row has to become an event there; the
      // tracker has no negative micro-time. `relocateEvent` owns the row
      // ordering and destination-emptiness rules, so the pointer planner and
      // the write cannot disagree.
      let dest = cell;
      if (relocating) {
        const moved = relocateEvent(pat, row, track, atRow!);
        if (!moved) {
          restore();
          return false;
        }
        dest = moved;
      }
      dest.at = nextAt > 0 ? nextAt : undefined;
      dest.len = lenTicks === null ? undefined : Math.max(1, Math.round(lenTicks));
      commit('resize', true);
      // The event is on another row now. Keep the editor's cursor with it when
      // the cursor was on the event being resized, so the pitch/Studio panels
      // do not immediately point at the empty source row.
      if (relocating && view.cursor.row === row) {
        view.placeCursor(atRow!, track);
      }
      view.draw();
      // A resize is an edit like any other: the engine, song info, status line,
      // spiral and load panel must see it before the next pointer click does.
      engine.sendSongState(state.song);
      renderSongInfo();
      updateStatusLine();
      refreshSpiral?.();
      cpuPanel?.render();
      return true;
    },
    audition: (degree) => auditionNote(degree),
    placeCursor: (row, track) => view.placeCursor(row, track),
    status: (msg) => setStatus(msg),
  };
  roll = new PianoRoll($('roll-canvas') as HTMLCanvasElement, rollHost);
  window.addEventListener('pagehide', () => roll.dispose(), { once: true });

  // The controls the Learn buttons can target. They are all continuous, and
  // each one writes the same value the strip or slider writes.
  const learnControls: LearnedControl[] = [
    {
      id: 'master',
      label: 'Master level',
      apply: (v) => {
        state.song.masterGain = Math.max(0, Math.min(1.4, v * 1.4));
        nativeEngine.setMaster(state.song.masterGain);
        $input('in-master').value = String(Math.round(state.song.masterGain * 100));
        syncMasterStrip();
      },
    },
    {
      id: 'tempo',
      label: 'Tempo',
      apply: (v) => {
        state.song.bpm = Math.round(20 + v * 979);
        pushBaseTempo();
        updateStatusLine();
      },
    },
    {
      id: 'swing',
      label: 'Global swing',
      apply: (v) => {
        state.song.swing = Math.max(0, Math.min(0.75, v));
        updateStatusLine();
      },
    },
  ];
  state.song.tracks.forEach((track, i) => {
    learnControls.push({
      id: `track:${i}:gain`,
      label: `${track.name} level`,
      apply: (v) => {
        state.song.tracks[i]!.gain = Math.max(0, Math.min(1, v));
        nativeEngine.setTrackMix(i, v);
        renderMixer();
      },
    });
  });
  (state.song.returns ?? []).forEach((bus, i) => {
    learnControls.push({
      id: `return:${i}:gain`,
      label: `Return ${bus.name} level`,
      apply: (v) => {
        state.song.returns![i]!.gain = Math.max(0, Math.min(1, v));
        nativeEngine.setReturn(i, state.song.returns![i]!);
        renderMixer();
      },
    });
  });
  // A learned knob is allowed to be a sound control, not just a fader: the
  // filter is where most live tweaking happens, so each instrument exposes its
  // cutoff and resonance. The chain is resent, which re-filters sounding voices.
  state.song.instruments.forEach((inst, i) => {
    const label = `${inst.name || `Instrument ${i + 1}`}`;
    learnControls.push({
      id: `inst:${i}:cutoff`,
      label: `${label} cutoff`,
      // Read the instrument at call time: a project load replaces every object
      // in `state.song`, and a learned knob must follow it, not the old song.
      apply: (v) => {
        const live = state.song.instruments[i];
        if (!live) return;
        live.cutoff = 100 + Math.max(0, Math.min(1, v)) * 15900;
        const chain = filterChain(live, null, state.song.bpm);
        nativeEngine.setChain(i, chain, voiceModel(live), ampSpec(live), live.smpLfo ?? null, live.vector ?? null);
      },
    });
    learnControls.push({
      id: `inst:${i}:res`,
      label: `${label} resonance`,
      apply: (v) => {
        const live = state.song.instruments[i];
        if (!live) return;
        live.res = Math.max(0, Math.min(1, v));
        const chain = filterChain(live, null, state.song.bpm);
        nativeEngine.setChain(i, chain, voiceModel(live), ampSpec(live), live.smpLfo ?? null, live.vector ?? null);
      },
    });
  });
  (state.song.audioTracks ?? []).forEach((lane, i) => {
    learnControls.push({
      id: `audio:${i}:gain`,
      label: `${lane.name || `Audio ${i + 1}`} level`,
      apply: (v) => {
        const live = state.song.audioTracks?.[i];
        if (!live) return;
        live.gain = Math.max(0, Math.min(1, v));
        nativeEngine.setTrackMix(18 + i, live.gain);
      },
    });
  });
  const liveLabel = (c: LearnedControl): LearnedControl => {
    if (c.id.startsWith('inst:')) {
      const i = Number(c.id.split(':')[1]);
      const name = state.song.instruments[i]?.name || `Instrument ${i + 1}`;
      return { ...c, label: `${name} ${c.id.endsWith(':res') ? 'resonance' : 'cutoff'}` };
    }
    if (c.id.startsWith('audio:')) {
      const i = Number(c.id.split(':')[1]);
      return { ...c, label: `${state.song.audioTracks?.[i]?.name || `Audio ${i + 1}`} level` };
    }
    if (c.id.startsWith('track:')) {
      const i = Number(c.id.split(':')[1]);
      return { ...c, label: `${state.song.tracks[i]?.name || `Track ${i + 1}`} level` };
    }
    if (c.id.startsWith('return:')) {
      const i = Number(c.id.split(':')[1]);
      return { ...c, label: `Return ${state.song.returns?.[i]?.name || String.fromCharCode(65 + i)} level` };
    }
    return c;
  };

  const studioHost: StudioHost = {
    song: () => state.song,
    baseTempoChanged: () => pushBaseTempo(),
    commit: (label, structural) => {
      commit(label, structural);
      if (!playAt && document.body.classList.contains('arranger')) arranger.draw();
      view.draw();
    },
    status: (msg) => setStatus(msg),
    controls: () => learnControls.map(liveLabel),
    currentCell: () => {
      const cell = state.song.patterns[state.patternIndex]?.rows[view.cursor.row]?.[view.cursor.track];
      return cell ? { row: view.cursor.row, track: view.cursor.track, cell } : null;
    },
    cursorSongRow: () => orderStartRow(state.song, state.orderIndex) + view.cursor.row,
    setCellTiming: (row, track, at, len) => {
      const cell = state.song.patterns[state.patternIndex]?.rows[row]?.[track];
      if (!cell || (cell.note === null && !(cell.chord && cell.chord.length))) return false;
      const speed = Math.max(1, state.song.speed);
      cell.at = at > 0 ? Math.max(0, Math.min(speed - 1, Math.round(at))) : undefined;
      cell.len = len === null ? undefined : Math.max(1, Math.round(len));
      commit('gate', true);
      view.draw();
      return true;
    },
    applyDup: (count, time, chance, vel, pitch) => {
      const cell = state.song.patterns[state.patternIndex]?.rows[view.cursor.row]?.[view.cursor.track];
      if (!cell || cell.note === null || cell.note < 0) return false;
      if (count <= 0) {
        cell.dup = undefined;
      } else {
        const stack = Math.min(8, Math.round(count));
        cell.dup = { count: stack, time: Math.max(0, Math.round(time)), chance, vel, pitch };
        // A stack needs voices on the host, or the mono track releases each
        // attack as the next one starts, whatever gate it was given.
        const track = state.song.tracks[view.cursor.track];
        if (track) {
          track.voices = Math.max(trackVoices(track), stack + 1);
          nativeEngine.setTrackVoices(view.cursor.track, trackVoices(track));
        }
      }
      commit('duplicator', true);
      setStatus(count > 0 ? `${count} repeat${count === 1 ? '' : 's'} at +${time} ticks` : 'Duplicate stack removed');
      view.draw();
      return true;
    },
    recordAudio: (track) => recordAudioTake(track),
    importAudio: (track) => importAudioTake(track),
    audioLaneChanged: (track) => {
      const lane = state.song.audioTracks?.[track];
      if (!lane) return;
      const source = lane.freezeOf !== undefined ? state.song.tracks[lane.freezeOf] : undefined;
      const anySolo = state.song.tracks.some((t) => t.solo);
      nativeEngine.setTrackAudible(18 + track, !lane.mute && (!source || frozenLaneAudible(source, anySolo)));
      nativeEngine.setTrackMix(18 + track, lane.gain);
    },
    mixerChanged: () => {
      state.song.tracks.forEach((t, i) => {
        nativeEngine.setTrackMix(i, t.gain);
        for (let ret = 0; ret < MAX_RETURN; ret++) nativeEngine.setSend(i, ret, t.sends?.[ret] ?? 0);
      });
      (state.song.returns ?? []).forEach((bus, i) => nativeEngine.setReturn(i, bus));
      nativeEngine.sendRoutes(state.song);
      // The patch graph can now write the two audio seqtrack faders as well.
      (state.song.audioTracks ?? []).forEach((lane, i) => {
        const source = lane.freezeOf !== undefined ? state.song.tracks[lane.freezeOf] : undefined;
        const anySolo = state.song.tracks.some((t) => t.solo);
        nativeEngine.setTrackAudible(18 + i, !lane.mute && (!source || frozenLaneAudible(source, anySolo)));
        nativeEngine.setTrackMix(18 + i, lane.gain);
      });
    },
    addClip: (track) => addAudioClipAtCursor(track),
    removeClip: (index) => removeAudioClip(index),
    paulStretchChanged: (inst, key, ps) => nativeEngine.setPaulStretch(inst, key, ps),
    exportScore: () => {
      const how = printScore(state.song);
      setStatus(how === 'sheet' ? 'Score opened — Print / Save as PDF' : 'Score SVG downloaded');
    },
  };
  studio = new Studio(studioHost);
  cpuPanel = new CpuPanel({
    song: () => state.song,
    freeze: (track) => freezeTrack(track),
    unfreeze: (track) => unfreezeTrack(track),
    canFreeze: () => nativeEngine.connected,
  });
  // The grid and the roll are two faces of one edit: whenever the grid paints,
  // the roll follows if it is the visible face. The hook sits before the grid's
  // own early return, so it still runs while the grid is hidden.
  view.onDraw = () => {
    if (document.body.classList.contains('roll')) roll.draw();
  };

  // The linear view over the same song: the order as blocks, the focused
  // instrument's automation as curves, and recorded samples as clips.
  arranger = new Arranger($('arranger-canvas') as HTMLCanvasElement, {
    song: () => state.song,
    select: (order) => selectOrder(order),
    removeClip: (index) => removeAudioClip(index),
    changed: (label) => {
      commit(label);
      renderOrder();
      updateStatusLine();
      renderVideoPanel();
      if (!playAt && document.body.classList.contains('arranger')) {
        videoSync?.showAt(state.orderIndex, view.cursor.row);
      }
    },
    status: (msg) => setStatus(msg),
    playRow: () => (playAt ? orderStartRow(state.song, playAt.order) + playAt.row : null),
    focusInst: () => state.instrument,
    clipSample: () => {
      const inst = state.song.instruments[state.instrument];
      return inst?.zones?.find((z) => !z.mute)?.sampleId ?? null;
    },
    videoDuration: () => videoSync?.duration ?? 0,
    videoError: () => videoSync?.error ?? null,
    loadVideo: () => void chooseVideo(),
    removeVideo: () => removeVideo(),
  });
  let verticalArranger = false;
  try {
    verticalArranger = localStorage.getItem('edo.arrangerVertical') === '1';
  } catch {
    verticalArranger = false;
  }
  arranger.setOrientation(verticalArranger);
  window.addEventListener('pagehide', () => arranger.dispose(), { once: true });
  videoSync = new VideoSync(
    {
      song: () => state.song,
      playRow: () => (playAt ? orderStartRow(state.song, playAt.order) + playAt.row : null),
      status: (msg) => setStatus(msg),
      allowPath: async (path) => {
        const bridge = appBridge();
        if (!bridge) return true;
        try {
          await bridge.invoke('allow_video', { path });
          return true;
        } catch (err) {
          console.error(err);
          return false;
        }
      },
    },
    $('video-el') as HTMLVideoElement,
  );
  videoSync.onState = () => {
    renderVideoPanel();
    arranger.invalidate();
  };
  videoSync.onTime = () => updateVideoTime();
  initVideoPanel();
  videoSync.setTrack(state.song.video);
  const viewPattern = (): void => setViewMode('pattern');
  const viewRoll = (): void => setViewMode('roll');
  const viewArranger = (): void => setViewMode('arranger');
  const viewMixer = (): void => setViewMode('mixer');
  $('btn-view-pattern').onclick = viewPattern;
  $('btn-view-roll').onclick = viewRoll;
  $('btn-view-arranger').onclick = viewArranger;
  $('btn-view-mixer').onclick = viewMixer;
  const verticalBtn = $('btn-arranger-vertical');
  verticalBtn.classList.toggle('on', verticalArranger);
  verticalBtn.setAttribute('aria-pressed', verticalArranger ? 'true' : 'false');
  verticalBtn.onclick = () => toggleArrangerVertical();

  scopes = new Scopes(
    $('scope-osc') as HTMLCanvasElement,
    $('scope-liss') as HTMLCanvasElement,
    $('scope-pad-canvas') as HTMLCanvasElement,
    () => scopeScales,
  );
  nativeEngine.onScope = (f) => {
    scopes?.push(f);
    for (const figure of lissFigures) figure.push(f);
    vectorScope?.push(f);
    for (const win of scopeWindows.values()) win.liss.push(f);
  };
  // The pad sets both scales at once: across is the time base, up and down is
  // the level. It writes to the card's device, so the setting travels with the
  // song and the card reopens on it.
  const padEl = $('scope-pad');
  const dragPad = (e: PointerEvent): void => {
    const r = padEl.getBoundingClientRect();
    if (r.width === 0 || r.height === 0) return;
    scopeScales.span = spanOf((e.clientX - r.left) / r.width);
    scopeScales.gain = gainOf((e.clientY - r.top) / r.height);
    const dev = fxChain().find((d) => d.kind === 'scopes');
    if (dev) {
      dev.span = scopeScales.span;
      dev.traceGain = scopeScales.gain;
      commit('scope scale', true);
    }
    paintScopeReadout();
    scopes?.drawPad();
  };
  // A drag is tracked by hand rather than by pointer capture alone: capture is
  // what keeps the drag alive when the pointer leaves the pad, but it can refuse
  // a pointer that a test dispatches, and the pad still has to follow that.
  let draggingPad = false;
  padEl.addEventListener('pointerdown', (e) => {
    draggingPad = true;
    try {
      padEl.setPointerCapture(e.pointerId);
    } catch {
      // No capture to take; the flags above carry the drag.
    }
    dragPad(e);
  });
  padEl.addEventListener('pointermove', (e) => {
    if (draggingPad) dragPad(e);
  });
  for (const done of ['pointerup', 'pointercancel'] as const) {
    padEl.addEventListener(done, () => {
      draggingPad = false;
    });
  }
  const scopeLoop = (): void => {
    // Frames arrive from the host through its scope stream; this only paints.
    scopes?.draw();
    for (const figure of lissFigures) figure.draw();
    vectorScope?.draw();
    for (const win of scopeWindows.values()) {
      win.syncTools();
      win.liss.draw();
    }
    requestAnimationFrame(scopeLoop);
  };
  requestAnimationFrame(scopeLoop);

  // The chord wheel. Each shape is drawn as its Lissajous signature, so a chord
  // is picked by the figure its intervals make in the tuning that is loaded.
  const chordBtn = $('btn-chord');
  // A shape id resolved where it will actually be written: the in-scale chord is
  // built on the cursor's root from the loaded scale, every other shape is a
  // constant. The wheel needs the pair so its figure and its spelling warning are
  // about the chord you would get, not about the chord on degree zero.
  const chordAt = (id: string | null): { shape: ChordShape; root: number } | null => {
    if (!id) return null;
    const root = view.chordRoot();
    const t = state.song.tuning;
    let shape: ChordShape | null;
    if (id === SCALE_CHORD_ID) {
      shape = scaleChord(t, root);
    } else if (id.startsWith('custom:')) {
      const saved = loadChordLibrary().chords.find((chord) => `custom:${chord.id}` === id);
      shape = saved ? resolveSavedChord(t, root, saved) : null;
    } else {
      shape = chordById(id);
    }
    return shape ? { shape, root } : null;
  };
  const chordLibrary = new ChordLibraryUI({
    tuning: () => state.song.tuning,
    root: () => view.chordRoot(),
    current: () => ({ shape: state.chord, write: state.chordWrite }),
    useChord: (saved: SavedChord) => {
      const shape = resolveSavedChord(state.song.tuning, view.chordRoot(), saved);
      if (!shape) return false;
      state.chord = shape;
      // Keep the saved voicing's inversion and spread. Its start track is an
      // old field the writer ignores: chords go on the selected track now.
      state.chordWrite = writeFor(saved, state.chordWrite);
      try {
        localStorage.setItem('edo.chord', shape.id);
        localStorage.setItem('edo.chordwrite', JSON.stringify(state.chordWrite));
      } catch {
        // Storage may be unavailable; the voicing still applies.
      }
      syncChordButton();
      updateStatusLine();
      return true;
    },
    addProgression: (progression: SavedProgression) => addProgressionToOrder(progression),
    refreshOrder: () => renderOrder(),
    status: (text) => setStatus(text),
  });
  const chordWheel = new ChordWheel(
    () => state.song.tuning,
    () => state.chord,
    (id) => {
      const picked = chordAt(id);
      if (id && !picked) {
        setStatus('This scale does not stack into a chord — no third and fifth to build on');
        return;
      }
      state.chord = picked?.shape ?? null;
      try {
        localStorage.setItem('edo.chord', id ?? '');
      } catch {
        // Storage may be unavailable; the chord still applies.
      }
      syncChordButton();
      updateStatusLine();
      // Picking a shape writes it where the cursor is: choosing a chord used to
      // only set the shape for the next typed note, which looked like nothing
      // happening at all. The edit is one undo step.
      const res = state.chord ? view.writeChordHere() : { written: 0, tracks: [], voices: 0 };
      if (!state.chord) setStatus('Chord off');
      else if (res.written === 0) setStatus(`Chord: ${state.chord.name} — no track to write it into here`);
      else {
        const track = res.tracks[0] ?? view.cursor.track;
        const short = res.voices - res.written;
        setStatus(
          `Chord: ${state.chord.name} (${state.chord.mood.label}) · ${writeSummary(state.chordWrite)} · track ${trackNum(track)} · ${res.written} voice${res.written === 1 ? '' : 's'} · row ${view.cursor.row}${short > 0 ? ` · ${short} voice${short === 1 ? '' : 's'} not written — track holds at most ${MAX_VOICES}` : ''} · ⌘Z to undo`,
        );
      }
    },
    (id) => chordAt(id),
    {
      write: () => state.chordWrite,
      setWrite: (w) => {
        state.chordWrite = w;
        try {
          localStorage.setItem('edo.chordwrite', JSON.stringify(w));
        } catch {
          // Storage may be unavailable; the writer still uses the new settings.
        }
        syncChordButton();
        spiralRef?.syncWrite();
      },
      record: () => recordHover,
      setRecord: setRecordHover,
      openLibrary: () => {
        shutPianoKeysHook();
        spiralRef?.hush();
        spiralRef?.close();
        chordWheel.close();
        chordLibrary.open();
      },
      audition: (chord, record) => {
        // All three keyboards share the four audition voices: taking them
        // releases the other Hold latches so their switches match what sounds,
        // and each window says who took the sound when its Hold was on.
        spiralRef?.hush('Chordomat');
        hushPianoKeys('Chordomat');
        auditionChord(chord.shape, chord.root, record);
      },
      auditionStop: () => engine.chordOff(state.instrument),
      // A shape dragged out of the ring is shown where it would land, then
      // written there on release: the wheel places chords anywhere in the song,
      // not only at the cursor.
      dragOver: (chord, x, y) => {
        view.setChordDrop(chord ? view.cellAtPoint(x, y) : null);
      },
      fit: () => fitPickerPair(),
      linksChanged: () => refreshPickerLinks(),
      drop: (chord, x, y) => {
        const res = view.dropChord(chord.shape, x, y);
        if (!res) {
          setStatus(`Chord ${chord.shape.name}: drop it on a pattern row to place it`);
          return false;
        }
        // Lifting a shape out of the ring also picks it, so the notes typed next
        // fill the same chord in.
        state.chord = chordAt(chord.shape.id)?.shape ?? chord.shape;
        try {
          localStorage.setItem('edo.chord', chord.shape.id);
        } catch {
          // Storage may be unavailable; the chord still applies.
        }
        syncChordButton();
        updateStatusLine();
        if (res.written === 0) {
          setStatus(`Chord ${chord.shape.name}: no track to write it into here`);
          return true;
        }
        const track = res.tracks[0] ?? res.track;
        const short = res.voices - res.written;
        setStatus(
          `Chord ${chord.shape.name} → row ${res.row}, track ${trackNum(track)}, ${res.written} voice${res.written === 1 ? '' : 's'}${short > 0 ? ` · ${short} voice${short === 1 ? '' : 's'} not written — track holds at most ${MAX_VOICES}` : ''} · ⌘Z to undo`,
        );
        return true;
      },
    },
  );
  chordWheel.mount();
  $('btn-chord-library').onclick = () => {
    shutPianoKeysHook();
    spiralRef?.hush();
    spiralRef?.close();
    chordWheel.close();
    chordLibrary.open();
  };
  function syncChordButton(): void {
    const text = state.chord ? `Chord ${state.chord.name}` : 'Chordomat';
    chordBtn.setAttribute('aria-label', text);
    chordBtn.classList.toggle('on', Boolean(state.chord));
    const how = `${state.chordWrite.inversion ? `${ordinal(state.chordWrite.inversion)} inversion` : 'root position'} · ${state.chordWrite.spread} · length ${chordLengthLabel(state.chordWrite.length)}`;
    chordBtn.title = state.chord
      ? `Chord ${state.chord.name} — writes ${how} on the selected track, with every voice in stacked pitch columns; typed notes fill it into the selected track (⌘K)`
      : 'Chordomat (⌘K) — every shape drawn as its Lissajous signature; picking one writes the whole chord on the selected track, and the wheel sets inversion, voicing and note length';
  }
  try {
    const saved = localStorage.getItem('edo.chord');
    state.chord = saved ? chordAt(saved)?.shape ?? null : null;
  } catch {
    state.chord = null;
  }
  // The writer's voicing is a workspace setting, not part of the song: it is
  // remembered per machine and never written into a project file.
  try {
    const savedWrite = JSON.parse(localStorage.getItem('edo.chordwrite') ?? 'null') as Partial<ChordWrite> | null;
    if (savedWrite) {
      state.chordWrite = {
        ...DEFAULT_WRITE,
        ...savedWrite,
        length: normaliseChordLength(savedWrite.length),
      };
    }
  } catch {
    state.chordWrite = { ...DEFAULT_WRITE };
  }
  // The in-scale shape has no id in the fixed list; it is rebuilt for the root
  // the cursor is on, and only exists where the scale can build it.
  if (!state.chord) {
    try {
      if (localStorage.getItem('edo.chord') === SCALE_CHORD_ID) {
        state.chord = scaleChord(state.song.tuning, view.chordRoot());
      }
    } catch {
      // Storage may be unavailable; no chord is chosen either way.
    }
  }
  syncChordButton();
  /** Anchor a floating picker to the toolbar when its own button is hidden by
   *  the desktop menu. A display:none button has no rectangle, and a wheel at
   *  0,0 is worse than no wheel. */
  const toolAnchor = (btn: HTMLElement): HTMLElement =>
    btn.getClientRects().length > 0 ? btn : $('pattern-toolbar');
  let spiralRef: SpiralKeyboard | null = null;
  let hushPianoKeys: (by?: string) => void = () => {};
  let refreshPianoKeys: () => void = () => {};
  let refreshPickerLinks: () => void = () => {};
  /** How much of the smaller picker one window must cover to count as stacked on it. */
  const PICKER_OVERLAP = 0.2;
  function pickerRectsOverlap(): boolean {
    if (!spiralRef || !chordWheel.isOpen || !spiralRef.isOpen) return false;
    const a = chordWheel.frameRect();
    const b = spiralRef.frameRect();
    const w = Math.max(0, Math.min(a.left + a.width, b.left + b.width) - Math.max(a.left, b.left));
    const h = Math.max(0, Math.min(a.top + a.height, b.top + b.height) - Math.max(a.top, b.top));
    const smaller = Math.min(a.width * a.height, b.width * b.height) || 1;
    return w * h > smaller * PICKER_OVERLAP;
  }
  /** The titlebar fit button is only useful while both pickers are open. */
  function syncPickerFitButtons(): void {
    const both = chordWheel.isOpen && !!spiralRef?.isOpen;
    for (const btn of [
      chordWheel.el.querySelector<HTMLButtonElement>('.cw-fit'),
      spiralRef?.el.querySelector<HTMLButtonElement>('.cw-fit'),
    ]) {
      if (btn) btn.style.display = both ? '' : 'none';
    }
  }
  // Closing by outside click, Escape or a toolbar button goes through the
  // panels themselves, so refresh the fit buttons after every such gesture.
  window.addEventListener('pointerdown', () => window.setTimeout(syncPickerFitButtons, 0), true);
  window.addEventListener(
    'keydown',
    (e) => {
      if (e.key === 'Escape') window.setTimeout(syncPickerFitButtons, 0);
    },
    true,
  );
  /**
   * Fit Chordomat and Snail Keys inside the viewport. Side by side when the
   * screen holds both, stacked when only height allows, else against opposite
   * edges with Snail Keys one titlebar lower so both titlebars stay reachable
   * and the overlap is as small as the screen allows. The places are saved.
   */
  function fitPickerPair(): void {
    if (!spiralRef || !chordWheel.isOpen || !spiralRef.isOpen) return;
    const a = chordWheel.frameRect();
    const b = spiralRef.frameRect();
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    const gap = 8;
    const wA = a.width || 772;
    const hA = a.height || 560;
    const wB = b.width || 772;
    const hB = b.height || 560;
    const clampX = (x: number, w: number): number => Math.max(gap, Math.min(x, Math.max(gap, vw - w - gap)));
    const clampY = (y: number, h: number): number => Math.max(gap, Math.min(y, Math.max(gap, vh - h - gap)));
    let chordPos: [number, number];
    let spiralPos: [number, number];
    if (wA + wB + gap * 3 <= vw) {
      const left = Math.max(gap, Math.min((vw - (wA + wB + gap)) / 2, vw - (wA + wB + gap) - gap));
      chordPos = [clampX(left, wA), clampY((vh - hA) / 2, hA)];
      spiralPos = [clampX(left + wA + gap, wB), clampY((vh - hB) / 2, hB)];
    } else if (hA + hB + gap * 3 <= vh) {
      const upper = Math.max(gap, Math.min((vh - (hA + hB + gap)) / 2, vh - (hA + hB + gap) - gap));
      chordPos = [clampX((vw - wA) / 2, wA), upper];
      spiralPos = [clampX((vw - wB) / 2, wB), upper + hA + gap];
    } else {
      const top = clampY((vh - Math.max(hA, hB)) / 2, Math.max(hA, hB));
      chordPos = [gap, clampY(top, hA)];
      spiralPos = [Math.max(gap, vw - wB - gap), clampY(top + 44, hB)];
    }
    chordWheel.moveTo(chordPos[0], chordPos[1]);
    spiralRef.moveTo(spiralPos[0], spiralPos[1]);
    syncPickerFitButtons();
  }
  /** Select a shape in Chordomat and open the wheel if it is closed, without writing it. */
  function showShapeInChordomat(id: string): void {
    const hit = chordAt(id);
    if (!hit) return;
    state.chord = hit.shape;
    try {
      localStorage.setItem('edo.chord', hit.shape.id);
    } catch {
      // Storage may be unavailable; the shape still applies.
    }
    syncChordButton();
    updateStatusLine();
    if (!chordWheel.isOpen) {
      chordWheel.toggle(toolAnchor(chordBtn));
      if (spiralRef?.isOpen && pickerRectsOverlap()) fitPickerPair();
    }
    // Show the chosen shape straight away: drop any hover so the readout and
    // centre figure follow the link instead of the last slot under the pointer.
    chordWheel.focusSelected();
    syncPickerFitButtons();
    setStatus(`Chordomat: ${hit.shape.name} chosen \u2014 click the shape to write it at the cursor`);
  }
  const toggleChordWheel = (): void => {
    chordWheel.toggle(toolAnchor(chordBtn));
    // Opening the second picker over the first tidies them into the screen.
    if (chordWheel.isOpen && spiralRef?.isOpen && pickerRectsOverlap()) fitPickerPair();
    syncPickerFitButtons();
  };
  let toggleSpiralKeyboard: (() => void) | null = null;
  chordBtn.onclick = (e) => {
    e.stopPropagation();
    toggleChordWheel();
  };
  // The spiral keyboard: the tuning as a keyboard that does not run off the
  // edge, one key per degree with an octave to a turn. It is the note picker
  // beside the wheel's chord picker and rests and clicks exactly the same way.
  const spiralBtn = $('btn-spiral');
  const spiral = new SpiralKeyboard(
    () => state.song.tuning,
    () => view.chordRoot(),
    {
      audition: (degree) => {
        // All three keyboards share the four audition voices: taking them
        // releases the other Hold latches so their switches match what sounds.
        chordWheel.hush('Snail Keys');
        hushPianoKeys('Snail Keys');
        auditionNote(degree);
      },
      auditionHeld: (degrees, fresh) => {
        chordWheel.hush('Snail Keys');
        hushPianoKeys('Snail Keys');
        auditionHeldNotes(degrees, fresh);
      },
      recordHeld: (degrees) => {
        // REC with Hold on writes the held keys together at the playhead each
        // time the held set changes, like the piano's held-chord recording.
        const row = view.playingRow;
        if (row === null) return;
        const len = noteLengthTicks(state.chordWrite.length, state.song.speed) ?? null;
        const res = view.recordHeldNotesAt(row, degrees, len);
        if (res.written === 0) return;
        const t = state.song.tuning;
        const readout = res.written > 1 ? heldChordReadout(t, degrees) : null;
        const what =
          res.written === 1
            ? `Recorded ${noteLabel(t, degrees[0] ?? 0, state.notation)}`
            : readout && readout.shape
              ? `Recorded ${readout.exact ? '' : '\u2248'}${readout.name} chord`
              : `Recorded ${res.written} voices`;
        setStatus(`${what} \u00b7 row ${row} \u00b7 \u2318Z to undo`);
      },
      showInChordomat: (id) => showShapeInChordomat(id),
      fit: () => fitPickerPair(),
      linksChanged: () => refreshPickerLinks(),
      auditionStop: () => engine.chordOff(state.instrument),
      record: () => recordHover,
      setRecord: setRecordHover,
      notes: () => view.rowNotes(),
      length: () => state.chordWrite.length,
      setLength: (length) => {
        state.chordWrite = { ...state.chordWrite, length };
        try {
          localStorage.setItem('edo.chordwrite', JSON.stringify(state.chordWrite));
        } catch {
          // Storage may be unavailable; the writer still uses the new length.
        }
        syncChordButton();
        chordWheel.syncWrite();
        spiralRef?.syncWrite();
      },
      write: (degree) => {
        const row = view.cursor.row;
        const t = state.song.tuning;
        const len = noteLengthTicks(state.chordWrite.length, state.song.speed) ?? null;
        view.insertNote(degree, len);
        setStatus(`Note ${noteLabel(t, degree, state.notation)} \u2192 row ${row} \u00b7 \u2318Z to undo`);
        return true;
      },
      onOpen: (open) => spiralBtn.classList.toggle('on', open),
      writeChord: (degrees) => {
        const row = view.cursor.row;
        const res = view.writeHeldChord(degrees);
        if (res.written === 0) {
          setStatus('No track to write the held chord into here');
          return false;
        }
        const track = res.tracks[0] ?? view.cursor.track;
        const t = state.song.tuning;
        if (res.written === 1) {
          const degree = [...new Set(degrees.filter((d) => Number.isFinite(d) && d >= 0))].sort(
            (a, b) => a - b,
          )[0];
          setStatus(
            `Note ${degree === undefined ? 'held key' : noteLabel(t, degree, state.notation)} \u2192 row ${row} \u00b7 \u2318Z to undo`,
          );
          return true;
        }
        const readout = heldChordReadout(t, degrees);
        const name = readout?.shape
          ? `${readout.exact ? '' : '\u2248'}${readout.name} (${readout.shape.mood.label})`
          : 'held chord';
        setStatus(
          `Chord ${name} \u00b7 ${res.written} voice${res.written === 1 ? '' : 's'} \u00b7 track ${trackNum(track)} \u00b7 row ${row} \u00b7 \u2318Z to undo`,
        );
        return true;
      },
    },
  );
  spiral.mount();
  spiralRef = spiral;
  syncPickerFitButtons();
  hushPickers = () => {
    chordWheel.hush();
    spiral.hush();
    hushPianoKeys();
  };
  refreshSpiral = () => {
    spiral.refresh();
    refreshPianoKeys();
  };
  toggleSpiralKeyboard = () => {
    spiral.toggle(toolAnchor(spiralBtn));
    // Opening the second picker over the first tidies them into the screen.
    if (spiral.isOpen && chordWheel.isOpen && pickerRectsOverlap()) fitPickerPair();
    syncPickerFitButtons();
  };
  spiralBtn.onclick = (e) => {
    e.stopPropagation();
    toggleSpiralKeyboard?.();
  };
  // The on-screen piano keys: Daruma's performance keyboard in the shape of
  // Reason's On-screen Piano Keys window. Mouse or computer keys play the
  // selected instrument on four audition voices; Repeat, Hold, Sustain,
  // Velocity and Variation shape the performance, and REC writes the held keys
  // at the playhead while the transport runs.
  const pianoBtn = $('btn-piano');
  const piano = new PianoKeys(
    () => state.song.tuning,
    {
      octave: () => state.octave,
      stepOctave: (delta) => stepOctave(delta),
      voiceOn: (slot, degree, velocity) => {
        const inst = state.song.instruments[state.instrument];
        if (!inst) return null;
        if (inst.plugin && !nativeEngine.connected) {
          setStatus(`${inst.name} is a plugin — the audio host is not connected`);
          return null;
        }
        // The piano shares the four audition voices with both pickers: taking
        // them releases their Hold latches and notes which window took over.
        chordWheel.hush('Piano Keys');
        spiral.hush('Piano Keys');
        engine.voiceOn(slot, hzOf(state.song.tuning, degree), state.instrument, inst, velocity / 127);
        return state.instrument;
      },
      voiceOff: (slot, instIndex) => engine.voiceOff(slot, instIndex),
      record: () => recordHover,
      setRecord: (on) => setRecordHover(on),
      recordNotes: (degrees, velocity) => {
        const row = view.playingRow;
        if (row === null) return;
        const len = noteLengthTicks(state.chordWrite.length, state.song.speed);
        const res = view.recordHeldNotesAt(row, degrees, len, velocity);
        if (res.written === 0) return;
        const what =
          res.written === 1
            ? `Recorded ${noteLabel(state.song.tuning, degrees[0] ?? 0, state.notation)}`
            : `Recorded ${res.written} voices`;
        setStatus(`${what} · row ${row} · velocity ${velocity} · ⌘Z to undo`);
      },
      rowMs: () => rowSeconds(state.song, 0) * 1000,
      onOpen: (open) => pianoBtn.classList.toggle('on', open),
      linksChanged: () => refreshPickerLinks(),
    },
  );
  piano.mount();
  let togglePianoKeys: (() => void) | null = null;
  togglePianoKeys = () => {
    // Piano Keys stays open beside Chordomat and Snail Keys; only the rhythm
    // window, scale explorer and chord library still give way to it.
    piano.toggle(toolAnchor(pianoBtn));
  };
  pianoBtn.onclick = (e) => {
    e.stopPropagation();
    togglePianoKeys?.();
  };
  hushPianoKeys = (by?: string) => piano.hush(by);
  shutPianoKeysHook = () => {
    piano.hush();
    piano.close();
  };
  refreshPianoKeys = () => piano.refresh();
  /** The degrees the Chordomat window shows: hovered shape, else held, else chosen, as voiced. */
  function chordWheelDegrees(): number[] {
    const chord = chordWheel.focusChord();
    if (!chord) return [];
    const t = state.song.tuning;
    return voiceDegrees(t, chord.root, voicedCents(t, chord.root, chord.shape, state.chordWrite));
  }
  /** The shape that matches keys selected in Snail Keys or Piano Keys, for Chordomat's ring. */
  function linkedWheelShape(spiralKeys: number[], pianoKeys: number[]): string | null {
    const t = state.song.tuning;
    for (const keys of [spiralKeys, pianoKeys]) {
      if (new Set(keys).size < 2) continue;
      const readout = heldChordReadout(t, keys);
      const shape = readout?.shape ?? readout?.nearest ?? null;
      if (shape) return shape.id;
    }
    return null;
  }
  // The three picker windows stay in sync: each window lights what the other
  // two select. Chordomat shows the keys of its hovered, held or chosen chord
  // in Snail Keys and Piano Keys; their held or hovered keys light in each
  // other, and a held chord rings the matching shape on Chordomat's wheel.
  let pickerLinksBusy = false;
  let pickerLinksAgain = false;
  refreshPickerLinks = () => {
    // A linked change can redraw another picker, which calls back here: settle
    // on the final state instead of applying a stale snapshot over it.
    if (pickerLinksBusy) {
      pickerLinksAgain = true;
      return;
    }
    pickerLinksBusy = true;
    do {
      pickerLinksAgain = false;
      const tones = chordWheelDegrees();
      const pianoKeys = piano.selectedKeys();
      spiral.setLinked([...tones, ...pianoKeys]);
      const spiralKeys = spiral.selectedKeys();
      piano.setLinked([...tones, ...spiralKeys]);
      chordWheel.setLinked(linkedWheelShape(spiralKeys, pianoKeys));
    } while (pickerLinksAgain);
    pickerLinksBusy = false;
  };
  // One record switch for all three pickers: toggling it in any window lights
  // the REC pill in the others at once.
  syncRecordButtons = () => {
    chordWheel.syncRecord();
    spiralRef?.syncRecord();
    piano.syncRecord();
  };
  refreshInScaleChord = () => {
    if (state.chord?.id !== SCALE_CHORD_ID) return;
    // Gone when the scale no longer stacks into a chord, rather than a label
    // that writes nothing.
    state.chord = scaleChord(state.song.tuning, view.chordRoot());
    syncChordButton();
  };

  const known = NOTATIONS.map((n) => n.id);
  try {
    const saved = localStorage.getItem('edo.notation') as Notation | null;
    state.notation = saved && known.includes(saved) ? saved : 'names';
  } catch {
    state.notation = 'names';
  }
  try {
    const raw = localStorage.getItem('edo.columns');
    const parsed: unknown = raw ? JSON.parse(raw) : null;
    const list = Array.isArray(parsed)
      ? parsed.filter((n): n is Notation => typeof n === 'string' && known.includes(n as Notation))
      : [];
    state.columns = [state.notation, ...list.filter((n) => n !== state.notation)];
  } catch {
    state.columns = [state.notation];
  }

  renderInstrumentList();
  renderInstrumentEditor();
  renderTuningPanel();
  renderEnginePanel();
  renderOrder();
  renderSongInfo();
  syncPatternSelect();
  syncTransport();
  view.refreshHeads();
  view.draw();
  updateStatusLine();

  $('btn-play').onclick = () => void togglePlay();
  $('btn-stop').onclick = stopPlayback;

  $input('in-bpm').onchange = () => {
    state.song.bpm = Math.max(20, Math.min(999, parseInt($input('in-bpm').value, 10) || 125));
    $('clk-tempo').textContent = String(state.song.bpm);
    // Synced sweeps and gates are in beats, so their Hz changed with the song.
    pushAllChains();
    pushBaseTempo();
    commit('bpm');
  };
  $input('in-speed').onchange = () => {
    state.song.speed = Math.max(1, Math.min(24, parseInt($input('in-speed').value, 10) || 6));
    commit('speed');
  };
  $input('in-octave').onchange = () => {
    state.octave = Math.max(0, Math.min(9, parseInt($input('in-octave').value, 10) || 0));
    $input('in-octave').value = String(state.octave);
    refreshSpiral?.();
  };
  const stepOctave = (delta: number): void => {
    state.octave = Math.max(0, Math.min(9, state.octave + delta));
    $input('in-octave').value = String(state.octave);
    refreshSpiral?.();
    setStatus(`Octave ${state.octave}`);
  };
  $('btn-oct-down').onclick = () => stepOctave(-1);
  $('btn-oct-up').onclick = () => stepOctave(1);
  $input('in-step').onchange = () => {
    state.step = Math.max(0, Math.min(16, parseInt($input('in-step').value, 10) || 0));
  };
  $input('in-master').oninput = () => {
    state.song.masterGain = Math.max(0, Math.min(1.4, parseFloat($input('in-master').value) / 100));
    engine.sendSongState(state.song);
    syncMasterStrip();
    syncMasterDb();
    commit('master', true);
  };

  // EDIT pill (Daruma Rusty's edit mode): unlit, printable keys and Backspace /
  // Delete no longer edit cells; navigation and shortcuts still work.
  const editBtn = $('btn-edit');
  editBtn.onclick = () => {
    editArmed = !editArmed;
    editBtn.classList.toggle('on', editArmed);
    editBtn.setAttribute('aria-pressed', String(editArmed));
    setStatus(editArmed ? 'Edit mode on' : 'Edit mode off — note keys do not write cells');
  };

  $('btn-follow').onclick = () => {
    state.followOn = !state.followOn;
    $('btn-follow').classList.toggle('on', state.followOn);
  };
  $('btn-loop-song').onclick = () => {
    state.song.loopSong = !state.song.loopSong;
    $('btn-loop-song').classList.toggle('on', state.song.loopSong);
    commit('loop');
  };
  $('btn-loop-pat').onclick = () => {
    state.song.loopPattern = !state.song.loopPattern;
    $('btn-loop-pat').classList.toggle('on', state.song.loopPattern);
    commit('loop');
  };

  // Tracker focus hides the two side rails so the pattern gets the whole
  // window. The rails and every control stay in the page, so nothing is lost.
  const focusBtn = $('btn-focus');
  const setTrackerFocus = (on: boolean): void => {
    document.body.classList.toggle('tracker-focus', on);
    focusBtn.classList.toggle('on', on);
    focusBtn.setAttribute('aria-pressed', String(on));
    view.draw();
    roll.draw();
  };
  focusBtn.setAttribute('aria-pressed', 'false');
  focusBtn.onclick = () => setTrackerFocus(!document.body.classList.contains('tracker-focus'));

  $('btn-undo').onclick = undoEdit;
  $('btn-redo').onclick = redoEdit;

  const blockDeg = $input('in-block-deg');
  $('btn-block-up').onclick = () => view.transposeBlock(1);
  $('btn-block-down').onclick = () => view.transposeBlock(-1);
  $('btn-block-transpose').onclick = () => {
    const n = Math.max(-512, Math.min(512, parseInt(blockDeg.value, 10) || 1));
    view.transposeBlock(n);
  };
  $('btn-block-period-up').onclick = () => view.transposePeriodBlock(1);
  $('btn-block-period-down').onclick = () => view.transposePeriodBlock(-1);
  $('btn-block-interp').onclick = () => view.interpolateBlock();
  $('btn-block-shrink').onclick = () => view.shrinkBlock();
  $('btn-block-expand').onclick = () => view.expandBlock();
  const blockOps = document.getElementById('block-ops') as HTMLDetailsElement | null;
  blockOps?.querySelectorAll<HTMLButtonElement>('[data-block-op]').forEach((btn) => {
    btn.onclick = () => {
      const op = btn.dataset.blockOp;
      if (op === 'reverse') view.reverseBlock();
      else if (op === 'invert') view.invertBlock();
      else if (op === 'glissando') view.glissandoBlock();
      else if (op === 'humanize') view.humanizeBlock();
      if (blockOps) blockOps.open = false;
    };
  });
  updateBlockBar();
  history.reset(snapshot());
  updateHistoryButtons();

  // Interface language: the picker saves the choice and reloads the window;
  // before the reload the page is English source text, so everything starts
  // from the same DOM. Native language names stay as written.
  const languageSel = $('in-language') as HTMLSelectElement;
  languageSel.value = activeLocale();
  languageSel.onchange = () => setLocale(languageSel.value as Locale);

  const versionEl = document.getElementById('prefs-version');
  if (versionEl) versionEl.textContent = translate(`Version ${__APP_VERSION__} — Editing update`);

  // Preferences theme picker: a grid of palette cards like Daruma Rusty's.
  // Each card paints its own palette as a miniature window instead of just
  // naming it in a select; the list keeps the group order of the old picker.
  const themePicker = $('theme-picker');
  const themeCurrent = $('theme-current');
  const allThemes = themes();
  const themeById = new Map(allThemes.map((t) => [t.id, t]));

  const syncThemePicker = (): void => {
    const active = currentThemeId();
    for (const card of themePicker.querySelectorAll<HTMLButtonElement>('.theme-card')) {
      const on = card.dataset.themeId === active;
      card.classList.toggle('selected', on);
      card.setAttribute('aria-checked', String(on));
      card.tabIndex = on ? 0 : -1;
    }
    const current = themeById.get(active);
    if (themeCurrent) {
      themeCurrent.textContent = current?.name ?? '';
      themeCurrent.dataset.noI18n = '';
    }
  };

  const applyThemeChoice = (id: string): void => {
    applyTheme(id);
    view.draw();
    // The pads are canvases too, and their colours came from the last theme.
    for (const paint of padPaints) paint(null);
    // The static voice figure and envelope curves read the palette when they
    // paint; rebuild the editor so none of them keep the old theme.
    renderInstrumentEditor();
    syncThemePicker();
  };

  const buildThemePicker = (): void => {
    themePicker.replaceChildren();
    for (const { label, match } of themeGroups()) {
      const list = allThemes.filter(match);
      if (!list.length) continue;
      const group = div('theme-group');
      const title = div('theme-group-title');
      title.textContent = translate(label);
      const grid = div('theme-cards');
      for (const t of list) {
        const card = document.createElement('button');
        card.type = 'button';
        card.className = 'theme-card';
        card.dataset.themeId = t.id;
        card.setAttribute('role', 'radio');
        card.title = t.name;
        card.dataset.noI18n = '';
        const vars = t.vars;
        const st = card.style;
        st.setProperty('--tc-bg', vars.bg ?? '#161616');
        st.setProperty('--tc-panel', vars.panel ?? '#262626');
        st.setProperty('--tc-well', vars.well ?? '#1f1f1f');
        st.setProperty('--tc-line', vars.line ?? '#3a3a3a');
        st.setProperty('--tc-text', vars.text ?? '#d7d7d7');
        st.setProperty('--tc-dim', vars.dim ?? '#999999');
        st.setProperty('--tc-accent', vars.accent ?? '#f16a32');
        st.setProperty('--tc-ok', vars.ok ?? '#2a905e');
        st.setProperty('--tc-cyan', vars['accent-2'] ?? '#42c1ea');
        st.setProperty('--tc-ink', vars['pat-play-fg'] ?? '#ffffff');

        const strip = div('theme-card-strip');
        strip.append(div('theme-card-bar'));
        const dots = div('theme-card-dots');
        for (const tone of ['accent', 'ok', 'cyan']) {
          const dot = document.createElement('i');
          dot.className = tone;
          dots.append(dot);
        }
        strip.append(dots);

        const row = div('theme-card-row');
        row.append(div('theme-card-well'), div('theme-card-line'));

        const foot = div('theme-card-foot');
        const name = div('theme-card-name');
        name.textContent = t.name;
        const mode = div('theme-card-mode');
        const light = luminance(vars.bg ?? '#000000') > 0.5;
        mode.textContent = translate(light ? 'Light' : 'Dark').toUpperCase();
        foot.append(name, mode);

        card.append(strip, row, foot, div('theme-card-check'));
        card.addEventListener('click', () => applyThemeChoice(t.id));
        grid.append(card);
      }
      group.append(title, grid);
      themePicker.append(group);
    }
    syncThemePicker();
  };

  themePicker.addEventListener('keydown', (e) => {
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    const keys = ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End'];
    if (!keys.includes(e.key)) return;
    const cards = [...themePicker.querySelectorAll<HTMLButtonElement>('.theme-card')];
    const at = cards.indexOf(document.activeElement as HTMLButtonElement);
    if (at < 0 || !cards.length) return;
    let next = at;
    if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') next = (at - 1 + cards.length) % cards.length;
    else if (e.key === 'ArrowRight' || e.key === 'ArrowDown') next = (at + 1) % cards.length;
    else if (e.key === 'Home') next = 0;
    else if (e.key === 'End') next = cards.length - 1;
    e.preventDefault();
    cards[next]?.focus();
    const id = cards[next]?.dataset.themeId;
    if (id) applyThemeChoice(id);
  });
  buildThemePicker();

  // Readable-font toggle: OpenDyslexic for the panels and controls.
  const fontBtn = $('btn-font');
  const applyFont = (dyslexic: boolean): void => {
    document.body.classList.toggle('dyslexic', dyslexic);
    fontBtn.classList.toggle('on', dyslexic);
    // The grid draws on a canvas, so it does not inherit the body font: the
    // view has to be told, and it measures its columns from whatever it gets.
    view.setFont(dyslexic ? 'OpenDyslexic Mono' : null);
    if (dyslexic) {
      // First paint uses the fallback until the faces arrive; measure again
      // once they are in, or the columns keep the fallback's widths.
      void Promise.all([
        document.fonts.load('12px "OpenDyslexic"'),
        document.fonts.load('12px "OpenDyslexic Mono"'),
      ])
        .then(() => view.setFont('OpenDyslexic Mono'))
        .catch(() => undefined);
    }
    try {
      localStorage.setItem('edo.font', dyslexic ? 'dyslexic' : 'mono');
    } catch {
      // Storage can be unavailable in a sandboxed window; the font still applies.
    }
  };
  let savedFont: string | null = null;
  try {
    savedFont = localStorage.getItem('edo.font');
  } catch {
    savedFont = null;
  }
  applyFont(savedFont === 'dyslexic');
  fontBtn.onclick = () => applyFont(!document.body.classList.contains('dyslexic'));

  $('btn-export').onclick = () => openExport();
  $('btn-export-go').onclick = () => void runExport();
  const exportBase = $('export-base') as HTMLInputElement;
  // One name for the set: typing here renames the project, MIDI and bounce
  // before the save panels open, so a rename does not have to be repeated in
  // each of the three dialogs.
  exportBase.oninput = () => {
    if (exportBusy) return;
    exportRows = planExport(exportBaseName(exportBase.value));
    renderExport();
    setExportProgress(0, 'Nothing is written until you press Export.');
  };
  exportBase.onkeydown = (e) => {
    if (e.key === 'Enter' && !exportBusy) {
      e.preventDefault();
      void runExport();
    }
  };
  ($('export-stems') as HTMLInputElement).onchange = () => {
    if (exportBusy) return;
    exportRows = planExport(exportBaseName(exportBase.value));
    renderExport();
    setExportProgress(0, 'Stems write one WAV per track into the folder you pick.');
  };
  $('btn-export-close').onclick = closeExport;
  $('btn-export-cancel').onclick = closeExport;
  $('export-modal').addEventListener('mousedown', (e) => {
    if (e.target === $('export-modal')) closeExport();
  });
  // The Save As sheet, beside the export sheet it borrows its shape from.
  $('btn-saveas-go').onclick = () => void runSaveAs();
  $('btn-saveas-close').onclick = closeSaveAs;
  $('btn-saveas-cancel').onclick = closeSaveAs;
  $('btn-saveas-folder').onclick = () => {
    void (async () => {
      if (saveAsBusy) return;
      const dir = await pickFolder();
      if (!dir) return;
      setSaveAsFolder(dir);
      rememberSaveDir(dir);
    })();
  };
  $('saveas-modal').addEventListener('mousedown', (e) => {
    if (e.target === $('saveas-modal')) closeSaveAs();
  });
  ($('saveas-name') as HTMLInputElement).addEventListener('input', () => {
    saveAsReplace = null;
    if (saveAsBusy) return;
    setSaveAsProgress(0, 'Nothing is written until you press Save.');
  });
  window.addEventListener(
    'keydown',
    (e) => {
      const modal = document.getElementById('saveas-modal');
      if (!modal || modal.classList.contains('hidden')) return;
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        closeSaveAs();
      } else if (e.key === 'Tab') {
        // The sheet is modal, so Tab cycles inside it rather than reaching the
        // pattern grid behind the overlay.
        const items = Array.from(modal.querySelectorAll<HTMLElement>('input, button')).filter(
          (el) => !(el as HTMLInputElement | HTMLButtonElement).disabled,
        );
        if (items.length === 0) return;
        const at = items.indexOf(document.activeElement as HTMLElement);
        const next = e.shiftKey
          ? at <= 0
            ? items.length - 1
            : at - 1
          : at < 0 || at === items.length - 1
            ? 0
            : at + 1;
        e.preventDefault();
        items[next]?.focus();
      } else if (e.key === 'Enter' && (e.target as HTMLElement | null)?.id === 'saveas-name') {
        if (e.isComposing) return;
        e.preventDefault();
        void runSaveAs();
      }
    },
    true,
  );
  $('btn-save').onclick = () => void saveProject();
  $('btn-load').onclick = () => void openProject();
  $('btn-save-as').onclick = () => openSaveAs();
  $('btn-prefs').onclick = () => openPreferences();
  // The top-bar language menu lists each locale by its own name. The language
  // picker in Preferences stays in sync through the same stored choice.
  const languageMenu = document.getElementById('tb-language-list');
  if (languageMenu) {
    languageMenu.innerHTML = '';
    for (const loc of LOCALES) {
      const item = button(loc.label, 'tb-menu-item' + (loc.id === activeLocale() ? ' active' : ''));
      item.type = 'button';
      item.dataset.noI18n = '';
      item.onclick = () => {
        (document.getElementById('tb-language') as HTMLDetailsElement | null)?.removeAttribute('open');
        setLocale(loc.id);
      };
      languageMenu.appendChild(item);
    }
  }
  // A click outside the menu closes it, as a native menu would.
  document.addEventListener('pointerdown', (e) => {
    const menu = document.getElementById('tb-language') as HTMLDetailsElement | null;
    if (menu?.open && !(e.target as HTMLElement | null)?.closest('#tb-language')) menu.open = false;
  });
  // The inspector header renames the selected instrument, as in Daruma Rusty.
  const headerName = document.getElementById('inst-name-input') as HTMLInputElement | null;
  if (headerName) {
    headerName.oninput = () => {
      const inst = state.song.instruments[state.instrument];
      if (!inst) return;
      inst.name = headerName.value;
      commit('instrument name', true);
      renderInstrumentList();
    };
  }

  // Side rails: each folds to a slim strip, and each left card folds from its
  // header. The right inspector also remembers its last tab.
  const panelFolds = readPanelFolds();
  $('btn-left-collapse').onclick = () => setLeftRailCollapsed(true);
  $('btn-left-restore').onclick = () => setLeftRailCollapsed(false);
  $('btn-inst-collapse').onclick = () => setInspectorCollapsed(true);
  $('btn-right-restore').onclick = () => setInspectorCollapsed(false);
  setLeftRailCollapsed(panelFolds.left === true, false);
  setInspectorCollapsed(panelFolds.right === true, false);
  document.querySelectorAll<HTMLButtonElement>('.inspector-tabs .inst-tab').forEach((tabBtn) => {
    tabBtn.onclick = () => selectInstTab(tabBtn.dataset.instTab as InstTab);
    tabBtn.onkeydown = (e) => {
      if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
      e.preventDefault();
      const at = INST_TABS.indexOf(tabBtn.dataset.instTab as InstTab);
      const next =
        INST_TABS[(at + (e.key === 'ArrowRight' ? 1 : INST_TABS.length - 1)) % INST_TABS.length]!;
      selectInstTab(next);
      document.querySelector<HTMLButtonElement>(`.inspector-tabs .inst-tab[data-inst-tab="${next}"]`)?.focus();
    };
  });
  let savedInstTab: InstTab = 'sound';
  try {
    const raw = localStorage.getItem('edo.instTab');
    if (raw && (INST_TABS as readonly string[]).includes(raw)) savedInstTab = raw as InstTab;
  } catch {
    savedInstTab = 'sound';
  }
  selectInstTab(savedInstTab, false);

  // Every left card folds from its whole header row, like a Reason device.
  for (const panel of document.querySelectorAll<HTMLElement>('#left .rail-scroll > .panel')) {
    const head = panel.querySelector<HTMLElement>(':scope > h2');
    if (!head) continue;
    const first = head.firstChild;
    const title = (first?.textContent ?? head.textContent ?? '').trim() || 'Panel';
    if (first && first.nodeType === Node.TEXT_NODE) {
      const span = document.createElement('span');
      span.className = 'panel-title';
      span.textContent = title;
      head.replaceChild(span, first);
    }
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'panel-toggle';
    btn.textContent = '▾';
    btn.setAttribute('aria-expanded', 'true');
    btn.setAttribute('aria-label', `Collapse ${title}`);
    btn.title = `Collapse ${title}`;
    head.prepend(btn);
    const key = panel.dataset.panel ?? title;
    const setFolded = (collapsed: boolean, persist = true): void => {
      panel.classList.toggle('collapsed', collapsed);
      btn.textContent = collapsed ? '▸' : '▾';
      const label = `${collapsed ? 'Expand' : 'Collapse'} ${title}`;
      btn.setAttribute('aria-expanded', String(!collapsed));
      btn.setAttribute('aria-label', label);
      btn.title = label;
      if (persist) writePanelFold(key, collapsed);
    };
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      setFolded(!panel.classList.contains('collapsed'));
    });
    head.addEventListener('click', (e) => {
      if ((e.target as HTMLElement).closest('button, input, select, a')) return;
      setFolded(!panel.classList.contains('collapsed'));
    });
    setFolded(panelFolds[key] === true, false);
  }

  // Read the remembered lines before the panel can be opened. Nothing stored is
  // a first run, so the seeded 3/16 and 5/16 pair is only a starting shape now.
  try {
    euclidLines.push(...(parseEuclidLines(localStorage.getItem('edo.euclid')) ?? euclidSeedLines()));
  } catch {
    euclidLines.push(...euclidSeedLines());
  }

  $('btn-euclid').onclick = () => openEuclid();
  $('tab-euclid').onclick = () => selectRhythmTab('euclid');
  $('tab-gen').onclick = () => selectRhythmTab('gen');
  $('rhythm-tabs').addEventListener('keydown', (e) => {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
    e.preventDefault();
    const next: RhythmTab = rhythmTab === 'euclid' ? 'gen' : 'euclid';
    selectRhythmTab(next);
    $(next === 'euclid' ? 'tab-euclid' : 'tab-gen').focus();
  });
  $('btn-euclid-cancel').onclick = () => closeRhythm();
  $('btn-euclid-fill').onclick = () => fillEuclid();
  $('btn-euclid-add').onclick = () => {
    euclidLines.push({ ...(euclidLines[euclidLines.length - 1] ?? euclidSeedLines()[0]!), track: Math.min(euclidLines.length, state.song.tracks.length - 1) });
    saveEuclid();
    renderEuclid();
  };
  $('btn-euclid-clear').onclick = () => {
    euclidLines.length = 0;
    saveEuclid();
    renderEuclid();
  };
  $('btn-generate').onclick = () => toggleRhythmTab('gen');
  $('btn-gen-close').onclick = () => closeRhythm();
  $('btn-gen-cancel').onclick = () => closeRhythm();
  $('btn-gen-write').onclick = () => writeGenerative();
  $('btn-gen-dice').onclick = () => {
    setSeedValue(Math.floor(Math.random() * 2147483645) + 1);
    refreshGenerative();
  };
  $input('gen-seed-scroll').addEventListener('input', () => {
    $input('gen-seed').value = $input('gen-seed-scroll').value;
    refreshGenerative();
  });
  for (const id of ['gen-seed', 'gen-bars', 'gen-density', 'gen-evolution']) {
    $(id).addEventListener('input', refreshGenerative);
  }
  for (const id of ['gen-intro', 'gen-break']) {
    $(id).addEventListener('change', refreshGenerative);
  }
  $input('gen-seed').addEventListener('change', () => {
    $input('gen-seed').value = String(generativeOptions().seed);
    refreshGenerative();
  });
  $input('gen-bars').addEventListener('change', () => {
    $input('gen-bars').value = String(generativeOptions().bars);
    refreshGenerative();
  });
  $('gen-modal').addEventListener('mousedown', (e) => {
    if (e.target === $('gen-modal')) closeRhythm();
  });

  $('btn-scale-close').onclick = () => closeScaleExplorer();
  $('btn-scale-close2').onclick = () => closeScaleExplorer();
  $('scale-modal').addEventListener('mousedown', (e) => {
    if (e.target === $('scale-modal')) closeScaleExplorer();
  });

  $('btn-plugin-close').onclick = () => closePluginLoader();
  $('btn-param-close').onclick = () => closeParams();
  $('param-modal').addEventListener('mousedown', (e) => {
    if (e.target === $('param-modal')) closeParams();
  });
  $input('param-search').oninput = () => renderParams();
  $('plugin-modal').addEventListener('mousedown', (e) => {
    if (e.target === $('plugin-modal')) closePluginLoader();
  });
  $input('plugin-search').oninput = () => renderPluginList();
  ($('plugin-format') as HTMLSelectElement).onchange = () => renderPluginList();
  $('btn-plugin-internal').onclick = () => loadPluginInto('');
  $('btn-plugin-rescan').onclick = () => {
    $('plugin-count').textContent = 'scanning…';
    void (async () => {
      state.plugins = await nativeEngine.scan();
      renderEnginePanel();
      renderInstrumentEditor();
      renderPluginList();
      setStatus(`${state.plugins.length} plugins found`);
    })();
  };

  midi.handler = handleMidiNote;
  midi.ccHandler = (cc, value, channel) => {
    studio.handleCC(cc, value, channel);
  };
  nativeEngine.onMidi = (note, vel, on) => midi.feed(note, vel, on);
  nativeEngine.onMidiCC = (cc, value) => studio.handleCC(cc, value, 0);
  midi.onDevices = () => renderEnginePanel();
  nativeEngine.onDevices = () => renderEnginePanel();
  void midi.start();
  void startNative();
  // The host is both the synth and, in the macOS app, the only controller
  // input, so it is asked for at start-up whatever the window can do: a browser
  // with Web MIDI still has nothing to play the song with.

  $('btn-help').onclick = () => {
    renderKeymap();
    renderLegend();
    $('help-modal').classList.remove('hidden');
  };
  // Preferences and Clear Pattern live in the desktop shell's menu bar
  // (src-tauri/src/main.rs); its items call back in through this hook. The
  // browser has no menu bar, so ⌘, opens Preferences there.
  const menuFileActions = new Set([
    'preferences',
    'new-project',
    'open',
    'save',
    'save-as',
    'export',
    'export-midi',
    'import-midi',
    'guide',
    'keymap',
  ]);
  (window as unknown as { darumaMenu?: (id: string) => void }).darumaMenu = (id) => {
    // A language choice works even while a sheet is open: it saves the choice
    // and reloads the page in that language.
    if (id.startsWith('language-')) {
      setLocale(id.slice('language-'.length) as Locale);
      return;
    }
    // A native key equivalent fires before the webview sees the key. If a
    // field, a select or a sheet owns the keyboard, editing commands must not
    // reach the song behind it. Deliberate File actions still work.
    const active = document.activeElement as HTMLElement | null;
    const typing = isTextEntry(active);
    const sheet = document.querySelector('.modal:not(.hidden), .clear-ask');
    if ((typing || sheet) && !menuFileActions.has(id)) return;
    if (id === 'new-project') openNewProjectDialog();
    else if (id === 'preferences') openPreferences();
    else if (id === 'clear-pattern') askClearLane();
    else if (id === 'undo') undoEdit();
    else if (id === 'redo') redoEdit();
    else if (id === 'export-midi') void exportMidi();
    else if (id === 'open') void openProject();
    else if (id === 'save') void saveProject();
    else if (id === 'save-as') openSaveAs();
    else if (id === 'import-midi') $input('midi-input').click();
    else if (id === 'export') openExport();
    else if (id === 'view-pattern') viewPattern();
    else if (id === 'view-roll') viewRoll();
    else if (id === 'view-arranger') viewArranger();
    else if (id === 'arranger-vertical') toggleArrangerVertical();
    else if (id === 'pattern-chord') toggleChordWheel();
    else if (id === 'pattern-spiral') toggleSpiralKeyboard?.();
    else if (id === 'pattern-piano') togglePianoKeys?.();
    else if (id === 'pattern-euclid') openEuclid();
    else if (id === 'pattern-generate') openGenerative();
    else if (id === 'pattern-automation') autoCanvas.show();
    else if (id === 'pattern-auto-record') setAutoRecord(!state.autoRecord);
    else if (id === 'pattern-new') newPattern();
    else if (id === 'pattern-dupe') duplicatePattern();
    else if (id === 'order-add') $('btn-order-add').click();
    else if (id === 'order-del') $('btn-order-del').click();
    else if (id === 'song-loop') $('btn-loop-song').click();
    else if (id === 'pattern-loop') $('btn-loop-pat').click();
    else if (id === 'follow') $('btn-follow').click();
    else if (id === 'video-load') void chooseVideo();
    else if (id === 'video-remove') removeVideo();
    else if (id === 'instrument-matrix') showModMatrix();
    else if (id === 'instrument-params') void openPluginParams(state.instrument);
    else if (id === 'instrument-test') testInstrument();
    else if (id === 'plugin-browser') openPluginLoader();
    else if (id === 'guide') guide.show();
    else if (id === 'keymap') {
      renderKeymap();
      renderLegend();
      $('help-modal').classList.remove('hidden');
    }
  };
  // Finder calls this after queueing a opened project path in the shell.
  (window as unknown as { darumaOpenFiles?: () => void }).darumaOpenFiles = () => {
    void takeOpenedFiles();
  };
  window.addEventListener('keydown', (e) => {
    if ((e.metaKey || e.ctrlKey) && e.shiftKey && e.key.toLowerCase() === 's') {
      e.preventDefault();
      openSaveAs();
    } else if ((e.metaKey || e.ctrlKey) && e.key === ',') {
      e.preventDefault();
      openPreferences();
    } else if (!appBridge() && (e.metaKey || e.ctrlKey) && !e.shiftKey && e.key.toLowerCase() === 'o') {
      // The desktop menu owns ⌘O; in the browser it is the only Open there is.
      e.preventDefault();
      void openProject();
    } else if (!appBridge() && (e.metaKey || e.ctrlKey) && !e.shiftKey && e.key.toLowerCase() === 'n') {
      // The desktop menu owns ⌘N; the browser opens the same start screen.
      e.preventDefault();
      openNewProjectDialog();
    }
  });
  $('btn-clear-pattern').onclick = () => askClearLane();
  // The automation lane: off, an instrument's curve, or one of the mixer's. The
  // two groups are told apart because they are filed under different things —
  // the instrument, or the track under the cursor.
  const selAuto = $('sel-auto') as HTMLSelectElement;
  const laneOptions = (group: 'instrument' | 'track'): string =>
    AUTO_TARGETS.filter((t) => t.group === group)
      .map((t) => `<option value="${t.id}">Auto: ${t.label}</option>`)
      .join('');
  selAuto.innerHTML =
    '<option value="">Auto: off</option>' +
    `<optgroup label="instrument">${laneOptions('instrument')}</optgroup>` +
    `<optgroup label="track">${laneOptions('track')}</optgroup>`;
  selAuto.value = state.autoTarget ?? '';
  selAuto.onchange = () => setAutomationLane((selAuto.value || null) as AutoTarget | null);
  ($('btn-auto-rec') as HTMLButtonElement).onclick = () => setAutoRecord(!state.autoRecord);
  // The whole-project view: every curve the song holds, over the whole order.
  // An edit there is the same edit the pattern lane makes, so it commits the
  // same way and the lane under the cursor redraws with it.
  const autoCanvas = new AutoCanvas({
    song: () => state.song,
    changed: () => {
      commit('automation', true);
      view.draw();
    },
    status: setStatus,
  });
  $('btn-auto-canvas').onclick = () => autoCanvas.show();

  // The guided path: the same records that become docs/MANUAL.md, with buttons
  // that open the real surface rather than a reduced copy of it.
  const guide = new WorkflowGuide({
    action: (id) => {
      switch (id) {
        case 'play':
          void togglePlay();
          break;
        case 'pattern':
          setViewMode('pattern');
          break;
        case 'chord':
          toggleChordWheel();
          break;
        case 'spiral':
          toggleSpiralKeyboard?.();
          break;
        case 'new-pattern':
          newPattern();
          break;
        case 'duplicate-pattern':
          duplicatePattern();
          break;
        case 'arranger':
          setViewMode('arranger');
          break;
        case 'automation': {
          const target = state.autoTarget ?? 'fcut';
          setAutomationLane(target);
          setStatus(`Automation lane open: ${autoTargetLabel(target)}`);
          break;
        }
        case 'auto-canvas':
          autoCanvas.show();
          break;
        case 'auto-record':
          setAutoRecord(!state.autoRecord);
          break;
        case 'export':
          openExport();
          break;
        case 'help':
          renderKeymap();
          renderLegend();
          $('help-modal').classList.remove('hidden');
          break;
      }
    },
  });
  $('btn-workflow').onclick = () => guide.show();

  // The shared FX picker: toolbar button, FX-cell double-click and the Guide's
  // FX reference all read the same records from stepfx.ts. Applying writes one
  // cell, commits one pattern undo step, reports the result and returns focus.
  let fxPicker: FxPicker | null = null;
  const fxTargetAt = (row: number, track: number): FxPickerTarget => {
    const pat = state.song.patterns[state.patternIndex];
    const cell = pat?.rows[row]?.[track] ?? null;
    const order = state.song.order;
    const orderPos = Math.max(0, Math.min(state.orderIndex, order.length - 1));
    const nextPos = Math.min(order.length - 1, orderPos + 1);
    const nextPatternIndex = order[nextPos] ?? state.patternIndex;
    const nextPattern = state.song.patterns[nextPatternIndex] ?? pat;
    const orderSlots = order.map((patternIndex, slot) => ({
      slot,
      patternName: state.song.patterns[patternIndex]?.name || `Pattern ${patternIndex + 1}`,
    }));
    if (orderSlots.length === 0) {
      orderSlots.push({ slot: 0, patternName: pat?.name || `Pattern ${state.patternIndex + 1}` });
    }
    return {
      patternIndex: state.patternIndex,
      patternName: pat?.name || `Pattern ${state.patternIndex + 1}`,
      row,
      track,
      trackName: state.song.tracks[track]?.name ?? '',
      patternLength: pat?.lines ?? 64,
      nextPatternLength: nextPattern?.lines ?? pat?.lines ?? 64,
      orderSlots,
      fx: cell?.fx ? { cmd: cell.fx.cmd, val: cell.fx.val } : null,
    };
  };
  const applyFxAt = (row: number, track: number, fx: { cmd: number; val: number }): void => {
    const pat = state.song.patterns[state.patternIndex];
    const cell = pat?.rows[row]?.[track];
    if (!cell) return;
    cell.fx = { cmd: fx.cmd, val: fx.val & 0xff };
    view.placeCursor(row, track, 3);
    host.onEdited();
    setStatus(fxStatusText(cell.fx.cmd, cell.fx.val, { speed: state.song.speed }));
    (document.getElementById('pattern-canvas') as HTMLCanvasElement | null)?.focus();
  };
  const openFxPickerFor = (row?: number, track?: number): void => {
    if (fxPicker?.open) return;
    const pat = state.song.patterns[state.patternIndex];
    if (!pat) return;
    const atRow = Math.max(0, Math.min(pat.lines - 1, Math.round(row ?? view.cursor.row)));
    const atTrack = Math.max(
      0,
      Math.min(state.song.tracks.length - 1, Math.round(track ?? view.cursor.track)),
    );
    view.placeCursor(atRow, atTrack, 3);
    const context = { speed: state.song.speed };
    fxPicker = new FxPicker({
      target: fxTargetAt(atRow, atTrack),
      readoutContext: context,
      onApply: (fx) => {
        fxPicker = null;
        applyFxAt(atRow, atTrack, fx);
      },
      onOpenReference: (cmd) => {
        fxPicker = null;
        guide.show('fx', cmd);
      },
      onClose: () => {
        fxPicker = null;
        (document.getElementById('pattern-canvas') as HTMLCanvasElement | null)?.focus();
      },
    });
  };
  openFxPickerAt = openFxPickerFor;
  const btnFxPicker = document.getElementById('btn-fx-picker');
  if (btnFxPicker) btnFxPicker.addEventListener('click', () => openFxPickerFor());

  const openKeymaps = document.getElementById('btn-open-keymaps');
  if (openKeymaps) {
    openKeymaps.onclick = () => {
      $('help-modal').classList.add('hidden');
      guide.show('keymap');
    };
  }
  $('btn-prefs-close').onclick = () => closePreferences();
  $('prefs-modal').addEventListener('mousedown', (e) => {
    if (e.target === $('prefs-modal')) closePreferences();
  });
  window.addEventListener(
    'keydown',
    (e) => {
      const modal = document.getElementById('prefs-modal');
      if (!modal || modal.classList.contains('hidden')) return;
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        closePreferences();
        return;
      }
      if (e.key !== 'Tab') return;
      // The sheet is modal, so Tab cycles inside it rather than reaching the
      // workspace behind the overlay. Only the selected theme card sits in the
      // tab order; the arrow keys move between theme cards.
      const items = Array.from(
        modal.querySelectorAll<HTMLElement>(
          'button, select, input, textarea, a[href], [tabindex]:not([tabindex="-1"])',
        ),
      ).filter((el) => !el.hasAttribute('disabled') && el.tabIndex >= 0 && el.offsetParent !== null);
      if (items.length === 0) return;
      const at = items.indexOf(document.activeElement as HTMLElement);
      const next = e.shiftKey
        ? at <= 0
          ? items.length - 1
          : at - 1
        : at < 0 || at === items.length - 1
          ? 0
          : at + 1;
      e.preventDefault();
      items[next]?.focus();
    },
    true,
  );

  $('btn-drift-close').onclick = () => closeDrift();
  $('btn-drift-keep').onclick = () => {
    closeDrift();
    setStatus('Tuning changed — the chords were left as written');
  };
  $('btn-drift-revoice').onclick = () => revoiceDrifts();
  $('drift-modal').addEventListener('mousedown', (e) => {
    if (e.target === $('drift-modal')) closeDrift();
  });

  $('btn-help-close').onclick = () => $('help-modal').classList.add('hidden');
  $('btn-midi-rec').onclick = () => setMidiRec(!midiRec);
  $('btn-take-apply').onclick = () => applyPendingTake();
  $('btn-take-discard').onclick = () => {
    closeTakeWindow();
    setStatus('MIDI take discarded');
  };
  $('btn-take-close').onclick = () => {
    closeTakeWindow();
    setStatus('MIDI take discarded');
  };
  $('help-modal').addEventListener('mousedown', (e) => {
    if (e.target === $('help-modal')) $('help-modal').classList.add('hidden');
  });

  $input('file-input').onchange = () => {
    const f = $input('file-input').files?.[0];
    if (f) void loadProject(f);
    $input('file-input').value = '';
  };
  $input('scl-input').onchange = () => {
    const f = $input('scl-input').files?.[0];
    if (f) loadScale(f);
    $input('scl-input').value = '';
  };
  $input('kbm-input').onchange = () => {
    const f = $input('kbm-input').files?.[0];
    if (f) loadKbm(f);
    $input('kbm-input').value = '';
  };
  $input('midi-input').onchange = () => {
    const f = $input('midi-input').files?.[0];
    if (f) importMidi(f);
    $input('midi-input').value = '';
  };
  $('btn-midi-export').onclick = () => void exportMidi();
  $('btn-midi-import').onclick = () => $input('midi-input').click();
  // A project Finder handed over wins over the welcome; otherwise the welcome
  // is the first thing on screen once the UI is ready to adopt a session.
  void takeOpenedFiles().then((opened) => {
    if (!opened) void showWelcome();
  });

  $('sel-pattern').onchange = () => {
    const idx = parseInt(($('sel-pattern') as HTMLSelectElement).value, 10) || 0;
    state.patternIndex = idx;
    view.setPattern(idx);
    const ord = state.song.order.indexOf(idx);
    if (ord >= 0) {
      state.orderIndex = ord;
      renderOrder();
    }
    updateStatusLine();
  };

  setMascot(false);

  bindProgressionDrop();
  $('btn-order-add').onclick = () => {
    state.song.order.push(state.patternIndex);
    renderOrder();
    renderSongInfo();
    commit('order');
    cpuPanel?.render();
  };
  $('btn-order-del').onclick = () => {
    if (state.song.order.length <= 1) return;
    state.song.order.splice(state.orderIndex, 1);
    state.orderIndex = Math.max(0, Math.min(state.orderIndex, state.song.order.length - 1));
    renderOrder();
    renderSongInfo();
    commit('order');
    cpuPanel?.render();
  };
  $('btn-pat-add').onclick = () => newPattern();
  $('btn-pat-dupe').onclick = () => duplicatePattern();
  $('btn-pat-new-tb').onclick = () => newPattern();
  $('btn-pat-dup-tb').onclick = () => duplicatePattern();
  $('btn-pat-oct-down').onclick = () => view.transposeOctave(-1);
  $('btn-pat-oct-up').onclick = () => view.transposeOctave(1);
  const patLines = $input('in-pat-lines');
  patLines.onchange = () => setPatternLines(Number(patLines.value));
  patLines.onkeydown = (e) => {
    if (e.key !== 'Enter') return;
    e.preventDefault();
    setPatternLines(Number(patLines.value));
    patLines.blur();
  };
  syncPatternLength();

  bindEngine(nativeEngine);
  nativeEngine.onStatus = (m) => {
    setStatus(m);
    updateHostBadge();
    cpuPanel?.render();
  };
  // A slow Wine scan can finish after the scan wait timed out. Adopt its list
  // when it arrives so the browser and plugin titles are not left on the old
  // host's plugins.
  nativeEngine.onPlugins = (list) => {
    state.plugins = list;
    scannedBackend = nativeEngine.hostBackend;
    renderEnginePanel();
    renderInstrumentEditor();
    if (!$('plugin-modal').classList.contains('hidden')) renderPluginList();
    setStatus(`${list.length} plugins found`);
  };
  nativeEngine.setScopeStream(true);
  // A plugin whose binary has no slice for this host — an Intel-only plugin on
  // an Apple silicon Mac — fails to load natively. The host flags the refusal;
  // switching to Rosetta and restoring the session loads it on the new host.
  nativeEngine.onIntelLoad = (_inst, _fx, name, error) => {
    if (
      nativeEngine.hostPlatform !== 'macos' ||
      nativeEngine.hostArch !== 'aarch64' ||
      !appBridge()
    ) {
      setStatus(`${name}: ${error}`);
      return;
    }
    setStatus(`${name}: Intel-only plugin — restarting the audio host under Rosetta to load it…`);
    void switchHostArch('intel');
  };
  // The shell restarts the host after a crash; put the session back.
  nativeEngine.onHostRestarted = () => {
    cpuPanel?.setPeak(0);
    // A fresh host holds none of the mix, sends, VCAs, returns, modulation or
    // samples. They live in the page, so they go back on before the slow plugin
    // reload — a keyboard audition during the restore is not silent, and a
    // crash restart and an architecture switch are put back the same way.
    nativeEngine.sendSongState(state.song);
    // Switching between the native Linux host and the Wine host changes which
    // plugin formats exist: scan the new host before restoring so VST2 names
    // and the browser reflect it, not the old host's list.
    const needScan = nativeEngine.hostBackend !== scannedBackend;
    // The transport is the page's, the playhead was the old host's: once the
    // session is back on the new host, pick the transport up where it stopped,
    // instead of leaving a lit play button over a silent engine.
    void (async () => {
      if (needScan) await doScan();
      if (applyPendingHostForSong()) return false;
      await restorePlugins(state.song);
      return true;
    })().then(async (restoredHere) => {
      if (!restoredHere) return;
      pushAllChains();
      // A quarantined insert has to show as such on its card.
      renderInstrumentEditor();
      // A crash and an architecture switch both come back through here. If an
      // editor asked for the Intel host, this is where its window opens.
      const retry = intelRetry;
      intelRetry = null;
      // Not awaited: a plugin's own first-run window can hold the editor request
      // for minutes, and the transport has to be able to resume without it.
      if (retry) void reopenAfterHostSwitch(retry);
      // Read now, not captured when the host came back: a stop during the seconds
      // a big plugin takes to restore has to keep the transport down. The health
      // line is for the case where nothing comes back — over a running transport
      // "Playing" is the more useful sentence, and it is the later one to write.
      if (transportWanted && !engine.playing) await startPlayback();
      else reportHealth();
      renderEnginePanel();
    });
  };

  nativeEngine.onHostGaveUp = () => {
    cpuPanel?.setPeak(0);
    // The host is not coming back this time, so the intent is a dead end: clear
    // it here, and leave the status line to the host's own reason for giving up.
    // A window waiting on a restart cannot open while there is no host either.
    intelRetry = null;
    clearTransport();
    // Giving up on the ten seconds is not giving up for good: a host started by
    // hand, or brought back by the shell a minute later, is picked up and the
    // session put back on it rather than the app staying silent until restart.
    void awaitNativeHost();
  };

  nativeEngine.onHostStopped = () => {
    cpuPanel?.setPeak(0);
    // The host says the transport is not running, whatever the page last
    // believed: the button goes out with it rather than staying lit over silence.
    clearTransport();
    setStatus('The audio host stopped the transport');
  };

  nativeEngine.onHostSilent = () => {
    cpuPanel?.setPeak(0);
    // The socket is still open but nothing is coming back, so this is the case
    // the close path never sees: the host is wedged, and the transport is over.
    clearTransport();
    setStatus('The audio host stopped answering — playback is off');
  };

  const runShortcut = (action: string): void => {
    switch (action) {
      case 'play':
        void togglePlay();
        break;
      case 'stop':
        stopPlayback();
        break;
      case 'save':
        void saveProject();
        break;
      case 'export':
        openExport();
        break;
      case 'undo':
        undoEdit();
        break;
      case 'redo':
        redoEdit();
        break;
      case 'guide':
        guide.show();
        break;
      case 'pattern':
        setViewMode('pattern');
        break;
      case 'arranger':
        setViewMode('arranger');
        break;
      case 'roll':
        setViewMode('roll');
        break;
      case 'automation':
        autoCanvas.show();
        break;
      case 'studio':
        studio.show();
        break;
      default:
        break;
    }
  };

  window.addEventListener('keydown', (e) => {
    const target = e.target as HTMLElement | null;
    // The guide is modal: Space, letters and the transport keys belong to it
    // until it closes, rather than writing notes into the pattern behind it.
    if (document.querySelector('.workflow-modal')) return;
    // The welcome owns the window until it is answered or closed; its own
    // Escape handler is the one that takes it down.
    if (document.getElementById('welcome-modal')) return;
    // Every sheet owns the keyboard while it is open, including the compact
    // Clear Lane ask that is built at runtime rather than declared in HTML.
    // Its own capture listener still gets Escape first; letters must not fall
    // through and write into the grid behind it.
    const openSheet = document.querySelector<HTMLElement>('.modal:not(.hidden), .clear-ask');
    if (openSheet) {
      // In the shared rhythm window the two shortcuts switch tabs, or close
      // the window when their own tab is already showing. Text fields keep
      // their keys, so typing a note or a seed is never interrupted.
      if (openSheet.id === 'gen-modal' && (e.metaKey || e.ctrlKey) && !isTextEntry(target)) {
        if (e.key === 'e' || e.key === 'E') {
          e.preventDefault();
          toggleRhythmTab('euclid');
          return;
        }
        if (e.key === 'g' || e.key === 'G') {
          e.preventDefault();
          toggleRhythmTab('gen');
          return;
        }
      }
      if (openSheet.id === 'gen-modal' && e.key === 'Escape') {
        e.preventDefault();
        closeRhythm();
        return;
      }
      // The help sheet has no keyboard close of its own; keep Escape and ?
      // working there, but never let a sheet pass a note to the grid behind it.
      if (openSheet.id === 'help-modal' && (e.key === 'Escape' || e.key === '?')) {
        e.preventDefault();
        $('help-modal').classList.add('hidden');
      }
      return;
    }
    if (target) {
      const formControl =
        /^(INPUT|TEXTAREA|SELECT|BUTTON)$/.test(target.tagName) || target.isContentEditable;
      if (formControl) {
        // Text fields keep every key, including their own undo. A checkbox,
        // slider, select or button has no text undo of its own, so only the
        // editing keys reach the song; every other key still belongs to it,
        // except the two rhythm shortcuts, so the button that opened the
        // window can open it again after close returns focus there.
        if (isTextEntry(target)) return;
        const undoKey =
          (e.metaKey || e.ctrlKey) &&
          (e.key === 'z' || e.key === 'Z' || e.key === 'y' || e.key === 'Y');
        const rhythmKey = (e.metaKey || e.ctrlKey) && /^[eg]$/i.test(e.key);
        if (!undoKey && !rhythmKey) return;
      }
    }
    // A user keymap is checked before the built-ins, so a recorded combination
    // is the one that runs. Only explicit assignments are matched here; the
    // defaults still belong to the long keydown path below.
    for (const [action, combo] of Object.entries(loadKeymap())) {
      if (!combo || !comboMatches(combo, e)) continue;
      e.preventDefault();
      e.stopImmediatePropagation();
      runShortcut(action);
      return;
    }
    // The Save As sheet is modal: Enter and Space belong to its buttons, and a
    // letter must not write a note into the pattern behind it. Tab is trapped by
    // the sheet's own capture listener.
    const sheet = document.getElementById('saveas-modal');
    if (sheet && !sheet.classList.contains('hidden')) return;
    const mod = e.metaKey || e.ctrlKey;
    // View and matrix shortcuts work from the pattern grid. They are views and
    // side-panel focus moves, never sheets over the writing path.
    // Option+letter is a typographic character on macOS (√, µ); match the
    // physical key so these accelerators work there as their labels promise.
    if (mod && e.altKey && (e.code === 'KeyV' || e.key === 'v' || e.key === 'V')) {
      e.preventDefault();
      toggleArrangerVertical();
      return;
    }
    if (mod && e.altKey && (e.code === 'KeyM' || e.key === 'm' || e.key === 'M')) {
      e.preventDefault();
      showModMatrix();
      return;
    }
    if (mod && !e.altKey && (e.key === '1' || e.key === '2' || e.key === '3' || e.key === '4')) {
      e.preventDefault();
      setViewMode(
        e.key === '1' ? 'pattern' : e.key === '2' ? 'arranger' : e.key === '3' ? 'roll' : 'mixer',
      );
      return;
    }
    if (mod && e.shiftKey && (e.key === 'e' || e.key === 'E')) {
      e.preventDefault();
      openExport();
      return;
    }
    if (mod && (e.key === 'z' || e.key === 'Z')) {
      e.preventDefault();
      if (e.shiftKey) redoEdit();
      else undoEdit();
      return;
    }
    if (mod && (e.key === 'y' || e.key === 'Y')) {
      e.preventDefault();
      redoEdit();
      return;
    }
    if (mod && (e.key === 'p' || e.key === 'P')) {
      e.preventDefault();
      openPluginLoader();
      return;
    }
    if (mod && (e.key === 'e' || e.key === 'E')) {
      e.preventDefault();
      toggleRhythmTab('euclid');
      return;
    }
    if (mod && (e.key === 'g' || e.key === 'G')) {
      e.preventDefault();
      toggleRhythmTab('gen');
      return;
    }
    // The chord wheel from the keyboard: the same toggle the toolbar button is,
    // anchored on that button so the ring hangs where it always does.
    if (mod && (e.key === 'k' || e.key === 'K')) {
      e.preventDefault();
      toggleChordWheel();
      return;
    }
    // The spiral keyboard, the note picker beside the chord wheel.
    if (mod && (e.key === 'j' || e.key === 'J')) {
      e.preventDefault();
      toggleSpiralKeyboard?.();
      return;
    }
    // The on-screen piano keys window.
    if (mod && (e.key === 'i' || e.key === 'I')) {
      e.preventDefault();
      togglePianoKeys?.();
      return;
    }
    if (mod && !e.shiftKey && (e.key === 's' || e.key === 'S')) {
      e.preventDefault();
      void saveProject();
      return;
    }
    if (e.key === 'F1') {
      e.preventDefault();
      if (
        view.cursor.col === 3 &&
        !document.body.classList.contains('arranger') &&
        !document.body.classList.contains('roll') &&
        !document.body.classList.contains('mixer-view')
      ) {
        const pat = state.song.patterns[state.patternIndex];
        const cell = pat?.rows[view.cursor.row]?.[view.cursor.track];
        guide.show('fx', cell?.fx?.cmd ?? null);
      } else {
        guide.show();
      }
      return;
    }
    // Automation record is a transport-adjacent switch: the controls tell you
    // what they wrote, and Alt+R arms or disarms the whole surface.
    if (e.altKey && !e.shiftKey && e.code === 'KeyR') {
      e.preventDefault();
      setAutoRecord(!state.autoRecord);
      return;
    }
    // Tracker focus from the keyboard, beside the other view accelerators.
    if (e.altKey && !mod && !e.shiftKey && e.code === 'KeyF') {
      e.preventDefault();
      setTrackerFocus(!document.body.classList.contains('tracker-focus'));
      return;
    }
    // Radium's piano-scroll key, in the same place: Alt+P opens the scroll, and
    // Alt+P again returns to the grid. ⌘3 is the same switch for the menu bar.
    if (e.altKey && !e.metaKey && !e.ctrlKey && e.code === 'KeyP') {
      e.preventDefault();
      setViewMode(document.body.classList.contains('roll') ? 'pattern' : 'roll');
      return;
    }
    // Order stepping with Alt+PageUp / Alt+PageDown, as the Guide and the
    // keyboard map say (no Shift). Alt+Shift+PageUp / PageDown stays as an
    // alias in the pattern and order block below.
    if (
      e.altKey &&
      !e.shiftKey &&
      !mod &&
      !document.body.classList.contains('roll') &&
      (e.code === 'PageUp' || e.key === 'PageUp' || e.code === 'PageDown' || e.key === 'PageDown')
    ) {
      e.preventDefault();
      stepOrderSlot(e.code === 'PageUp' || e.key === 'PageUp' ? -1 : 1);
      return;
    }
    // Pattern and order edits from the keyboard. They work in the pattern and
    // arranger views, not in the piano scroll, and use the physical code so
    // macOS Option+Shift letters still fire.
    if (e.altKey && e.shiftKey && !mod && !document.body.classList.contains('roll')) {
      const patternCode = e.code;
      if (patternCode === 'KeyN' || /^[nN]$/.test(e.key)) {
        e.preventDefault();
        newPattern();
        return;
      }
      if (patternCode === 'KeyD' || /^[dD]$/.test(e.key)) {
        e.preventDefault();
        duplicatePattern();
        return;
      }
      if (patternCode === 'KeyO' || /^[oO]$/.test(e.key)) {
        e.preventDefault();
        $('btn-order-add').click();
        return;
      }
      if (patternCode === 'KeyX' || /^[xX]$/.test(e.key)) {
        e.preventDefault();
        if (state.song.order.length <= 1) setStatus('Keep at least one order slot');
        else $('btn-order-del').click();
        return;
      }
      if (patternCode === 'PageUp' || e.key === 'PageUp') {
        e.preventDefault();
        stepOrderSlot(-1);
        return;
      }
      if (patternCode === 'PageDown' || e.key === 'PageDown') {
        e.preventDefault();
        stepOrderSlot(1);
        return;
      }
    }
    if (e.key === ' ') {
      e.preventDefault();
      void togglePlay();
      return;
    }
    if (e.key === 'Escape') {
      stopPlayback();
      return;
    }
    if (e.key === '?' ) {
      if ($('help-modal').classList.contains('hidden')) {
        renderKeymap();
        renderLegend();
      }
      $('help-modal').classList.toggle('hidden');
      return;
    }
    // The pattern view owns note and navigation keys only while it is the
    // visible surface. The arranger and the piano scroll have their own canvases;
    // letting the hidden grid take them would edit a surface nobody can see.
    const typingKey =
      !mod && !e.altKey && (e.key.length === 1 || e.key === 'Backspace' || e.key === 'Delete');
    if (
      !document.body.classList.contains('arranger') &&
      !document.body.classList.contains('roll') &&
      !(typingKey && !editArmed) &&
      view.handleKey(e)
    ) {
      e.preventDefault();
    }
  });

  setStatus('Ready · press Space to play');
}

/**
 * Let the launch splash go: its CSS life is 3.33 s, and this only removes the
 * node after that (or after a click, which gets a short fade instead). Keeping
 * the timing in CSS means the splash still clears if the rest of startup is
 * slow; this listener is the early-exit path, not its clock.
 */
function armLaunchSplash(): void {
  const splash = document.getElementById('launch-splash');
  if (!splash) return;
  let finished = false;
  const remove = (): void => {
    if (finished) return;
    finished = true;
    splash.remove();
  };
  const auto = window.setTimeout(remove, 3330);
  splash.addEventListener(
    'pointerdown',
    () => {
      if (finished) return;
      window.clearTimeout(auto);
      splash.classList.add('splash-out');
      window.setTimeout(remove, 260);
    },
    { once: true },
  );
}

if (document.readyState === 'loading') {
  document.addEventListener('DOMContentLoaded', () => {
    armLaunchSplash();
    init();
  });
} else {
  armLaunchSplash();
  init();
}
