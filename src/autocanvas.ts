// Every automation curve in the project, on one timeline.
//
// The pattern view draws one lane at a time, for one pattern, because that is
// what a tracker row is. This is the other reading of the same data: the whole
// order left to right, every lane the song holds stacked in one 0..1 plot, so a
// sweep can be seen against the arrangement it belongs to. Each lane is a
// (owner, target) pair — an instrument's curve, or a track's fader and sends —
// and a curve is stored per pattern, so a lane is drawn span by span and breaks
// where a pattern has no point for it.
//
// Every lane in this app is a 0..1 number by design, which is what lets them
// share one vertical axis: cutoff, pad axes, faders, sends and the sample
// window are all fractions, and only the readout turns them back into Hz or
// percent.
//
// It is also the editor for the curve in focus: drag a point, double-click to
// add one, Alt-click to remove it. The other lanes stay visible but untouchable,
// so a drag can never land on the wrong curve.

import {
  AUTO_TARGETS,
  cutoffOf,
  curveFor,
  isTrackTarget,
  pruneAutomation,
  resOf,
  valueAt,
  type AutoCurve,
  type AutoPoint,
  type AutoTarget,
} from './automation';
import type { Pattern, Song } from './song';
import { patternPalette } from './theme';

export interface AutoCanvasHost {
  /** The song as it stands; read on every draw, so an undo shows up too. */
  song(): Song;
  /** A point moved: the host commits it, so it undoes and saves. */
  changed(): void;
  status(msg: string): void;
}

/** One pattern's place in the order, in absolute rows from the top. */
interface Span {
  order: number;
  pattern: Pattern;
  start: number;
  rows: number;
}

/** A curve's identity: whose it is, and what it moves. */
interface Lane {
  key: string;
  inst: number;
  target: AutoTarget;
  label: string;
  color: string;
  visible: boolean;
}

const TARGET_LABEL = new Map<string, string>(AUTO_TARGETS.map((t) => [t.id, t.label]));

/** The order, flattened into row spans. */
function spansOf(song: Song): Span[] {
  const out: Span[] = [];
  let at = 0;
  song.order.forEach((index) => {
    const pattern = song.patterns[index];
    if (!pattern) return;
    const rows = Math.max(1, pattern.lines || 64);
    out.push({ order: out.length, pattern, start: at, rows });
    at += rows;
  });
  return out;
}

/** The curve a lane holds in one span, or undefined when it has none there. */
function curveIn(span: Span, lane: Lane): AutoCurve | undefined {
  return span.pattern.automation?.find((c) => c.inst === lane.inst && c.target === lane.target);
}

/** A lane's 0..1 value in words a reader of that lane expects. */
function valueText(target: AutoTarget, v: number): string {
  if (target === 'cutoff' || target === 'fcut') return `${Math.round(cutoffOf(v))} Hz`;
  if (target === 'fres') return `${Math.round(resOf(v) * 100)}%`;
  return `${Math.round(v * 100)}%`;
}

const MIN_PX_PER_ROW = 0.6;
const MAX_PX_PER_ROW = 44;
const HEADER = 22;
const RULER = 14;
const AXIS = 40;

export class AutoCanvas {
  private root: HTMLElement | null = null;
  private canvas: HTMLCanvasElement | null = null;
  private list: HTMLElement | null = null;
  private readout: HTMLElement | null = null;
  private zoomLabel: HTMLElement | null = null;
  private lanes: Lane[] = [];
  private focusKey: string | null = null;
  /** Rows from the left edge, and how wide a row is drawn. */
  private x0 = 0;
  private pxPerRow = 6;
  private hoverRow: number | null = null;
  private drag:
    | { kind: 'pan'; x: number; x0: number }
    | { kind: 'point'; x: number; x0: number; curve: AutoCurve; point: AutoPoint; span: Span }
    | null = null;
  private resize: ResizeObserver | null = null;

  constructor(private host: AutoCanvasHost) {}

  get open(): boolean {
    return this.root !== null;
  }

  show(): void {
    if (this.root) {
      this.collect();
      this.render();
      return;
    }
    const modal = document.createElement('div');
    modal.className = 'modal auto-canvas-modal';
    const box = document.createElement('div');
    box.className = 'modal-box auto-canvas-box';

    const head = document.createElement('div');
    head.className = 'auto-head';
    const title = document.createElement('h2');
    title.textContent = 'Automation';
    const fit = document.createElement('button');
    fit.className = 'preset';
    fit.textContent = 'Fit';
    fit.title = 'Show the whole order at once';
    fit.onclick = () => this.fit();
    const zoom = document.createElement('span');
    zoom.className = 'dim auto-zoom';
    const close = document.createElement('button');
    close.className = 'modal-close';
    close.textContent = '×';
    close.onclick = () => this.close();
    head.append(title, fit, zoom, close);

    const body = document.createElement('div');
    body.className = 'auto-body';
    const list = document.createElement('div');
    list.className = 'auto-lanes';
    const canvas = document.createElement('canvas');
    canvas.className = 'auto-plot';
    const readout = document.createElement('div');
    readout.className = 'auto-readout dim';
    const plot = document.createElement('div');
    plot.className = 'auto-plot-wrap';
    plot.append(canvas, readout);
    body.append(list, plot);

    box.append(head, body);
    modal.appendChild(box);
    modal.addEventListener('mousedown', (e) => {
      if (e.target === modal) this.close();
    });
    document.body.appendChild(modal);

    this.root = modal;
    this.canvas = canvas;
    this.list = list;
    this.readout = readout;
    this.zoomLabel = zoom;

    canvas.addEventListener('wheel', (e) => this.onWheel(e), { passive: false });
    canvas.addEventListener('pointerdown', (e) => this.onDown(e));
    canvas.addEventListener('pointermove', (e) => this.onMove(e));
    canvas.addEventListener('pointerup', (e) => this.onUp(e));
    canvas.addEventListener('pointerleave', () => this.onLeave());
    canvas.addEventListener('dblclick', (e) => this.onDouble(e));
    canvas.addEventListener('contextmenu', (e) => e.preventDefault());

    this.resize = new ResizeObserver(() => this.render());
    this.resize.observe(plot);

    this.collect();
    this.fit();
    this.render();
    document.addEventListener('keydown', this.onKey);
  }

  close(): void {
    this.resize?.disconnect();
    this.resize = null;
    document.removeEventListener('keydown', this.onKey);
    this.root?.remove();
    this.root = null;
    this.canvas = null;
    this.list = null;
    this.readout = null;
    this.zoomLabel = null;
    this.drag = null;
  }

  private onKey = (e: KeyboardEvent): void => {
    if (e.key === 'Escape') this.close();
  };

  /* ------------------------------------------------------------ the lanes */

  /** Every (owner, target) pair the song holds a point for, in a stable order. */
  private collect(): void {
    const song = this.host.song();
    const seen = new Map<string, Lane>();
    for (const pattern of song.patterns) {
      for (const curve of pattern.automation ?? []) {
        if (curve.points.length === 0) continue;
        const key = `${curve.inst}:${curve.target}`;
        if (seen.has(key)) continue;
        const target = curve.target;
        const track = isTrackTarget(target);
        const owner = track
          ? song.tracks[curve.inst]?.name ?? `Track ${curve.inst + 1}`
          : song.instruments[curve.inst]?.name ?? `Instrument ${curve.inst + 1}`;
        seen.set(key, {
          key,
          inst: curve.inst,
          target,
          label: `${owner} · ${TARGET_LABEL.get(target) ?? target}`,
          color: '',
          visible: true,
        });
      }
    }
    const lanes = [...seen.values()];
    // Hues are spread by the golden angle, so neighbouring lanes never look
    // alike however many of them a project holds.
    lanes.forEach((lane, i) => {
      lane.color = `hsl(${Math.round((i * 137.5) % 360)} 65% 62%)`;
    });
    // Keep each lane's own on/off and focus across a redraw, so editing a point
    // does not reopen the panel with everything showing.
    for (const lane of lanes) {
      const before = this.lanes.find((l) => l.key === lane.key);
      if (before) lane.visible = before.visible;
    }
    this.lanes = lanes;
    if (!lanes.some((l) => l.key === this.focusKey)) this.focusKey = lanes[0]?.key ?? null;
    this.renderList();
  }

  private renderList(): void {
    const list = this.list;
    if (!list) return;
    list.replaceChildren();
    if (this.lanes.length === 0) {
      const empty = document.createElement('div');
      empty.className = 'dim auto-empty';
      empty.textContent =
        'No automation yet. Pick a lane in the Auto menu under the pattern and click in its strip; it appears here, over the whole order.';
      list.appendChild(empty);
      return;
    }
    for (const lane of this.lanes) {
      const row = document.createElement('div');
      row.className = 'auto-lane' + (lane.key === this.focusKey ? ' focused' : '');
      row.title = 'Click to edit this curve; the tick box hides it';
      row.onclick = () => {
        this.focusKey = lane.key;
        this.renderList();
        this.render();
      };
      const box = document.createElement('input');
      box.type = 'checkbox';
      box.checked = lane.visible;
      box.onclick = (e) => {
        e.stopPropagation();
        lane.visible = box.checked;
        this.render();
      };
      const swatch = document.createElement('span');
      swatch.className = 'auto-swatch';
      swatch.style.background = lane.color;
      const name = document.createElement('span');
      name.className = 'auto-lane-name';
      name.textContent = lane.label;
      row.append(box, swatch, name);
      list.appendChild(row);
    }
  }

  /* ------------------------------------------------------------- geometry */

  private spans(): Span[] {
    return spansOf(this.host.song());
  }

  private totalRows(): number {
    const spans = this.spans();
    return spans.length ? spans[spans.length - 1]!.start + spans[spans.length - 1]!.rows : 0;
  }

  private plotWidth(): number {
    const c = this.canvas;
    if (!c) return 1;
    return Math.max(1, c.clientWidth - AXIS);
  }

  private plotHeight(): number {
    const c = this.canvas;
    if (!c) return 1;
    return Math.max(1, c.clientHeight - HEADER - RULER);
  }

  private fit(): void {
    const total = this.totalRows();
    if (total <= 0) return;
    this.x0 = 0;
    this.pxPerRow = Math.max(MIN_PX_PER_ROW, Math.min(MAX_PX_PER_ROW, this.plotWidth() / total));
    this.render();
  }

  private xOfRow(row: number): number {
    return AXIS + (row - this.x0) * this.pxPerRow;
  }

  private rowOfX(x: number): number {
    return this.x0 + (x - AXIS) / this.pxPerRow;
  }

  private yOfValue(v: number): number {
    const h = this.plotHeight();
    return HEADER + RULER + (1 - Math.max(0, Math.min(1, v))) * h;
  }

  private valueOfY(y: number): number {
    const h = this.plotHeight();
    return Math.max(0, Math.min(1, 1 - (y - HEADER - RULER) / h));
  }

  /** The span a row falls in, and the row inside that pattern. */
  private locate(row: number): { span: Span; local: number } | null {
    for (const span of this.spans()) {
      if (row >= span.start && row < span.start + span.rows) {
        return { span, local: Math.floor(row) - span.start };
      }
    }
    return null;
  }

  /* -------------------------------------------------------------- drawing */

  render(): void {
    const canvas = this.canvas;
    if (!canvas) return;
    const P = patternPalette();
    const dpr = window.devicePixelRatio || 1;
    const w = canvas.clientWidth || 800;
    const h = canvas.clientHeight || 400;
    canvas.width = Math.max(1, Math.round(w * dpr));
    canvas.height = Math.max(1, Math.round(h * dpr));
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);

    ctx.fillStyle = P.bg;
    ctx.fillRect(0, 0, w, h);

    const spans = this.spans();
    if (spans.length === 0) return;
    const total = this.totalRows();
    const maxX0 = Math.max(0, total - this.plotWidth() / this.pxPerRow);
    this.x0 = Math.max(0, Math.min(maxX0, this.x0));
    const plotTop = HEADER + RULER;
    const plotH = this.plotHeight();
    const plotW = this.plotWidth();

    // The order: every pattern in its place, alternating shading so the seams
    // are obvious at a glance.
    spans.forEach((span, i) => {
      const x = this.xOfRow(span.start);
      const wpx = span.rows * this.pxPerRow;
      if (x + wpx < AXIS || x > w + AXIS) return;
      if (i % 2 === 1) {
        ctx.fillStyle = P.row4;
        ctx.globalAlpha = 0.5;
        ctx.fillRect(x, plotTop, wpx, plotH);
        ctx.globalAlpha = 1;
      }
      ctx.fillStyle = P.grid;
      ctx.fillRect(Math.round(x), HEADER, 1, h - HEADER);
      // The pattern's number, when its span is wide enough to hold it.
      const label = String(span.order + 1).padStart(2, '0');
      ctx.fillStyle = P.num;
      ctx.font = '10px ui-monospace, Menlo, monospace';
      if (wpx > 14) {
        ctx.fillText(label, x + 3, HEADER - 8);
      }
      ctx.textAlign = 'right';
      if (wpx > 14) ctx.fillText(String(span.rows), x + wpx - 3, HEADER - 8);
      ctx.textAlign = 'left';
    });

    // Row rules, at the spacing that still reads at this zoom.
    const step = this.pxPerRow >= 12 ? 1 : this.pxPerRow >= 3 ? 4 : this.pxPerRow >= 0.9 ? 16 : 64;
    const first = Math.floor(this.x0 / step) * step;
    const last = Math.min(total, this.rowOfX(w) + step);
    ctx.strokeStyle = P.grid;
    ctx.globalAlpha = 0.7;
    ctx.beginPath();
    for (let row = first; row <= last; row += step) {
      const x = Math.round(this.xOfRow(row)) + 0.5;
      if (x < AXIS) continue;
      ctx.moveTo(x, plotTop);
      ctx.lineTo(x, plotTop + plotH);
    }
    ctx.stroke();
    ctx.globalAlpha = 1;

    // Value guides at 0, half and 1, with the axis labels.
    ctx.strokeStyle = P.sep;
    ctx.beginPath();
    for (const v of [0, 0.5, 1]) {
      const y = Math.round(this.yOfValue(v)) + 0.5;
      ctx.moveTo(AXIS, y);
      ctx.lineTo(w, y);
    }
    ctx.stroke();
    ctx.fillStyle = P.num;
    ctx.font = '10px ui-monospace, Menlo, monospace';
    ctx.textAlign = 'right';
    for (const v of [1, 0.5, 0]) {
      ctx.fillText(`${Math.round(v * 100)}`, AXIS - 6, this.yOfValue(v) + 3);
    }
    ctx.textAlign = 'left';

    // The curves. One polyline per lane per span, sampled at the pixel: that is
    // the curve the sequencer plays, not a redraw of its points.
    const px = 1 / this.pxPerRow;
    for (const lane of this.lanes) {
      if (!lane.visible) continue;
      const focused = lane.key === this.focusKey;
      ctx.strokeStyle = lane.color;
      ctx.globalAlpha = focused ? 1 : 0.75;
      ctx.lineWidth = focused ? 2 : 1.25;
      for (const span of spans) {
        const curve = curveIn(span, lane);
        if (!curve || curve.points.length === 0) continue;
        ctx.beginPath();
        let drawing = false;
        for (let row = Math.max(span.start, this.x0); row < span.start + span.rows; row += px) {
          const v = valueAt(curve, row - span.start);
          if (v === null) {
            drawing = false;
            continue;
          }
          const x = this.xOfRow(row);
          if (x > w + 2) break;
          const y = this.yOfValue(v);
          if (!drawing) {
            ctx.moveTo(x, y);
            drawing = true;
          } else ctx.lineTo(x, y);
        }
        // The end of the span is a sample of its own: a curve that stops short
        // of its last row should not read as one that continues.
        const tail = valueAt(curve, span.rows - 1);
        if (tail !== null) ctx.lineTo(this.xOfRow(span.start + span.rows), this.yOfValue(tail));
        ctx.stroke();
      }
      // Handles belong to the lane in focus, so a busy plot stays readable.
      if (!focused) continue;
      ctx.globalAlpha = 1;
      ctx.fillStyle = P.cursor;
      for (const span of spans) {
        const curve = curveIn(span, lane);
        if (!curve) continue;
        for (const p of curve.points) {
          const x = this.xOfRow(span.start + p.row);
          if (x < AXIS - 4 || x > w + 4) continue;
          ctx.beginPath();
          ctx.arc(x, this.yOfValue(p.value), 3, 0, Math.PI * 2);
          ctx.fill();
        }
      }
    }
    ctx.globalAlpha = 1;
    ctx.lineWidth = 1;

    // Hover: a rule down the plot and the lane values on that row, so a stack of
    // curves can still be read one row at a time.
    if (this.hoverRow !== null) {
      const x = Math.round(this.xOfRow(this.hoverRow)) + 0.5;
      if (x >= AXIS && x <= w) {
        ctx.strokeStyle = P.cursor;
        ctx.setLineDash([2, 3]);
        ctx.beginPath();
        ctx.moveTo(x, HEADER);
        ctx.lineTo(x, plotTop + plotH);
        ctx.stroke();
        ctx.setLineDash([]);
        this.showReadout(this.hoverRow, x);
      }
    } else if (this.readout) {
      this.readout.textContent = '';
    }

    if (this.zoomLabel) {
      this.zoomLabel.textContent = `${this.pxPerRow.toFixed(2)} px/row · ${Math.round(
        plotW / Math.max(1, this.pxPerRow),
      )} of ${total} rows`;
    }
  }

  private showReadout(row: number, x: number): void {
    const out = this.readout;
    const canvas = this.canvas;
    if (!out || !canvas) return;
    const at = this.locate(row);
    if (!at) {
      out.textContent = '';
      return;
    }
    const parts = [`row ${at.local} · pattern ${String(at.span.order + 1).padStart(2, '0')}`];
    for (const lane of this.lanes) {
      if (!lane.visible) continue;
      const curve = curveIn(at.span, lane);
      if (!curve) continue;
      const v = valueAt(curve, at.local);
      if (v === null) continue;
      parts.push(`${lane.label} ${valueText(lane.target, v)}`);
    }
    out.textContent = parts.join('   ·   ');
    const width = out.offsetWidth || 0;
    out.style.left = `${Math.max(4, Math.min(canvas.clientWidth - width - 8, x + 8))}px`;
  }

  /* ------------------------------------------------------------ editing */

  private onWheel(e: WheelEvent): void {
    e.preventDefault();
    if (e.shiftKey) {
      this.x0 += (e.deltaY || e.deltaX) / this.pxPerRow;
    } else {
      const at = this.rowOfX(e.offsetX);
      const factor = Math.pow(1.0015, -e.deltaY);
      this.pxPerRow = Math.max(MIN_PX_PER_ROW, Math.min(MAX_PX_PER_ROW, this.pxPerRow * factor));
      // Zoom about the pointer: the row under it stays where it is.
      this.x0 = at - (e.offsetX - AXIS) / this.pxPerRow;
    }
    this.render();
  }

  private onDown(e: PointerEvent): void {
    if (e.offsetX < AXIS) return;
    const row = this.rowOfX(e.offsetX);
    const lane = this.lanes.find((l) => l.key === this.focusKey);
    if (lane) {
      const at = this.locate(row);
      const curve = at ? curveIn(at.span, lane) : undefined;
      if (at && curve) {
        // A point within a few pixels is what a drag would grab.
        const hit = curve.points.find(
          (p) =>
            Math.abs(this.xOfRow(at.span.start + p.row) - e.offsetX) < 7 &&
            Math.abs(this.yOfValue(p.value) - e.offsetY) < 7,
        );
        if (hit) {
          if (e.altKey || e.button === 2) {
            const index = curve.points.indexOf(hit);
            if (index >= 0) curve.points.splice(index, 1);
            pruneAutomation(at.span.pattern);
            this.host.changed();
            this.collect();
            this.render();
            return;
          }
          this.drag = {
            kind: 'point',
            x: e.offsetX,
            x0: this.x0,
            curve,
            point: hit,
            span: at.span,
          };
          this.canvas?.setPointerCapture(e.pointerId);
          return;
        }
      }
    }
    this.drag = { kind: 'pan', x: e.offsetX, x0: this.x0 };
    this.canvas?.setPointerCapture(e.pointerId);
  }

  private onMove(e: PointerEvent): void {
    const row = this.rowOfX(e.offsetX);
    this.hoverRow = e.offsetX >= AXIS && row >= 0 && row < this.totalRows() ? Math.floor(row) : null;
    const drag = this.drag;
    if (drag?.kind === 'pan') {
      this.x0 = drag.x0 - (e.offsetX - drag.x) / this.pxPerRow;
    } else if (drag?.kind === 'point') {
      // A point moves on both axes, but only inside its own pattern: a curve is
      // stored per pattern, so dragging past a seam would otherwise silently
      // leave the curve it came from.
      const local = Math.round(row) - drag.span.start;
      drag.point.row = Math.max(0, Math.min(drag.span.rows - 1, local));
      drag.point.value = this.valueOfY(e.offsetY);
      drag.curve.points.sort((a, b) => a.row - b.row);
      this.host.changed();
    }
    this.render();
  }

  private onUp(e: PointerEvent): void {
    if (this.drag?.kind === 'point') {
      // A drag can leave a lane with no points; the lane itself goes with it.
      for (const pattern of this.host.song().patterns) pruneAutomation(pattern);
      this.collect();
    }
    this.drag = null;
    this.canvas?.releasePointerCapture(e.pointerId);
    this.render();
  }

  private onDouble(e: MouseEvent): void {
    const row = Math.floor(this.rowOfX(e.offsetX));
    const lane = this.lanes.find((l) => l.key === this.focusKey);
    const at = this.locate(row);
    if (!lane || !at) return;
    const curve = curveFor(at.span.pattern, lane.inst, lane.target);
    const value = this.valueOfY(e.offsetY);
    curve.points.push({ row: at.local, value });
    curve.points.sort((a, b) => a.row - b.row);
    this.host.changed();
    this.render();
  }

  private onLeave(): void {
    this.hoverRow = null;
    this.render();
  }
}
