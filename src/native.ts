// Client for the native audio process (native/src). The JS sequencer keeps
// owning note timing and streams events here stamped with absolute song frames;
// the host renders Audio Unit instruments on the audio thread.

import { AUDITION_TRACK, AUDITION_VOICES, type TrackerEngine } from './backend';
import { returnMessage, Sequencer, type MeterState, type Msg } from './sequencer';
import { filterChain, type FilterChain } from './fx';
import { bytesToBase64, nearestZone, zoneGain, zoneRatio, zoneWindow } from './samples';
import { audioRouteEdges } from './routing';
import type { ScopeFrame } from './scopes';
import {
  type SmpLfo,
  MAX_RETURN,
  normalizeMod,
  trackAudible,
  frozenLaneAudible,
  trackVoices,
  type ModMatrix,
  type AmpSpec,
  type Instrument,
  type ReturnBus,
  type SampleData,
  type Song,
  type VectorModel,
  type VoiceModel,
  voiceModel,
  ampSpec,
} from './song';
import { degreeNearHz, hzOf } from './tuning';
import { normalisePaulStretch, type PaulStretch } from './paulstretch';

/** One parameter of a hosted plugin, as the host lists it. */
export interface PluginParam {
  id: number;
  name: string;
  min: number;
  max: number;
  default: number;
  value: number;
  writable: boolean;
  /** The plugin only accepts integer values for this parameter. */
  stepped: boolean;
}

export interface PluginParamList {
  ok: boolean;
  name?: string;
  error?: string;
  params: PluginParam[];
}

export interface PluginParamSet {
  ok: boolean;
  id?: number;
  v?: number;
  /** The plugin applies this write in a later process block (CLAP), so `v` is
   *  queued rather than the final value. */
  deferred?: boolean;
  error?: string;
}

export interface PluginInfo {
  id: string;
  name: string;
  format: string;
  vendor: string;
  /** An effect: it can host in a chain, but cannot play notes. */
  effect?: boolean;
  /** The plugin's editor crashes inside the plugin; the host refuses it and
   *  the pickers leave it out. The AU entry is the supported one. */
  editor_unsafe?: boolean;
}

/** How many hosted inserts one instrument's chain can hold. */
export const MAX_INSERTS = 4;

/**
 * Where to look for the host. The desktop app owns 8767 and the standalone
 * development host (`bun run host`) uses 8766; a browser window tries the app
 * first and falls back to the standalone host. A page naming an instance
 * (`?host=127.0.0.1:8767`) gets only that one, so the Tauri window cannot
 * silently attach to a different host.
 */
function hostCandidates(): string[] {
  const at = new URLSearchParams(location.search).get('host');
  if (at) return [`ws://${at}`];
  return ['ws://127.0.0.1:8767', 'ws://127.0.0.1:8766'];
}

const PREROLL_FRAMES = 2400;

/** How long `pos` may be missing mid-playback before the host is presumed wedged. */
const POS_SILENCE_MS = 1500;
/** How long the host may take to pick `start` up before a `playing: false` counts. */
const HOST_START_GRACE_MS = 750;
/** A request this recent is a host working, not a host that stopped answering. */
const HOST_BUSY_MS = 5000;
/** How often an open plugin window's patch is sampled while the host runs. */
const STATE_SAMPLE_MS = 5000;

/** How one socket attempt ended, for the retry in `connect`. */
type ConnectOutcome = 'ok' | 'refused' | 'silent' | 'closed';

function b64ToBytes(b64: string): Uint8Array<ArrayBuffer> {
  const bin = atob(b64);
  const out = new Uint8Array(new ArrayBuffer(bin.length));
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

/** Base64 of raw 32-bit floats. The sample encoder owns the chunking rule,
 *  because a project save and a host sample must decode with the same padding. */
function f32ToB64(data: Float32Array): string {
  return bytesToBase64(new Uint8Array(data.buffer, data.byteOffset, data.byteLength));
}

export class NativeEngine implements TrackerEngine {
  ws: WebSocket | null = null;
  playing = false;
  sr = 48000;
  connected = false;
  plugins: PluginInfo[] = [];
  lastLog = '';
  onRow: ((order: number, row: number) => void) | null = null;
  onMeters: ((state: MeterState) => void) | null = null;
  onStop: (() => void) | null = null;
  onStatus: ((msg: string) => void) | null = null;
  /** An analysed window from the host, for the scope views. */
  onScope: ((frame: ScopeFrame) => void) | null = null;
  /** Called after the host came back from a crash, so the UI can rebuild. */
  onHostRestarted: (() => void) | null = null;
  /** Called when recovery gave up: whatever the UI still wanted is unreachable. */
  onHostGaveUp: (() => void) | null = null;
  /**
   * Called when the host reports the transport is not running although the page
   * asked it to: the button has to go out rather than outlive the sound.
   */
  onHostStopped: (() => void) | null = null;
  /**
   * Called when `pos` stops arriving on a socket that is still open. A host can
   * wedge with the connection healthy, which a close handler never sees.
   */
  onHostSilent: (() => void) | null = null;
  /** Note events from the host's own MIDI input (WKWebView has no Web MIDI). */
  onMidi: ((note: number, vel: number, on: boolean) => void) | null = null;
  /** Control-change events from the same MIDI input, for MIDI learn. */
  onMidiCC: ((cc: number, value: number) => void) | null = null;
  /** Controllers the host has opened. */
  midiDevices: string[] = [];
  /** Called when that list arrives or changes. */
  onDevices: (() => void) | null = null;
  /** A scan finished after its caller had already timed out and stopped waiting. */
  onPlugins: ((plugins: PluginInfo[]) => void) | null = null;
  /** A plugin failed to load because its binary has no slice for this host (an
   *  Intel-only plugin on an Apple silicon Mac). The app restarts under Rosetta. */
  onIntelLoad:
    | ((inst: number, fx: number | undefined, name: string, error: string) => void)
    | null = null;

  private auditionInst = 0;
  /// Piano voices asked for while the host was still connecting, by slot.
  private pendingVoiceOn = new Map<number, number>();
  /** Plugins that took the host down; the UI leaves them unloaded. */
  crashedPlugins = new Set<string>();

  private seq: Sequencer | null = null;
  private timer: number | null = null;
  private raf = 0;
  private hostFrame = 0;
  private posAt = 0;
  /** When playback was asked for, so a slow `start` is not read as a refusal. */
  private playingSince = 0;
  /** When the host was last sent a request it may still be working on. */
  private lastAskAt = 0;
  private watchTimer: number | null = null;
  private rowQueue: Array<{ frame: number; order: number; row: number; bpm: number }> = [];
  /** Last tempo sent to this host, so a drag does not repeat the message. */
  private lastTempo = -1;
  private scanResolve: ((list: PluginInfo[]) => void) | null = null;
  private stateGets = new Map<number, (b64: string) => void>();
  private wavParts = new Map<number, Uint8Array<ArrayBuffer>[]>();
  private wavDone = new Map<number, (blob: Blob | null) => void>();
  private stateSets = new Map<number, (ok: boolean) => void>();
  private editors = new Map<
    number,
    (r: { ok: boolean; error?: string; w?: number; h?: number; intel?: boolean }) => void
  >();
  /** Pending parameter-list readers per instrument key. The host answers by
   *  slot, not by request, so readers for the same slot share one reply
   *  instead of replacing each other's resolver. */
  private paramList = new Map<number, Array<(r: PluginParamList) => void>>();
  /** Pending parameter sets, keyed by request id so two knobs on one plugin
   *  cannot resolve each other's answers. */
  private paramSets = new Map<number, (r: PluginParamSet) => void>();
  /** Fallback for a host that predates request ids. */
  private paramSetsByKey = new Map<number, (r: PluginParamSet) => void>();
  private paramSetSeq = 1;
  /** Insert slots already sent to the host, so a knob move reloads nothing. */
  private insertIds = new Map<string, string>();
  /** Which instance each slot was last told to hold. A reorder of two copies of
   *  one plugin keeps the ids the same, so the ids alone cannot see it. */
  private insertUids = new Map<string, string>();
  /** Loads (and any patch they restore) still in flight per slot. A parameter
   *  read waits for this so it cannot take a default for the final value. */
  private insertSettles = new Map<string, Promise<void>>();
  /** The bypass flag the host holds per insert slot, so only changes go out. */
  private insertBypass = new Map<string, boolean>();
  private insertReqs = new Map<
    number,
    (r: { ok: boolean; name?: string; error?: string; crashed?: boolean; intel?: boolean }) => void
  >();
  private insertSeq = 1;
  /** The insert the host is loading right now, so a crash can be pinned on it. */
  private pendingInsert: { id: string; inst: number; slot: number } | null = null;
  private reqSeq = 1;
  private lastSong: Song | null = null;
  /** Samples the host already holds, by object identity, so audio is sent once. */
  private sentSamples = new Map<string, SampleData>();
  private lastLoaded: { name: string; inst: number } | null = null;
  /**
   * The shell is about to replace the host on purpose (an architecture
   * switch). The close that follows is ours, not a plugin crash, so it must not
   * quarantine the plugin that happened to be loaded.
   */
  private expectingRestart = false;
  /**
   * The patch each plugin actually holds, as the host last reported it. The
   * project captures `inst.pluginState` only when it is written, so without
   * this a crash brings every plugin back at its last saved patch and drops
   * whatever was moved since — while recovery says it restored the session.
   */
  private liveState = new Map<number, string>();
  /** Instruments whose patch may have changed: sampled one per tick. */
  private stateWatch = new Set<number>();
  /** Instruments whose own plugin window is open, so they stay sampled. */
  private openInstEditors = new Set<number>();
  private mirrorTimer: number | null = null;
  private mirrorBusy = false;
  private userClosed = false;
  private recovering = false;
  private everConnected = false;
  private wantScope = false;

  /** Did the host open its output device? `null` until the first handshake. */
  deviceOk: boolean | null = null;
  /** Which slice answered: `x86_64` is the host running under Rosetta. */
  hostArch: string | null = null;
  /** The host's operating system: `macos`, `linux` or `windows`. */
  hostPlatform: string | null = null;
  /** `wine` for the Windows host the Linux app runs under Wine, else `native`. */
  hostBackend: string | null = null;
  /** Plugin instances the host holds right now: instruments plus inserts. */
  pluginsLoaded = 0;
  /** Sandboxed plugin deaths already reported in the status line. */
  sandboxCrashed = 0;
  /** Has the host published audio since this window connected? */
  posSeen = false;

  /**
   * Open the socket to the host. `quiet` suppresses the status messages, for the
   * retries at startup that would otherwise overwrite whatever the UI just said.
   *
   * A refused socket is tried once more before it is reported: a browser can
   * refuse a connection to a port it has just seen failures on even though a
   * host is listening again, and a Play press that says the host is not running
   * over a host that is there is worse than the 200 ms. A handshake that times
   * out is not retried — something answered, it is just slow.
   */
  async connect(url?: string, timeoutMs = 1500, quiet = false): Promise<boolean> {
    if (this.ws && this.ws.readyState === WebSocket.OPEN) return true;
    this.userClosed = false;
    const candidates = url === undefined ? hostCandidates() : [url];
    for (const target of candidates) {
      // The first try is silent, so a refusal that the retry may fix never shows.
      const first = await this.connectOnce(target, timeoutMs, true);
      if (first === 'ok') return true;
      if (first !== 'refused' || this.userClosed) return false;
      if (!quiet) {
        await new Promise((r) => window.setTimeout(r, 200));
        if (this.userClosed) return false;
        const retry = await this.connectOnce(target, timeoutMs, quiet);
        if (retry === 'ok') return true;
        // A silent host answered the socket but not the handshake. It is busy,
        // not absent, so trying the fallback host would attach the page to a
        // different engine behind its back.
        if (retry !== 'refused') return false;
      }
      // This host is not listening. A browser page may still find the other
      // one; an explicitly named host does not fall through to a different
      // instance.
    }
    return false;
  }

  /** One socket attempt, and how it ended, so `connect` can retry a refusal. */
  private connectOnce(
    url: string,
    timeoutMs: number,
    quiet: boolean,
  ): Promise<ConnectOutcome> {
    return new Promise<ConnectOutcome>((resolve) => {
      let settled = false;
      const settle = (outcome: ConnectOutcome): void => {
        if (!settled) {
          settled = true;
          resolve(outcome);
        }
      };
      let ws: WebSocket;
      try {
        ws = new WebSocket(url);
      } catch {
        settle('refused');
        return;
      }
      // An attempt that fails or times out has to give its socket up. The host
      // serves one client at a time, so a half-open socket left behind sits in
      // its accept queue and every later attempt hangs instead of connecting:
      // the session was left silent for the rest of the run.
      const abandon = (): void => {
        ws.onopen = null;
        ws.onmessage = null;
        ws.onerror = null;
        ws.onclose = null;
        try {
          ws.close();
        } catch {
          // Nothing was open to close.
        }
      };
      ws.onopen = () => {
        this.ws = ws;
        this.connected = true;
        this.lastTempo = -1;
        // A fresh host has no inserts in it: everything the chain wants is sent
        // again, once the editor asks for it. Its slots are unbypassed too.
        this.insertIds.clear();
        this.insertUids.clear();
        this.insertSettles.clear();
        this.insertBypass.clear();
        // A reconnected host holds nothing, so every sample goes again.
        this.sentSamples.clear();
        this.post({ t: 'hello' });
        if (this.wantScope) this.post({ t: 'scope', on: true });
        this.startMirror();
        // Quiet attempts have a caller that says what happened in its own words
        // (recovery, the start-up wait), so the line would only be overwritten.
        if (!quiet) this.onStatus?.(`native host connected (${url})`);
        settle('ok');
      };
      ws.onmessage = (ev) => this.handle(ev.data);
      ws.onerror = () => {
        if (!quiet) this.onStatus?.('native host not reachable — start it with "bun run host"');
        abandon();
        settle('refused');
      };
      ws.onclose = () => {
        // Only the socket that is the connection may report on it: a socket
        // from an earlier attempt closing late must not sign off a live one.
        if (this.ws !== ws) {
          settle('closed');
          return;
        }
        const wasConnected = this.connected;
        const expected = this.expectingRestart;
        this.expectingRestart = false;
        this.connected = false;
        this.playing = false;
        this.halt();
        this.ws = null;
        // The next host may answer with a different architecture; until its
        // hello arrives, which slice is running is unknown, not the old one.
        this.hostArch = null;
        this.hostPlatform = null;
        this.hostBackend = null;
        // A scan waiting on the old host must not wait out its timeout after
        // the socket is gone: answer it with the list the host last sent.
        const scan = this.scanResolve;
        this.scanResolve = null;
        scan?.(this.plugins);
        // Keep the sampled patches: the recovery this close may start is the
        // one thing that needs them.
        this.pauseMirror();
        // A load in flight when the host was replaced on purpose was not the
        // thing that killed it; a real crash keeps the old, guilty verdict.
        const suspected = expected ? null : this.quarantineInsert();
        if (expected) this.pendingInsert = null;
        if (suspected) {
          this.onStatus?.(`native host crashed loading '${suspected}' — that insert is left unloaded`);
        }
        if (wasConnected && !this.userClosed) {
          // The host died (a plugin crashed it, or it was killed): say so and
          // wait for the shell to bring it back.
          void this.recover(suspected, expected);
        } else if (!quiet) {
          this.onStatus?.('native host disconnected');
        }
        settle('closed');
      };
      window.setTimeout(() => {
        if (settled) return;
        // Something is listening but the handshake never came back: the host
        // is wedged, or still busy scanning plugins for another window.
        if (!quiet) {
          this.onStatus?.(
            'the audio host did not answer — it may still be scanning plugins; try again in a moment',
          );
        }
        abandon();
        settle('silent');
      }, timeoutMs);
    });
  }

  disconnect(): void {
    this.userClosed = true;
    this.pauseMirror();
    this.liveState.clear();
    this.hostArch = null;
    this.hostPlatform = null;
    this.hostBackend = null;
    this.stop();
    this.ws?.close();
    this.ws = null;
    this.connected = false;
  }

  /**
   * The start-up health check as one line: a host, a device and what it is
   * holding. "It doesn't play" should arrive with a reason, not with silence.
   */
  health(): string {
    if (!this.connected) return 'audio host not running — the transport needs it';
    const khz = `${(this.sr / 1000).toFixed(1)} kHz`;
    const device =
      this.deviceOk === false
        ? 'no audio device opened'
        : this.posSeen
          ? `output open at ${khz}`
          : `device open at ${khz}, no audio blocks yet`;
    const n = this.pluginsLoaded;
    return `audio host running · ${device} · ${n} plugin${n === 1 ? '' : 's'} loaded`;
  }

  /** The patch the host actually holds for `inst`, or null if never sampled. */
  liveStateFor(inst: number): string | null {
    return this.liveState.get(inst) ?? null;
  }

  /**
   * Forget sampled patches and editor watches when another song replaces the
   * session; those patches belong to the old song's plugins, not the new one.
   */
  forgetLiveState(): void {
    this.liveState.clear();
    this.stateWatch.clear();
    this.openInstEditors.clear();
  }

  /**
   * Sample the patch a plugin currently holds. The host saves plugin state on
   * its audio thread, so this is background work: one capture at a time, and it
   * must not count as the user's own request, which would hold the silence
   * watchdog off.
   */
  private async mirrorState(inst: number): Promise<void> {
    if (this.mirrorBusy || !this.connected) return;
    this.mirrorBusy = true;
    try {
      const b64 = await this.getState(inst, 4000, false);
      if (b64 && this.liveState.get(inst) !== b64) this.liveState.set(inst, b64);
      // Sampled once is enough unless its window is still open: keeping every
      // loaded plugin in the watch would put a state save on the audio thread
      // every few seconds for a patch nobody is touching.
      if (b64 && !this.openInstEditors.has(inst)) this.stateWatch.delete(inst);
    } finally {
      this.mirrorBusy = false;
    }
  }

  private startMirror(): void {
    if (this.mirrorTimer !== null) return;
    this.mirrorTimer = window.setInterval(this.mirrorTick, STATE_SAMPLE_MS);
  }

  /** Stop sampling without dropping what was sampled: recovery needs it. */
  private pauseMirror(): void {
    if (this.mirrorTimer !== null) {
      clearInterval(this.mirrorTimer);
      this.mirrorTimer = null;
    }
    this.stateWatch.clear();
    // The windows are the host's, and a host that went away took them with it;
    // a socket that comes back has no editor open until the page opens one.
    this.openInstEditors.clear();
    this.mirrorBusy = false;
  }

  /**
   * One instrument per tick, round-robin, and none while a bounce owns the host:
   * a state save is cheap but it is not free, and a patch is not news.
   */
  private mirrorTick = (): void => {
    if (!this.connected || this.mirrorBusy || this.wavDone.size) return;
    const inst = this.stateWatch.values().next().value;
    if (inst === undefined) return;
    // Rotate, so a window that stays open does not starve the instruments still
    // waiting for their first sample.
    this.stateWatch.delete(inst);
    this.stateWatch.add(inst);
    void this.mirrorState(inst);
  };

  /**
   * Say that the next socket close is deliberate. The shell stops the host
   * before it starts the other architecture, and that close arrives through the
   * same handler a crash does: without this, recovery would take the plugin
   * that was loaded for the thing that took the host down, quarantine it, and
   * bring the session back without it — exactly the plugin whose window the
   * switch is for. The flag expires so an invoke that never closes the socket
   * cannot make a later real crash look deliberate.
   */
  expectRestart(): void {
    this.expectingRestart = true;
    this.lastLoaded = null;
    this.pendingInsert = null;
    window.setTimeout(() => {
      this.expectingRestart = false;
    }, 20_000);
  }

  /** The switch did not happen after all: the next close is a crash again. */
  cancelRestart(): void {
    this.expectingRestart = false;
  }

  /**
   * Connect again after the shell replaced the host on purpose.
   *
   * A WebKit socket whose peer was stopped can sit closed without ever
   * delivering `close`: the page then still believes it is connected, the
   * close-driven recovery never runs, and the editor retry waits for an event
   * that will not come. Forget that socket here and run the recovery the close
   * would have started. A close that did arrive is already recovering, and
   * `recover` joins it rather than restoring the session twice.
   */
  async reattach(): Promise<void> {
    if (this.connected && this.ws?.readyState === WebSocket.OPEN) return;
    const ws = this.ws;
    this.ws = null;
    this.connected = false;
    this.playing = false;
    this.hostArch = null;
    this.hostPlatform = null;
    this.hostBackend = null;
    this.halt();
    this.pauseMirror();
    if (ws) {
      ws.onopen = null;
      ws.onmessage = null;
      ws.onerror = null;
      ws.onclose = null;
      try {
        ws.close();
      } catch {
        // Nothing was open to close.
      }
    }
    await this.recover(null, true);
  }

  /**
   * The insert the host was loading when it died is the prime suspect: it is
   * quarantined for the session, so no later chain edit can load it again. Runs
   * on every socket close, whichever attempt it was, so it cannot be missed.
   */
  private quarantineInsert(): string | null {
    const insert = this.pendingInsert;
    this.pendingInsert = null;
    if (!insert) return null;
    this.crashedPlugins.add(insert.id);
    this.insertIds.delete(`${insert.inst}:${insert.slot}`);
    this.insertUids.delete(`${insert.inst}:${insert.slot}`);
    return this.plugins.find((p) => p.id === insert.id)?.name ?? 'an effect';
  }

  /**
   * The host died. Say so, wait for the shell to restart it, then hand control
   * back to the UI so it can reload instruments and plugins. `suspectedInsert` is
   * what the close handler caught mid-load, already quarantined and reported.
   */
  private async recover(suspectedInsert: string | null, expected = false): Promise<void> {
    if (this.recovering) return;
    this.recovering = true;
    let quarantined = suspectedInsert;
    // An intentional restart is not evidence against the plugin it replaced:
    // the page has already said what is happening, and the session is meant to
    // come back on the new host with the same plugins.
    if (!expected) {
      const inst = this.lastLoaded?.inst ?? -1;
      const crashedId = inst >= 0 ? this.lastSong?.instruments[inst]?.plugin : undefined;
      if (crashedId) {
        this.crashedPlugins.add(crashedId);
        quarantined = this.lastLoaded?.name ?? 'a plugin';
        this.onStatus?.(`native host crashed with '${quarantined}' loaded — restarting without it`);
      } else if (!quarantined) {
        this.onStatus?.('native host stopped — reconnecting');
      }
    }
    for (let i = 0; i < 40; i++) {
      await new Promise((r) => window.setTimeout(r, 250));
      if (this.userClosed) break;
      // Quiet: while the shell brings the host back, the status line holds the
      // "reconnecting" note. A retry that failed is not news yet.
      if (await this.connect(undefined, 1500, true)) {
        this.recovering = false;
        this.lastLoaded = null;
        this.onStatus?.(
          quarantined
            ? `native host back up — '${quarantined}' left unloaded`
            : 'native host back up — restoring the session',
        );
        this.onHostRestarted?.();
        return;
      }
    }
    this.recovering = false;
    // Let the UI drop what it still wanted before saying why: a play button
    // left lit over a host that is gone is a promise nothing can keep.
    this.onHostGaveUp?.();
    this.onStatus?.('native host did not come back — audio is off');
  }

  /** The key an editor window is filed under, matching the host's own numbering. */
  private editorKey(inst: number, fx?: number): number {
    return fx === undefined ? inst : 1000 + inst * MAX_INSERTS + fx;
  }

  openEditor(
    inst: number,
    fx?: number,
    timeoutMs = 6000,
  ): Promise<{ ok: boolean; error?: string; w?: number; h?: number; intel?: boolean }> {
    return new Promise((resolve) => {
      if (!this.ws || this.ws.readyState !== WebSocket.OPEN) {
        resolve({ ok: false, error: 'native host not connected' });
        return;
      }
      let settled = false;
      const finish = (r: { ok: boolean; error?: string; w?: number; h?: number; intel?: boolean }) => {
        if (settled) return;
        settled = true;
        // An instrument window that opened is what makes its patch worth
        // sampling; one that failed must not keep being asked for.
        if (fx === undefined) {
          if (r.ok) {
            this.openInstEditors.add(inst);
            // An open window is where the knobs move: keep sampling it, even
            // though its first capture already took it off the watch.
            this.stateWatch.add(inst);
          } else {
            this.openInstEditors.delete(inst);
            this.stateWatch.delete(inst);
          }
        }
        resolve(r);
      };
      const key = this.editorKey(inst, fx);
      this.editors.set(key, finish);
      this.lastAskAt = performance.now();
      this.post(fx === undefined ? { t: 'editor', inst } : { t: 'editor', inst, fx });
      window.setTimeout(() => {
        if (this.editors.get(key) === finish) this.editors.delete(key);
        finish({ ok: false, error: 'the host did not answer' });
      }, timeoutMs);
    });
  }

  /**
   * The parameters a plugin exposes to the app. A plugin whose own editor macOS
   * keeps out of process still has its parameters here, so this is how the app
   * gives it a usable surface instead of only an error.
   */
  async pluginParams(inst: number, fx?: number): Promise<PluginParamList> {
    // A slot that has just been reloaded may still be receiving the patch that
    // belongs in it. Reading its list before that lands would report the
    // plugin's defaults as the current values, and a route would take those as
    // its base. The load promise carries the patch write too.
    if (fx !== undefined) {
      const settle = this.insertSettles.get(`${inst}:${fx}`);
      if (settle) {
        await Promise.race([
          settle,
          new Promise<void>((resolve) => window.setTimeout(resolve, 4500)),
        ]);
      }
    }
    const key = this.editorKey(inst, fx);
    return new Promise((resolve) => {
      if (!this.ws || this.ws.readyState !== WebSocket.OPEN) {
        resolve({ ok: false, error: 'native host not connected', params: [] });
        return;
      }
      const pending = this.paramList.get(key);
      if (pending) {
        pending.push(resolve);
        return;
      }
      this.paramList.set(key, [resolve]);
      this.lastAskAt = performance.now();
      this.post(fx === undefined ? { t: 'params', inst } : { t: 'params', inst, fx });
      window.setTimeout(() => {
        const waiters = this.paramList.get(key);
        if (!waiters) return;
        this.paramList.delete(key);
        for (const done of waiters) {
          done({ ok: false, error: 'the host did not answer', params: [] });
        }
      }, 8000);
    });
  }

  /** Set one parameter and hand back the value the plugin reports afterwards. */
  setPluginParam(inst: number, id: number, value: number, fx?: number): Promise<PluginParamSet> {
    const key = this.editorKey(inst, fx);
    const req = this.paramSetSeq++;
    return new Promise((resolve) => {
      if (!this.ws || this.ws.readyState !== WebSocket.OPEN) {
        resolve({ ok: false, id, error: 'native host not connected' });
        return;
      }
      this.paramSets.set(req, resolve);
      this.paramSetsByKey.set(key, resolve);
      this.lastAskAt = performance.now();
      this.post(
        fx === undefined
          ? { t: 'param', inst, id, v: value, req }
          : { t: 'param', inst, fx, id, v: value, req },
      );
      window.setTimeout(() => {
        if (this.paramSets.get(req) === resolve) {
          this.paramSets.delete(req);
          if (this.paramSetsByKey.get(key) === resolve) this.paramSetsByKey.delete(key);
          resolve({ ok: false, id, error: 'the host did not answer' });
        }
      }, 4000);
    });
  }

  /** Put an effect in one of an instrument's insert slots, or clear it (""). */
  loadInsert(
    inst: number,
    slot: number,
    id: string,
  ): Promise<{ ok: boolean; name?: string; error?: string; crashed?: boolean; intel?: boolean }> {
    if (!this.connected) {
      return Promise.resolve({ ok: false, error: 'native host not connected' });
    }
    const req = this.insertSeq++;
    // Clearing an empty slot must not erase the fail point of a load in flight.
    if (id) this.pendingInsert = { id, inst, slot };
    return new Promise((resolve) => {
      this.insertReqs.set(req, resolve);
      this.lastAskAt = performance.now();
      this.post({ t: 'fxins', inst, slot, plugin: id, req });
      window.setTimeout(() => {
        const done = this.insertReqs.get(req);
        if (!done) return;
        this.insertReqs.delete(req);
        this.pendingInsert = null;
        done({ ok: false, error: 'the host did not answer' });
      }, 20000);
    });
  }

  /**
   * Make the host's insert slots match a chain. Only what changed is loaded: a
   * knob move resends the chain many times a second and must not reload plugins.
   *
   * `bypass` is the chain's On switch per slot (the plugin stays loaded, the bus
   * goes past it) and `patches` the state a parked effect left with: an empty id
   * is a deactivated device, whose slot is cleared so nothing of it runs.
   */
  syncInserts(
    inst: number,
    ids: string[],
    bypass: boolean[] = [],
    patches: (string | undefined)[] = [],
    uids: string[] = [],
  ): void {
    for (let slot = 0; slot < MAX_INSERTS; slot++) {
      const id = ids[slot] ?? '';
      // A plugin that took the host down with it is left out until the app is
      // restarted, so the chain cannot crash the host again on every edit.
      if (id && this.crashedPlugins.has(id)) continue;
      const key = `${inst}:${slot}`;
      // Bypass is idempotent on the host, but a knob move pushes the chain many
      // times a second, so only a change goes out.
      const by = Boolean(bypass[slot]);
      if (this.insertBypass.get(key) !== by) {
        this.insertBypass.set(key, by);
        this.post({ t: 'fxbypass', inst, slot, on: by });
      }
      const uid = uids[slot] ?? id;
      if (this.insertIds.get(key) === id && this.insertUids.get(key) === uid) continue;
      this.insertIds.set(key, id);
      this.insertUids.set(key, uid);
      let job!: Promise<void>;
      job = this.loadInsert(inst, slot, id)
        .then(async (r) => {
          if (r.ok) {
            // A device that was deactivated, or a project that parked one, carries
            // the patch it left with. A fresh load would come back on the plugin's
            // own defaults instead. A cleared slot has nothing to give it to.
            const patch = id ? patches[slot] : undefined;
            if (patch) await this.putState(inst, patch, 4000, slot);
            return;
          }
          this.insertIds.delete(key);
          this.insertUids.delete(key);
          const reason = r.error ?? 'could not load';
          // An Intel-only effect: the page switches this host to Rosetta and
          // restores the session, which loads the slot on the new host.
          if (r.intel && id) {
            const label = this.plugins.find((p) => p.id === id)?.name ?? 'Plugin';
            this.onIntelLoad?.(inst, slot, label, reason);
            return;
          }
          // A plugin the host's load probe caught crashing is quarantined the same
          // way one that took the host down used to be: the chain stops asking for
          // it, and its card stays unloaded for the session.
          if (r.crashed && id) this.crashedPlugins.add(id);
          const name = r.crashed ? this.plugins.find((p) => p.id === id)?.name : undefined;
          this.onStatus?.(
            name
              ? `insert ${slot + 1}: '${name}' crashed in the load probe — left unloaded`
              : `insert ${slot + 1}: ${reason}`,
          );
        })
        .finally(() => {
          if (this.insertSettles.get(key) === job) this.insertSettles.delete(key);
        });
      this.insertSettles.set(key, job);
    }
  }

  closeEditor(inst: number): void {
    this.post({ t: 'editor', inst, close: true });
  }

  /** Ask the host to stream output frames for the scopes (and to stop). */
  setScopeStream(on: boolean): void {
    this.wantScope = on;
    this.post({ t: 'scope', on });
  }

  private post(msg: unknown): void {
    if (this.ws && this.ws.readyState === WebSocket.OPEN) {
      this.ws.send(JSON.stringify(msg));
    }
  }

  private handle(raw: unknown): void {
    let msg: Record<string, unknown>;
    try {
      msg = JSON.parse(String(raw)) as Record<string, unknown>;
    } catch {
      return;
    }
    const t = msg.t;
    if (t === 'midi') {
      if (msg.k === 'cc') this.onMidiCC?.(Number(msg.cc ?? 0), Number(msg.val ?? 0));
      else this.onMidi?.(Number(msg.note ?? 0), Number(msg.vel ?? 0), msg.k === 'on');
      return;
    }
    if (t === 'hello') {
      this.sr = (msg.sr as number) || 48000;
      this.hostArch = typeof msg.arch === 'string' ? msg.arch : null;
      this.hostPlatform = typeof msg.platform === 'string' ? msg.platform : null;
      this.hostBackend = typeof msg.backend === 'string' ? msg.backend : null;
      this.deviceOk = msg.device === undefined ? null : Boolean(msg.device);
      if (msg.loaded !== undefined) this.pluginsLoaded = Number(msg.loaded) || 0;
      // A sandboxed plugin that died is news: the session kept running, which
      // is the whole point, and the window should say so once.
      if (msg.sandboxCrashed !== undefined) {
        const crashed = Number(msg.sandboxCrashed) || 0;
        if (crashed > this.sandboxCrashed) {
          this.onStatus?.(
            'a sandboxed plugin crashed — the rest of the session kept playing',
          );
        }
        this.sandboxCrashed = crashed;
      }
      if (Number(msg.rendered ?? 0) > 0) this.posSeen = true;
      const devices = Array.isArray(msg.midi) ? (msg.midi as string[]) : [];
      if (devices.join(',') !== this.midiDevices.join(',')) {
        this.midiDevices = devices;
        this.onDevices?.();
      }
      // Only the first handshake reports the health of the host; after a crash
      // the recovery message must survive, and its reply lands after the
      // reconnect resolves.
      if (!this.everConnected) {
        this.everConnected = true;
        this.onStatus?.(this.health());
      }
      return;
    }
    if (t === 'plugins') {
      const list = (msg.plugins as PluginInfo[]) ?? [];
      this.plugins = list;
      const r = this.scanResolve;
      this.scanResolve = null;
      if (r) r(list);
      else this.onPlugins?.(list);
      return;
    }
    if (t === 'log') {
      this.lastLog = String(msg.msg ?? '');
      // Remember which plugin was being loaded: if the host dies right after,
      // that is the one to leave unloaded when it comes back.
      const loaded = this.lastLog.match(/loaded '(.*)' into instrument (\d+)/);
      if (loaded) this.lastLoaded = { name: loaded[1] ?? '', inst: Number(loaded[2]) };
      this.onStatus?.(this.lastLog);
      return;
    }
    if (t === 'scope') {
      const n = Number(msg.n ?? 0);
      const bins = Number(msg.bins ?? 0);
      const pairs = Number(msg.xy ?? 0);
      if (n <= 0 || bins <= 0 || !this.onScope) return;
      const bytes = b64ToBytes(String(msg.d ?? ''));
      // One analysed window, laid out little-endian by the host: the trace as
      // i16, the spectrum as f32, then the figure's pairs as i16. Nothing here
      // computes anything — the scopes are the host's readings, decoded.
      const need = n * 2 + bins * 4 + pairs * 4;
      if (bytes.length < need) return;
      const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
      const wave = new Float32Array(n);
      const spec = new Float32Array(bins);
      const xy = new Float32Array(pairs * 2);
      let at = 0;
      for (let i = 0; i < n; i++, at += 2) wave[i] = view.getInt16(at, true) / 32768;
      for (let i = 0; i < bins; i++, at += 4) spec[i] = view.getFloat32(at, true);
      for (let i = 0; i < pairs * 2; i++, at += 2) xy[i] = view.getInt16(at, true) / 32768;
      this.onScope({ sr: Number(msg.sr ?? this.sr), wave, spec, xy });
      return;
    }
    if (t === 'wav') {
      const parts = this.wavParts.get(Number(msg.req ?? 0));
      if (parts) parts.push(b64ToBytes(String(msg.data ?? '')));
      return;
    }
    if (t === 'wav_end') {
      const req = Number(msg.req ?? 0);
      const parts = this.wavParts.get(req) ?? [];
      const done = this.wavDone.get(req);
      this.wavParts.delete(req);
      this.wavDone.delete(req);
      if (!done) return;
      if (msg.error) {
        this.onStatus?.(`bounce failed: ${String(msg.error)}`);
        done(null);
        return;
      }
      done(new Blob(parts, { type: 'audio/wav' }));
      return;
    }
    if (t === 'assign') {
      // The host only replies when a load failed for the plugin's architecture:
      // an Intel-only plugin needs the Rosetta host, which the app switches to.
      if (msg.intel) {
        const inst = Number(msg.inst ?? 0);
        const id = typeof msg.plugin === 'string' ? msg.plugin : '';
        const name = this.plugins.find((p) => p.id === id)?.name ?? 'Plugin';
        this.onIntelLoad?.(inst, undefined, name, String(msg.error ?? 'could not load'));
      }
      return;
    }
    if (t === 'fxins') {
      const req = Number(msg.req ?? 0);
      const done = this.insertReqs.get(req);
      this.insertReqs.delete(req);
      const pending = this.pendingInsert;
      if (pending && pending.inst === Number(msg.inst) && pending.slot === Number(msg.slot)) {
        this.pendingInsert = null;
      }
      done?.({
        ok: Boolean(msg.ok),
        name: msg.name ? String(msg.name) : undefined,
        error: msg.error ? String(msg.error) : undefined,
        crashed: Boolean(msg.crashed),
        intel: Boolean(msg.intel),
      });
      return;
    }
    if (t === 'params') {
      const key = Number(msg.key ?? msg.inst ?? 0);
      const waiters = this.paramList.get(key);
      this.paramList.delete(key);
      const result: PluginParamList = {
        ok: Boolean(msg.ok),
        name: msg.name ? String(msg.name) : undefined,
        error: msg.error ? String(msg.error) : undefined,
        params: Array.isArray(msg.params) ? (msg.params as PluginParam[]) : [],
      };
      for (const done of waiters ?? []) done(result);
      return;
    }
    if (t === 'param') {
      const key = Number(msg.key ?? msg.inst ?? 0);
      const req = Number(msg.req ?? 0);
      const done = req ? this.paramSets.get(req) : this.paramSetsByKey.get(key);
      if (req) this.paramSets.delete(req);
      if (this.paramSetsByKey.get(key) === done) this.paramSetsByKey.delete(key);
      done?.({
        ok: Boolean(msg.ok),
        id: Number(msg.id ?? 0),
        v: typeof msg.v === 'number' ? msg.v : undefined,
        deferred: Boolean(msg.deferred),
        error: msg.error ? String(msg.error) : undefined,
      });
      return;
    }
    if (t === 'editor') {
      const inst = Number(msg.key ?? msg.inst ?? 0);
      // A window the user closed is the moment a patch stops changing: take
      // the last sample now and stop watching it, or an instrument that had an
      // editor once would be sampled every few seconds for the whole session.
      // Keys outside the instrument range are insert editors, whose state is
      // the song's, not the plugin's.
      if (msg.closed && inst < 1000) {
        this.openInstEditors.delete(inst);
        if (this.connected) {
          this.stateWatch.add(inst);
          void this.mirrorState(inst);
        }
        return;
      }
      const done = this.editors.get(inst);
      this.editors.delete(inst);
      done?.({
        ok: Boolean(msg.ok),
        error: msg.error ? String(msg.error) : undefined,
        w: Number(msg.w ?? 0) || undefined,
        h: Number(msg.h ?? 0) || undefined,
        // The editor exists, but only an Intel host can draw it.
        intel: msg.intel ? true : undefined,
      });
      return;
    }
    if (t === 'state') {
      const req = Number(msg.req ?? 0);
      const get = this.stateGets.get(req);
      if (get) {
        this.stateGets.delete(req);
        get(String(msg.data ?? ''));
        return;
      }
      const set = this.stateSets.get(req);
      if (set) {
        this.stateSets.delete(req);
        set(Boolean(msg.ok));
      }
      return;
    }
    if (t === 'pos') {
      this.hostFrame = Number(msg.frame ?? 0);
      this.posAt = performance.now();
      // Audio blocks are the only proof the device is really running.
      this.posSeen = true;
      // The host's flag, not the page's, decides whether anything is playing.
      this.applyHostPlaying(Boolean(msg.playing));
      if (msg.loaded !== undefined) this.pluginsLoaded = Number(msg.loaded) || 0;
      const peaks = (msg.peaks as number[]) ?? [];
      // `masterPeak` is the final output after returns, the master fader and
      // the limiter. An older host has no field; fall back to the pre-master
      // track peaks only for that case, never for the new meter.
      const masterPeak = Number(msg.masterPeak);
      let master = Number.isFinite(masterPeak) ? masterPeak : 0;
      if (!Number.isFinite(masterPeak)) {
        for (const p of peaks) master = Math.max(master, p);
      }
      this.onMeters?.({ peaks: Float32Array.from(peaks), master });
    }
  }

  scan(): Promise<PluginInfo[]> {
    return new Promise((resolve) => {
      if (!this.ws || this.ws.readyState !== WebSocket.OPEN) {
        resolve(this.plugins);
        return;
      }
      this.scanResolve = resolve;
      this.lastAskAt = performance.now();
      this.post({ t: 'scan' });
      // The Windows host probed under Wine can take much longer: every VST2
      // DLL starts its own probe process, and the first run also wakes Wine.
      const waitMs = this.hostBackend === 'wine' ? 120000 : 4000;
      window.setTimeout(() => {
        if (this.scanResolve === resolve) {
          this.scanResolve = null;
          resolve(this.plugins);
        }
      }, waitMs);
    });
  }

  assign(inst: number, plugin: string, gain = 0.85, pan = 0.5): void {
    // The patch the host holds belongs to the plugin it was holding: a new one
    // starts from its own defaults, not from the last plugin's state. A patch
    // is sampled once the load lands, so an instrument that is assigned but
    // never opened still has something to restore.
    this.liveState.delete(inst);
    if (plugin) this.stateWatch.add(inst);
    else {
      this.stateWatch.delete(inst);
      this.openInstEditors.delete(inst);
    }
    this.post({ t: 'assign', inst, plugin, gain, pan });
  }

  /**
   * Bounce the whole song in the host: same engine as playback, but driven
   * faster than real time, so the file contains the AU/CLAP/VST3 instruments.
   */
  async renderSong(
    song: Song,
    onlyTrack?: number,
    options: { master?: number; keepSends?: boolean; keepTrackGain?: boolean } = {},
  ): Promise<Blob | null> {
    if (!(await this.connect())) return null;

    const seq = new Sequencer(song, 0, 0, this.sr, {
      loopSong: false,
      loopPattern: false,
    });
    const events: Record<string, unknown>[] = [];
    // The offline engine starts at its own default tempo; the song's base tempo
    // is a frame-stamped event so a bounce is not left at 120 BPM.
    events.push({ t: 'tempo', bpm: song.bpm, at: 0 });
    const anySolo = song.tracks.some((t) => t.solo);
    song.tracks.forEach((t, i) => {
      // A stem is one track alone, whatever the song's mutes and solos say.
      const on = onlyTrack === undefined ? trackAudible(t, anySolo) : i === onlyTrack;
      events.push({ t: 'trk', tr: i, on });
      // A freeze lifts the track fader out of the WAV: the frozen clip's lane
      // level then follows the source strip, instead of baking one setting.
      const gain = onlyTrack === undefined || options.keepTrackGain !== false ? t.gain : 1;
      events.push({ t: 'trkmix', trk: i, gain });
      events.push({ t: 'trackvoices', tr: i, voices: trackVoices(t) });
      events.push({ t: 'vca', tr: i, vca: t.vca ?? null });
      for (let ret = 0; ret < MAX_RETURN; ret++) {
        // A stem closes its sends; a freeze keeps them, because the frozen
        // track should sound the way it did before it was committed. The
        // source fader is lifted out of a freeze, so scale its post-fader
        // sends by the value that fader had at freeze time.
        const level = onlyTrack === undefined || options.keepSends
          ? (t.sends?.[ret] ?? 0) * (onlyTrack !== undefined && options.keepTrackGain === false ? t.gain : 1)
          : 0;
        events.push({ t: 'snd', tr: i, ret, level });
      }
    });
    // Audio lanes are channels above the song tracks; the bounce runs their
    // faders here just as playback does. A stem bounce leaves them out.
    (song.audioTracks ?? []).slice(0, 2).forEach((t, i) => {
      const source = t.freezeOf !== undefined ? song.tracks[t.freezeOf] : undefined;
      const on = onlyTrack === undefined && !t.mute && (!source || frozenLaneAudible(source, anySolo));
      events.push({ t: 'trk', tr: 18 + i, on });
      events.push({ t: 'trkmix', trk: 18 + i, gain: t.gain });
    });
    for (const [i, v] of (song.vcas ?? []).entries()) {
      events.push({ t: 'vcag', vca: i, gain: v.gain });
    }
    for (const [i, bus] of (song.returns ?? []).entries()) {
      events.push(returnMessage(i, bus));
    }
    // The modular audio graph, when the song has one, runs in the bounce too.
    {
      const routes = audioRouteEdges(song);
      events.push(routes === null ? { t: 'routes', on: false } : { t: 'routes', on: true, edges: routes });
    }
    // The bounce runs the same matrix as playback, from frame zero.
    song.instruments.forEach((inst, i) => {
      events.push({ t: 'mod', inst: i, mod: normalizeMod(inst.mod) });
      // The native source and Sound card are slot state, not note payloads, so
      // the bounce needs the same chain a live slot gets or line horizon would
      // disappear from the file.
      events.push({
        t: 'chain',
        inst: i,
        model: voiceModel(inst),
        amp: ampSpec(inst),
        smplfo: inst.smpLfo ?? null,
        vector: inst.vector ?? null,
      });
    });
    let last = 0;
    let bounceBpm = song.bpm;
    for (let ev = seq.next(); ev; ev = seq.next()) {
      if (ev.rowStart && ev.rowStart.bpm !== bounceBpm) {
        bounceBpm = ev.rowStart.bpm;
        events.push({ t: 'tempo', bpm: bounceBpm, at: ev.frame });
      }
      for (const m of ev.msgs) {
        const msg = this.translate(m, ev.frame);
        if (msg) events.push(msg);
      }
      last = ev.frame;
    }

    // The live patches are what the song sounds like right now, so ask for them
    // rather than trusting whatever the file had.
    const insts: Record<string, unknown>[] = [];
    for (let i = 0; i < song.instruments.length; i++) {
      const inst = song.instruments[i];
      if (!inst) continue;
      // A plugin that crashed the host before must not be loaded into the
      // bounce either: the render runs inside that same process.
      const plugin = inst.plugin && !this.crashedPlugins.has(inst.plugin) ? inst.plugin : '';
      const state = plugin ? await this.getState(i) : '';
      insts.push({ inst: i, plugin, gain: inst.gain, pan: inst.pan, state });
    }

    const seconds = Math.max(1, last / this.sr + 2.5);
    const req = this.reqSeq++;
    return new Promise<Blob | null>((resolve) => {
      this.wavParts.set(req, []);
      this.wavDone.set(req, resolve);
      this.post({
        t: 'render',
        req,
        seconds,
        master: options.master ?? song.masterGain,
        insts,
        events,
      });
      window.setTimeout(() => {
        if (this.wavDone.delete(req)) {
          this.wavParts.delete(req);
          this.onStatus?.('bounce timed out');
          resolve(null);
        }
      }, 180000);
    });
  }

  /**
   * Capture instrument `inst`'s plugin state as base64 ('' if unavailable).
   * `foreground` is false for the mirror's background sampling, which must not
   * make the host look busy to the silence watchdog.
   */
  getState(inst: number, timeoutMs = 4000, foreground = true, slot?: number): Promise<string> {
    return new Promise((resolve) => {
      if (!this.ws || this.ws.readyState !== WebSocket.OPEN) {
        resolve('');
        return;
      }
      const req = this.reqSeq++;
      this.stateGets.set(req, resolve);
      if (foreground) this.lastAskAt = performance.now();
      // `fx` names a chain insert instead of the instrument's own plugin.
      this.post(slot === undefined ? { t: 'getstate', inst, req } : { t: 'getstate', inst, req, fx: slot });
      window.setTimeout(() => {
        const r = this.stateGets.get(req);
        if (r) {
          this.stateGets.delete(req);
          r('');
        }
      }, timeoutMs);
    });
  }

  /** Apply base64 plugin state; resolves false when the plugin rejects it. */
  putState(inst: number, data: string, timeoutMs = 4000, slot?: number): Promise<boolean> {
    return new Promise((resolve) => {
      if (!this.ws || this.ws.readyState !== WebSocket.OPEN || !data) {
        resolve(false);
        return;
      }
      const req = this.reqSeq++;
      // What the host now holds is this patch, so the mirror has it without a
      // second round trip. An insert's patch is the song's, not the
      // instrument's, so it never enters the mirror.
      const done = (ok: boolean): void => {
        if (ok && slot === undefined) this.liveState.set(inst, data);
        resolve(ok);
      };
      this.stateSets.set(req, done);
      this.lastAskAt = performance.now();
      this.post(slot === undefined ? { t: 'setstate', inst, req, data } : { t: 'setstate', inst, req, data, fx: slot });
      window.setTimeout(() => {
        const r = this.stateSets.get(req);
        if (r) {
          this.stateSets.delete(req);
          r(false);
        }
      }, timeoutMs);
    });
  }

  setPluginGain(inst: number, gain: number, pan: number): void {
    this.post({ t: 'mix', inst, gain, pan });
  }

  /** One track's fader, which the host applies where it sums the track. */
  setMaster(gain: number): void {
    if (!this.connected) return;
    this.post({ t: 'master', v: Math.max(0, Math.min(1.4, gain)) });
  }

  setTrackMix(tr: number, gain: number): void {
    this.post({ t: 'trkmix', trk: tr, gain });
  }

  /**
   * How many notes one track sounds at once. The host keeps that many of the
   * track's voices and releases the oldest beyond it, which is what turns a
   * cell's chord into a chord instead of a stack of retriggers.
   */
  setTrackVoices(tr: number, voices: number): void {
    this.post({ t: 'trackvoices', tr, voices });
  }

  /**
   * An instrument's modulation matrix. The host applies it every block, so a
   * depth moved here is heard on the note that is already sounding — no
   * retrigger, no reload.
   */
  setMod(inst: number, mod: ModMatrix | undefined): void {
    this.post({ t: 'mod', inst, mod: normalizeMod(mod) });
  }

  /** One track's send into one return bus, post-fader. */
  setSend(tr: number, ret: number, level: number): void {
    this.post({ t: 'snd', tr, ret, level });
  }

  /** Put a track's fader under a VCA, or take it out with null. */
  setVca(tr: number, vca: number | null): void {
    this.post({ t: 'vca', tr, vca });
  }

  setVcaGain(vca: number, gain: number): void {
    this.post({ t: 'vcag', vca, gain });
  }

  /** A return bus's level, pan and filter, which the host runs over its sends. */
  setReturn(index: number, bus: ReturnBus): void {
    this.post(returnMessage(index, bus));
  }

  /** The modular audio graph, or null for the fixed mixer. */
  sendRoutes(song: Song): void {
    if (!this.connected) return;
    const edges = audioRouteEdges(song);
    this.post(edges === null ? { t: 'routes', on: false } : { t: 'routes', on: true, edges });
  }

  /** The song's tempo, one message for every instrument's transport ramp. */
  setTempo(bpm: number): void {
    if (!this.connected || !Number.isFinite(bpm)) return;
    const v = Math.max(20, Math.min(999, bpm));
    if (v === this.lastTempo) return;
    this.lastTempo = v;
    this.post({ t: 'tempo', bpm: v });
  }

  sendSongState(song: Song): void {
    // A running sequencer is pointed at the same song the editor now holds, so
    // an undo/load does not leave it playing the replaced object's curves and
    // row lengths. During ordinary edits this is the same object, so position
    // and loop state are untouched.
    this.seq?.retarget(song);
    this.lastSong = song;
    // The host re-pitches notes still in its queue whenever the tuning changes.
    this.post({
      t: 'tuning',
      rootHz: song.tuning.rootHz,
      periodCents: song.tuning.periodCents,
      divisions: song.tuning.divisions,
      steps: song.tuning.steps,
    });
    this.setTempo(song.bpm);
    this.post({ t: 'master', v: song.masterGain });
    song.instruments.forEach((inst, i) => {
      this.post({ t: 'mix', inst: i, gain: inst.gain, pan: inst.pan });
    });
    // Mute/solo are per track, so the host gates note events by track rather
    // than touching the instrument mix.
    const anySolo = song.tracks.some((t) => t.solo);
    song.tracks.forEach((t, i) => {
      this.setTrackAudible(i, trackAudible(t, anySolo));
    });
    // The faders, sends and VCAs are the song's, separate from the instrument
    // mix above, and so are the returns they feed.
    song.tracks.forEach((t, i) => {
      this.setTrackMix(i, t.gain);
      this.setTrackVoices(i, trackVoices(t));
      this.setVca(i, t.vca ?? null);
      for (let ret = 0; ret < MAX_RETURN; ret++) this.setSend(i, ret, t.sends?.[ret] ?? 0);
    });
    this.sendRoutes(song);
    // Audio lanes are channels above the song tracks, like the clip lane. Their
    // faders and mutes live on the lane, not on an instrument.
    (song.audioTracks ?? []).slice(0, 2).forEach((t, i) => {
      const tr = 18 + i;
      // A frozen lane follows the solo state of the track it came from.
      const source = t.freezeOf !== undefined ? song.tracks[t.freezeOf] : undefined;
      this.setTrackAudible(tr, !t.mute && (!source || frozenLaneAudible(source, anySolo)));
      this.setTrackMix(tr, t.gain);
    });
    for (const [i, v] of (song.vcas ?? []).entries()) this.setVcaGain(i, v.gain);
    for (const [i, bus] of (song.returns ?? []).entries()) this.setReturn(i, bus);
    // Every instrument's matrix, so a loaded song modulates the way it was saved.
    song.instruments.forEach((inst, i) => this.setMod(i, inst.mod));
    this.pushSamples(song);
  }

  /**
   * Hand the host every sample it does not already hold. The bank is compared by
   * object identity: a sample edit produces a new object, so the host is sent the
   * new audio, while an unchanged song costs nothing.
   */
  private pushSamples(song: Song): void {
    if (!this.connected) return;
    const bank = song.samples ?? {};
    for (const [id, s] of Object.entries(bank)) {
      if (this.sentSamples.get(id) === s || !s.pcm.length) continue;
      this.sentSamples.set(id, s);
      const ch = Math.min(2, Math.max(1, s.pcm.length));
      const frames = s.pcm[0]!.length;
      // Interleaved frames, which is the layout the host's sampler reads.
      let data = s.pcm[0]!;
      if (ch === 2) {
        data = new Float32Array(frames * 2);
        for (let i = 0; i < frames; i++) {
          data[i * 2] = s.pcm[0]![i] ?? 0;
          data[i * 2 + 1] = s.pcm[1]![i] ?? 0;
        }
      }
      this.post({ t: 'smp', id, rate: s.rate, ch, d: f32ToB64(data) });
    }
    for (const id of [...this.sentSamples.keys()]) if (!bank[id]) this.sentSamples.delete(id);
  }

  /**
   * The sample payload a note carries. The sequencer builds the same one for the
   * browser engine; an audition note has a frequency but no cell, so the nearest
   * zone is chosen the way the browser preview does.
   */
  private samplePayload(inst: Instrument, hz: number, vel = 1): { src: number; sample: unknown } {
    if (inst.source !== 'sample') return { src: 0, sample: null };
    const tuning = this.lastSong?.tuning;
    const vel127 = Math.round(Math.max(0, Math.min(1, vel)) * 127);
    const zone = tuning
      ? nearestZone(inst, degreeNearHz(tuning, hz), vel127)
      : (inst.zones?.[0] ?? null);
    if (!zone) return { src: 1, sample: null };
    const rootHz = tuning ? hzOf(tuning, zone.root) : hz;
    const win = zoneWindow(zone, this.lastSong?.samples?.[zone.sampleId]);
    const zoneIndex = inst.zones?.indexOf(zone) ?? -1;
    return {
      src: 1,
      sample: {
        id: zone.sampleId,
        ratio: zoneRatio(zone, hz, rootHz),
        gain: zoneGain(zone),
        start: win.start,
        end: win.end,
        loop: win.loop,
        loopStart: win.loopStart,
        loopEnd: win.loopEnd,
        ...(zone.ps ? { ps: zone.ps } : {}),
        ...(zoneIndex >= 0 ? { psKey: `zone:${zoneIndex}` } : {}),
      },
    };
  }

  setTrackAudible(track: number, on: boolean): void {
    this.post({ t: 'trk', tr: track, on });
  }

  /** A controller note, rendered by the host's instrument on that track now. */
  noteOn(hz: number, instIndex: number, inst: Instrument, vel: number): void {
    this.auditionInst = instIndex;
    const send = (): void => {
      this.post({
        t: 'on',
        inst: instIndex,
        trk: AUDITION_TRACK,
        hz,
        vel,
        filt: filterChain(inst, null, this.lastSong?.bpm ?? 96),
        ...this.samplePayload(inst, hz, vel),
        at: this.currentFrame(),
      });
    };
    if (this.connected) send();
    else void this.connect().then((ok) => {
      if (ok) send();
    });
  }

  noteOff(): void {
    if (!this.connected) return;
    this.post({ t: 'off', inst: this.auditionInst, trk: AUDITION_TRACK, at: this.currentFrame() });
  }

  /**
   * A chord from the wheel, held while the pointer rests on a shape. Each voice
   * takes its own audition track so the host keeps all of them sounding; the
   * same track would release the note before it.
   */
  chordOn(hzs: readonly number[], instIndex: number, inst: Instrument, vel: number): void {
    this.auditionInst = instIndex;
    const send = (): void => {
      hzs.slice(0, AUDITION_VOICES).forEach((hz, i) => {
        this.post({
          t: 'on',
          inst: instIndex,
          trk: AUDITION_TRACK + i,
          hz,
          vel,
          filt: filterChain(inst, null, this.lastSong?.bpm ?? 96),
          ...this.samplePayload(inst, hz, vel),
          at: this.currentFrame(),
        });
      });
    };
    if (this.connected) send();
    else void this.connect().then((ok) => {
      if (ok) send();
    });
  }

  chordOff(): void {
    if (!this.connected) return;
    for (let i = 0; i < AUDITION_VOICES; i++) {
      this.post({ t: 'off', inst: this.auditionInst, trk: AUDITION_TRACK + i, at: this.currentFrame() });
    }
  }

  /**
   * Play or retrigger one audition voice on its own track. The on-screen piano
   * keys hold a chord key by key, so releasing one key must leave the rest
   * sounding; each key owns one audition track.
   */
  voiceOn(voice: number, hz: number, instIndex: number, inst: Instrument, vel: number): void {
    const slot = Math.max(0, Math.min(AUDITION_VOICES - 1, Math.round(voice)));
    this.auditionInst = instIndex;
    const send = (): void => {
      this.pendingVoiceOn.delete(slot);
      this.post({
        t: 'on',
        inst: instIndex,
        trk: AUDITION_TRACK + slot,
        hz,
        vel,
        filt: filterChain(inst, null, this.lastSong?.bpm ?? 96),
        ...this.samplePayload(inst, hz, vel),
        at: this.currentFrame(),
      });
    };
    if (this.connected) {
      send();
    } else {
      // A key released before the host connects must not sound when it does.
      this.pendingVoiceOn.set(slot, instIndex);
      void this.connect().then((ok) => {
        if (ok && this.pendingVoiceOn.get(slot) === instIndex) send();
      });
    }
  }

  /** Release one audition voice and leave the others sounding. */
  voiceOff(voice: number, instIndex: number): void {
    const slot = Math.max(0, Math.min(AUDITION_VOICES - 1, Math.round(voice)));
    this.pendingVoiceOn.delete(slot);
    if (!this.connected) return;
    this.post({ t: 'off', inst: instIndex, trk: AUDITION_TRACK + slot, at: this.currentFrame() });
  }

  /**
   * A live edit of an instrument's insert chain. The host re-filters the notes
   * that instrument is already holding, so a knob move is heard on the note
   * that is sounding rather than only on the next one.
   */
  setChain(
    instIndex: number,
    chain: FilterChain | null,
    model?: VoiceModel,
    amp?: AmpSpec,
    smpLfo?: SmpLfo | null,
    vector?: VectorModel | null,
  ): void {
    if (!this.connected) return;
    const msg: Record<string, unknown> = { t: 'chain', inst: instIndex, filt: chain };
    // The oscillator travels with the chain: the host sets both on the slot, so
    // a song load or a waveform change reaches the notes the slot holds. No
    // model (a pad lane re-filtering) leaves the slot's voice as it was.
    if (model) msg.model = model;
    // The Sound card's envelope and filter go the same way, so its sliders are
    // heard on a held note instead of only on the next one.
    if (amp) msg.amp = amp;
    // The sample scan rides the same push, so a song load and a rate change reach
    // the notes the slot is holding. `null` is a still window.
    if (model) msg.smplfo = smpLfo ?? null;
    // A native Sternmull source replaces the Plaits voice. `null` is a source
    // turned off; `undefined` would mean the push has no opinion, which only a
    // caller that is not the instrument editor would send.
    if (vector !== undefined) msg.vector = vector;
    this.post(msg);
  }

  /**
   * A live PaulStretch edit for one zone or clip. The tag matches the notes
   * that source started, so the note or clip already sounding follows the new
   * settings and Freeze at once instead of waiting for the next note.
   */
  setPaulStretch(instIndex: number, key: string, ps: PaulStretch | null): void {
    if (!this.connected || !key) return;
    this.post({ t: 'ps', inst: instIndex, key, ps: ps ? normalisePaulStretch(ps) : null });
  }

  private currentFrame(): number {
    return this.hostFrame + ((performance.now() - this.posAt) * this.sr) / 1000;
  }

  private translate(m: Msg, at: number): Record<string, unknown> | null {
    // A cell's micro-time and an explicit gate travel on the message itself.
    // The row frame stays the fallback for every event that has no offset.
    const frame = Number(m.at ?? at);
    return toHostMessage(m, Number.isFinite(frame) ? frame : at);
  }

  async play(song: Song, order: number, row: number): Promise<boolean> {
    const ok = await this.connect();
    if (!ok) return false;
    this.halt();
    this.sendSongState(song);
    this.seq = new Sequencer(song, order, row, this.sr, {
      loopSong: song.loopSong,
      loopPattern: song.loopPattern,
    });
    this.rowQueue = [];
    this.post({ t: 'start' });
    this.hostFrame = -PREROLL_FRAMES;
    this.posAt = performance.now();
    this.playingSince = this.posAt;
    this.playing = true;
    this.armWatchdog();
    this.pump();
    this.timer = window.setInterval(() => this.pump(), 20);
    cancelAnimationFrame(this.raf);
    this.raf = requestAnimationFrame(this.followLoop);
    return true;
  }

  private pump = (): void => {
    if (!this.seq) return;
    const horizon = this.currentFrame() + this.sr * 0.25;
    let guard = 0;
    while (guard++ < 4000) {
      if (this.seq.frame >= horizon) break;
      const ev = this.seq.next();
      if (!ev) {
        this.stop();
        return;
      }
      for (const m of ev.msgs) {
        const t = this.translate(m, ev.frame);
        if (t) this.post(t);
      }
      if (ev.rowStart) this.rowQueue.push({ frame: ev.frame, ...ev.rowStart });
    }
  };

  private followLoop = (): void => {
    if (!this.playing) return;
    const now = this.currentFrame();
    while (this.rowQueue.length > 1 && this.rowQueue[1]!.frame <= now) this.rowQueue.shift();
    const cur = this.rowQueue[0];
    if (cur) {
      this.onRow?.(cur.order, cur.row);
      // A tempo-lane point changes the Drive ramp as the row it sits on is
      // reached; the base BPM was already sent with the song state.
      this.setTempo(cur.bpm);
    }
    this.raf = requestAnimationFrame(this.followLoop);
  };

  /**
   * The host's transport flag. `start` takes a moment to land, and preroll runs
   * before the first row, so a `false` that arrives right after it is the host
   * catching up rather than a refusal.
   */
  private applyHostPlaying(on: boolean): void {
    if (on || !this.playing) return;
    if (performance.now() - this.playingSince < HOST_START_GRACE_MS) return;
    // The host dropped the transport, or never picked it up: stop pumping at it
    // and report it, so the page cannot claim to be playing over silence.
    this.playing = false;
    this.halt();
    this.onHostStopped?.();
  }

  /** Whether a recent request means a quiet host is busy rather than wedged. */
  private hostBusy(): boolean {
    return performance.now() - this.lastAskAt < HOST_BUSY_MS;
  }

  /**
   * Is an editor request still open? A host opening a window does that work on
   * its AppKit thread, and a plugin's own first-run window can hold that thread
   * for as long as the user takes to answer it. While it is held the host sends
   * no `pos`, though it is alive and its audio is running: the silence watchdog
   * must not call that a wedge and stop the transport.
   */
  private editorOpening(): boolean {
    return this.editors.size > 0;
  }

  private armWatchdog(): void {
    this.disarmWatchdog();
    this.watchTimer = window.setInterval(this.watchdog, 250);
  }

  private disarmWatchdog(): void {
    if (this.watchTimer !== null) {
      clearInterval(this.watchTimer);
      this.watchTimer = null;
    }
  }

  /**
   * `pos` arrives every 35 ms, so a second and a half of silence on an open
   * socket means the host is not merely between blocks: its audio thread may be
   * blocked in a plugin while the connection still looks healthy. The close path
   * cannot see that, so it is watched here.
   */
  private watchdog = (): void => {
    if (!this.playing || !this.connected) return;
    if (this.hostBusy() || this.editorOpening()) return;
    if (performance.now() - this.posAt < POS_SILENCE_MS) return;
    this.playing = false;
    this.halt();
    // The host is not reading its socket; this is for the case where it wakes.
    this.post({ t: 'stop' });
    this.onHostSilent?.();
  };

  private halt(): void {
    this.disarmWatchdog();
    if (this.timer !== null) {
      clearInterval(this.timer);
      this.timer = null;
    }
    cancelAnimationFrame(this.raf);
    this.seq = null;
    this.rowQueue = [];
  }

  stop(): void {
    const wasPlaying = this.playing;
    this.playing = false;
    this.halt();
    this.post({ t: 'stop' });
    if (wasPlaying) this.onStop?.();
  }
}

/**
 * One sequencer message as the native host expects it. Pitch, vibrato and volume
 * carry the track as well as the instrument, because the sequencer's FX are per
 * track: sending only the instrument let one track's slide detune every note of
 * the same instrument. Messages the host cannot express return null.
 */
export function toHostMessage(m: Msg, at: number): Record<string, unknown> | null {
  const inst = Number(m.inst ?? 0);
  const trk = Number(m.tr ?? 0);
  switch (m.t) {
    case 'on':
      // `filt` is the instrument's insert chain, which the host's own synth runs
      // stage by stage; null when nothing in the chain reaches the audio path.
      // `src`/`sample` are the engine's own payload: 1 with a sample spec for a
      // sampled instrument, 0 with null for the oscillator.
      return {
        t: 'on',
        inst,
        trk,
        hz: m.hz,
        vel: m.vol,
        filt: noteFilter(m),
        src: noteSample(m).src,
        sample: noteSample(m).sample,
        ...(m.deg === undefined ? {} : { deg: m.deg }),
        ...(m.sampleRoot === undefined
          ? {}
          : { sampleRoot: m.sampleRoot, sampleTune: m.sampleTune }),
        gate: m.gate === undefined ? 0 : Number(m.gate),
        at,
      };
    case 'off':
    case 'cut':
      return {
        t: 'off',
        inst,
        trk,
        at,
        gate: m.gate === undefined ? 0 : Number(m.gate),
      };
    case 'pitch':
      return { t: 'bend', inst, trk, cents: m.cents, at };
    case 'vib':
      return { t: 'vib', inst, trk, speed: m.speed, depth: m.depth, at };
    case 'vol':
      return { t: 'vol', inst, trk, v: m.v, at };
    case 'pan':
      return { t: 'pan', inst, trk, v: m.v, at };
    // A step filter on an empty row: the host re-filters only this track's
    // sounding voices. The chain already carries the step stage at its head.
    case 'tfilt':
      return {
        t: 'tfilt',
        inst,
        trk: Number(m.trk ?? trk),
        filt: (m.filt as FilterChain | null | undefined) ?? null,
        at,
      };
    // A mixer lane on a row. The strip's own fader move goes out with no `at` and
    // lands at once; a curve carries its frame so the host moves the fader with
    // the notes instead of a pump horizon early.
    case 'gain':
      return { t: 'trkmix', trk, gain: m.v, at };
    case 'snd':
      return { t: 'snd', tr: trk, ret: Number(m.ret ?? 0), level: m.level, at };
    // A pad lane moving on a row: the host re-filters the notes that instrument
    // is holding, which is the same message a knob move sends.
    case 'filt':
      return { t: 'chain', inst, filt: (m.f as FilterChain | null | undefined) ?? null };
    // A sample window moving on a row: the host retargets the notes that
    // instrument is already holding, which is the whole point of the window being
    // a parameter rather than part of a note's launch.
    case 'win':
      return {
        t: 'win',
        inst,
        start: m.start,
        end: m.end,
        loop: m.loop,
        loopStart: m.loopStart,
        loopEnd: m.loopEnd,
        at,
      };
    default:
      return null;
  }
}

/** The sample the note names: `{src, sample}` off the engine's voice message. */
function noteSample(m: Msg): { src: number; sample: unknown } {
  const p = m.p as { src?: number; sample?: unknown } | undefined;
  return { src: Number(p?.src ?? 0), sample: p?.sample ?? null };
}

/** The note's insert chain as the message carries it, for the host. */
function noteFilter(m: Msg): FilterChain | null {
  const p = m.p as { filt?: FilterChain | null } | undefined;
  return p?.filt ?? null;
}
