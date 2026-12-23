// The linear view: the song as time, left to right.
//
// The pattern editor is the tracking half of the app — one row at a time, every
// column visible. This is the composition half: the order laid out as blocks you
// can see whole, an automation lane drawn from the curves the patterns already
// hold, and a clip lane for recorded audio placed against that arrangement.
//
// The two views are the same song. A block selected here is the order slot the
// pattern editor jumps to; a curve drawn here is the one the pattern lane edits;
// a clip added here is played by the sequencer on its own track.

import { orderStartRow, rowDuration, songRows, type Song } from './song';
import { AUTO_TARGETS, valueAt, type AutoTarget } from './automation';
import { videoClock } from './video';

export interface ArrangerHost {
  song(): Song;
  /** An order slot was picked: the pattern editor follows it. */
  select(order: number): void;
  /** The song changed: record it for undo and save it. */
  changed(label: string): void;
  /** Remove a clip. The host unfreezes its track first when the clip is frozen. */
  removeClip(index: number): void;
  status(msg: string): void;
  /** The absolute row the transport is on, or null when it is stopped. */
  playRow(): number | null;
  /** The instrument whose curves the lane draws. */
  focusInst(): number;
  /** What a double click in the clip lane places, or null for nothing. */
  clipSample(): string | null;
  /** The loaded video's duration, or 0 while it is unknown. */
  videoDuration(): number;
  /** Why the reference video is unavailable, or null when it is fine. */
  videoError(): string | null;
  /** Load or replace the reference video. */
  loadVideo(): void;
  /** Remove the reference video from the song. */
  removeVideo(): void;
}

const RULER = 20;
const VIDEO_H = 40;
const PATTERN_H = 52;
const CURVE_H = 68;
const CLIP_H = 64;
const TIMELINE_H = RULER + VIDEO_H + PATTERN_H + CURVE_H + CLIP_H + 8;
const GUTTER = 58;
const MIN_PPR = 0.35;
const MAX_PPR = 18;
const CLIP_ROWS = 16;
/** Vertical mode's fixed header and row-number gutter. Time runs down, so the
 *  lanes become columns across the remaining width. */
const V_HEADER = 20;
const V_GUTTER = 54;
const V_LANES = ['video', 'pattern', 'curve', 'clip'] as const;
type VLane = (typeof V_LANES)[number];

/** One block's colours, by pattern index, so the same pattern reads the same
 *  everywhere in the arrangement. */
const BLOCK_COLORS = [
  '#3d5a78',
  '#4b6a4f',
  '#6b4d6b',
  '#6d5a3c',
  '#3f6363',
  '#71503f',
  '#4a4f74',
  '#5d6440',
];

interface Hit {
  kind: 'video' | 'pattern' | 'clip' | 'empty';
  /** Order slot for a pattern block, clip index for a clip. */
  index: number;
  /** The order slot a pattern block sits in, for a clip. */
  order: number;
}

export class Arranger {
  private ctx: CanvasRenderingContext2D;
  /** Pixels per row: the zoom. */
  private ppr = 2.6;
  /** First row at the left edge. */
  private scroll = 0;
  /** Vertical mode's own scale and first row at the top. */
  private vppr = 6;
  private vscroll = 0;
  private vertical = false;
  /** True once the user has zoomed; a panel resize must not undo that. */
  private userZoom = false;
  private selectedOrder: number | null = null;
  private selectedClip: number | null = null;
  private selectedVideo = false;
  private drag: {
    kind: 'video' | 'pattern' | 'clip';
    index: number;
    startPos: number;
    fromRow: number;
    toRow: number;
    moved: boolean;
  } | null = null;
  private raf = 0;
  private visible = false;
  private readonly onPointerDown: (e: PointerEvent) => void;
  private readonly onPointerMove: (e: PointerEvent) => void;
  private readonly onPointerUp: (e: PointerEvent) => void;
  private readonly onWheel: (e: WheelEvent) => void;
  private readonly onDouble: (e: MouseEvent) => void;
  private readonly onKey: (e: KeyboardEvent) => void;
  private readonly onResize: () => void;
  private readonly ro: ResizeObserver | null = null;

  constructor(
    private canvas: HTMLCanvasElement,
    private host: ArrangerHost,
  ) {
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('arranger: no 2d context');
    this.ctx = ctx;
    this.onPointerDown = (e) => this.pointerDown(e);
    this.onPointerMove = (e) => this.pointerMove(e);
    this.onPointerUp = () => this.pointerUp();
    this.onWheel = (e) => this.wheel(e);
    this.onDouble = (e) => this.doubleClick(e);
    this.onKey = (e) => this.key(e);
    this.onResize = () => this.resize();
    canvas.addEventListener('pointerdown', this.onPointerDown);
    canvas.addEventListener('pointermove', this.onPointerMove);
    canvas.addEventListener('pointerup', this.onPointerUp);
    canvas.addEventListener('wheel', this.onWheel, { passive: false });
    canvas.addEventListener('dblclick', this.onDouble);
    canvas.addEventListener('keydown', this.onKey);
    window.addEventListener('resize', this.onResize);
    if (typeof ResizeObserver !== 'undefined' && canvas.parentElement) {
      this.ro = new ResizeObserver(() => this.resize());
      this.ro.observe(canvas.parentElement);
    }
    this.resize();
  }

  /* ------------------------------------------------------------- lifecycle */

  show(): void {
    this.visible = true;
    this.resize();
    this.fitIfUnseen();
    if (this.raf === 0) {
      const tick = (): void => {
        if (!this.visible) {
          this.raf = 0;
          return;
        }
        this.draw();
        this.raf = requestAnimationFrame(tick);
      };
      this.raf = requestAnimationFrame(tick);
    }
  }

  hide(): void {
    this.visible = false;
    if (this.raf !== 0) {
      cancelAnimationFrame(this.raf);
      this.raf = 0;
    }
  }

  get isShown(): boolean {
    return this.visible;
  }

  /** Re-read the song (an undo, a load): the next frame draws the new one. */
  invalidate(): void {
    if (this.visible) this.draw();
  }

  setZoom(mult: number): void {
    this.zoomTo((this.vertical ? this.vppr : this.ppr) * mult);
  }

  /** The arranger's time axis: left to right, or down. */
  setOrientation(vertical: boolean): void {
    if (this.vertical === vertical) return;
    this.vertical = vertical;
    this.scroll = 0;
    this.vscroll = 0;
    this.resize();
    this.fit();
    this.draw();
  }

  get isVertical(): boolean {
    return this.vertical;
  }

  dispose(): void {
    this.ro?.disconnect();
    window.removeEventListener('resize', this.onResize);
    this.canvas.removeEventListener('pointerdown', this.onPointerDown);
    this.canvas.removeEventListener('pointermove', this.onPointerMove);
    this.canvas.removeEventListener('pointerup', this.onPointerUp);
    this.canvas.removeEventListener('wheel', this.onWheel);
    this.canvas.removeEventListener('dblclick', this.onDouble);
    this.canvas.removeEventListener('keydown', this.onKey);
    if (this.raf !== 0) cancelAnimationFrame(this.raf);
    this.raf = 0;
  }

  fit(): void {
    const song = this.host.song();
    const rows = Math.max(1, songRows(song));
    if (this.vertical) {
      const height = Math.max(1, this.canvas.clientHeight - V_HEADER - 12);
      this.vppr = Math.max(MIN_PPR, Math.min(MAX_PPR, height / rows));
      this.vscroll = 0;
    } else {
      const width = Math.max(1, this.canvas.clientWidth - GUTTER - 12);
      this.ppr = Math.max(MIN_PPR, Math.min(MAX_PPR, width / rows));
      this.scroll = 0;
    }
    this.userZoom = false;
    this.draw();
  }

  private fitIfUnseen(): void {
    const song = this.host.song();
    const rows = songRows(song);
    const visibleRows = this.vertical
      ? (this.canvas.clientHeight - V_HEADER) / this.vppr
      : (this.canvas.clientWidth - GUTTER) / this.ppr;
    if (rows > 0 && visibleRows > rows * 1.5) this.fit();
  }

  private zoomTo(ppr: number): void {
    const vertical = this.vertical;
    const mid = vertical ? this.vRowAt(this.canvas.clientHeight / 2) : this.rowAt(this.canvas.clientWidth / 2);
    if (vertical) this.vppr = Math.max(MIN_PPR, Math.min(MAX_PPR, ppr));
    else this.ppr = Math.max(MIN_PPR, Math.min(MAX_PPR, ppr));
    this.userZoom = true;
    // Keep the row under the playhead (or the middle) in place.
    const at = this.host.playRow() ?? mid;
    if (vertical) {
      this.vscroll = Math.max(0, at - (this.canvas.clientHeight - V_HEADER) / 2 / this.vppr);
    } else {
      this.scroll = Math.max(0, at - (this.canvas.clientWidth - GUTTER) / 2 / this.ppr);
    }
    this.draw();
  }

  private resize(): void {
    const dpr = window.devicePixelRatio || 1;
    const w = Math.max(320, this.canvas.clientWidth);
    const h = this.vertical
      ? Math.max(240, this.canvas.parentElement?.clientHeight ?? 0)
      : TIMELINE_H;
    if (this.canvas.width !== Math.round(w * dpr) || this.canvas.height !== Math.round(h * dpr)) {
      this.canvas.width = Math.round(w * dpr);
      this.canvas.height = Math.round(h * dpr);
      this.canvas.style.height = `${h}px`;
    }
    if (this.vertical) this.canvas.style.alignSelf = 'stretch';
    else this.canvas.style.removeProperty('align-self');
    this.ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    if (!this.visible) return;
    if (this.vertical && !this.userZoom) this.fit();
    else this.draw();
  }

  /* ---------------------------------------------------------------- layout */

  private laneY(lane: 'video' | 'pattern' | 'curve' | 'clip'): number {
    if (lane === 'video') return RULER;
    if (lane === 'pattern') return RULER + VIDEO_H;
    if (lane === 'curve') return RULER + VIDEO_H + PATTERN_H;
    return RULER + VIDEO_H + PATTERN_H + CURVE_H;
  }

  /** How many rows the video covers at the song's current tempo. */
  private videoRows(song: Song): number {
    const duration = this.host.videoDuration();
    return duration > 0 ? Math.max(1, duration / rowDuration(song)) : 64;
  }

  private rowAt(x: number): number {
    return this.scroll + Math.max(0, x - GUTTER) / this.ppr;
  }

  private xOf(row: number): number {
    return GUTTER + (row - this.scroll) * this.ppr;
  }

  private vRowAt(y: number): number {
    return this.vscroll + Math.max(0, y - V_HEADER) / this.vppr;
  }

  private vYOf(row: number): number {
    return V_HEADER + (row - this.vscroll) * this.vppr;
  }

  private vLaneWidth(): number {
    return Math.max(1, (this.canvas.clientWidth - V_GUTTER) / V_LANES.length);
  }

  private vLaneLeft(lane: VLane): number {
    return V_GUTTER + V_LANES.indexOf(lane) * this.vLaneWidth();
  }

  private vLaneAt(x: number): VLane | null {
    if (x < V_GUTTER) return null;
    const i = Math.floor((x - V_GUTTER) / this.vLaneWidth());
    return V_LANES[i] ?? null;
  }

  /* ------------------------------------------------------------------ draw */

  draw(): void {
    if (this.vertical) {
      this.drawVertical();
      return;
    }
    const song = this.host.song();
    const ctx = this.ctx;
    const w = this.canvas.clientWidth;
    const h = TIMELINE_H;
    ctx.clearRect(0, 0, w, h);
    const css = getComputedStyle(document.documentElement);
    const v = (name: string, fallback: string): string =>
      css.getPropertyValue(name).trim() || fallback;
    const bg = v('--pat-bg', '#161616');
    const line = v('--pat-row4', '#292929');
    const strong = v('--pat-row16', '#2f2f2f');
    const fg = v('--pat-note', '#c8c8c8');
    const dim = v('--pat-num', '#949494');
    const play = v('--pat-play-bg', '#994000');
    ctx.fillStyle = bg;
    ctx.fillRect(0, 0, w, h);

    const total = Math.max(1, songRows(song));
    const visibleRows = (w - GUTTER) / this.ppr;

    // The lane grid: a line every four rows, a heavier one every sixteen (a bar
    // at four rows per beat), and the ruler above them.
    const firstRow = Math.floor(this.scroll / 4) * 4;
    const lastRow = Math.min(total + 64, this.scroll + visibleRows + 4);
    for (let row = firstRow; row <= lastRow; row += 4) {
      const x = Math.round(this.xOf(row)) + 0.5;
      if (x < GUTTER - 1 || x > w) continue;
      const bar = row % 16 === 0;
      ctx.strokeStyle = bar ? strong : line;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(x, RULER);
      ctx.lineTo(x, h);
      ctx.stroke();
      if (bar) {
        ctx.fillStyle = dim;
        ctx.font = '10px ui-monospace, monospace';
        ctx.fillText(String(row / 16 + 1), x + 3, RULER - 6);
      }
    }

    // Ruler line and the lane separators.
    ctx.strokeStyle = strong;
    ctx.beginPath();
    ctx.moveTo(0, RULER + 0.5);
    ctx.lineTo(w, RULER + 0.5);
    ctx.stroke();
    for (const lane of ['pattern', 'curve', 'clip'] as const) {
      const y = Math.round(this.laneY(lane)) + 0.5;
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.lineTo(w, y);
      ctx.stroke();
    }

    this.drawVideo(song, fg, dim);
    this.drawPatterns(song, fg, dim);
    this.drawCurves(song, fg);
    this.drawClips(song, fg, dim);

    // Lane names, in the gutter.
    ctx.fillStyle = dim;
    ctx.font = '10px ui-monospace, monospace';
    ctx.fillText('video', 6, this.laneY('video') + 14);
    ctx.fillText('patterns', 6, this.laneY('pattern') + 14);
    ctx.fillText('automation', 6, this.laneY('curve') + 14);
    ctx.fillText(`${song.audioTracks?.length ?? 1} clip lanes`, 6, this.laneY('clip') + 14);

    // The playhead, over everything.
    const at = this.host.playRow();
    if (at !== null) {
      const x = Math.round(this.xOf(at)) + 0.5;
      ctx.strokeStyle = play;
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.moveTo(x, RULER);
      ctx.lineTo(x, h);
      ctx.stroke();
    }
  }

  private drawVideo(song: Song, fg: string, dim: string): void {
    const ctx = this.ctx;
    const y0 = this.laneY('video') + 4;
    const h = VIDEO_H - 8;
    const video = song.video;
    if (!video) {
      ctx.fillStyle = dim;
      ctx.font = '10px ui-monospace, monospace';
      ctx.fillText('double-click to load a reference video', GUTTER + 6, y0 + h / 2 + 3);
      return;
    }
    const rows = this.videoRows(song);
    const x = this.xOf(video.startRow);
    const w = Math.max(8, rows * this.ppr);
    if (x + w < GUTTER || x > this.canvas.clientWidth) return;
    const left = Math.max(GUTTER, x);
    const right = Math.min(this.canvas.clientWidth, x + w);
    ctx.fillStyle = '#35546b';
    ctx.globalAlpha = this.selectedVideo ? 1 : 0.82;
    ctx.fillRect(left, y0, Math.max(1, right - left), h);
    ctx.globalAlpha = 1;
    ctx.strokeStyle = this.selectedVideo ? fg : dim;
    ctx.lineWidth = this.selectedVideo ? 2 : 1;
    ctx.strokeRect(left + 0.5, y0 + 0.5, Math.max(1, right - left - 1), h - 1);
    if (right - left > 24) {
      ctx.fillStyle = fg;
      ctx.font = '10px ui-monospace, monospace';
      ctx.save();
      ctx.beginPath();
      ctx.rect(left, y0, right - left, h);
      ctx.clip();
      ctx.fillText(video.name || 'Video', left + 4, y0 + 14);
      ctx.fillStyle = dim;
      const length = this.host.videoDuration();
      const error = this.host.videoError();
      ctx.fillText(
        `${error ? 'missing — relink' : length > 0 ? videoClock(length) : 'loading…'} · ${video.startRow}r`,
        left + 4,
        y0 + 26,
      );
      ctx.restore();
    }
  }

  private drawPatterns(song: Song, fg: string, dim: string): void {
    const ctx = this.ctx;
    const y0 = this.laneY('pattern') + 4;
    const h = PATTERN_H - 8;
    song.order.forEach((patternIndex, order) => {
      const pattern = song.patterns[patternIndex];
      const start = orderStartRow(song, order);
      const rows = Math.max(1, pattern?.lines ?? 64);
      const x = this.xOf(start);
      const w = rows * this.ppr - 1;
      if (x + w < GUTTER || x > this.canvas.clientWidth) return;
      const color = BLOCK_COLORS[patternIndex % BLOCK_COLORS.length]!;
      ctx.fillStyle = color;
      ctx.globalAlpha = this.selectedOrder === order ? 1 : 0.78;
      const left = Math.max(GUTTER, x);
      const right = Math.min(this.canvas.clientWidth, x + w);
      ctx.fillRect(left, y0, Math.max(1, right - left), h);
      ctx.globalAlpha = 1;
      if (this.selectedOrder === order) {
        ctx.strokeStyle = fg;
        ctx.lineWidth = 2;
        ctx.strokeRect(left + 1, y0 + 1, Math.max(1, right - left - 2), h - 2);
      }
      if (right - left > 26) {
        ctx.fillStyle = fg;
        ctx.font = '11px ui-monospace, monospace';
        const label = `${String(patternIndex).padStart(2, '0')} ${pattern?.name ?? ''}`;
        ctx.save();
        ctx.beginPath();
        ctx.rect(left + 3, y0, right - left - 6, h);
        ctx.clip();
        ctx.fillText(label, left + 5, y0 + 15);
        ctx.fillStyle = dim;
        ctx.font = '9px ui-monospace, monospace';
        ctx.fillText(`${rows}r · #${order}`, left + 5, y0 + 30);
        ctx.restore();
      }
    });
  }

  private drawCurves(song: Song, fg: string): void {
    const ctx = this.ctx;
    const inst = this.host.focusInst();
    const y0 = this.laneY('curve') + 6;
    const h = CURVE_H - 12;
    // Every lane the instrument has, in order, each a colour of its own; the
    // zero of the plot is the value 0, the top is 1, which is the same 0..1 the
    // automation editor draws.
    const lanes: AutoTarget[] = AUTO_TARGETS.map((t) => t.id);
    let any = false;
    song.order.forEach((patternIndex, order) => {
      const pattern = song.patterns[patternIndex];
      if (!pattern?.automation) return;
      const start = orderStartRow(song, order);
      const rows = Math.max(1, pattern.lines ?? 64);
      for (const curve of pattern.automation) {
        if (curve.inst !== inst) continue;
        const lane = lanes.indexOf(curve.target);
        if (lane < 0) continue;
        any = true;
        ctx.strokeStyle = `hsl(${(lane * 47) % 360} 62% 62%)`;
        ctx.lineWidth = 1.5;
        ctx.beginPath();
        let drawing = false;
        for (let r = 0; r < rows; r++) {
          const v = valueAt(curve, r);
          // A curve with no point here leaves a gap rather than a line to zero.
          if (v === null) {
            drawing = false;
            continue;
          }
          const x = this.xOf(start + r);
          const y = y0 + h - Math.max(0, Math.min(1, v)) * h;
          if (!drawing) ctx.moveTo(x, y);
          else ctx.lineTo(x, y);
          drawing = true;
        }
        ctx.stroke();
      }
    });
    if (!any) {
      ctx.fillStyle = fg;
      ctx.globalAlpha = 0.5;
      ctx.font = '10px ui-monospace, monospace';
      ctx.fillText(
        `no automation for ${song.instruments[inst]?.name ?? `instrument ${inst}`}`,
        GUTTER + 6,
        y0 + h / 2,
      );
      ctx.globalAlpha = 1;
    }
  }

  private drawClips(song: Song, fg: string, dim: string): void {
    const ctx = this.ctx;
    const laneCount = Math.max(1, song.audioTracks?.length ?? 1);
    const y0 = this.laneY('clip') + 4;
    const laneH = (CLIP_H - 8) / laneCount;
    const clips = song.clips ?? [];
    if (clips.length === 0) {
      ctx.fillStyle = dim;
      ctx.font = '10px ui-monospace, monospace';
      ctx.fillText('double-click to place a clip of the current instrument’s sample', GUTTER + 6, y0 + laneH / 2);
      return;
    }
    // One lane per audio seqtrack: a clip's `track` also chooses the row it is
    // drawn on, so overlapping lanes are visible at a glance.
    for (let lane = 0; lane < laneCount; lane++) {
      const y = y0 + lane * laneH;
      ctx.fillStyle = dim;
      ctx.font = '9px ui-monospace, monospace';
      ctx.fillText(String(lane + 1), GUTTER - 12, y + 12);
      ctx.strokeStyle = dim;
      ctx.globalAlpha = 0.4;
      ctx.beginPath();
      ctx.moveTo(GUTTER, y + laneH - 0.5);
      ctx.lineTo(this.canvas.clientWidth, y + laneH - 0.5);
      ctx.stroke();
      ctx.globalAlpha = 1;
    }
    clips.forEach((clip, i) => {
      const x = this.xOf(clip.row);
      const w = Math.max(3, clip.rows * this.ppr);
      if (x + w < GUTTER || x > this.canvas.clientWidth) return;
      const lane = Math.max(0, Math.min(laneCount - 1, Math.round(clip.track ?? 0)));
      const y = y0 + lane * laneH;
      const h = laneH - 2;
      const left = Math.max(GUTTER, x);
      const right = Math.min(this.canvas.clientWidth, x + w);
      ctx.fillStyle = lane === 0 ? '#7a5b3a' : '#5b6a7a';
      ctx.globalAlpha = this.selectedClip === i ? 1 : 0.8;
      ctx.fillRect(left, y, Math.max(1, right - left), h);
      ctx.globalAlpha = 1;
      ctx.strokeStyle = this.selectedClip === i ? fg : dim;
      ctx.lineWidth = this.selectedClip === i ? 2 : 1;
      ctx.strokeRect(left + 0.5, y + 0.5, Math.max(1, right - left - 1), h - 1);
      // Fade ramps: a rising line for fade-in and a falling line for fade-out,
      // so the shaping set in Studio is visible on the clip itself.
      const fin = Math.min(clip.rows, Math.max(0, clip.fadeIn ?? 0, clip.crossfade ?? 0));
      const fout = Math.min(clip.rows, Math.max(0, clip.fadeOut ?? 0, clip.crossfade ?? 0));
      if (fin > 0 || fout > 0) {
        ctx.save();
        ctx.beginPath();
        ctx.rect(left, y, Math.max(1, right - left), h);
        ctx.clip();
        ctx.strokeStyle = fg;
        ctx.globalAlpha = 0.7;
        ctx.lineWidth = 1;
        ctx.beginPath();
        if (fin > 0) {
          ctx.moveTo(x, y + h);
          ctx.lineTo(x + fin * this.ppr, y);
        }
        if (fout > 0) {
          ctx.moveTo(x + w - fout * this.ppr, y);
          ctx.lineTo(x + w, y + h);
        }
        ctx.stroke();
        ctx.restore();
      }
      if (right - left > 20) {
        ctx.fillStyle = fg;
        ctx.font = '10px ui-monospace, monospace';
        ctx.save();
        ctx.beginPath();
        ctx.rect(left, y, right - left, h);
        ctx.clip();
        ctx.fillText(song.samples?.[clip.sampleId]?.name ?? clip.sampleId, left + 4, y + 12);
        if (h >= 22) {
          ctx.fillStyle = dim;
          ctx.fillText(`${(clip.gain * 100).toFixed(0)}% · ${clip.rows}r`, left + 4, y + 23);
        }
        ctx.restore();
      }
    });
  }

  /* ------------------------------------------------------- vertical drawing */

  /**
   * The same arrangement, time down: four lane columns, the order stacked from
   * the top, and the video and clips drawn against their rows. This is a view
   * of one song, not a second arrangement, so every gesture has the same effect
   * it has horizontally.
   */
  private drawVertical(): void {
    const song = this.host.song();
    const ctx = this.ctx;
    const w = this.canvas.clientWidth;
    const h = this.canvas.clientHeight;
    if (w === 0 || h === 0) return;
    const css = getComputedStyle(document.documentElement);
    const v = (name: string, fallback: string): string =>
      css.getPropertyValue(name).trim() || fallback;
    const bg = v('--pat-bg', '#161616');
    const line = v('--pat-row4', '#292929');
    const strong = v('--pat-row16', '#2f2f2f');
    const fg = v('--pat-note', '#c8c8c8');
    const dim = v('--pat-num', '#949494');
    const play = v('--pat-play-bg', '#994000');
    ctx.fillStyle = bg;
    ctx.fillRect(0, 0, w, h);

    const total = Math.max(1, songRows(song));
    const lastRow = this.vscroll + (h - V_HEADER) / this.vppr + 4;
    const firstRow = Math.max(0, Math.floor(this.vscroll / 4) * 4);
    for (let row = firstRow; row <= Math.min(total + 64, lastRow); row += 4) {
      const y = Math.round(this.vYOf(row)) + 0.5;
      if (y < V_HEADER || y > h) continue;
      const bar = row % 16 === 0;
      ctx.strokeStyle = bar ? strong : line;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(V_GUTTER, y);
      ctx.lineTo(w, y);
      ctx.stroke();
      ctx.fillStyle = dim;
      ctx.font = '10px ui-monospace, monospace';
      ctx.fillText(String(row).padStart(3, ' '), 4, y - 3);
      if (bar) {
        ctx.fillStyle = fg;
        ctx.fillText(String(row / 16 + 1), 30, y - 3);
      }
    }

    // The header names the columns; the gutter is the row ruler.
    ctx.fillStyle = '#1d1d1d';
    ctx.fillRect(0, 0, w, V_HEADER);
    ctx.strokeStyle = strong;
    ctx.beginPath();
    ctx.moveTo(0, V_HEADER + 0.5);
    ctx.lineTo(w, V_HEADER + 0.5);
    ctx.stroke();
    ctx.fillStyle = dim;
    ctx.font = '10px ui-monospace, monospace';
    for (const lane of V_LANES) {
      const left = this.vLaneLeft(lane);
      ctx.strokeStyle = strong;
      ctx.beginPath();
      ctx.moveTo(Math.round(left) + 0.5, 0);
      ctx.lineTo(Math.round(left) + 0.5, h);
      ctx.stroke();
      ctx.fillStyle = dim;
      ctx.fillText(
        lane === 'pattern' ? 'patterns' : lane === 'curve' ? 'automation' : lane,
        left + 6,
        14,
      );
    }
    ctx.strokeStyle = strong;
    ctx.beginPath();
    ctx.moveTo(V_GUTTER + 0.5, 0);
    ctx.lineTo(V_GUTTER + 0.5, h);
    ctx.stroke();

    this.drawVideoVertical(song, fg, dim);
    this.drawPatternsVertical(song, fg, dim);
    this.drawCurvesVertical(song, fg);
    this.drawClipsVertical(song, fg, dim);

    const at = this.host.playRow();
    if (at !== null) {
      const y = Math.round(this.vYOf(at)) + 0.5;
      ctx.strokeStyle = play;
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.moveTo(V_GUTTER, y);
      ctx.lineTo(w, y);
      ctx.stroke();
    }
  }

  private drawVideoVertical(song: Song, fg: string, dim: string): void {
    const ctx = this.ctx;
    const x0 = this.vLaneLeft('video') + 4;
    const w = this.vLaneWidth() - 8;
    const video = song.video;
    if (!video) {
      ctx.fillStyle = dim;
      ctx.font = '10px ui-monospace, monospace';
      ctx.fillText('double-click to load', x0, V_HEADER + 18);
      return;
    }
    const y = this.vYOf(video.startRow);
    const h = Math.max(5, this.videoRows(song) * this.vppr);
    ctx.fillStyle = '#35546b';
    ctx.globalAlpha = this.selectedVideo ? 1 : 0.82;
    ctx.fillRect(x0, y, w, h);
    ctx.globalAlpha = 1;
    ctx.strokeStyle = this.selectedVideo ? fg : dim;
    ctx.lineWidth = this.selectedVideo ? 2 : 1;
    ctx.strokeRect(x0 + 0.5, y + 0.5, Math.max(1, w - 1), Math.max(1, h - 1));
    if (h > 14) {
      ctx.fillStyle = fg;
      ctx.font = '10px ui-monospace, monospace';
      ctx.save();
      ctx.beginPath();
      ctx.rect(x0, y, w, h);
      ctx.clip();
      ctx.fillText(video.name || 'Video', x0 + 4, y + 13);
      ctx.fillStyle = dim;
      const length = this.host.videoDuration();
      const error = this.host.videoError();
      ctx.fillText(
        `${error ? 'missing' : length > 0 ? videoClock(length) : 'loading…'} · ${video.startRow}r`,
        x0 + 4,
        y + 25,
      );
      ctx.restore();
    }
  }

  private drawPatternsVertical(song: Song, fg: string, dim: string): void {
    const ctx = this.ctx;
    const x0 = this.vLaneLeft('pattern') + 4;
    const w = this.vLaneWidth() - 8;
    song.order.forEach((patternIndex, order) => {
      const pattern = song.patterns[patternIndex];
      const start = orderStartRow(song, order);
      const rows = Math.max(1, pattern?.lines ?? 64);
      const y = this.vYOf(start);
      const h = Math.max(4, rows * this.vppr - 1);
      const color = BLOCK_COLORS[patternIndex % BLOCK_COLORS.length]!;
      ctx.fillStyle = color;
      ctx.globalAlpha = this.selectedOrder === order ? 1 : 0.78;
      ctx.fillRect(x0, y, w, h);
      ctx.globalAlpha = 1;
      if (this.selectedOrder === order) {
        ctx.strokeStyle = fg;
        ctx.lineWidth = 2;
        ctx.strokeRect(x0 + 1, y + 1, Math.max(1, w - 2), Math.max(1, h - 2));
      }
      if (h > 16) {
        ctx.fillStyle = fg;
        ctx.font = '11px ui-monospace, monospace';
        ctx.save();
        ctx.beginPath();
        ctx.rect(x0, y, w, h);
        ctx.clip();
        ctx.fillText(`${String(patternIndex).padStart(2, '0')} ${pattern?.name ?? ''}`, x0 + 4, y + 14);
        ctx.fillStyle = dim;
        ctx.font = '9px ui-monospace, monospace';
        ctx.fillText(`${rows}r · #${order}`, x0 + 4, y + 27);
        ctx.restore();
      }
    });
  }

  private drawCurvesVertical(song: Song, fg: string): void {
    const ctx = this.ctx;
    const inst = this.host.focusInst();
    const x0 = this.vLaneLeft('curve') + 7;
    const w = this.vLaneWidth() - 14;
    // The empty-state sentence is longer than a narrow lane. Clip the whole
    // column rather than letting it run into the clip lane beside it.
    ctx.save();
    ctx.beginPath();
    ctx.rect(this.vLaneLeft('curve'), V_HEADER, this.vLaneWidth(), this.canvas.clientHeight - V_HEADER);
    ctx.clip();
    const lanes: AutoTarget[] = AUTO_TARGETS.map((t) => t.id);
    let any = false;
    song.order.forEach((patternIndex, order) => {
      const pattern = song.patterns[patternIndex];
      if (!pattern?.automation) return;
      const start = orderStartRow(song, order);
      const rows = Math.max(1, pattern.lines ?? 64);
      for (const curve of pattern.automation) {
        if (curve.inst !== inst) continue;
        const lane = lanes.indexOf(curve.target);
        if (lane < 0) continue;
        any = true;
        ctx.strokeStyle = `hsl(${(lane * 47) % 360} 62% 62%)`;
        ctx.lineWidth = 1.5;
        ctx.beginPath();
        let drawing = false;
        for (let r = 0; r < rows; r++) {
          const value = valueAt(curve, r);
          if (value === null) {
            drawing = false;
            continue;
          }
          const y = this.vYOf(start + r);
          const x = x0 + Math.max(0, Math.min(1, value)) * w;
          if (!drawing) ctx.moveTo(x, y);
          else ctx.lineTo(x, y);
          drawing = true;
        }
        ctx.stroke();
      }
    });
    if (!any) {
      ctx.fillStyle = fg;
      ctx.globalAlpha = 0.5;
      ctx.font = '10px ui-monospace, monospace';
      ctx.fillText(
        `no automation for ${song.instruments[inst]?.name ?? `instrument ${inst}`}`,
        x0,
        V_HEADER + 18,
      );
      ctx.globalAlpha = 1;
    }
    ctx.restore();
  }

  private drawClipsVertical(song: Song, fg: string, dim: string): void {
    const ctx = this.ctx;
    const laneCount = Math.max(1, song.audioTracks?.length ?? 1);
    const x0 = this.vLaneLeft('clip') + 4;
    const w = this.vLaneWidth() - 8;
    const laneW = w / laneCount;
    const clips = song.clips ?? [];
    if (clips.length === 0) {
      ctx.fillStyle = dim;
      ctx.font = '10px ui-monospace, monospace';
      ctx.fillText('double-click to place a clip', x0, V_HEADER + 18);
      return;
    }
    for (let lane = 0; lane < laneCount; lane++) {
      ctx.fillStyle = dim;
      ctx.font = '9px ui-monospace, monospace';
      ctx.fillText(String(lane + 1), x0 + lane * laneW + 2, V_HEADER + 12);
    }
    clips.forEach((clip, i) => {
      const lane = Math.max(0, Math.min(laneCount - 1, Math.round(clip.track ?? 0)));
      const x = x0 + lane * laneW;
      const ww = Math.max(3, laneW - 2);
      const y = this.vYOf(clip.row);
      const h = Math.max(4, clip.rows * this.vppr);
      ctx.fillStyle = lane === 0 ? '#7a5b3a' : '#5b6a7a';
      ctx.globalAlpha = this.selectedClip === i ? 1 : 0.8;
      ctx.fillRect(x, y, ww, h);
      ctx.globalAlpha = 1;
      ctx.strokeStyle = this.selectedClip === i ? fg : dim;
      ctx.lineWidth = this.selectedClip === i ? 2 : 1;
      ctx.strokeRect(x + 0.5, y + 0.5, Math.max(1, ww - 1), Math.max(1, h - 1));
      const finV = Math.min(clip.rows, Math.max(0, clip.fadeIn ?? 0, clip.crossfade ?? 0));
      const foutV = Math.min(clip.rows, Math.max(0, clip.fadeOut ?? 0, clip.crossfade ?? 0));
      if ((finV > 0 || foutV > 0) && h > 4) {
        ctx.save();
        ctx.beginPath();
        ctx.rect(x, y, ww, h);
        ctx.clip();
        ctx.strokeStyle = fg;
        ctx.globalAlpha = 0.7;
        ctx.lineWidth = 1;
        ctx.beginPath();
        if (finV > 0) {
          ctx.moveTo(x, y);
          ctx.lineTo(x + ww, y + finV * this.vppr);
        }
        if (foutV > 0) {
          ctx.moveTo(x, y + h - foutV * this.vppr);
          ctx.lineTo(x + ww, y + h);
        }
        ctx.stroke();
        ctx.restore();
      }
      if (h > 14) {
        ctx.fillStyle = fg;
        ctx.font = '10px ui-monospace, monospace';
        ctx.save();
        ctx.beginPath();
        ctx.rect(x, y, ww, h);
        ctx.clip();
        ctx.fillText(song.samples?.[clip.sampleId]?.name ?? clip.sampleId, x + 4, y + 14);
        ctx.fillStyle = dim;
        ctx.fillText(`${(clip.gain * 100).toFixed(0)}% · ${clip.rows}r`, x + 4, y + 26);
        ctx.restore();
      }
    });
  }

  private vHit(x: number, y: number): Hit | null {
    const song = this.host.song();
    if (y < V_HEADER) return null;
    const lane = this.vLaneAt(x);
    if (!lane) return null;
    const row = this.vRowAt(y);
    if (lane === 'video') {
      const video = song.video;
      if (video && row >= video.startRow && row < video.startRow + this.videoRows(song)) {
        return { kind: 'video', index: 0, order: 0 };
      }
      return null;
    }
    if (lane === 'clip') {
      const clips = song.clips ?? [];
      for (let i = 0; i < clips.length; i++) {
        const c = clips[i]!;
        if (row >= c.row && row < c.row + Math.max(1, c.rows)) {
          return { kind: 'clip', index: i, order: 0 };
        }
      }
      return null;
    }
    if (lane === 'pattern') {
      for (let order = 0; order < song.order.length; order++) {
        const pat = song.patterns[song.order[order]!];
        const start = orderStartRow(song, order);
        const rows = Math.max(1, pat?.lines ?? 64);
        if (row >= start && row < start + rows) return { kind: 'pattern', index: order, order };
      }
      return { kind: 'empty', index: -1, order: song.order.length };
    }
    return null;
  }

  /* ------------------------------------------------------------ interaction */

  private hit(x: number, y: number): Hit | null {
    if (this.vertical) return this.vHit(x, y);
    const song = this.host.song();
    if (y >= this.laneY('video') && y <= this.laneY('video') + VIDEO_H) {
      const video = song.video;
      if (!video) return null;
      const row = this.rowAt(x);
      if (row >= video.startRow && row < video.startRow + this.videoRows(song)) {
        return { kind: 'video', index: 0, order: 0 };
      }
      return null;
    }
    if (y < this.laneY('pattern') || y > this.laneY('pattern') + PATTERN_H) {
      if (y >= this.laneY('clip') && y <= this.laneY('clip') + CLIP_H) {
        const row = this.rowAt(x);
        const clips = song.clips ?? [];
        for (let i = 0; i < clips.length; i++) {
          const c = clips[i]!;
          if (row >= c.row && row < c.row + Math.max(1, c.rows)) return { kind: 'clip', index: i, order: 0 };
        }
      }
      return null;
    }
    const row = this.rowAt(x);
    for (let order = 0; order < song.order.length; order++) {
      const pat = song.patterns[song.order[order]!];
      const start = orderStartRow(song, order);
      const rows = Math.max(1, pat?.lines ?? 64);
      if (row >= start && row < start + rows) return { kind: 'pattern', index: order, order };
    }
    return { kind: 'empty', index: -1, order: song.order.length };
  }

  private pointerDown(e: PointerEvent): void {
    const rect = this.canvas.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    if (this.vertical) {
      this.verticalPointerDown(e, x, y);
      return;
    }
    this.canvas.focus();
    if (y < RULER) {
      // The ruler selects the order slot under the pointer, which is the
      // quickest way to jump the pattern editor.
      const row = this.rowAt(x);
      const song = this.host.song();
      for (let order = 0; order < song.order.length; order++) {
        const pat = song.patterns[song.order[order]!];
        const start = orderStartRow(song, order);
        const rows = Math.max(1, pat?.lines ?? 64);
        if (row >= start && row < start + rows) {
          this.selectedOrder = order;
          this.selectedVideo = false;
          this.selectedClip = null;
          this.host.select(order);
          break;
        }
      }
      this.draw();
      return;
    }
    const hit = this.hit(x, y);
    if (!hit) return;
    if (hit.kind === 'video') {
      const video = this.host.song().video;
      if (!video) return;
      if (e.altKey) {
        this.host.removeVideo();
        this.selectedVideo = false;
        return;
      }
      this.selectedVideo = true;
      this.selectedOrder = null;
      this.selectedClip = null;
      this.drag = {
        kind: 'video',
        index: 0,
        startPos: x,
        fromRow: video.startRow,
        toRow: video.startRow,
        moved: false,
      };
    } else if (hit.kind === 'pattern') {
      this.selectedOrder = hit.index;
      this.selectedClip = null;
      this.selectedVideo = false;
      this.host.select(hit.index);
      this.drag = {
        kind: 'pattern',
        index: hit.index,
        startPos: x,
        fromRow: orderStartRow(this.host.song(), hit.index),
        toRow: orderStartRow(this.host.song(), hit.index),
        moved: false,
      };
      if (e.altKey) {
        // Alt-click removes the slot, the same gesture the pattern view uses to
        // clear a cell.
        this.removeOrder(hit.index);
        this.drag = null;
        return;
      }
    } else if (hit.kind === 'clip') {
      this.selectedClip = hit.index;
      this.selectedOrder = null;
      this.selectedVideo = false;
      const clip = (this.host.song().clips ?? [])[hit.index];
      if (!clip) return;
      if (e.altKey) {
        this.selectedClip = null;
        this.host.removeClip(hit.index);
        this.draw();
        return;
      }
      this.drag = {
        kind: 'clip',
        index: hit.index,
        startPos: x,
        fromRow: clip.row,
        toRow: clip.row,
        moved: false,
      };
    } else {
      // Empty pattern lane: clear the selection, so a stray click is harmless.
      this.selectedOrder = null;
      this.selectedVideo = false;
      this.draw();
    }
  }

  private verticalPointerDown(e: PointerEvent, x: number, y: number): void {
    this.canvas.focus();
    if (y < V_HEADER) return;
    if (x < V_GUTTER) {
      // The row gutter selects the order slot under the pointer, the same as
      // the horizontal ruler.
      const row = this.vRowAt(y);
      const song = this.host.song();
      for (let order = 0; order < song.order.length; order++) {
        const pat = song.patterns[song.order[order]!];
        const start = orderStartRow(song, order);
        const rows = Math.max(1, pat?.lines ?? 64);
        if (row >= start && row < start + rows) {
          this.selectedOrder = order;
          this.selectedVideo = false;
          this.selectedClip = null;
          this.host.select(order);
          break;
        }
      }
      this.draw();
      return;
    }
    const hit = this.vHit(x, y);
    if (!hit) return;
    if (hit.kind === 'video') {
      const video = this.host.song().video;
      if (!video) return;
      if (e.altKey) {
        this.host.removeVideo();
        this.selectedVideo = false;
        return;
      }
      this.selectedVideo = true;
      this.selectedOrder = null;
      this.selectedClip = null;
      this.drag = {
        kind: 'video',
        index: 0,
        startPos: y,
        fromRow: video.startRow,
        toRow: video.startRow,
        moved: false,
      };
    } else if (hit.kind === 'pattern') {
      this.selectedOrder = hit.index;
      this.selectedClip = null;
      this.selectedVideo = false;
      this.host.select(hit.index);
      this.drag = {
        kind: 'pattern',
        index: hit.index,
        startPos: y,
        fromRow: orderStartRow(this.host.song(), hit.index),
        toRow: orderStartRow(this.host.song(), hit.index),
        moved: false,
      };
      if (e.altKey) {
        this.removeOrder(hit.index);
        this.drag = null;
        return;
      }
    } else if (hit.kind === 'clip') {
      this.selectedClip = hit.index;
      this.selectedOrder = null;
      this.selectedVideo = false;
      const clip = (this.host.song().clips ?? [])[hit.index];
      if (!clip) return;
      if (e.altKey) {
        this.selectedClip = null;
        this.host.removeClip(hit.index);
        this.draw();
        return;
      }
      this.drag = {
        kind: 'clip',
        index: hit.index,
        startPos: y,
        fromRow: clip.row,
        toRow: clip.row,
        moved: false,
      };
    } else {
      this.selectedOrder = null;
      this.selectedVideo = false;
      this.selectedClip = null;
      this.draw();
    }
  }

  private pointerMove(e: PointerEvent): void {
    if (!this.drag) return;
    const rect = this.canvas.getBoundingClientRect();
    const pos = this.vertical ? e.clientY - rect.top : e.clientX - rect.left;
    const delta = pos - this.drag.startPos;
    if (Math.abs(delta) > 3) this.drag.moved = true;
    const rows = Math.round(delta / (this.vertical ? this.vppr : this.ppr));
    this.drag.toRow = Math.max(0, this.drag.fromRow + rows);
  }

  private pointerUp(): void {
    const drag = this.drag;
    this.drag = null;
    if (!drag || !drag.moved) {
      this.draw();
      return;
    }
    const song = this.host.song();
    if (drag.kind === 'video') {
      const video = song.video;
      if (!video) return;
      video.startRow = Math.max(0, Math.round(drag.toRow / 4) * 4);
      this.host.changed('move video clip');
      this.draw();
      return;
    }
    if (drag.kind === 'pattern') {
      // Vertical position is the order slot; the block was dragged by rows, so
      // the target slot is the one under its new start row. Removing the block
      // first shifts every later insertion point left by one.
      const target = this.slotAtRow(drag.toRow);
      if (target === null || target === drag.index) {
        this.draw();
        return;
      }
      const [moved] = song.order.splice(drag.index, 1);
      if (moved === undefined) return;
      const insertAt = Math.min(target > drag.index ? target - 1 : target, song.order.length);
      song.order.splice(insertAt, 0, moved);
      this.selectedOrder = Math.min(insertAt, song.order.length - 1);
      this.host.select(this.selectedOrder);
      this.host.changed('move pattern in order');
    } else {
      const clip = (song.clips ?? [])[drag.index];
      if (!clip) return;
      clip.row = Math.max(0, Math.round(drag.toRow / 4) * 4);
      this.host.changed('move clip');
    }
    this.draw();
  }

  private doubleClick(e: MouseEvent): void {
    const rect = this.canvas.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    const song = this.host.song();
    if (this.vertical) {
      this.verticalDoubleClick(x, y, song);
      return;
    }
    if (y >= this.laneY('video') && y <= this.laneY('video') + VIDEO_H) {
      this.host.loadVideo();
      return;
    }
    if (y >= this.laneY('clip') && y <= this.laneY('clip') + CLIP_H) {
      const sampleId = this.host.clipSample();
      if (!sampleId) {
        this.host.status('No sample to place: give the instrument a zone first');
        return;
      }
      const row = Math.max(0, Math.round(this.rowAt(x) / 4) * 4);
      const laneCount = Math.max(1, song.audioTracks?.length ?? 1);
      const lane = Math.max(
        0,
        Math.min(laneCount - 1, Math.floor((y - this.laneY('clip')) / (CLIP_H / laneCount))),
      );
      song.clips = song.clips ?? [];
      song.clips.push({ sampleId, row, rows: CLIP_ROWS, gain: 0.9, track: lane });
      this.selectedClip = song.clips.length - 1;
      this.host.changed('add clip');
      this.draw();
      return;
    }
    if (y < RULER || y > this.laneY('pattern') + PATTERN_H) return;
    const hit = this.hit(x, y);
    if (hit && hit.kind !== 'empty') return;
    // Past the end of the order, a double-click appends a block of the pattern
    // the cursor's slot holds, which is how a song is grown here.
    const last = song.order[song.order.length - 1] ?? 0;
    song.order.push(last);
    this.selectedOrder = song.order.length - 1;
    this.host.select(this.selectedOrder);
    this.host.changed('append pattern to order');
    // Fit the new end into the view; an append that lands off-screen reads as
    // a no-op until the user happens to press 0.
    this.fit();
  }

  private verticalDoubleClick(x: number, y: number, song: Song): void {
    if (y < V_HEADER) return;
    const lane = this.vLaneAt(x);
    if (!lane) return;
    const row = Math.max(0, Math.round(this.vRowAt(y) / 4) * 4);
    if (lane === 'video') {
      this.host.loadVideo();
      return;
    }
    if (lane === 'clip') {
      const sampleId = this.host.clipSample();
      if (!sampleId) {
        this.host.status('No sample to place: give the instrument a zone first');
        return;
      }
      const laneCount = Math.max(1, song.audioTracks?.length ?? 1);
      const audioLane = Math.max(
        0,
        Math.min(laneCount - 1, Math.floor((x - this.vLaneLeft('clip')) / (this.vLaneWidth() / laneCount))),
      );
      song.clips = song.clips ?? [];
      song.clips.push({ sampleId, row, rows: CLIP_ROWS, gain: 0.9, track: audioLane });
      this.selectedClip = song.clips.length - 1;
      this.host.changed('add clip');
      this.draw();
      return;
    }
    if (lane !== 'pattern') return;
    const hit = this.vHit(x, y);
    if (hit && hit.kind !== 'empty') return;
    const last = song.order[song.order.length - 1] ?? 0;
    song.order.push(last);
    this.selectedOrder = song.order.length - 1;
    this.host.select(this.selectedOrder);
    this.host.changed('append pattern to order');
    // The new block starts at the old end of the song, which may be below the
    // current scroll. Fit it into view so the append is visible immediately.
    this.fit();
  }

  private key(e: KeyboardEvent): void {
    if (e.key === 'Delete' || e.key === 'Backspace') {
      if (this.selectedVideo) {
        this.selectedVideo = false;
        this.host.removeVideo();
        this.draw();
        e.preventDefault();
        return;
      }
      if (this.selectedClip !== null) {
        const clips = this.host.song().clips ?? [];
        if (this.selectedClip < clips.length) {
          const index = this.selectedClip;
          this.selectedClip = null;
          this.host.removeClip(index);
          this.draw();
        }
        e.preventDefault();
      }
    } else if (e.key === '+' || e.key === '=') {
      this.setZoom(1.25);
      e.preventDefault();
    } else if (e.key === '-' || e.key === '_') {
      this.setZoom(1 / 1.25);
      e.preventDefault();
    } else if (e.key === '0') {
      this.fit();
      e.preventDefault();
    }
  }

  private wheel(e: WheelEvent): void {
    e.preventDefault();
    if (this.vertical) {
      if (e.ctrlKey || e.metaKey) {
        const before = this.vRowAt(e.offsetY);
        this.vppr = Math.max(MIN_PPR, Math.min(MAX_PPR, this.vppr * (e.deltaY < 0 ? 1.15 : 1 / 1.15)));
        this.userZoom = true;
        this.vscroll = Math.max(0, before - (e.offsetY - V_HEADER) / this.vppr);
      } else {
        const step = (e.shiftKey ? 8 : 2) * (e.deltaY > 0 ? 1 : -1);
        this.vscroll = Math.max(0, this.vscroll + step);
      }
      this.draw();
      return;
    }
    if (e.ctrlKey || e.metaKey) {
      const before = this.rowAt(e.offsetX);
      this.ppr = Math.max(MIN_PPR, Math.min(MAX_PPR, this.ppr * (e.deltaY < 0 ? 1.15 : 1 / 1.15)));
      this.userZoom = true;
      // Zoom around the pointer, so the row under it stays put.
      this.scroll = Math.max(0, before - (e.offsetX - GUTTER) / this.ppr);
    } else {
      const step = (e.shiftKey ? 8 : 2) / this.ppr;
      this.scroll = Math.max(0, this.scroll + e.deltaY * step * this.ppr * 0.4);
    }
    this.draw();
  }

  /** The order slot whose block covers `row`, or the slot to insert at. */
  private slotAtRow(row: number): number | null {
    const song = this.host.song();
    if (row < 0) return 0;
    for (let order = 0; order < song.order.length; order++) {
      const pat = song.patterns[song.order[order]!];
      const start = orderStartRow(song, order);
      const rows = Math.max(1, pat?.lines ?? 64);
      if (row < start + rows) return order;
    }
    return song.order.length;
  }

  private removeOrder(order: number): void {
    const song = this.host.song();
    if (song.order.length <= 1) {
      this.host.status('The order needs at least one slot');
      return;
    }
    song.order.splice(order, 1);
    this.selectedOrder = Math.min(order, song.order.length - 1);
    this.host.select(this.selectedOrder);
    this.host.changed('remove pattern from order');
    this.draw();
  }
}
