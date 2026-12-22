// Daruma Roto — trace a subject frame by frame over a video, then export a
// matte or an overlay. A shape is a closed polygon; it carries keys, and its
// points interpolate linearly from key to key.

import { ZipWriter } from './zip';
import {
  PALETTE,
  cloneShapes,
  deletePointEveryKey,
  emptyProject,
  ensureKey,
  evalShape,
  insertPointEveryKey,
  keyAt,
  normalizeProject,
  uid,
  type Point,
  type Project,
  type Shape,
  type ViewMode,
} from './model';

function el<T extends HTMLElement>(id: string): T {
  const node = document.getElementById(id);
  if (!node) throw new Error(`Missing #${id}`);
  return node as T;
}

const canvas = el<HTMLCanvasElement>('stage');
const stageWrap = el<HTMLElement>('stage-wrap');
const emptyBox = el<HTMLDivElement>('empty');
const hud = el<HTMLDivElement>('hud');
const shapeList = el<HTMLDivElement>('shape-list');
const props = el<HTMLDivElement>('shape-props');
const keyStrip = el<HTMLCanvasElement>('key-strip');
const frameInput = el<HTMLInputElement>('in-frame');
const frameRead = el<HTMLSpanElement>('frame-read');
const durationLabel = el<HTMLSpanElement>('duration');
const inInput = el<HTMLInputElement>('in-in');
const outInput = el<HTMLInputElement>('in-out');
const fpsInput = el<HTMLInputElement>('in-fps');
const playBtn = el<HTMLButtonElement>('btn-play');
const penBtn = el<HTMLButtonElement>('btn-pen');
const exportBtn = el<HTMLButtonElement>('btn-export');
const modeSelect = el<HTMLSelectElement>('sel-mode');
const onionBox = el<HTMLInputElement>('in-onion');
const audioBox = el<HTMLInputElement>('in-audio');
const statusLine = el<HTMLParagraphElement>('status');
const undoBtn = el<HTMLButtonElement>('btn-undo');
const redoBtn = el<HTMLButtonElement>('btn-redo');
const videoInput = el<HTMLInputElement>('file-video');
const projectInput = el<HTMLInputElement>('file-project');
const openBtn = el<HTMLButtonElement>('btn-open');
const saveBtn = el<HTMLButtonElement>('btn-save');
const loadBtn = el<HTMLButtonElement>('btn-load');

// The decoder lives off screen. Its picture is drawn to the canvas, so the
// canvas is the only thing the eye and the pointer work with.
const video = document.createElement('video');
video.className = 'video-src';
video.preload = 'auto';
video.muted = true;
document.body.append(video);

interface State {
  project: Project;
  frame: number;
  total: number;
  inFrame: number;
  outFrame: number;
  playing: boolean;
  ready: boolean;
  mode: ViewMode;
  tool: 'select' | 'pen';
  selected: string | null;
  point: number;
  onion: boolean;
  draft: Point[];
}

const state: State = {
  project: emptyProject(),
  frame: 0,
  total: 0,
  inFrame: 0,
  outFrame: 0,
  playing: false,
  ready: false,
  mode: 'overlay',
  tool: 'select',
  selected: null,
  point: -1,
  onion: true,
  draft: [],
};

let hover: Point | null = null;
let drag:
  | {
      kind: 'point' | 'shape';
      id: string;
      index: number;
      start: Point;
      origin: Point[];
      moved: boolean;
      pushed: boolean;
    }
  | null = null;

const undoStack: Shape[][] = [];
const redoStack: Shape[][] = [];
let exporting = false;
let cancelExport = false;
let videoUrl: string | null = null;
let playRaf = 0;
let seekToken = 0;
let lastPenFinish = 0;

function clamp(n: number, lo: number, hi: number): number {
  return Math.min(hi, Math.max(lo, n));
}

function lastFrame(): number {
  return Math.max(0, state.total - 1);
}

function selectedShape(): Shape | null {
  return state.project.shapes.find((s) => s.id === state.selected) ?? null;
}

function shapeById(id: string): Shape | null {
  return state.project.shapes.find((s) => s.id === id) ?? null;
}

function status(msg: string): void {
  statusLine.textContent = msg;
}

function clock(seconds: number): string {
  const s = Math.max(0, Number.isFinite(seconds) ? seconds : 0);
  const m = Math.floor(s / 60);
  const rest = s - m * 60;
  return `${String(m).padStart(2, '0')}:${rest.toFixed(3).padStart(6, '0')}`;
}

function hitRadius(): number {
  const rect = canvas.getBoundingClientRect();
  const scale = rect.width > 0 ? canvas.width / rect.width : 1;
  return 9 * scale;
}

function toVideo(e: MouseEvent | PointerEvent): Point {
  const rect = canvas.getBoundingClientRect();
  const sx = rect.width > 0 ? canvas.width / rect.width : 1;
  const sy = rect.height > 0 ? canvas.height / rect.height : 1;
  return { x: (e.clientX - rect.left) * sx, y: (e.clientY - rect.top) * sy };
}

function nearestPoint(pts: Point[], p: Point, r: number): number {
  let best = -1;
  let bestD = r * r;
  for (let i = 0; i < pts.length; i += 1) {
    const dx = pts[i].x - p.x;
    const dy = pts[i].y - p.y;
    const d = dx * dx + dy * dy;
    if (d <= bestD) {
      bestD = d;
      best = i;
    }
  }
  return best;
}

function pointInPolygon(p: Point, pts: Point[]): boolean {
  let inside = false;
  for (let i = 0, j = pts.length - 1; i < pts.length; j = i, i += 1) {
    const a = pts[i];
    const b = pts[j];
    if (a.y > p.y !== b.y > p.y && p.x < ((b.x - a.x) * (p.y - a.y)) / (b.y - a.y) + a.x) {
      inside = !inside;
    }
  }
  return inside;
}

function nearestEdge(pts: Point[], p: Point, maxDist: number): { index: number; t: number } | null {
  let best: { index: number; t: number } | null = null;
  let bestD = maxDist * maxDist;
  for (let i = 0; i < pts.length; i += 1) {
    const a = pts[i];
    const b = pts[(i + 1) % pts.length];
    const vx = b.x - a.x;
    const vy = b.y - a.y;
    const len2 = vx * vx + vy * vy;
    if (len2 < 1e-6) continue;
    const t = clamp(((p.x - a.x) * vx + (p.y - a.y) * vy) / len2, 0, 1);
    const dx = a.x + vx * t - p.x;
    const dy = a.y + vy * t - p.y;
    const d = dx * dx + dy * dy;
    if (d <= bestD) {
      bestD = d;
      best = { index: i, t };
    }
  }
  return best;
}

function hexAlpha(hex: string, alpha: number): string {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex);
  if (!m) return hex;
  const n = parseInt(m[1], 16);
  return `rgba(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}, ${alpha})`;
}

function trace(ctx: CanvasRenderingContext2D, pts: Point[]): void {
  ctx.beginPath();
  ctx.moveTo(pts[0].x, pts[0].y);
  for (let i = 1; i < pts.length; i += 1) ctx.lineTo(pts[i].x, pts[i].y);
  ctx.closePath();
}

function render(
  ctx: CanvasRenderingContext2D,
  frame: number,
  mode: ViewMode,
  w: number,
  h: number,
  editor: boolean,
): void {
  const s = Math.max(0.5, w / 1280);
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, w, h);

  if (mode === 'overlay') {
    if (state.ready && video.readyState >= 2 && video.videoWidth > 0) {
      ctx.drawImage(video, 0, 0, w, h);
    } else {
      ctx.fillStyle = '#191716';
      ctx.fillRect(0, 0, w, h);
    }
  } else if (mode === 'matte') {
    ctx.fillStyle = '#000000';
    ctx.fillRect(0, 0, w, h);
  }

  const selected = selectedShape();

  if (editor && state.onion && selected && mode === 'overlay') {
    const before = selected.keys.filter((k) => k.frame < frame).pop();
    const after = selected.keys.find((k) => k.frame > frame);
    if (before || after) {
      ctx.save();
      ctx.setLineDash([7 * s, 6 * s]);
      ctx.lineWidth = Math.max(1, 1.25 * s);
      ctx.strokeStyle = hexAlpha(selected.color, 0.5);
      for (const key of [before, after]) {
        if (!key) continue;
        trace(ctx, key.points);
        ctx.stroke();
      }
      ctx.restore();
    }
  }

  for (const shape of state.project.shapes) {
    if (!shape.visible) continue;
    const pts = evalShape(shape, frame);
    if (pts.length < 2) continue;
    trace(ctx, pts);
    if (mode === 'overlay') {
      ctx.fillStyle = hexAlpha(shape.color, 0.24);
      ctx.fill();
      ctx.lineWidth = Math.max(1, 1.75 * s);
      ctx.strokeStyle = shape.color;
      ctx.stroke();
    } else {
      ctx.fillStyle = '#ffffff';
      ctx.fill();
    }
  }

  if (editor && selected) {
    const pts = evalShape(selected, frame);
    const r = Math.max(3, 4.5 * s);
    for (let i = 0; i < pts.length; i += 1) {
      ctx.beginPath();
      ctx.arc(pts[i].x, pts[i].y, i === state.point ? r * 1.5 : r, 0, Math.PI * 2);
      ctx.fillStyle = i === state.point ? '#ffffff' : selected.color;
      ctx.fill();
      ctx.lineWidth = Math.max(1, 1.2 * s);
      ctx.strokeStyle = '#0c0b0b';
      ctx.stroke();
    }
  }

  if (editor && state.draft.length) {
    const pts = state.draft;
    ctx.beginPath();
    ctx.moveTo(pts[0].x, pts[0].y);
    for (let i = 1; i < pts.length; i += 1) ctx.lineTo(pts[i].x, pts[i].y);
    ctx.strokeStyle = '#ffffff';
    ctx.lineWidth = Math.max(1, 1.5 * s);
    ctx.stroke();

    if (hover) {
      ctx.save();
      ctx.setLineDash([5 * s, 4 * s]);
      ctx.beginPath();
      ctx.moveTo(pts[pts.length - 1].x, pts[pts.length - 1].y);
      ctx.lineTo(hover.x, hover.y);
      ctx.strokeStyle = 'rgba(255, 255, 255, 0.55)';
      ctx.lineWidth = Math.max(1, 1.2 * s);
      ctx.stroke();
      ctx.restore();
    }

    for (let i = 0; i < pts.length; i += 1) {
      ctx.beginPath();
      ctx.arc(pts[i].x, pts[i].y, (i === 0 ? 6 : 3.5) * s, 0, Math.PI * 2);
      ctx.fillStyle = '#ffffff';
      ctx.fill();
    }
  }
}

let drawQueued = false;

function scheduleDraw(): void {
  if (drawQueued) return;
  drawQueued = true;
  requestAnimationFrame(() => {
    drawQueued = false;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    render(ctx, state.frame, state.mode, canvas.width, canvas.height, true);
  });
}

function drawKeyStrip(): void {
  const rect = keyStrip.getBoundingClientRect();
  if (rect.width < 2 || rect.height < 2) return;
  const dpr = Math.min(2, window.devicePixelRatio || 1);
  const w = Math.round(rect.width);
  const h = Math.round(rect.height);
  if (keyStrip.width !== Math.round(w * dpr) || keyStrip.height !== Math.round(h * dpr)) {
    keyStrip.width = Math.round(w * dpr);
    keyStrip.height = Math.round(h * dpr);
  }
  const ctx = keyStrip.getContext('2d');
  if (!ctx) return;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, w, h);
  ctx.fillStyle = '#141212';
  ctx.fillRect(0, 0, w, h);

  const last = lastFrame();
  const x = (f: number): number => (last <= 0 ? 2 : (f / last) * (w - 8) + 4);

  if (state.ready) {
    const a = x(Math.min(state.inFrame, state.outFrame));
    const b = x(Math.max(state.inFrame, state.outFrame));
    ctx.fillStyle = 'rgba(241, 106, 50, 0.14)';
    ctx.fillRect(a, 0, Math.max(2, b - a), h);
    ctx.fillStyle = 'rgba(241, 106, 50, 0.7)';
    ctx.fillRect(a, 0, 1, h);
    ctx.fillRect(b - 1, 0, 1, h);

    const fps = Math.max(1, state.project.fps);
    let step = Math.round(fps);
    while (last / step > 32) step *= 2;
    ctx.fillStyle = 'rgba(255, 255, 255, 0.10)';
    for (let f = 0; f <= last; f += step) {
      ctx.fillRect(Math.round(x(f)), h - 7, 1, 7);
    }
  }

  const shape = selectedShape();
  if (shape) {
    ctx.fillStyle = shape.color;
    for (const key of shape.keys) {
      ctx.save();
      ctx.translate(x(key.frame), 14);
      ctx.rotate(Math.PI / 4);
      ctx.fillRect(-3, -3, 6, 6);
      ctx.restore();
    }
  }

  if (state.ready) {
    const px = Math.round(x(state.frame));
    ctx.fillStyle = '#f6f2ef';
    ctx.fillRect(px - 1, 0, 2, h);
    ctx.fillStyle = '#f16a32';
    ctx.fillRect(px, 0, 2, 4);
  }
}

function updateTimeUI(): void {
  frameInput.value = String(state.frame);
  frameInput.max = String(lastFrame());
  frameInput.disabled = !state.ready;
  frameRead.textContent = state.ready ? `${state.frame} / ${lastFrame()}` : 'no clip';
  durationLabel.textContent = state.ready ? clock(video.duration || 0) : '';
  inInput.value = String(state.inFrame);
  outInput.value = String(state.outFrame);
  inInput.max = String(lastFrame());
  outInput.max = String(lastFrame());
  playBtn.textContent = state.playing ? '⏸' : '▶';
  hud.textContent = state.ready
    ? `${state.project.width}×${state.project.height} · ${state.project.fps} fps · ${state.project.video || state.project.name}`
    : `no video · ${state.project.fps} fps`;
  drawKeyStrip();
}

function updateUndo(): void {
  undoBtn.disabled = undoStack.length === 0;
  redoBtn.disabled = redoStack.length === 0;
}

function pushUndo(): void {
  undoStack.push(cloneShapes(state.project.shapes));
  if (undoStack.length > 80) undoStack.shift();
  redoStack.length = 0;
  updateUndo();
}

function undo(): void {
  const prev = undoStack.pop();
  if (!prev) return;
  redoStack.push(cloneShapes(state.project.shapes));
  state.project.shapes = prev;
  if (!state.project.shapes.some((s) => s.id === state.selected)) state.selected = null;
  state.point = -1;
  renderShapeList();
  drawKeyStrip();
  scheduleDraw();
  updateUndo();
  status('Undone.');
}

function redo(): void {
  const next = redoStack.pop();
  if (!next) return;
  undoStack.push(cloneShapes(state.project.shapes));
  state.project.shapes = next;
  if (!state.project.shapes.some((s) => s.id === state.selected)) state.selected = null;
  state.point = -1;
  renderShapeList();
  drawKeyStrip();
  scheduleDraw();
  updateUndo();
  status('Redone.');
}

function select(id: string | null): void {
  state.selected = id;
  state.point = -1;
  renderShapeList();
  scheduleDraw();
}

function miniButton(text: string, onClick: () => void): HTMLButtonElement {
  const b = document.createElement('button');
  b.className = 'mini-btn';
  b.textContent = text;
  b.addEventListener('click', onClick);
  return b;
}

function renderShapeList(): void {
  shapeList.textContent = '';
  if (!state.project.shapes.length) {
    const p = document.createElement('p');
    p.className = 'muted small';
    p.textContent = 'No shapes. Pick the pen, then click points around the subject.';
    shapeList.append(p);
  }

  for (const shape of state.project.shapes) {
    const row = document.createElement('div');
    row.className = `shape-row${shape.id === state.selected ? ' on' : ''}${shape.visible ? '' : ' off'}`;
    row.addEventListener('click', (e) => {
      if ((e.target as HTMLElement).closest('button')) return;
      select(shape.id);
    });

    const dot = document.createElement('span');
    dot.className = 'dot';
    dot.style.background = shape.color;

    const name = document.createElement('span');
    name.className = 'shape-name';
    name.textContent = shape.name;

    const count = document.createElement('span');
    count.className = 'shape-keys';
    count.textContent = String(shape.keys.length);
    count.title = `${shape.keys.length} key${shape.keys.length === 1 ? '' : 's'}`;

    const eye = document.createElement('button');
    eye.className = 'mini';
    eye.textContent = shape.visible ? '◉' : '○';
    eye.title = 'Show or hide this shape';
    eye.addEventListener('click', () => {
      shape.visible = !shape.visible;
      renderShapeList();
      scheduleDraw();
    });

    const del = document.createElement('button');
    del.className = 'mini';
    del.textContent = '×';
    del.title = 'Delete this shape';
    del.addEventListener('click', () => deleteShape(shape.id));

    row.append(dot, name, count, eye, del);
    shapeList.append(row);
  }

  renderProps();
}

function renderProps(): void {
  props.textContent = '';
  const shape = selectedShape();
  if (!shape) {
    const p = document.createElement('p');
    p.className = 'muted small';
    p.textContent = 'Select a shape to edit its name, colour and keys.';
    props.append(p);
    return;
  }

  const nameRow = document.createElement('label');
  nameRow.className = 'prop';
  const nameLabel = document.createElement('span');
  nameLabel.textContent = 'Name';
  const nameInput = document.createElement('input');
  nameInput.type = 'text';
  nameInput.value = shape.name;
  nameInput.addEventListener('change', () => {
    shape.name = nameInput.value.trim() || 'Shape';
    renderShapeList();
  });
  nameRow.append(nameLabel, nameInput);

  const colorRow = document.createElement('label');
  colorRow.className = 'prop';
  const colorLabel = document.createElement('span');
  colorLabel.textContent = 'Colour';
  const colorInput = document.createElement('input');
  colorInput.type = 'color';
  colorInput.value = shape.color;
  colorInput.addEventListener('change', () => {
    shape.color = colorInput.value;
    renderShapeList();
    scheduleDraw();
  });
  colorRow.append(colorLabel, colorInput);

  const exact = keyAt(shape, state.frame);
  const info = document.createElement('p');
  info.className = 'muted small';
  info.textContent = exact
    ? `Key at frame ${state.frame} · ${shape.keys.length} key${shape.keys.length === 1 ? '' : 's'}.`
    : `No key at frame ${state.frame} — the outline is interpolated. Move a point to key it.`;

  const chips = document.createElement('div');
  chips.className = 'key-chips';
  for (const key of shape.keys) {
    const chip = document.createElement('button');
    chip.className = `chip${key.frame === state.frame ? ' on' : ''}`;
    chip.textContent = String(key.frame);
    chip.title = `Go to frame ${key.frame}`;
    chip.addEventListener('click', () => {
      if (state.playing) stop();
      void showFrame(key.frame);
    });
    chips.append(chip);
  }

  const row = document.createElement('div');
  row.className = 'btn-row';
  row.append(
    miniButton('Duplicate', () => duplicateShape(shape)),
    miniButton('Delete key', () => deleteKeyAtFrame()),
    miniButton('Clear keys', () => clearKeys(shape)),
    miniButton('Delete shape', () => deleteShape(shape.id)),
  );

  props.append(nameRow, colorRow, info, chips, row);
}

function setTool(tool: 'select' | 'pen'): void {
  state.tool = tool;
  penBtn.classList.toggle('on', tool === 'pen');
  if (tool !== 'pen') {
    state.draft = [];
    hover = null;
  }
  canvas.style.cursor = tool === 'pen' ? 'crosshair' : 'default';
  scheduleDraw();
  status(
    tool === 'pen'
      ? 'Pen: click around the subject. Enter or double-click closes the shape; Esc cancels.'
      : 'Select: drag a point, or drag inside the shape. Double-click an edge adds a point; Alt-click a point removes it.',
  );
}

function finishDraft(): void {
  if (state.draft.length < 3) {
    state.draft = [];
    hover = null;
    scheduleDraw();
    status('A shape needs at least three points.');
    return;
  }
  pushUndo();
  const shape: Shape = {
    id: uid(),
    name: `Shape ${state.project.shapes.length + 1}`,
    color: PALETTE[state.project.shapes.length % PALETTE.length],
    visible: true,
    keys: [{ frame: state.frame, points: state.draft.map((p) => ({ ...p })) }],
  };
  state.project.shapes.push(shape);
  state.selected = shape.id;
  state.point = -1;
  state.draft = [];
  hover = null;
  lastPenFinish = performance.now();
  setTool('select');
  renderShapeList();
  drawKeyStrip();
  scheduleDraw();
  status(`${shape.name} added at frame ${state.frame}. It holds until its next key.`);
}

function deleteShape(id: string): void {
  const shape = shapeById(id);
  if (!shape) return;
  pushUndo();
  state.project.shapes = state.project.shapes.filter((s) => s.id !== id);
  if (state.selected === id) state.selected = null;
  renderShapeList();
  drawKeyStrip();
  scheduleDraw();
  status(`Deleted ${shape.name}.`);
}

function duplicateShape(shape: Shape): void {
  pushUndo();
  const copy = structuredClone(shape);
  copy.id = uid();
  copy.name = `${shape.name} copy`;
  state.project.shapes.push(copy);
  state.selected = copy.id;
  renderShapeList();
  drawKeyStrip();
  scheduleDraw();
  status(`Duplicated ${shape.name}.`);
}

function clearKeys(shape: Shape): void {
  pushUndo();
  const points = evalShape(shape, state.frame).map((p) => ({ ...p }));
  shape.keys = [{ frame: state.frame, points }];
  renderShapeList();
  drawKeyStrip();
  scheduleDraw();
  status(`Kept one key at frame ${state.frame}.`);
}

function deleteKeyAtFrame(): void {
  const shape = selectedShape();
  if (!shape) return;
  const key = keyAt(shape, state.frame);
  if (!key) {
    status('No key at this frame.');
    return;
  }
  if (shape.keys.length <= 1) {
    status('A shape needs at least one key. Use Clear keys, or delete the shape.');
    return;
  }
  pushUndo();
  shape.keys = shape.keys.filter((k) => k !== key);
  renderShapeList();
  drawKeyStrip();
  scheduleDraw();
  status(`Deleted the key at frame ${state.frame}.`);
}

function keyThisFrame(): void {
  const shape = selectedShape();
  if (!shape) {
    status('Select a shape first.');
    return;
  }
  pushUndo();
  ensureKey(shape, state.frame);
  renderProps();
  drawKeyStrip();
  scheduleDraw();
  status(`Key at frame ${state.frame}.`);
}

function recalcTotal(): void {
  const d = Number.isFinite(video.duration) ? video.duration : 0;
  state.total = Math.max(1, Math.round(d * state.project.fps));
  state.inFrame = clamp(state.inFrame, 0, lastFrame());
  state.outFrame = clamp(state.outFrame, state.inFrame, lastFrame());
  state.frame = clamp(state.frame, 0, lastFrame());
}

function onMeta(): void {
  const w = video.videoWidth || 1280;
  const h = video.videoHeight || 720;
  state.project.width = w;
  state.project.height = h;
  canvas.width = w;
  canvas.height = h;
  state.ready = true;
  state.total = Math.max(1, Math.round((video.duration || 0) * state.project.fps));
  state.inFrame = 0;
  state.outFrame = lastFrame();
  state.frame = 0;
  emptyBox.hidden = true;
  updateTimeUI();
  renderShapeList();
  void showFrame(0);
  status(`${state.project.video || 'Video'} · ${w}×${h} · ${clock(video.duration || 0)}. Frames are sampled at ${state.project.fps} fps.`);
}

video.addEventListener('loadedmetadata', onMeta);
video.addEventListener('error', () => {
  if (!video.getAttribute('src')) return;
  state.ready = false;
  emptyBox.hidden = false;
  status('That video could not be read. Try an MP4 or MOV with H.264 video.');
  updateTimeUI();
});
video.addEventListener('ended', () => {
  if (state.playing) stop();
});

function openVideo(file: File): void {
  if (state.playing) stop();
  if (videoUrl) URL.revokeObjectURL(videoUrl);
  videoUrl = URL.createObjectURL(file);
  state.project.video = file.name;
  if (!state.project.shapes.length && state.project.name === 'Untitled') {
    state.project.name = file.name.replace(/\.[^.]+$/, '');
  }
  state.ready = false;
  emptyBox.hidden = true;
  video.src = videoUrl;
  video.load();
  status(`Loading ${file.name}…`);
}

function seek(frame: number): Promise<void> {
  if (!state.ready) return Promise.resolve();
  const t = frame / state.project.fps;
  const duration = Number.isFinite(video.duration) ? video.duration : t;
  const target = Math.max(0, Math.min(t, Math.max(0, duration - 0.001)));
  if (Math.abs(video.currentTime - target) < 0.0005 && video.readyState >= 2) return Promise.resolve();
  return new Promise((resolve) => {
    let settled = false;
    const finish = (): void => {
      if (settled) return;
      settled = true;
      video.removeEventListener('seeked', finish);
      resolve();
    };
    video.addEventListener('seeked', finish);
    video.currentTime = target;
    window.setTimeout(finish, 1500);
  });
}

async function showFrame(frame: number): Promise<void> {
  state.frame = clamp(Math.round(frame), 0, lastFrame());
  updateTimeUI();
  scheduleDraw();
  if (!state.ready || state.playing) return;
  const token = (seekToken += 1);
  await seek(state.frame);
  if (token === seekToken) scheduleDraw();
}

let drawFrameQueued = false;

function drawPlayhead(): void {
  if (drawFrameQueued) return;
  drawFrameQueued = true;
  requestAnimationFrame(() => {
    drawFrameQueued = false;
    updateTimeUI();
    scheduleDraw();
  });
}

function play(): void {
  if (!state.ready || state.playing) return;
  if (state.frame >= lastFrame()) state.frame = 0;
  state.playing = true;
  video.muted = !audioBox.checked;
  video.currentTime = state.frame / state.project.fps;
  playBtn.textContent = '⏸';
  void video.play().catch(() => {
    state.playing = false;
    playBtn.textContent = '▶';
    status('The video would not play here. Try another file.');
  });

  const loop = (): void => {
    if (!state.playing) return;
    const f = Math.min(lastFrame(), Math.floor(video.currentTime * state.project.fps + 0.0001));
    if (f !== state.frame) {
      state.frame = f;
      drawPlayhead();
    }
    playRaf = requestAnimationFrame(loop);
  };
  playRaf = requestAnimationFrame(loop);
}

function stop(): void {
  state.playing = false;
  cancelAnimationFrame(playRaf);
  video.pause();
  playBtn.textContent = '▶';
  void showFrame(state.frame);
  updateTimeUI();
}

function togglePlay(): void {
  if (state.playing) stop();
  else play();
}

function step(n: number): void {
  if (!state.ready) return;
  if (state.playing) stop();
  void showFrame(state.frame + n);
}

function readRange(): void {
  const last = lastFrame();
  const a = clamp(Math.round(Number(inInput.value) || 0), 0, last);
  const b = clamp(Math.round(Number(outInput.value) || 0), 0, last);
  state.inFrame = a;
  state.outFrame = Math.max(a, b);
  inInput.value = String(state.inFrame);
  outInput.value = String(state.outFrame);
  drawKeyStrip();
}

function safeName(name: string): string {
  return (
    (name || 'roto')
      .replace(/[^\w.-]+/g, '-')
      .replace(/^-+|-+$/g, '')
      .replace(/-{2,}/g, '-') || 'roto'
  );
}

function download(blob: Blob, name: string): void {
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = name;
  document.body.append(a);
  a.click();
  a.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 10000);
}

function toBlob(c: HTMLCanvasElement): Promise<Blob> {
  return new Promise((resolve, reject) => {
    c.toBlob((b) => (b ? resolve(b) : reject(new Error('The frame could not be encoded'))), 'image/png');
  });
}

async function exportSequence(): Promise<void> {
  if (!state.ready) {
    status('Load a video first.');
    return;
  }
  if (state.playing) stop();
  const mode = state.mode;
  const start = Math.min(state.inFrame, state.outFrame);
  const end = Math.max(state.inFrame, state.outFrame);
  const count = end - start + 1;
  if (count > 300 && !window.confirm(`${count} PNGs will be written. A shorter range uses less memory. Continue?`)) {
    return;
  }

  exporting = true;
  cancelExport = false;
  exportBtn.textContent = 'Cancel';
  exportBtn.classList.add('busy');
  const off = document.createElement('canvas');
  off.width = canvas.width || 1280;
  off.height = canvas.height || 720;
  const ctx = off.getContext('2d');
  const saved = state.frame;
  const base = safeName(state.project.name);
  const zip = new ZipWriter();
  let done = 0;

  try {
    if (!ctx) throw new Error('The export canvas could not be made');
    for (let f = start; f <= end; f += 1) {
      if (cancelExport) break;
      await seek(f);
      render(ctx, f, mode, off.width, off.height, false);
      const blob = await toBlob(off);
      zip.add(`${base}_${mode}_${String(f - start + 1).padStart(4, '0')}.png`, new Uint8Array(await blob.arrayBuffer()));
      done += 1;
      if (done % 2 === 0 || f === end) {
        status(`Exporting ${done} / ${count} …`);
        await new Promise((r) => setTimeout(r, 0));
      }
    }
    if (cancelExport) {
      status(`Export cancelled after ${done} frame${done === 1 ? '' : 's'}. Nothing was written.`);
    } else {
      const name = `${base}-${mode}-${start}-${end}.zip`;
      download(zip.finish(), name);
      status(`Wrote ${done} PNG${done === 1 ? '' : 's'} — ${name}`);
    }
  } catch (err) {
    status(`Export failed: ${err instanceof Error ? err.message : String(err)}`);
  } finally {
    exporting = false;
    cancelExport = false;
    exportBtn.textContent = 'Export PNGs…';
    exportBtn.classList.remove('busy');
    await showFrame(saved);
  }
}

function saveProject(): void {
  const data = JSON.stringify(state.project, null, 1);
  download(new Blob([data], { type: 'application/json' }), `${safeName(state.project.name)}.roto`);
  status(`Saved ${state.project.shapes.length} shapes. The video file is not copied.`);
}

async function loadProjectFile(file: File): Promise<void> {
  try {
    const raw = JSON.parse(await file.text()) as unknown;
    const project = normalizeProject(raw);
    state.project = project;
    state.selected = project.shapes[0]?.id ?? null;
    state.point = -1;
    fpsInput.value = String(project.fps);
    if (state.ready) {
      recalcTotal();
      state.frame = 0;
      state.inFrame = 0;
      state.outFrame = lastFrame();
      await showFrame(0);
    }
    renderShapeList();
    updateTimeUI();
    scheduleDraw();
    status(
      state.ready
        ? `Loaded ${project.shapes.length} shapes from ${file.name}.`
        : `Loaded ${project.shapes.length} shapes from ${file.name}. Load the video to trace against it.`,
    );
  } catch {
    status('That file is not a Daruma Roto project.');
  }
}

// --- Events -------------------------------------------------------------

openBtn.addEventListener('click', () => videoInput.click());
videoInput.addEventListener('change', () => {
  const file = videoInput.files?.[0];
  if (file) openVideo(file);
  videoInput.value = '';
});

saveBtn.addEventListener('click', saveProject);
loadBtn.addEventListener('click', () => projectInput.click());
projectInput.addEventListener('change', () => {
  const file = projectInput.files?.[0];
  if (file) void loadProjectFile(file);
  projectInput.value = '';
});

undoBtn.addEventListener('click', undo);
redoBtn.addEventListener('click', redo);

playBtn.addEventListener('click', togglePlay);
el<HTMLButtonElement>('btn-first').addEventListener('click', () => {
  if (state.playing) stop();
  void showFrame(0);
});
el<HTMLButtonElement>('btn-prev').addEventListener('click', () => step(-1));
el<HTMLButtonElement>('btn-next').addEventListener('click', () => step(1));
el<HTMLButtonElement>('btn-last').addEventListener('click', () => {
  if (state.playing) stop();
  void showFrame(lastFrame());
});
el<HTMLButtonElement>('btn-key').addEventListener('click', keyThisFrame);
penBtn.addEventListener('click', () => setTool(state.tool === 'pen' ? 'select' : 'pen'));

frameInput.addEventListener('change', () => {
  if (state.playing) stop();
  void showFrame(Number(frameInput.value) || 0);
});
inInput.addEventListener('change', readRange);
outInput.addEventListener('change', readRange);
fpsInput.addEventListener('change', () => {
  const fps = clamp(Math.round(Number(fpsInput.value) || 24), 1, 120);
  fpsInput.value = String(fps);
  state.project.fps = fps;
  if (state.ready) {
    recalcTotal();
    state.inFrame = 0;
    state.outFrame = lastFrame();
    void showFrame(state.frame);
  }
  updateTimeUI();
});

modeSelect.addEventListener('change', () => {
  state.mode = modeSelect.value as ViewMode;
  document.body.dataset.mode = state.mode;
  scheduleDraw();
});

onionBox.addEventListener('change', () => {
  state.onion = onionBox.checked;
  scheduleDraw();
});

audioBox.addEventListener('change', () => {
  video.muted = !audioBox.checked;
});

exportBtn.addEventListener('click', () => {
  if (exporting) {
    cancelExport = true;
    status('Stopping after this frame…');
    return;
  }
  void exportSequence();
});

exportBtn.title = 'Write the in–out range as one PNG per frame, in a zip';

canvas.addEventListener('pointerdown', (e) => {
  if (e.button === 2) return;
  const p = toVideo(e);

  if (state.tool === 'pen') {
    if (!state.ready) {
      status('Load a video first.');
      return;
    }
    if (e.detail >= 2 && state.draft.length >= 3) {
      finishDraft();
      return;
    }
    state.draft.push(p);
    scheduleDraw();
    return;
  }

  const shape = selectedShape();
  if (shape) {
    const pts = evalShape(shape, state.frame);
    const index = nearestPoint(pts, p, hitRadius());
    if (index >= 0) {
      if (e.altKey) {
        if (pts.length <= 3) {
          status('A shape needs at least three points.');
          return;
        }
        pushUndo();
        deletePointEveryKey(shape, index);
        state.point = -1;
        renderProps();
        drawKeyStrip();
        scheduleDraw();
        return;
      }
      drag = {
        kind: 'point',
        id: shape.id,
        index,
        start: p,
        origin: pts.map((q) => ({ ...q })),
        moved: false,
        pushed: false,
      };
      state.point = index;
      canvas.setPointerCapture(e.pointerId);
      scheduleDraw();
      return;
    }
    if (pointInPolygon(p, pts)) {
      drag = {
        kind: 'shape',
        id: shape.id,
        index: -1,
        start: p,
        origin: pts.map((q) => ({ ...q })),
        moved: false,
        pushed: false,
      };
      state.point = -1;
      canvas.setPointerCapture(e.pointerId);
      scheduleDraw();
      return;
    }
  }

  for (let i = state.project.shapes.length - 1; i >= 0; i -= 1) {
    const candidate = state.project.shapes[i];
    if (!candidate.visible) continue;
    if (pointInPolygon(p, evalShape(candidate, state.frame))) {
      select(candidate.id);
      return;
    }
  }
  select(null);
});

canvas.addEventListener('pointermove', (e) => {
  const p = toVideo(e);

  if (state.tool === 'pen') {
    if (state.draft.length) {
      hover = p;
      scheduleDraw();
    }
    return;
  }

  if (!drag) {
    const shape = selectedShape();
    if (!shape) {
      canvas.style.cursor = 'default';
      return;
    }
    const pts = evalShape(shape, state.frame);
    canvas.style.cursor =
      nearestPoint(pts, p, hitRadius()) >= 0 ? 'grab' : pointInPolygon(p, pts) ? 'move' : 'default';
    return;
  }

  const dx = p.x - drag.start.x;
  const dy = p.y - drag.start.y;
  const scale = canvas.getBoundingClientRect().width > 0 ? canvas.width / canvas.getBoundingClientRect().width : 1;
  if (!drag.moved && Math.hypot(dx, dy) * scale < 3) return;

  const shape = shapeById(drag.id);
  if (!shape) return;
  if (!drag.pushed) {
    pushUndo();
    drag.pushed = true;
  }
  drag.moved = true;

  const key = ensureKey(shape, state.frame);
  if (drag.kind === 'point') {
    key.points[drag.index] = { x: p.x, y: p.y };
  } else {
    key.points = drag.origin.map((q) => ({ x: q.x + dx, y: q.y + dy }));
  }
  scheduleDraw();
});

function endDrag(e: PointerEvent): void {
  if (!drag) return;
  drag = null;
  if (canvas.hasPointerCapture(e.pointerId)) canvas.releasePointerCapture(e.pointerId);
  renderProps();
  drawKeyStrip();
  scheduleDraw();
}

canvas.addEventListener('pointerup', endDrag);
canvas.addEventListener('pointercancel', endDrag);

canvas.addEventListener('pointerleave', () => {
  hover = null;
  if (!drag) canvas.style.cursor = state.tool === 'pen' ? 'crosshair' : 'default';
  scheduleDraw();
});

canvas.addEventListener('dblclick', (e) => {
  if (performance.now() - lastPenFinish < 400) return;
  if (state.tool === 'pen') return;
  const shape = selectedShape();
  if (!shape) return;
  const p = toVideo(e);
  const pts = evalShape(shape, state.frame);
  const edge = nearestEdge(pts, p, hitRadius() * 1.6);
  if (!edge) return;
  pushUndo();
  insertPointEveryKey(shape, edge.index, edge.t);
  state.point = edge.index + 1;
  renderProps();
  drawKeyStrip();
  scheduleDraw();
  status('Point added on that edge, on every key.');
});

canvas.addEventListener('contextmenu', (e) => {
  e.preventDefault();
  if (state.tool !== 'select') return;
  const shape = selectedShape();
  if (!shape) return;
  const p = toVideo(e);
  const pts = evalShape(shape, state.frame);
  const index = nearestPoint(pts, p, hitRadius());
  if (index < 0) return;
  if (pts.length <= 3) {
    status('A shape needs at least three points.');
    return;
  }
  pushUndo();
  deletePointEveryKey(shape, index);
  state.point = -1;
  renderProps();
  drawKeyStrip();
  scheduleDraw();
});

stageWrap.addEventListener('dragover', (e) => {
  e.preventDefault();
  stageWrap.classList.add('drop');
});
stageWrap.addEventListener('dragleave', () => stageWrap.classList.remove('drop'));
stageWrap.addEventListener('drop', (e) => {
  e.preventDefault();
  stageWrap.classList.remove('drop');
  const file = e.dataTransfer?.files?.[0];
  if (!file) return;
  if (file.name.toLowerCase().endsWith('.roto')) {
    void loadProjectFile(file);
  } else if (file.type.startsWith('video/')) {
    openVideo(file);
  } else {
    status('Drop a video, or a .roto project.');
  }
});

function scrubTo(e: PointerEvent): void {
  const rect = keyStrip.getBoundingClientRect();
  const x = clamp(e.clientX - rect.left, 0, rect.width);
  const frame = Math.round((x / Math.max(1, rect.width - 8)) * Math.max(1, lastFrame()));
  if (state.playing) stop();
  void showFrame(frame);
}

keyStrip.addEventListener('pointerdown', (e) => {
  keyStrip.setPointerCapture(e.pointerId);
  scrubTo(e);
});
keyStrip.addEventListener('pointermove', (e) => {
  if (keyStrip.hasPointerCapture(e.pointerId)) scrubTo(e);
});

window.addEventListener('resize', () => {
  drawKeyStrip();
});

window.addEventListener('keydown', (e) => {
  const target = e.target as HTMLElement | null;
  if (
    target &&
    (target.tagName === 'INPUT' || target.tagName === 'SELECT' || target.tagName === 'TEXTAREA' || target.isContentEditable)
  ) {
    if (e.key === 'Escape') target.blur();
    return;
  }

  const mod = e.metaKey || e.ctrlKey;
  if (mod && e.key.toLowerCase() === 'z') {
    e.preventDefault();
    if (e.shiftKey) redo();
    else undo();
    return;
  }
  if (mod) return;

  switch (e.key) {
    case ' ':
      e.preventDefault();
      togglePlay();
      break;
    case 'ArrowLeft':
      e.preventDefault();
      step(e.shiftKey ? -10 : -1);
      break;
    case 'ArrowRight':
      e.preventDefault();
      step(e.shiftKey ? 10 : 1);
      break;
    case 'Home':
      e.preventDefault();
      if (state.playing) stop();
      void showFrame(0);
      break;
    case 'End':
      e.preventDefault();
      if (state.playing) stop();
      void showFrame(lastFrame());
      break;
    case 'Delete':
    case 'Backspace':
      e.preventDefault();
      deleteKeyAtFrame();
      break;
    case 'Enter':
      if (state.draft.length) {
        e.preventDefault();
        finishDraft();
      }
      break;
    case 'Escape':
      if (state.draft.length) {
        state.draft = [];
        hover = null;
        scheduleDraw();
        status('Pen cancelled.');
      } else {
        select(null);
      }
      break;
    default:
      if (e.key.toLowerCase() === 'k') {
        e.preventDefault();
        keyThisFrame();
      } else if (e.key.toLowerCase() === 'p') {
        e.preventDefault();
        setTool(state.tool === 'pen' ? 'select' : 'pen');
      }
  }
});

window.addEventListener('beforeunload', (e) => {
  if (!state.project.shapes.length) return;
  e.preventDefault();
  e.returnValue = '';
});

// --- Start --------------------------------------------------------------

canvas.width = 1280;
canvas.height = 720;
state.project = emptyProject();
state.mode = modeSelect.value as ViewMode;
document.body.dataset.mode = state.mode;
state.onion = onionBox.checked;
renderShapeList();
updateTimeUI();
updateUndo();
scheduleDraw();
requestAnimationFrame(() => drawKeyStrip());
