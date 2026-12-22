// The rotoscope model: closed shapes whose vertices move between keyframes.
//
// Every key of one shape holds the same number of points, so a point can be
// interpolated from key to key. Adding or removing a point therefore edits
// every key of that shape, not only the frame in front of you.

export type ViewMode = 'overlay' | 'matte' | 'alpha';

export interface Point {
  x: number;
  y: number;
}

export interface Keyframe {
  frame: number;
  points: Point[];
}

export interface Shape {
  id: string;
  name: string;
  color: string;
  visible: boolean;
  keys: Keyframe[];
}

export interface Project {
  app: 'daruma-roto';
  version: 1;
  name: string;
  fps: number;
  width: number;
  height: number;
  video: string;
  shapes: Shape[];
}

export const PALETTE = [
  '#f16a32',
  '#4fd1c5',
  '#f6c445',
  '#a78bfa',
  '#ef5b6b',
  '#5aa9ff',
  '#8bd450',
  '#f472b6',
];

let counter = 0;

export function uid(): string {
  counter += 1;
  return `sh${Date.now().toString(36)}${counter.toString(36)}`;
}

export function emptyProject(): Project {
  return {
    app: 'daruma-roto',
    version: 1,
    name: 'Untitled',
    fps: 24,
    width: 1280,
    height: 720,
    video: '',
    shapes: [],
  };
}

export function sortKeys(shape: Shape): void {
  shape.keys.sort((a, b) => a.frame - b.frame);
}

export function keyAt(shape: Shape, frame: number): Keyframe | null {
  return shape.keys.find((k) => k.frame === frame) ?? null;
}

/** The outline at a frame: the key itself, or a linear blend of the two keys around it. */
export function evalShape(shape: Shape, frame: number): Point[] {
  const keys = shape.keys;
  if (!keys.length) return [];
  if (frame <= keys[0].frame) return keys[0].points;
  const last = keys[keys.length - 1];
  if (frame >= last.frame) return last.points;
  for (let i = 0; i < keys.length - 1; i += 1) {
    const a = keys[i];
    const b = keys[i + 1];
    if (frame >= a.frame && frame <= b.frame) {
      const span = b.frame - a.frame;
      const t = span <= 0 ? 0 : (frame - a.frame) / span;
      const n = Math.min(a.points.length, b.points.length);
      const out: Point[] = [];
      for (let j = 0; j < n; j += 1) {
        out.push({
          x: a.points[j].x + (b.points[j].x - a.points[j].x) * t,
          y: a.points[j].y + (b.points[j].y - a.points[j].y) * t,
        });
      }
      return out;
    }
  }
  return last.points;
}

/** The key on this frame, created from the interpolated outline when it is missing. */
export function ensureKey(shape: Shape, frame: number): Keyframe {
  const existing = keyAt(shape, frame);
  if (existing) return existing;
  const points = evalShape(shape, frame).map((p) => ({ ...p }));
  const key: Keyframe = { frame, points };
  shape.keys.push(key);
  sortKeys(shape);
  return key;
}

/** Insert a point on an edge, at `t` along it, in every key so the topology stays equal. */
export function insertPointEveryKey(shape: Shape, edge: number, t: number): void {
  for (const key of shape.keys) {
    const a = key.points[edge];
    const b = key.points[(edge + 1) % key.points.length];
    if (!a || !b) continue;
    key.points.splice(edge + 1, 0, {
      x: a.x + (b.x - a.x) * t,
      y: a.y + (b.y - a.y) * t,
    });
  }
}

/** Remove one point from every key. Returns false when a shape would fall under three points. */
export function deletePointEveryKey(shape: Shape, index: number): boolean {
  if (!shape.keys.length) return false;
  if (shape.keys[0].points.length <= 3) return false;
  for (const key of shape.keys) {
    if (index < key.points.length) key.points.splice(index, 1);
  }
  return true;
}

export function cloneShapes(shapes: Shape[]): Shape[] {
  return structuredClone(shapes);
}

/** Read a project back, dropping anything that cannot be drawn. */
export function normalizeProject(data: unknown): Project {
  const p = data as Partial<Project> | null;
  if (!p || p.app !== 'daruma-roto' || !Array.isArray(p.shapes)) {
    throw new Error('Not a Daruma Roto project');
  }
  const base = emptyProject();
  const shapes: Shape[] = p.shapes
    .filter((s): s is Shape => Boolean(s) && Array.isArray(s.keys) && s.keys.length > 0)
    .map((s) => ({
      id: String(s.id || uid()),
      name: String(s.name || 'Shape'),
      color: /^#[0-9a-f]{6}$/i.test(String(s.color)) ? String(s.color) : PALETTE[0],
      visible: s.visible !== false,
      keys: s.keys
        .filter((k) => k && Number.isFinite(k.frame) && Array.isArray(k.points))
        .map((k) => ({
          frame: Math.max(0, Math.round(k.frame)),
          points: k.points
            .filter((pt) => pt && Number.isFinite(pt.x) && Number.isFinite(pt.y))
            .map((pt) => ({ x: pt.x, y: pt.y })),
        }))
        .sort((a, b) => a.frame - b.frame),
    }))
    .filter((s) => s.keys.length > 0 && s.keys[0].points.length >= 3);

  return {
    app: 'daruma-roto',
    version: 1,
    name: String(p.name || 'Untitled'),
    fps: Math.min(120, Math.max(1, Number(p.fps) || base.fps)),
    width: Math.max(1, Number(p.width) || base.width),
    height: Math.max(1, Number(p.height) || base.height),
    video: String(p.video || ''),
    shapes,
  };
}
