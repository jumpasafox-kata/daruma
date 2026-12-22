#!/usr/bin/env python3
"""Motion-graphics toolkit for the Daruma tutorial videos (Pillow only).

Used by scenes.py, episodes.py and build.py in this folder. The look comes from
the brand palette and the two brand typefaces (Georgia and Arial). The mascot is
always brand/png/daruma-idle-512.png; this module composites it, never redraws it.
"""
import functools
import glob as _glob
import math
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont, ImageFilter, ImageChops

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BRAND = ROOT / 'brand' / 'png'
ASSETS = HERE / 'stills'
FRAMES = HERE / 'frames'

INK = (23, 21, 18)
WARM = (243, 239, 230)
MUTED = (166, 157, 142)
DIM = (116, 108, 96)
RED = (208, 52, 44)
RED_HOT = (238, 92, 60)
ORANGE = (241, 106, 50)
LINE = (62, 55, 45)
GLOW = (96, 70, 42)

GEORGIA = '/System/Library/Fonts/Supplemental/Georgia.ttf'
GEORGIA_B = '/System/Library/Fonts/Supplemental/Georgia Bold.ttf'
GEORGIA_I = '/System/Library/Fonts/Supplemental/Georgia Italic.ttf'
ARIAL = '/System/Library/Fonts/Supplemental/Arial.ttf'
ARIAL_B = '/System/Library/Fonts/Supplemental/Arial Bold.ttf'
# Fonts that carry the ⌘ (place of interest) glyph that Arial and Georgia lack.
_w6 = sorted(_glob.glob('/System/Library/Fonts/*W6.ttc'))
CMD_BOLD = _w6[0] if _w6 else '/Library/Fonts/Arial Unicode.ttf'
CMD_REG = '/Library/Fonts/Arial Unicode.ttf'

TAU = math.pi * 2


def clamp(x, a=0.0, b=1.0):
    return a if x < a else b if x > b else x


def ease_out(t):
    t = clamp(t)
    return 1 - (1 - t) ** 3


def ease_io(t):
    t = clamp(t)
    return t * t * (3 - 2 * t)


def ease_back(t):
    t = clamp(t)
    s = 1.35
    return 1 + (s + 1) * (t - 1) ** 3 + s * (t - 1) ** 2


@functools.lru_cache(maxsize=256)
def font(path, size):
    return ImageFont.truetype(path, int(size))


def _cmd_font(f):
    return font(CMD_BOLD if 'Bold' in (f.path or '') else CMD_REG, f.size)


def _word_w(word, f, tracking):
    if '\u2318' in word:
        cf = _cmd_font(f)
        w = sum((cf.getlength(c) if c == '\u2318' else f.getlength(c)) for c in word)
        return w + (len(word) - 1) * tracking if tracking else w
    if not tracking:
        return f.getlength(word)
    return sum(f.getlength(c) + tracking for c in word) - tracking


def T(segs, max_w, line_h=1.2, tracking=0.0, align='left'):
    """Rich text block. segs = [(text, fontpath, size, fill), ...].
    Returns RGBA image of width max_w (or tight when max_w is None) and its height."""
    tight = max_w is None
    if tight:
        max_w = 20000
    # tokenise
    lines, cur, cur_w = [], [], 0.0

    def flush():
        nonlocal cur, cur_w
        if cur:
            lines.append(cur)
            cur, cur_w = [], 0.0

    for seg in segs:
        text, fp, size, fill = seg
        f = font(fp, size)
        parts = text.split('\n')
        for bi, part in enumerate(parts):
            if bi > 0:
                flush()
            for word in [w for w in part.split(' ') if w != '']:
                sp = (f.getlength(' ') + tracking) if cur else 0.0
                ww = _word_w(word, f, tracking)
                if cur and cur_w + sp + ww > max_w:
                    flush()
                    sp = 0.0
                cur.append((word, f, fill, cur_w + sp, ww))
                cur_w += sp + ww
    flush()
    if not lines:
        return Image.new('RGBA', (1, 1), (0, 0, 0, 0)), 1
    # metrics
    rows, y, maxw = [], 0.0, 0.0
    for ln in lines:
        a = max(tok[1].getmetrics()[0] for tok in ln)
        d = max(tok[1].getmetrics()[1] for tok in ln)
        lh = (a + d) * line_h
        lw = ln[-1][3] + ln[-1][4]
        maxw = max(maxw, lw)
        rows.append((ln, y, a, lh, lw))
        y += lh
    H = int(math.ceil(y)) + 2
    W = int(math.ceil(maxw if tight else max_w))
    img = Image.new('RGBA', (W, H), (0, 0, 0, 0))
    dr = ImageDraw.Draw(img)
    for ln, ly, a, lh, lw in rows:
        base_y = ly + a + (lh - (a + max(tok[1].getmetrics()[1] for tok in ln))) / 2
        if align == 'center':
            ox = (W - lw) / 2
        elif align == 'right':
            ox = W - lw
        else:
            ox = 0
        for word, f, fill, tx, ww in ln:
            if tracking:
                x = ox + tx
                cf = _cmd_font(f) if '\u2318' in word else None
                for c in word:
                    if c == '\u2318':
                        dr.text((x, base_y), c, font=cf, fill=fill, anchor='ls')
                        x += cf.getlength(c) + tracking
                    else:
                        dr.text((x, base_y), c, font=f, fill=fill, anchor='ls')
                        x += f.getlength(c) + tracking
            elif '\u2318' in word:
                x = ox + tx
                cf = _cmd_font(f)
                buf = ''
                for c in word:
                    if c == '\u2318':
                        if buf:
                            dr.text((x, base_y), buf, font=f, fill=fill, anchor='ls')
                            x += f.getlength(buf)
                            buf = ''
                        dr.text((x, base_y), c, font=cf, fill=fill, anchor='ls')
                        x += cf.getlength(c)
                    else:
                        buf += c
                if buf:
                    dr.text((x, base_y), buf, font=f, fill=fill, anchor='ls')
            else:
                dr.text((ox + tx, base_y), word, font=f, fill=fill, anchor='ls')
    return img, H


def T1(text, fp, size, fill, tracking=0.0):
    """Single-line tight text -> (img, w, h)."""
    img, h = T([(text, fp, size, fill)], None, 1.0, tracking, 'left')
    return img, img.width, h


def put(base, layer, x, y, alpha=1.0):
    """Paste RGBA layer on RGBA/RGB base with an opacity factor."""
    if alpha <= 0.004:
        return
    x, y = int(round(x)), int(round(y))
    if alpha >= 0.996:
        base.paste(layer, (x, y), layer)
    else:
        a = layer.getchannel('A').point(lambda v: int(v * alpha))
        base.paste(layer, (x, y), a)


def fade(base, layer, x, y, t, t0, d=0.35, rise=14, alpha=1.0):
    """Fade/slide-in helper: layer appears at t0 over d seconds, rising by `rise` px."""
    p = ease_out((t - t0) / d) if d > 0 else (1.0 if t >= t0 else 0.0)
    if p <= 0:
        return
    put(base, layer, x, y + (1 - p) * rise, alpha * p)


# ---------------------------------------------------------------- backgrounds
@functools.lru_cache(maxsize=16)
def _radial(size, strength, color, power=2.0):
    r = int(size)
    g = Image.radial_gradient('L').resize((2 * r, 2 * r), Image.BICUBIC)
    # PIL's radial gradient reaches 181 (not 0) at the square's edge; pull that to zero so no seam shows
    lut = [int(strength * max(0.0, 1 - v / 180.0) ** power) for v in range(256)]
    g = g.point(lut)
    col = Image.new('RGBA', (2 * r, 2 * r), tuple(color) + (255,))
    col.putalpha(g)
    return col


@functools.lru_cache(maxsize=8)
def _noise(W, H):
    n = Image.effect_noise((W // 2, H // 2), 22).resize((W, H), Image.BILINEAR)
    return n


@functools.lru_cache(maxsize=8)
def _vignette(W, H, strength=78):
    g = Image.radial_gradient('L').resize((int(W * 1.35), int(H * 1.35)), Image.BICUBIC)
    g = g.crop(((int(W * 1.35) - W) // 2, (int(H * 1.35) - H) // 2, (int(W * 1.35) - W) // 2 + W, (int(H * 1.35) - H) // 2 + H))
    lut = [int(strength * (v / 255.0) ** 1.8) for v in range(256)]
    a = g.point(lut)
    layer = Image.new('RGBA', (W, H), (6, 5, 4, 255))
    layer.putalpha(a)
    return layer


_BG = {}


def bg_plain(W, H, glows=(), vig=78, grain=0.035, key=None):
    """Cached ink background with glows, vignette and a little grain. Returns RGB copy."""
    k = ('bg', W, H, tuple((g[0], g[1], g[2], tuple(g[3]) if isinstance(g[3], (list, tuple)) else g[3], g[4]) for g in glows), vig, grain, key)
    if k not in _BG:
        base = Image.new('RGBA', (W, H), INK + (255,))
        for cx, cy, r, color, strength in glows:
            base.alpha_composite(_radial(r, strength, color), (int(cx - r), int(cy - r)))
        base.alpha_composite(_vignette(W, H, vig))
        rgb = base.convert('RGB')
        if grain:
            n = _noise(W, H).convert('RGB')
            rgb = Image.blend(rgb, ImageChops.add(rgb, ImageChops.subtract(n, Image.new('RGB', n.size, (128, 128, 128)))), grain)
        _BG[k] = rgb
    return _BG[k].copy()


@functools.lru_cache(maxsize=64)
def doll(n):
    im = Image.open(BRAND / 'daruma-idle-512.png').convert('RGBA')
    return im.resize((int(n), int(n)), Image.LANCZOS)


def draw_lissajous(base, cx, cy, rx, ry, a, b, delta, rot, phase, color=RED, alpha=150, width=3, progress=1.0, n=560, halo=True):
    """Draw an animated Lissajous figure on an RGBA image."""
    if progress <= 0.001:
        return
    layer = Image.new('RGBA', base.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    m = max(2, int(n * clamp(progress)))
    pts = []
    for i in range(m + 1):
        th = (i / n) * TAU
        pts.append((cx + rx * math.sin(a * th + delta + phase), cy + ry * math.sin(b * th + rot)))
    if len(pts) > 1:
        if halo:
            d.line(pts, fill=color + (int(alpha * 0.16),), width=width * 6, joint='curve')
        d.line(pts, fill=color + (int(alpha * 0.55),), width=width * 2, joint='curve')
        d.line(pts, fill=color + (alpha,), width=width, joint='curve')
    base.alpha_composite(layer)


def rounded_mask(w, h, radius):
    m = Image.new('L', (w, h), 0)
    ImageDraw.Draw(m).rounded_rectangle((0, 0, w - 1, h - 1), radius=radius, fill=255)
    return m


# ---------------------------------------------------------------- sources
class Still:
    def __init__(self, name, crop):
        im = Image.open(ASSETS / f'{name}.png').convert('RGB')
        x0, y0, x1, y1 = [int(round(v * 2)) for v in crop]
        self.im = im.crop((x0, y0, x1, y1))
        self.crop = crop
        self.aspect = self.im.width / self.im.height

    def render(self, t, w, h, z, focus):
        cw, ch = self.im.size
        ww, wh = cw / z, ch / z
        cx = min(max(focus[0] * cw, ww / 2), cw - ww / 2)
        cy = min(max(focus[1] * ch, wh / 2), ch - wh / 2)
        box = (int(round(cx - ww / 2)), int(round(cy - wh / 2)), int(round(cx + ww / 2)), int(round(cy + wh / 2)))
        return self.im.crop(box).resize((w, h), Image.LANCZOS), cx / cw, cy / ch


class Seq:
    def __init__(self, prefix, n, fps=10.0, start=0, loop=True):
        self.paths = [str(FRAMES / f'{prefix}-{i:03d}.jpg') for i in range(n)]
        self.fps, self.start, self.loop = fps, start, loop
        self.first = Image.open(self.paths[0]).convert('RGB')
        self.aspect = self.first.width / self.first.height
        self._cache = (None, None)

    def render(self, t, w, h, z, focus):
        n = len(self.paths)
        k = int(t * self.fps)
        if self.loop:
            i = self.start + (k % max(1, n - self.start))
        else:
            i = min(n - 1, self.start + k)
        ci, cim = self._cache
        if ci != i:
            cim = Image.open(self.paths[i]).convert('RGB')
            self._cache = (i, cim)
        cw, ch = cim.size
        ww, wh = cw / z, ch / z
        cx = min(max(focus[0] * cw, ww / 2), cw - ww / 2)
        cy = min(max(focus[1] * ch, wh / 2), ch - wh / 2)
        box = (int(round(cx - ww / 2)), int(round(cy - wh / 2)), int(round(cx + ww / 2)), int(round(cy + wh / 2)))
        return cim.crop(box).resize((w, h), Image.LANCZOS), cx / cw, cy / ch


# ---------------------------------------------------------------- card
class Card:
    def __init__(self, box, source, radius=26, zoom=(1.0, 1.035), focus=(0.5, 0.5), ease=True, border=(88, 78, 65)):
        self.x, self.y, self.w, self.h = [int(round(v)) for v in box]
        self.source, self.radius, self.zoom, self.focus, self.ease = source, radius, zoom, focus, ease
        w, h, r = self.w, self.h, radius
        self.mask = rounded_mask(w, h, r)
        b = Image.new('RGBA', (w, h), (0, 0, 0, 0))
        ImageDraw.Draw(b).rounded_rectangle((0, 0, w - 1, h - 1), radius=r, outline=border + (255,), width=2)
        self.border = b
        pad = 60
        sh = Image.new('RGBA', (w + 2 * pad, h + 2 * pad), (0, 0, 0, 0))
        ImageDraw.Draw(sh).rounded_rectangle((pad, pad, pad + w, pad + h), radius=r, fill=(0, 0, 0, 165))
        self.shadow = sh.filter(ImageFilter.GaussianBlur(26))
        self.pad = pad

    def zoom_at(self, tl, dur):
        z0, z1 = self.zoom
        p = ease_io(clamp(tl / max(dur, 0.001))) if self.ease else 0.0
        return z0 + (z1 - z0) * p

    def pt(self, u, v, z, uc=0.5, vc=0.5):
        return (((u - uc) * z + 0.5) * self.w, ((v - vc) * z + 0.5) * self.h)

    def draw(self, base, tl, dur, overlays=(), radius=None):
        z = self.zoom_at(tl, dur)
        content, uc, vc = self.source.render(tl, self.w, self.h, z, self.focus)
        base.alpha_composite(self.shadow, (self.x - self.pad, self.y - self.pad + 12))
        base.paste(content, (self.x, self.y))
        if overlays:
            ov = Image.new('RGBA', (self.w, self.h), (0, 0, 0, 0))
            for o in overlays:
                self._overlay(ov, o, tl, z, uc, vc)
            ov.putalpha(ImageChops.multiply(ov.getchannel('A'), self.mask))
            base.alpha_composite(ov, (self.x, self.y))
        base.alpha_composite(self.border, (self.x, self.y))

    # ---- overlays (normalised crop coords)
    def _box_px(self, u0, v0, u1, v1, z, uc, vc, pad=0):
        x0, y0 = self.pt(u0, v0, z, uc, vc)
        x1, y1 = self.pt(u1, v1, z, uc, vc)
        return (x0 - pad, y0 - pad, x1 + pad, y1 + pad)

    def _overlay(self, ov, o, tl, z, uc, vc):
        t0 = o.get('t0', 0.0)
        t1 = o.get('t1', 1e9)
        fin = o.get('fin', 0.3)
        fout = o.get('fout', 0.3)
        a = clamp((tl - t0) / fin) * clamp((t1 - tl) / fout)
        if a <= 0.003:
            return
        a = ease_io(a)
        d = ImageDraw.Draw(ov)
        if o.get('spot'):
            u0, v0, u1, v1 = o['spot']
            x0, y0, x1, y1 = self._box_px(u0, v0, u1, v1, z, uc, vc)
            r = o.get('spot_r', 14)
            dim = int(o.get('dim', 105) * a)
            m = Image.new('L', (self.w, self.h), dim)
            ImageDraw.Draw(m).rounded_rectangle((x0, y0, x1, y1), radius=r, fill=0)
            layer = Image.new('RGBA', (self.w, self.h), (10, 9, 8, 255))
            layer.putalpha(m)
            ov.alpha_composite(layer)
        if o.get('rings'):
            for (u0, v0, u1, v1) in o['rings']:
                x0, y0, x1, y1 = self._box_px(u0, v0, u1, v1, z, uc, vc)
                pulse = 0.5 + 0.5 * math.sin(tl * 3.4)
                col = o.get('ring_color', ORANGE)
                rr = o.get('ring_r', 10)
                if o.get('ring_glow', True):
                    # soft outer halo; leave it off when a neighbour cell sits right beside the ring
                    d.rounded_rectangle((x0 - 6, y0 - 6, x1 + 6, y1 + 6), radius=rr + 4, outline=col + (int((70 + 45 * pulse) * a),), width=9)
                    ra = 240
                else:
                    ra = 205 + 40 * pulse
                d.rounded_rectangle((x0, y0, x1, y1), radius=rr, outline=col + (int(ra * a),), width=max(3, o.get('ring_w', 4)))
        if o.get('ptr'):
            keys = o['ptr']  # [(t,u,v), ...]
            clicks = o.get('clicks', [])
            u = v = None
            if tl <= keys[0][0]:
                _, u, v = keys[0]
            elif tl >= keys[-1][0]:
                _, u, v = keys[-1]
            else:
                for k0, k1 in zip(keys, keys[1:]):
                    if k0[0] <= tl <= k1[0]:
                        p = ease_io((tl - k0[0]) / max(1e-6, k1[0] - k0[0]))
                        u = k0[1] + (k1[1] - k0[1]) * p
                        v = k0[2] + (k1[2] - k0[2]) * p
                        break
            if u is not None:
                px, py = self.pt(u, v, z, uc, vc)
                # dark halo behind
                d.ellipse((px - 19, py - 19, px + 19, py + 19), fill=(10, 9, 8, int(110 * a)))
                d.ellipse((px - 14, py - 14, px + 14, py + 14), outline=(255, 250, 240, int(235 * a)), width=3)
                d.ellipse((px - 5, py - 5, px + 5, py + 5), fill=(255, 250, 240, int(245 * a)))
                for c in clicks:
                    dt = tl - c
                    if 0 <= dt <= 0.5:
                        q = dt / 0.5
                        rad = 16 + 30 * ease_out(q)
                        d.ellipse((px - rad, py - rad, px + rad, py + rad), outline=ORANGE + (int(230 * (1 - q) * a),), width=4)
