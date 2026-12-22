#!/usr/bin/env python3
"""Scene classes for the Daruma tutorial videos."""
import math
from PIL import Image, ImageDraw
from vgfx import *

FORMATS = {
    'v': dict(key='v', W=1080, H=1920, vert=True),
    'h': dict(key='h', W=1920, H=1080, vert=False),
}

STYLES = {
    'gw': (GEORGIA, WARM), 'gr': (GEORGIA, RED), 'gi': (GEORGIA_I, WARM), 'gim': (GEORGIA_I, MUTED),
    'gm': (GEORGIA, MUTED), 'grh': (GEORGIA, RED_HOT),
    'aw': (ARIAL, WARM), 'am': (ARIAL, MUTED), 'ar': (ARIAL, RED), 'ad': (ARIAL, DIM),
    'ab': (ARIAL_B, WARM), 'abr': (ARIAL_B, RED), 'abm': (ARIAL_B, MUTED),
}


def S(text, style, size):
    fp, fill = STYLES[style]
    return (text, fp, size, fill)


def make_topbar(fmt, ep_no, ep_short):
    W, H = fmt['W'], fmt['H']
    layer = Image.new('RGBA', (W, H), (0, 0, 0, 0))
    if fmt['vert']:
        x, y, dolln, fsz = 60, 104, 46, 26
    else:
        x, y, dolln, fsz = 90, 38, 44, 25
    layer.alpha_composite(doll(dolln), (x, y - 2))
    tx = x + dolln + 16
    t, w, h = T1('DARUMA', ARIAL_B, fsz, WARM, tracking=5)
    layer.alpha_composite(t, (tx, y + (dolln - h) // 2 + 1))
    sx = tx + w + 16
    dot, wd, hd = T1('·', ARIAL_B, fsz, MUTED)
    layer.alpha_composite(dot, (sx, y + (dolln - hd) // 2 + 1))
    st, ws, hs = T1(ep_short, ARIAL_B, fsz - 4, MUTED, tracking=4)
    layer.alpha_composite(st, (sx + wd + 12, y + (dolln - hs) // 2 + 1))
    num, wn, hn = T1(f'{ep_no} / 04', ARIAL_B, fsz - 4, MUTED, tracking=3)
    rx = (W - 100) if fmt['vert'] else (W - 90)
    layer.alpha_composite(num, (rx - wn, y + (dolln - hn) // 2 + 1))
    return layer


def make_keys(items, size=28):
    """Row of keycaps with labels -> RGBA, w, h."""
    parts, x, h = [], 0, 0
    kh = int(size * 2.15)
    for key, label in items:
        kt, kw, khh = T1(key, ARIAL_B, size, WARM)
        bw = int(kw + size * 1.25)
        box = Image.new('RGBA', (bw + 8, kh + 8), (0, 0, 0, 0))
        d = ImageDraw.Draw(box)
        d.rounded_rectangle((4, 4, 4 + bw, 4 + kh), radius=13, fill=(46, 42, 36, 255), outline=(114, 102, 84, 255), width=2)
        d.line((4 + 12, 4 + kh - 2, 4 + bw - 12, 4 + kh - 2), fill=(20, 18, 16, 200), width=2)
        box.alpha_composite(kt, (4 + (bw - kw) // 2, 4 + (kh - khh) // 2 - 1))
        lw = 0
        lt = lh = None
        if label:
            lt, lw, lh = T1(label, ARIAL, int(size * 1.18), MUTED)
            lw = lw + 16
        lay = Image.new('RGBA', (bw + 8 + lw, kh + 8), (0, 0, 0, 0))
        lay.alpha_composite(box, (0, 0))
        if label:
            lay.alpha_composite(lt, (bw + 8 + 16, 4 + (kh - lh) // 2))
        parts.append((lay, x))
        x += bw + 8 + lw + 38
        h = kh + 8
    out = Image.new('RGBA', (max(1, x - 38), h), (0, 0, 0, 0))
    for lay, px in parts:
        out.alpha_composite(lay, (px, 0))
    return out, out.width, out.height


def make_chips(items, size=32):
    """Row of pill chips -> RGBA, w, h. items: [(text, active), ...]"""
    parts, x, h = [], 0, 0
    ph = int(size * 1.95)
    for text, active in items:
        tt, tw, th = T1(text, ARIAL_B, size, WARM if active else MUTED)
        pw = int(tw + size * 1.7)
        box = Image.new('RGBA', (pw + 8, ph + 8), (0, 0, 0, 0))
        d = ImageDraw.Draw(box)
        if active:
            d.rounded_rectangle((4, 4, 4 + pw, 4 + ph), radius=ph // 2, fill=RED + (255,))
        else:
            d.rounded_rectangle((4, 4, 4 + pw, 4 + ph), radius=ph // 2, fill=(34, 31, 27, 255), outline=LINE + (255,), width=2)
        box.alpha_composite(tt, (4 + (pw - tw) // 2, 4 + (ph - th) // 2 - 1))
        parts.append((box, x))
        x += pw + 8 + 14
        h = ph + 8
    out = Image.new('RGBA', (max(1, x - 14), h), (0, 0, 0, 0))
    for lay, px in parts:
        out.alpha_composite(lay, (px, 0))
    return out, out.width, out.height


def make_step(num, label, fmt, size=28):
    """Step pill + tracked label -> RGBA, w, h."""
    dsz = 48 if fmt['vert'] else 44
    lay = Image.new('RGBA', (10, 10), (0, 0, 0, 0))
    circ = Image.new('RGBA', (dsz + 4, dsz + 4), (0, 0, 0, 0))
    d = ImageDraw.Draw(circ)
    d.ellipse((2, 2, 2 + dsz, 2 + dsz), fill=RED + (255,))
    nt, nw, nh = T1(num, ARIAL_B, int(dsz * 0.54), WARM)
    circ.alpha_composite(nt, (2 + (dsz - nw) // 2, 2 + (dsz - nh) // 2 - 1))
    lt, lw, lh = T1(label, ARIAL_B, size, MUTED, tracking=4)
    W = dsz + 4 + 18 + lw
    H = max(dsz + 4, lh + 2)
    lay = Image.new('RGBA', (W, H), (0, 0, 0, 0))
    lay.alpha_composite(circ, (0, (H - dsz - 4) // 2))
    lay.alpha_composite(lt, (dsz + 22, (H - lh) // 2 + 1))
    return lay, W, H


def make_strip(width, height=124):
    """Designed arrangement strip for Techno 01 -> full RGBA, w, h (for reveal)."""
    segs = [('A', 4, (64, 92, 120)), ('B', 4, (78, 106, 76)), ('C', 8, (100, 76, 104)),
            ('D', 4, (124, 106, 64)), ('C', 4, (100, 76, 104)), ('A', 4, (64, 92, 120))]
    gap = 6
    total = sum(c for _, c, _ in segs)
    avail = width - gap * (len(segs) - 1)
    img = Image.new('RGBA', (width, height), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    x = 0.0
    for name, count, col in segs:
        w = avail * count / total
        box = (int(round(x)), 0, int(round(x + w)), height)
        d.rounded_rectangle(box, radius=16, fill=col + (255,))
        # soft top highlight + bottom shade
        d.line((box[0] + 18, 3, box[2] - 18, 3), fill=(255, 255, 255, 26), width=2)
        lab = f'{name} ×{count}'
        lt, lw, lh = T1(lab, ARIAL_B, 36, WARM)
        bars = count * 4
        bl, bw, bh = T1(f'{bars} bars', ARIAL, 23, (235, 229, 218))
        d.text((box[0] + 20, height // 2 - 14), lab, font=font(ARIAL_B, 36), fill=WARM + (255,), anchor='ls')
        d.text((box[0] + 21, height // 2 + 28), f'{bars} bars', font=font(ARIAL, 23), fill=(240, 234, 222, 210), anchor='ls')
        x += w + gap
    return img


# ============================================================ Hook
class HookScene:
    show_topbar = False

    def __init__(self, ep, fmt, d, kicker, head_segs, sub, liss=(3, 4, 1.1), head_w=None):
        self.ep, self.fmt, self.d = ep, fmt, d
        self.kicker, self.head_segs, self.sub, self.liss = kicker, head_segs, sub, liss
        self.head_w = head_w

    def prepare(self):
        f = self.fmt
        W, H = f['W'], f['H']
        if f['vert']:
            self.base_bg = bg_plain(W, H, glows=[(540, 640, 680, GLOW, 165)], vig=92, key='hookv')
            self.fig = (540, 596, 300, 232)   # cx, cy, rx, ry
            self.doll = doll(158)
            self.x, self.k_y, self.h_y = 84, 948, 1012
            self.hw = self.head_w or 912
            self.rule_y = None
            self.k_lay, self.k_w, self.k_h = T1(self.kicker, ARIAL_B, 30, RED, tracking=6)
            self.h_lay, self.h_h = T(self.head_segs, self.hw, line_h=1.05)
            self.sub_y = self.h_y + self.h_h + 34
            self.s_lay, self.s_h = T([(self.sub, GEORGIA_I, 46, MUTED)], self.hw, 1.28)
        else:
            self.base_bg = bg_plain(W, H, glows=[(1480, 520, 820, GLOW, 170)], vig=92, key='hookh2')
            self.fig = (1490, 524, 356, 314)
            self.doll = doll(196)
            self.x, self.k_y, self.h_y = 130, 318, 384
            self.hw = self.head_w or 1000
            self.k_lay, self.k_w, self.k_h = T1(self.kicker, ARIAL_B, 28, RED, tracking=6)
            self.h_lay, self.h_h = T(self.head_segs, self.hw, line_h=1.05)
            self.sub_y = self.h_y + self.h_h + 32
            self.s_lay, self.s_h = T([(self.sub, GEORGIA_I, 44, MUTED)], self.hw, 1.28)
        self.rule = Image.new('RGBA', (104, 6), RED + (255,))

    def frame(self, tl):
        f = self.fmt
        W, H = f['W'], f['H']
        base = self.base_bg.convert('RGBA')
        cx, cy, rx, ry = self.fig
        a, b, delta = self.liss
        prog = ease_out(tl / 1.35)
        draw_lissajous(base, cx, cy, rx, ry, a, b, delta, rot=-0.7 + 0.10 * tl, phase=0.30 * tl, color=RED, alpha=185, width=3, progress=prog)
        # doll in the middle of the figure
        dp = ease_back((tl - 0.25) / 0.7)
        if dp > 0:
            dn = self.doll
            scale = 0.86 + 0.14 * dp
            if abs(scale - 1.0) > 0.004:
                dn = dn.resize((int(self.doll.width * scale), int(self.doll.height * scale)), Image.LANCZOS)
            dx = cx - dn.width // 2
            dy = cy - dn.height // 2 + math.sin(tl * 1.3) * 4
            put(base, dn, dx, dy, clamp(dp))
        fade(base, self.k_lay, self.x, self.k_y, tl, 0.12, 0.4, 14)
        # red rule under kicker grows
        rp = ease_out((tl - 0.25) / 0.6)
        if rp > 0:
            put(base, self.rule.crop((0, 0, max(1, int(104 * rp)), 6)), self.x, self.k_y - 26)
        fade(base, self.h_lay, self.x, self.h_y, tl, 0.22, 0.5, 26)
        fade(base, self.s_lay, self.x, self.sub_y, tl, 0.62, 0.5, 16)
        return base.convert('RGB')


# ============================================================ End card
class EndScene:
    show_topbar = False

    def __init__(self, ep, fmt, d, ep_no, liss=(3, 4, 1.1)):
        self.ep, self.fmt, self.d = ep, fmt, d
        self.ep_no, self.liss = ep_no, liss

    def prepare(self):
        f = self.fmt
        W, H = f['W'], f['H']
        URL = 'strangeloops.gumroad.com/l/daruma'
        self.wordmark, ww, wh = T1('DARUMA', GEORGIA, 170 if f['vert'] else 156, WARM, tracking=12)
        self.kick, kw, kh = T1('MICROTONAL TRACKER SEQUENCER', ARIAL_B, 29 if f['vert'] else 27, RED, tracking=6)
        self.tag, th = T([('Any-EDO tuning. Every degree.', GEORGIA_I, 46 if f['vert'] else 44, WARM)], None, 1.25)
        self.free, fw, fh = T1('Free for macOS 12+  ·  Apple silicon & Intel', ARIAL, 36 if f['vert'] else 33, MUTED)
        # pill
        ut, uw, uh = T1(URL, ARIAL_B, 33 if f['vert'] else 31, WARM)
        pw, ph = int(uw + 92), int(uh + 46)
        pill = Image.new('RGBA', (pw + 8, ph + 8), (0, 0, 0, 0))
        d = ImageDraw.Draw(pill)
        d.rounded_rectangle((4, 4, 4 + pw, 4 + ph), radius=ph // 2, fill=RED + (255,))
        pill.alpha_composite(ut, (4 + (pw - uw) // 2, 4 + (ph - uh) // 2 - 1))
        self.pill = pill
        self.pw, self.ph = pw, ph
        self.rule = Image.new('RGBA', (110, 6), RED + (255,))
        self.dot1, self.dot2 = (100, 28, 24), (120, 112, 100)  # unused
        # layout
        if f['vert']:
            self.base_bg = bg_plain(W, H, glows=[(540, 760, 660, GLOW, 170)], vig=94, key='endv')
            self.fig = (540, 520, 330, 250)
            self.dolln = 292
            self.doll_xy = (540 - 146, 404)
            self.wm_xy = ((W - ww) // 2, 700)
            self.rule_xy = ((W - 110) // 2 - 42, 900)  # x adjusted for layer pad
            self.kick_xy = ((W - kw) // 2, 936)
            self.tag_xy = ((W - self.tag.width) // 2, 1004)
            self.free_xy = ((W - fw) // 2, 1112)
            self.pill_xy = ((W - pw) // 2 - 4, 1200)
        else:
            self.base_bg = bg_plain(W, H, glows=[(430, 540, 620, GLOW, 170)], vig=94, key='endh')
            self.fig = (430, 540, 330, 290)
            self.dolln = 352
            self.doll_xy = (430 - 176, 540 - 176 + 6)
            tx = 800
            self.wm_xy = (tx, 214)
            self.rule_xy = (tx + 2, 396)
            self.kick_xy = (tx + 4, 430)
            self.tag_xy = (tx + 2, 494)
            self.free_xy = (tx + 4, 598)
            self.pill_xy = (tx - 4, 678)
        self.wm_w = ww

    def frame(self, tl):
        f = self.fmt
        base = self.base_bg.convert('RGBA')
        cx, cy, rx, ry = self.fig
        a, b, delta = self.liss
        draw_lissajous(base, cx, cy, rx, ry, a, b, delta, rot=1.1 + 0.12 * tl, phase=0.22 * tl, color=RED, alpha=80, width=2, progress=clamp(0.35 + tl * 0.5))
        # doll
        p = ease_back((tl - 0.05) / 0.75)
        if p > 0:
            dn = doll(self.dolln)
            base.alpha_composite(dn, self.doll_xy)
        # wordmark tracks in: letter spacing animates by scaling layer in from 1.04 -> 1.0
        wp = ease_out((tl - 0.15) / 0.6)
        if wp > 0:
            wm = self.wordmark
            if wp < 0.999:
                sc = 1.05 - 0.05 * wp
                wm2 = wm.resize((int(wm.width * sc), int(wm.height * sc)), Image.LANCZOS)
            else:
                wm2 = wm
            put(base, wm2, (self.wm_xy[0] + self.wm_w / 2) - wm2.width / 2, self.wm_xy[1] + wm.height / 2 - wm2.height / 2, wp)
        rp = ease_out((tl - 0.35) / 0.55)
        if rp > 0:
            put(base, self.rule.crop((0, 0, max(1, int(110 * rp)), 6)), self.rule_xy[0], self.rule_xy[1])
        fade(base, self.kick, self.kick_xy[0], self.kick_xy[1], tl, 0.45, 0.4, 12)
        fade(base, self.tag, self.tag_xy[0], self.tag_xy[1], tl, 0.55, 0.4, 14)
        fade(base, self.free, self.free_xy[0], self.free_xy[1], tl, 0.7, 0.4, 12)
        pp = ease_back((tl - 0.8) / 0.5)
        if pp > 0:
            put(base, self.pill, self.pill_xy[0], self.pill_xy[1] + (1 - pp) * 14, clamp(pp))
        return base.convert('RGB')


# ============================================================ Demo scene
class DemoScene:
    show_topbar = True

    def __init__(self, ep, fmt, d, spec):
        self.ep, self.fmt, self.d, self.spec = ep, fmt, d, spec
        self.paras_spec = spec.get('paras', [])
        self.keys_spec = spec.get('keys', [])
        self.chips_spec = spec.get('chips', [])  # list of {'t': delay, 'items': [(text, active)...]}
        self.card_ov = []

    def _crop(self):
        # A Still carries its crop; a pre-clipped Seq gets crop=(...) beside the source.
        return getattr(self.spec['src'], 'crop', None) or self.spec['crop']

    def _cv(self, x, y):
        c = self._crop()
        u, v = (x - c[0]) / (c[2] - c[0]), (y - c[1]) / (c[3] - c[1])
        if not (0 <= u <= 1 and 0 <= v <= 1):
            raise ValueError(f"overlay point ({x}, {y}) is outside the crop {c} in episode {self.ep['no']} step {self.spec['step'][0]}")
        return u, v

    def prepare(self):
        f = self.fmt
        W, H = f['W'], f['H']
        spec = self.spec
        self.base_bg = bg_plain(W, H, glows=spec.get('glows', [(W - 80, 60, 620, GLOW, 70)]), vig=86, key=f"demo{spec.get('bgkey', '')}")
        self.topbar = make_topbar(f, self.ep['no'], self.ep['short'])
        # step + headline
        self.step_lay, self.step_w, self.step_h = make_step(spec['step'][0], spec['step'][1], f, size=28 if f['vert'] else 26)
        head_size = spec.get('head_size')
        head_segs = spec['head']
        if f['vert']:
            self.tx = 60
            self.tw = 920
            self.step_xy = (60, 224)
            self.head_xy = (58, 290)
            self.head_lay, self.head_h = T(head_segs, self.tw, line_h=1.06)
        else:
            self.tx = 96
            self.tw = 560
            self.step_xy = (96, 168)
            self.head_xy = (94, 232)
            self.head_lay, self.head_h = T(head_segs, self.tw, line_h=1.06)
        # card geometry
        src = spec['src']
        aspect = src.aspect
        if f['vert']:
            cw = int(spec.get('card_w', 920))
            ch = int(round(cw / aspect))
            cy = self.head_xy[1] + self.head_h + spec.get('card_gap', 36)
            box = (60, cy, cw, ch)
            self.card = Card(box, src, zoom=spec.get('zoom', (1.0, 1.035)), focus=spec.get('focus', (0.5, 0.5)))
            self.below_y = cy + ch + 42
            self.para_w = 920
        else:
            wmax, hmax = 1150, 840
            if spec.get('card_fit'):
                cw, ch, cx, cy = spec['card_fit']
            else:
                cw = min(wmax, hmax * aspect)
                ch = cw / aspect
                cx = 690 + (wmax - cw) / 2
                cy = spec.get('card_y', 120 + (hmax - ch) / 2)
            box = (cx, cy, cw, ch)
            self.card = Card(box, src, zoom=spec.get('zoom', (1.0, 1.03)), focus=spec.get('focus', (0.5, 0.5)))
            self.below_y = 232 + self.head_h + 36
            self.para_w = 552
        # overlays (CSS -> normalised)
        for o in spec.get('overlays', []):
            o2 = {k: v for k, v in o.items() if k not in ('spot', 'rings', 'ptr')}
            if 'spot' in o:
                x0, y0, x1, y1 = o['spot']
                o2['spot'] = self._cv(x0, y0) + self._cv(x1, y1)
            if 'rings' in o:
                o2['rings'] = [self._cv(b[0], b[1]) + self._cv(b[2], b[3]) for b in o['rings']]
            if 'ptr' in o:
                o2['ptr'] = [(t, *self._cv(x, y)) for (t, x, y) in o['ptr']]
                o2['clicks'] = o.get('clicks', [])
            self.card_ov.append(o2)
        # paragraphs
        self.paras = []
        yy = self.below_y
        for i, p in enumerate(self.paras_spec):
            segs = p['segs']
            lay, h = T(segs, self.para_w, line_h=1.33)
            t0 = p.get('t', 0.32 + 0.22 * i)
            self.paras.append((lay, self.tx, yy, t0))
            yy += h + 10
        self.para_end = yy
        # keys / chips
        self.blk = None
        if self.keys_spec:
            lay, w, h = make_keys(self.keys_spec, size=27 if f['vert'] else 25)
            self.blk = (lay, self.tx, self.para_end + 24)
            self.blk_end = self.para_end + 24 + h
        elif self.chips_spec:
            self.blk = None
            self.chips = []
            chipsize = 33 if f['vert'] else 30
            avail = 920 if f['vert'] else 560
            for cs in self.chips_spec:
                lay, w, h = make_chips(cs['items'], size=chipsize)
                if w > avail and len(cs['items']) > 2:
                    # Too wide for the text column: stack the chips in two rows.
                    half = (len(cs['items']) + 1) // 2
                    rows = [make_chips(cs['items'][:half], size=chipsize), make_chips(cs['items'][half:], size=chipsize)]
                    gap = 12
                    lay = Image.new('RGBA', (max(r[1] for r in rows), sum(r[2] for r in rows) + gap * (len(rows) - 1)), (0, 0, 0, 0))
                    yy = 0
                    for r, rw, rh in rows:
                        lay.alpha_composite(r, (0, yy))
                        yy += rh + gap
                    h = lay.height
                self.chips.append((lay, self.tx, self.para_end + 26, 0.4 + cs.get('t', 0.0)))
            self.blk_end = self.para_end + 26 + max(c[0].height for c in self.chips)
        else:
            self.blk_end = self.para_end
        self.spec['_layout_bottom'] = self.blk_end

    def frame(self, tl):
        f = self.fmt
        W, H = f['W'], f['H']
        base = self.base_bg.convert('RGBA')
        # text first (behind card? no overlap anyway)
        fade(base, self.step_lay, self.step_xy[0], self.step_xy[1], tl, 0.04, 0.32, 10)
        fade(base, self.head_lay, self.head_xy[0], self.head_xy[1], tl, 0.10, 0.42, 16)
        self.card.draw(base, tl, self.d, overlays=self.card_ov)
        for lay, x, y, t0 in self.paras:
            fade(base, lay, x, y, tl, t0, 0.36, 14)
        if self.blk:
            lay, x, y = self.blk
            fade(base, lay, x, y, tl, 0.55, 0.36, 10)
        if getattr(self, 'chips', None):
            for lay, x, y, t0 in self.chips:
                p = ease_back((tl - t0) / 0.4)
                if p > 0:
                    a = clamp((tl - t0) / 0.2)
                    if t0 > 0:
                        # later chips replace earlier ones
                        prev = [c for c in self.chips if c[3] < t0]
                        if prev and tl < t0 + 0.01:
                            pass
                    put(base, lay, x, y + (1 - clamp(p)) * 12, a)
        base.alpha_composite(self.topbar)
        return base.convert('RGB')


# ============================================================ Tuning scene (Ep1 S2)
class TuningScene:
    show_topbar = True

    def __init__(self, ep, fmt, d, spec):
        self.ep, self.fmt, self.d, self.spec = ep, fmt, d, spec

    def prepare(self):
        f = self.fmt
        W, H = f['W'], f['H']
        self.base_bg = bg_plain(W, H, glows=[(W - 80, 60, 620, GLOW, 70)], vig=86, key='tune')
        self.topbar = make_topbar(f, self.ep['no'], self.ep['short'])
        self.step_lay, sw, sh = make_step('2', 'SEE THE TUNING', f, size=28 if f['vert'] else 26)
        src = Still('grid-idle', (8, 36, 304, 402))
        if f['vert']:
            self.tx, self.tw = 60, 920
            self.step_xy = (60, 224)
            self.head_xy = (58, 290)
            self.head_lay, self.head_h = T([S('See the tuning.', 'gw', 84)], 920, 1.06)
            card_top = self.head_xy[1] + self.head_h + 36
            cw = 440
            ch = int(round(cw / src.aspect))
            self.card = Card((60, card_top, cw, ch), src, zoom=(1.0, 1.025), focus=(0.5, 0.36))
            mx = 552
            self.m1v, w1v, h1v = T1('31', GEORGIA, 150, WARM)
            self.m1l, h1l = T([S('equal steps', 'aw', 38), S('in one octave.', 'aw', 38)], 440, 1.28)
            self.m2v, w2v, h2v = T1('38.71¢', GEORGIA, 104, RED_HOT)
            self.m2l, h2l = T([S('per step', 'aw', 38)], 440, 1.28)
            self.m1_xy = (mx, card_top + 4)
            self.m1l_xy = (mx + 4, card_top + 4 + h1v + 2)
            self.sep_y = card_top + 4 + h1v + 2 + h1l + 22
            self.m2_xy = (mx - 2, self.sep_y + 20)
            self.m2l_xy = (mx + 4, self.sep_y + 20 + h2v + 4)
            self.para_xy = (60, max(card_top + ch, self.m2l_xy[1] + h2l) + 40)
            self.para_w = 920
            self.keys_spec = [('Space', 'play'), ('31-EDO', 'pick a tuning')]
        else:
            self.tx, self.tw = 96, 560
            self.step_xy = (96, 168)
            self.head_xy = (94, 232)
            self.head_lay, self.head_h = T([S('See the tuning.', 'gw', 78)], 560, 1.06)
            aspect = src.aspect
            ch = 800
            cw = int(round(ch * aspect))
            self.card = Card((930, 140, cw, ch), src, zoom=(1.0, 1.025), focus=(0.5, 0.36))
            self.para_xy = (96, 232 + self.head_h + 34)
            self.para_w = 552
            self.keys_spec = []
        self.para_lay, self.para_h = T(self.spec['paras'][0]['segs'], self.para_w, line_h=1.33)
        if f['vert']:
            self.keys_lay, kw, kh = make_keys(self.keys_spec, size=27)
            self.keys_xy = (60, self.para_xy[1] + self.para_h + 26)
            self.spec['_layout_bottom'] = self.keys_xy[1] + kh
        else:
            self.keys_lay = None
            # metric rows sit at the bottom of the left column
            my = self.para_xy[1] + self.para_h + 42
            self.m1v, w1v, h1v = T1('31', GEORGIA, 88, WARM)
            self.m1l, h1l = T([S('equal steps\nper octave', 'am', 30)], 300, 1.25)
            self.m2v, w2v, h2v = T1('38.71¢', GEORGIA, 70, RED_HOT)
            self.m2l, h2l = T([S('per step', 'am', 30)], 300, 1.25)
            self.my = my
            self.m1_xy = (96, my)
            self.m1l_xy = (104, my + h1v + 4)
            self.m2_xy = (342, my + 14)
            self.m2l_xy = (346, my + 14 + h2v + 4)
            self.spec['_layout_bottom'] = my + max(h1v + h1l, 14 + h2v + h2l)

    def frame(self, tl):
        f = self.fmt
        base = self.base_bg.convert('RGBA')
        fade(base, self.step_lay, self.step_xy[0], self.step_xy[1], tl, 0.04, 0.32, 10)
        fade(base, self.head_lay, self.head_xy[0], self.head_xy[1], tl, 0.10, 0.42, 16)
        self.card.draw(base, tl, self.d)
        if f['vert']:
            fade(base, self.m1v, self.m1_xy[0], self.m1_xy[1], tl, 0.38, 0.45, 18)
            fade(base, self.m1l, self.m1l_xy[0], self.m1l_xy[1], tl, 0.5, 0.4, 12)
            rp = ease_out((tl - 0.6) / 0.5)
            if rp > 0:
                d = ImageDraw.Draw(base)
                d.line((self.m1_xy[0] + 4, self.sep_y, self.m1_xy[0] + 4 + int(220 * rp), self.sep_y), fill=LINE + (255,), width=2)
            fade(base, self.m2v, self.m2_xy[0], self.m2_xy[1], tl, 0.85, 0.45, 18)
            fade(base, self.m2l, self.m2l_xy[0], self.m2l_xy[1], tl, 0.98, 0.4, 12)
            fade(base, self.para_lay, self.para_xy[0], self.para_xy[1], tl, 1.45, 0.45, 14)
            fade(base, self.keys_lay, self.keys_xy[0], self.keys_xy[1], tl, 1.9, 0.4, 10)
        else:
            fade(base, self.para_lay, self.para_xy[0], self.para_xy[1], tl, 0.35, 0.42, 14)
            fade(base, self.m1v, self.m1_xy[0], self.m1_xy[1], tl, 0.8, 0.45, 16)
            fade(base, self.m1l, self.m1l_xy[0], self.m1l_xy[1], tl, 0.9, 0.4, 12)
            fade(base, self.m2v, self.m2_xy[0], self.m2_xy[1], tl, 1.05, 0.45, 16)
            fade(base, self.m2l, self.m2l_xy[0], self.m2l_xy[1], tl, 1.15, 0.4, 12)
        base.alpha_composite(self.topbar)
        return base.convert('RGB')


# ============================================================ Arranger scene (Ep4 S2)
class ArrangerScene:
    show_topbar = True

    def __init__(self, ep, fmt, d, spec):
        self.ep, self.fmt, self.d, self.spec = ep, fmt, d, spec

    def prepare(self):
        f = self.fmt
        W, H = f['W'], f['H']
        self.base_bg = bg_plain(W, H, glows=[(W - 80, 60, 620, GLOW, 70)], vig=86, key='arr')
        self.topbar = make_topbar(f, self.ep['no'], self.ep['short'])
        self.step_lay, sw, sh = make_step('2', 'OPEN THE ARRANGER', f, size=28 if f['vert'] else 26)
        src = Still('techno-focus-fit', (6, 152, 1099, 386))
        self.strip = make_strip(920 if f['vert'] else 1150, height=124 if f['vert'] else 132)
        if f['vert']:
            self.tx, self.tw = 60, 920
            self.step_xy = (60, 224)
            self.head_xy = (58, 290)
            self.head_lay, self.head_h = T([S('Follow the order.', 'gw', 84)], 920, 1.06)
            card_top = self.head_xy[1] + self.head_h + 36
            cw = 920
            ch = int(round(cw / src.aspect))
            self.card = Card((60, card_top, cw, ch), src, zoom=(1.0, 1.03), focus=(0.3, 0.5))
            self.strip_xy = (60, card_top + ch + 26)
            self.below_y = self.strip_xy[1] + self.strip.height + 34
            self.para_w = 920
        else:
            self.tx, self.tw = 96, 560
            self.step_xy = (96, 168)
            self.head_xy = (94, 232)
            self.head_lay, self.head_h = T([S('Follow the order.', 'gw', 78)], 560, 1.06)
            cw = 1150
            ch = cw / src.aspect
            self.card = Card((690, 300, cw, ch), src, zoom=(1.0, 1.03), focus=(0.3, 0.5))
            self.strip_xy = (690, 300 + ch + 34)
            self.below_y = 232 + self.head_h + 36
            self.para_w = 552
        for i, p in enumerate(self.spec['paras']):
            lay, h = T(p['segs'], self.para_w, line_h=1.33)
            setattr(self, f'p{i}', (lay, self.tx, self.below_y if f['vert'] else self.below_y, p.get('t', 0.35 + i * 0.25)))
            self.below_y += h + 10
        self.spec['_layout_bottom'] = self.below_y

    def frame(self, tl):
        f = self.fmt
        base = self.base_bg.convert('RGBA')
        fade(base, self.step_lay, self.step_xy[0], self.step_xy[1], tl, 0.04, 0.32, 10)
        fade(base, self.head_lay, self.head_xy[0], self.head_xy[1], tl, 0.10, 0.42, 16)
        self.card.draw(base, tl, self.d)
        # strip reveal
        rp = ease_io((tl - 0.45) / 0.95)
        if rp > 0.004:
            sw = max(2, int(self.strip.width * rp))
            put(base, self.strip.crop((0, 0, sw, self.strip.height)), self.strip_xy[0], self.strip_xy[1] + 6)
        if tl > 1.5:
            # slow playhead sweeping across the strip
            sp = clamp((tl - 1.5) / (self.d - 1.9))
            px = self.strip_xy[0] + sp * self.strip.width
            ov = Image.new('RGBA', base.size, (0, 0, 0, 0))
            d = ImageDraw.Draw(ov)
            y0, y1 = self.strip_xy[1] - 4, self.strip_xy[1] + self.strip.height + 8
            pa = int(190 * clamp((tl - 1.5) / 0.3) * clamp((self.d - tl) / 0.4))
            d.line((px, y0, px, y1), fill=(250, 244, 232, pa), width=3)
            d.polygon([(px - 9, y0 - 12), (px + 9, y0 - 12), (px, y0 - 1)], fill=(250, 244, 232, pa))
            base.alpha_composite(ov)
        for i in range(len(self.spec['paras'])):
            lay, x, y, t0 = getattr(self, f'p{i}')
            fade(base, lay, x, y, tl, t0, 0.36, 14)
        base.alpha_composite(self.topbar)
        return base.convert('RGB')
