// The reference video: one file, laid against the song's row clock.
//
// The picture is decoded by the webview. The audio host is still the master
// clock: the transport tells us which row is sounding, we turn that row into
// seconds, and the video follows. A file reference, not the bytes, travels in
// the project.

import { orderStartRow, type Song, type VideoTrack } from './song';
import { rowSeconds } from './timing';

export interface VideoHost {
  song(): Song;
  /** The absolute row the transport is sounding, or null when it is stopped. */
  playRow(): number | null;
  status(msg: string): void;
  /** Let the desktop shell serve this path through the asset protocol. */
  allowPath?(path: string): Promise<boolean>;
}

/** The URL a local video is read from in the desktop shell. */
export function videoAssetUrl(path: string): string {
  const internals = (
    globalThis as {
      __TAURI_INTERNALS__?: { convertFileSrc?: (path: string, protocol?: string) => string };
    }
  ).__TAURI_INTERNALS__;
  if (typeof internals?.convertFileSrc === 'function') {
    return internals.convertFileSrc(path, 'asset');
  }
  // macOS/Linux form. Windows uses http://asset.localhost/, but the desktop
  // shell also exposes convertFileSrc, which is the branch above.
  const clean = path.replace(/\\/g, '/').replace(/^\/+/, '');
  return `asset://localhost/${clean.split('/').map(encodeURIComponent).join('/')}`;
}

/** mm:ss.mmm, for the dock and the lane. */
export function videoClock(seconds: number): string {
  const s = Math.max(0, Number.isFinite(seconds) ? seconds : 0);
  const m = Math.floor(s / 60);
  const rest = s - m * 60;
  return `${String(m).padStart(2, '0')}:${rest.toFixed(3).padStart(6, '0')}`;
}

export class VideoSync {
  readonly el: HTMLVideoElement;
  /** The loaded file's duration, or 0 until metadata arrives. */
  duration = 0;
  ready = false;
  error: string | null = null;
  onState: (() => void) | null = null;
  onTime: ((time: number, duration: number) => void) | null = null;

  private track: VideoTrack | null = null;
  private sourceKey = '';
  private objectUrl: string | null = null;
  /** Where the transport is, and when that row landed. */
  private anchor: { row: number; at: number } | null = null;
  private transport = false;
  private previewTime = 0;
  private raf = 0;
  private playPending = false;
  private warned = false;
  /** Guards an async path grant against a path chosen after it. */
  private loadToken = 0;

  constructor(
    private host: VideoHost,
    el: HTMLVideoElement,
  ) {
    this.el = el;
    el.preload = 'metadata';
    el.addEventListener('loadedmetadata', () => {
      this.duration = Number.isFinite(el.duration) ? el.duration : 0;
      this.ready = true;
      this.error = null;
      if (!this.transport && this.previewTime === 0) {
        this.previewTime = this.timeAtAbs(0) ?? 0;
      }
      this.apply(this.transport);
      this.onState?.();
      this.onTime?.(el.currentTime, this.duration);
    });
    el.addEventListener('error', () => {
      // Clearing a source also empties it; only a source we meant to load can
      // report a missing or unsupported file.
      if (!this.sourceKey || (!el.getAttribute('src') && !el.currentSrc)) return;
      this.ready = false;
      this.duration = 0;
      this.error = 'Video could not be loaded — relink or choose another file';
      this.transport = false;
      this.cancelTick();
      this.onState?.();
    });
    el.addEventListener('play', () => this.onState?.());
    el.addEventListener('pause', () => this.onState?.());
    el.addEventListener('timeupdate', () => this.onTime?.(el.currentTime, this.duration));
    el.addEventListener('ended', () => {
      if (this.transport) this.apply(true);
    });
  }

  /** Follow the song's track, loading the file when the path changes. */
  setTrack(track: VideoTrack | null | undefined, force = false): void {
    this.track = track ?? null;
    if (!track) {
      this.clear();
      return;
    }
    this.el.muted = !track.audio;
    if (track.path && (force || track.path !== this.sourceKey)) {
      this.loadPath(track.path);
      return;
    }
    if (!track.path && !this.sourceKey.startsWith('file:')) {
      this.resetSource();
      this.error = 'Video path missing — relink';
      this.onState?.();
      return;
    }
    this.resync();
    this.onState?.();
  }

  /** A browser preview: the object URL lives for this session only. */
  loadFile(file: File): void {
    this.loadToken += 1;
    this.releaseObjectUrl();
    this.objectUrl = URL.createObjectURL(file);
    this.sourceKey = `file:${file.name}`;
    this.ready = false;
    this.duration = 0;
    this.error = null;
    this.previewTime = 0;
    this.anchor = null;
    this.warned = false;
    this.el.src = this.objectUrl;
    this.el.load();
    this.onState?.();
  }

  /** Play from an absolute transport position, before the first row lands. */
  startAt(order: number, row: number): void {
    const song = this.host.song();
    this.anchor = { row: orderStartRow(song, order) + row, at: performance.now() };
    this.transport = true;
    this.startTick();
    this.apply(true);
  }

  /** A row landed in the host: the transport's new anchor. */
  onRow(order: number, row: number): void {
    const song = this.host.song();
    this.anchor = { row: orderStartRow(song, order) + row, at: performance.now() };
    this.transport = true;
    this.startTick();
    this.apply(true);
  }

  /** Stopped: hold the frame that was showing, not a library poster. */
  stop(): void {
    this.transport = false;
    this.previewTime = this.el.currentTime;
    this.cancelTick();
    this.anchor = null;
    try {
      this.el.pause();
    } catch {
      // A source that was never loaded has nothing to pause.
    }
    this.onState?.();
  }

  /** Show the frame at a row while the transport is stopped. */
  showAt(order: number, row: number): void {
    if (this.transport) return;
    const song = this.host.song();
    this.previewTime = this.timeAtAbs(orderStartRow(song, order) + row) ?? 0;
    this.apply(false);
  }

  /** Re-apply after a trim or offset edit. */
  resync(): void {
    this.apply(this.transport);
    this.onTime?.(this.el.currentTime, this.duration);
  }

  clear(): void {
    this.transport = false;
    this.cancelTick();
    this.anchor = null;
    this.releaseObjectUrl();
    this.resetSource();
    this.onState?.();
  }

  private loadPath(path: string): void {
    const token = ++this.loadToken;
    this.releaseObjectUrl();
    this.sourceKey = path;
    this.ready = false;
    this.duration = 0;
    this.error = null;
    this.previewTime = 0;
    this.anchor = null;
    this.warned = false;
    this.onState?.();
    void this.allowAndLoad(path, token);
  }

  private async allowAndLoad(path: string, token: number): Promise<void> {
    let allowed = true;
    if (this.host.allowPath) {
      try {
        allowed = await this.host.allowPath(path);
      } catch {
        allowed = false;
      }
    }
    if (token !== this.loadToken) return;
    if (!allowed) {
      this.error = 'Video file could not be allowed — relink';
      this.onState?.();
      return;
    }
    this.el.src = videoAssetUrl(path);
    this.el.load();
    this.onState?.();
  }

  private resetSource(): void {
    this.loadToken += 1;
    this.sourceKey = '';
    this.ready = false;
    this.duration = 0;
    this.error = null;
    this.previewTime = 0;
    try {
      this.el.pause();
    } catch {
      // Nothing loaded.
    }
    this.el.removeAttribute('src');
    this.el.load();
  }

  private releaseObjectUrl(): void {
    if (this.objectUrl) {
      URL.revokeObjectURL(this.objectUrl);
      this.objectUrl = null;
    }
  }

  private timeAtAbs(abs: number): number | null {
    const track = this.track;
    if (!track) return null;
    // Follow the tempo lane row by row; a tempo change would otherwise drift
    // the picture away from the sound for the rest of the song.
    const song = this.host.song();
    let seconds = track.offset;
    for (let row = track.startRow; row < abs; row++) seconds += rowSeconds(song, row);
    return seconds;
  }

  /** Where the picture should be now, in seconds of the file. */
  private expected(): number | null {
    if (!this.anchor) {
      const abs = this.host.playRow();
      return abs === null ? this.previewTime : this.timeAtAbs(abs);
    }
    const base = this.timeAtAbs(this.anchor.row);
    if (base === null) return null;
    return base + (performance.now() - this.anchor.at) / 1000;
  }

  private apply(playing: boolean): void {
    if (!this.track || !this.ready) return;
    const raw = playing ? this.expected() : this.previewTime;
    if (raw === null) return;
    const duration = Number.isFinite(this.el.duration) ? this.el.duration : this.duration;
    if (duration <= 0) return;
    const target = Math.max(0, Math.min(duration, raw));
    this.el.muted = !this.track.audio;
    this.el.playbackRate = 1;

    // Before the clip starts and after it ends the picture holds, silent, at
    // the nearest frame; the audio keeps running underneath it.
    if (!playing || raw < 0 || raw >= duration) {
      if (!this.el.paused) this.el.pause();
      this.seek(target);
      return;
    }

    const drift = target - this.el.currentTime;
    if (this.el.ended || this.el.paused) {
      if (Math.abs(drift) > 0.05) this.seek(target);
      this.requestPlay();
    } else if (Math.abs(drift) > 0.15) {
      this.seek(target);
    }
  }

  private requestPlay(): void {
    if (this.playPending) return;
    this.playPending = true;
    void this.el
      .play()
      .then(() => {
        this.playPending = false;
      })
      .catch((err: unknown) => {
        this.playPending = false;
        // A seek can abort a play that is already in flight; that is not a
        // failure worth reporting.
        if (err instanceof DOMException && err.name === 'AbortError') return;
        if (this.warned) return;
        this.warned = true;
        this.host.status('The video could not start — press play again or check the file');
      });
  }

  private seek(seconds: number): void {
    try {
      if (Math.abs(this.el.currentTime - seconds) > 0.01) this.el.currentTime = seconds;
    } catch {
      // Metadata can disappear between the check and the seek.
    }
  }

  private startTick(): void {
    if (this.raf !== 0) return;
    const tick = (): void => {
      this.raf = 0;
      if (!this.transport) return;
      this.apply(true);
      this.onTime?.(this.el.currentTime, this.duration);
      this.raf = requestAnimationFrame(tick);
    };
    this.raf = requestAnimationFrame(tick);
  }

  private cancelTick(): void {
    if (this.raf !== 0) {
      cancelAnimationFrame(this.raf);
      this.raf = 0;
    }
  }
}
