#!/usr/bin/env python3
"""Build 1990s-rave-flyer style promo posters for Daruma.

    python3 brand/tools/rave_flyers.py

Composites the existing one-eyed idle app icon (brand/png/daruma-icon-idle-1024.png)
with flyer art made in Pillow: halftone bursts, sunbursts, chrome type, xerox grain
and perspective grids. The mascot is not redrawn or changed; the first eye stays
the doll's own left eye (cx=624) and no plate is put behind him.

Writes four 1080x1350 PNGs to brand/dist/rave/.
"""

import math
import random
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageOps

from art_kit import ICON, ROOT, font

OUT = ROOT / "brand" / "dist" / "rave"
SUP = "/System/Library/Fonts/Supplemental/"
IMPACT = SUP + "Impact.ttf"
DIN = SUP + "DIN Condensed Bold.ttf"
BLACK = SUP + "Arial Black.ttf"
MONO = SUP + "Andale Mono.ttf"
FUTURA = SUP + "Futura.ttc"

W, H = 1080, 1350
URL = "GITHUB.COM/JUMPASAFOX-KATA/DARUMA/RELEASES"
HANDLE = "@DARUMASEQUENCER"


# ------------------------------------------------------------------ helpers
def vgrad(w, h, stops):
    strip = Image.new("RGB", (1, h))
    px = strip.load()
    for y in range(h):
        t = y / max(h - 1, 1)
        for i in range(len(stops) - 1):
            t0, c0 = stops[i]
            t1, c1 = stops[i + 1]
            if t0 <= t <= t1:
                k = (t - t0) / (t1 - t0) if t1 > t0 else 0
                px[0, y] = tuple(round(c0[j] + (c1[j] - c0[j]) * k) for j in range(3))
                break
    return strip.resize((w, h))


def text(img, xy, s, f, fill, anchor="la", stroke=0, stroke_fill=None, tracking=0):
    d = ImageDraw.Draw(img)
    if tracking:
        x, y = xy
        total = sum(f.getlength(c) for c in s) + tracking * (len(s) - 1)
        if anchor[0] == "m":
            x -= total / 2
        elif anchor[0] == "r":
            x -= total
        for c in s:
            d.text((x, y), c, font=f, fill=fill, anchor="l" + anchor[1],
                   stroke_width=stroke, stroke_fill=stroke_fill)
            x += f.getlength(c) + tracking
    else:
        d.text(xy, s, font=f, fill=fill, anchor=anchor,
               stroke_width=stroke, stroke_fill=stroke_fill)


def sunburst(img, cx, cy, n, colors, phase=0.0, alpha=255):
    w, h = img.size
    r = int(math.hypot(max(cx, w - cx), max(cy, h - cy))) + 4
    ov = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(ov)
    for i in range(n):
        a0 = phase + i * 2 * math.pi / n
        a1 = phase + (i + 1) * 2 * math.pi / n
        c = colors[i % len(colors)]
        d.polygon([(cx, cy),
                   (cx + r * math.cos(a0), cy + r * math.sin(a0)),
                   (cx + r * math.cos(a1), cy + r * math.sin(a1))],
                  fill=c + (alpha,))
    img.alpha_composite(ov)


def halftone(img, cx, cy, radius, color, spacing=24, max_dot=None, alpha=255):
    w, h = img.size
    ov = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(ov)
    max_dot = max_dot or spacing * 0.56
    for y in range(spacing // 2, h + spacing, spacing):
        for x in range(spacing // 2, w + spacing, spacing):
            dist = math.hypot(x - cx, y - cy)
            if dist > radius:
                continue
            r = max_dot * (1 - dist / radius)
            if r < 0.7:
                continue
            d.ellipse((x - r, y - r, x + r, y + r), fill=color + (alpha,))
    img.alpha_composite(ov)


def add_doll(img, cx, cy, size, glow=None):
    if glow:
        g = Image.new("RGBA", img.size, (0, 0, 0, 0))
        r = int(size * 0.46)
        ImageDraw.Draw(g).ellipse((cx - r, cy - r, cx + r, cy + r), fill=glow)
        img.alpha_composite(g.filter(ImageFilter.GaussianBlur(r * 0.28)))
    icon = Image.open(ICON).convert("RGBA").resize((size, size), Image.LANCZOS)
    img.alpha_composite(icon, (int(cx - size / 2), int(cy - size / 2)))


def chrome_text(img, cx, cy, s, f, outline=10, anchor="mm", shadow=True,
                stops=None):
    w, h = img.size
    mask = Image.new("L", (w, h), 0)
    ImageDraw.Draw(mask).text((cx, cy), s, font=f, fill=255, anchor=anchor)
    edge = Image.new("L", (w, h), 0)
    ImageDraw.Draw(edge).text((cx, cy), s, font=f, fill=255, stroke_width=outline,
                              stroke_fill=255, anchor=anchor)
    if shadow:
        sm = Image.new("L", (w, h), 0)
        sm.paste(edge, (8, 12))
        sh = Image.new("RGBA", (w, h), (0, 0, 0, 0))
        sh.putalpha(sm.point(lambda v: int(v * 0.6)))
        img.alpha_composite(sh.filter(ImageFilter.GaussianBlur(7)))
    layer = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    layer.paste((10, 10, 20, 255), (0, 0), edge)
    box = mask.getbbox()
    if box:
        stops = stops or [(0, (255, 255, 255)), (.26, (168, 214, 255)),
                          (.44, (36, 70, 150)), (.50, (6, 10, 30)),
                          (.56, (124, 196, 255)), (.63, (255, 255, 255)),
                          (.82, (224, 240, 255)), (1, (44, 84, 150))]
        grad = vgrad(box[2] - box[0], box[3] - box[1], stops).convert("RGBA")
        gl = Image.new("RGBA", (w, h), (0, 0, 0, 0))
        gl.paste(grad, (box[0], box[1]))
        layer.paste(gl, (0, 0), mask)
    img.alpha_composite(layer)


def grain(img, amount=16, seed=7):
    random.seed(seed)
    noise = Image.effect_noise(img.size, amount).convert("L")
    if seed % 2:
        noise = ImageOps.invert(noise)
    ov = Image.new("RGBA", img.size, (255, 255, 255, 0))
    ov.putalpha(noise.point(lambda v: int(abs(v - 128) * 0.35)))
    return Image.alpha_composite(img, ov)


def scanlines(img, step=5, alpha=46):
    ov = Image.new("RGBA", img.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(ov)
    for y in range(0, img.size[1], step):
        d.line((0, y, img.size[0], y), fill=(0, 0, 0, alpha))
    return Image.alpha_composite(img, ov)


def finish(img, name, do_grain=True):
    if do_grain:
        img = grain(img)
    img.convert("RGB").save(OUT / name, "PNG", optimize=True)
    path = OUT / name
    print(f"wrote {path.relative_to(ROOT)} {W}x{H} {path.stat().st_size} bytes")


# ------------------------------------------------------------------ 1. ACID
def flyer_acid():
    img = Image.new("RGBA", (W, H), (239, 255, 0, 255))
    halftone(img, W // 2, 720, 700, (255, 42, 109), spacing=26)
    ov = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(ov)
    for r in range(140, 620, 64):
        d.ellipse((W // 2 - r, 720 - r, W // 2 + r, 720 + r),
                  outline=(20, 16, 20, 255), width=10)
    img.alpha_composite(ov)
    add_doll(img, W // 2, 720, 620)

    d = ImageDraw.Draw(img)
    d.rectangle((0, 0, W, 76), fill=(18, 14, 18, 255))
    text(img, (W // 2, 38), "STRANGE LOOPS AUDIO  *  DARUMA  *  v0.2.0",
         font(MONO, 23), (239, 255, 0, 255), "mm", tracking=2)

    text(img, (W // 2 + 12, 262), "DARUMA", font(IMPACT, 262),
         (255, 42, 109, 255), "mm")
    text(img, (W // 2, 248), "DARUMA", font(IMPACT, 262), (20, 16, 20, 255), "mm")

    d.rectangle((60, 392, W - 60, 468), fill=(20, 16, 20, 255))
    text(img, (W // 2, 430), "MICROTONAL TRACKER SEQUENCER",
         font(DIN, 56), (239, 255, 0, 255), "mm", tracking=8)

    d.rectangle((0, 1060, W, H), fill=(20, 16, 20, 255))
    text(img, (W // 2, 1112), "ANY-EDO TUNING. EVERY DEGREE.",
         font(IMPACT, 62), (239, 255, 0, 255), "mm")
    text(img, (W // 2, 1192), "FREE 0.2.0  *  MAC  *  WIN  *  LINUX",
         font(MONO, 26), (255, 42, 109, 255), "mm", tracking=3)
    text(img, (W // 2, 1244), URL, font(MONO, 22), (243, 239, 230, 255),
         "mm", tracking=1)
    text(img, (W // 2, 1294), HANDLE, font(MONO, 22), (166, 157, 142, 255),
         "mm", tracking=4)
    finish(img, "flyer-acid-1080x1350.png")


# ---------------------------------------------------------------- 2. CHROME
def flyer_chrome():
    img = vgrad(W, H, [(0, (6, 8, 28)), (.55, (4, 10, 34)),
                       (1, (20, 6, 44))]).convert("RGBA")
    horizon = 980
    ov = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(ov)
    for i in range(-12, 13):
        d.line((W // 2 + i * 40, H, W // 2 + i * 260, horizon),
               fill=(0, 240, 255, 190), width=2)
    for k in range(1, 15):
        y = horizon + int((H - horizon) * (k / 15) ** 2.2)
        d.line((0, y, W, y), fill=(255, 60, 210, 150), width=2)
    d.line((0, horizon, W, horizon), fill=(255, 255, 255, 255), width=4)
    img.alpha_composite(ov)

    # rings around the doll
    ov = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(ov)
    for r, c, wd in ((340, (0, 240, 255, 220), 6), (392, (255, 60, 210, 200), 3)):
        d.ellipse((W // 2 - r, 690 - r, W // 2 + r, 690 + r), outline=c, width=wd)
    img.alpha_composite(ov.filter(ImageFilter.GaussianBlur(1)))
    add_doll(img, W // 2, 690, 600, glow=(0, 170, 255, 120))

    chrome_text(img, W // 2, 218, "DARUMA", font(BLACK, 172), outline=10)
    text(img, (W // 2, 366), "MICROTONAL TRACKER SEQUENCER",
         font(MONO, 27), (0, 240, 255, 255), "mm", tracking=5)
    d = ImageDraw.Draw(img)
    d.rectangle((300, 398, W - 300, 402), fill=(255, 60, 210, 255))
    band = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    ImageDraw.Draw(band).rectangle((0, 1024, W, H), fill=(6, 4, 24, 235))
    img.alpha_composite(band)

    text(img, (W // 2, 1094), "ANY-EDO TUNING", font(IMPACT, 86),
         (255, 60, 210, 255), "mm", stroke=4, stroke_fill=(10, 8, 30, 255))
    text(img, (W // 2, 1172), "EVERY DEGREE.", font(IMPACT, 86),
         (0, 240, 255, 255), "mm", stroke=4, stroke_fill=(10, 8, 30, 255))
    text(img, (W // 2, 1248), "FREE 0.2.0  *  MAC  *  WIN  *  LINUX",
         font(MONO, 25), (243, 239, 230, 255), "mm", tracking=3)
    text(img, (W // 2, 1296), URL + "  *  " + HANDLE,
         font(MONO, 19), (166, 157, 142, 255), "mm", tracking=1)
    img = scanlines(img)
    finish(img, "flyer-chrome-1080x1350.png")


# ----------------------------------------------------------------- 3. XEROX
def photocopy_doll(img, cx, cy, size):
    ic = Image.open(ICON).convert("RGBA").resize((size, size), Image.LANCZOS)
    gray = ImageOps.autocontrast(ImageOps.grayscale(ic), cutoff=2)
    gray = gray.point(lambda v: 0 if v < 118 else min(255, int((v - 118) * 190 / 137)))
    ink = Image.new("RGBA", ic.size, (24, 22, 20, 255))
    ink.putalpha(ImageChops.multiply(ImageOps.invert(gray), ic.getchannel("A")))
    img.alpha_composite(ink, (int(cx - size / 2), int(cy - size / 2)))


def stamp(img, cx, cy, s, f, color, angle=-14):
    box = 520
    layer = Image.new("RGBA", (box, box), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    d.ellipse((16, 16, box - 16, box - 16), outline=color, width=12)
    d.ellipse((44, 44, box - 44, box - 44), outline=color, width=4)
    d.text((box // 2, box // 2), s, font=f, fill=color, anchor="mm")
    layer = layer.rotate(angle, resample=Image.BICUBIC)
    img.alpha_composite(layer, (int(cx - box / 2), int(cy - box / 2)))


def flyer_xerox():
    img = Image.new("RGBA", (W, H), (236, 232, 220, 255))
    # photocopy streaks and dust
    random.seed(42)
    ov = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(ov)
    for _ in range(900):
        x = random.randint(0, W)
        y = random.randint(0, H)
        r = random.randint(1, 3)
        d.ellipse((x - r, y - r, x + r, y + r),
                  fill=(24, 22, 20, random.randint(30, 110)))
    for _ in range(14):
        x = random.randint(0, W)
        d.line((x, 0, x + random.randint(-40, 40), H),
               fill=(24, 22, 20, random.randint(8, 22)), width=random.randint(2, 10))
    img.alpha_composite(ov)

    text(img, (60, 92), "ONE EYE OPEN.", font(MONO, 30), (24, 22, 20, 255),
         "lm", tracking=3)
    text(img, (W - 60, 92), "EST. 2026", font(MONO, 30), (24, 22, 20, 255),
         "rm", tracking=3)
    d = ImageDraw.Draw(img)
    d.line((60, 120, W - 60, 120), fill=(24, 22, 20, 255), width=4)

    text(img, (W // 2 + 8, 286), "DARUMA", font(IMPACT, 272),
         (208, 52, 44, 255), "mm")
    text(img, (W // 2, 274), "DARUMA", font(IMPACT, 272), (24, 22, 20, 255), "mm")

    d.rectangle((60, 420, W - 60, 490), fill=(24, 22, 20, 255))
    text(img, (W // 2, 456), "MICROTONAL TRACKER SEQUENCER",
         font(DIN, 54), (236, 232, 220, 255), "mm", tracking=9)

    photocopy_doll(img, 570, 800, 660)
    stamp(img, 880, 1020, "FREE", font(IMPACT, 124), (208, 52, 44, 255))

    d.rectangle((0, 1110, W, H), fill=(24, 22, 20, 255))
    text(img, (W // 2, 1162), "ANY-EDO TUNING. EVERY DEGREE.",
         font(IMPACT, 60), (236, 232, 220, 255), "mm")
    text(img, (W // 2, 1234), "v0.2.0  /  MAC  /  WIN  /  LINUX",
         font(MONO, 28), (208, 52, 44, 255), "mm", tracking=4)
    text(img, (W // 2, 1288), URL + "  /  " + HANDLE,
         font(MONO, 20), (236, 232, 220, 255), "mm", tracking=1)
    img = grain(img, amount=26, seed=11)
    finish(img, "flyer-xerox-1080x1350.png")


# -------------------------------------------------------------- 4. SUNBURST
def flyer_sunburst():
    img = Image.new("RGBA", (W, H), (12, 10, 16, 255))
    sunburst(img, W // 2, 620, 28, [(255, 86, 0), (16, 12, 20)])
    ov = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(ov)
    d.ellipse((W // 2 - 340, 620 - 340, W // 2 + 340, 620 + 340),
              fill=(16, 12, 20, 255))
    d.ellipse((W // 2 - 340, 620 - 340, W // 2 + 340, 620 + 340),
              outline=(0, 240, 255, 255), width=12)
    d.ellipse((W // 2 - 372, 620 - 372, W // 2 + 372, 620 + 372),
              outline=(255, 214, 0, 255), width=4)
    img.alpha_composite(ov)
    add_doll(img, W // 2, 620, 540)

    text(img, (W // 2 + 10, 172), "DARUMA", font(IMPACT, 214),
         (255, 42, 109, 255), "mm", stroke=12, stroke_fill=(12, 10, 16, 255))
    text(img, (W // 2, 158), "DARUMA", font(IMPACT, 214),
         (255, 214, 0, 255), "mm", stroke=12, stroke_fill=(12, 10, 16, 255))

    d = ImageDraw.Draw(img)
    d.rectangle((0, 1030, W, 1122), fill=(0, 240, 255, 255))
    text(img, (W // 2, 1076), "MICROTONAL TRACKER SEQUENCER",
         font(DIN, 62), (12, 10, 16, 255), "mm", tracking=9)
    text(img, (W // 2, 1176), "ANY-EDO TUNING. EVERY DEGREE.",
         font(IMPACT, 58), (243, 239, 230, 255), "mm")
    text(img, (W // 2, 1244), "FREE 0.2.0  *  MAC  *  WIN  *  LINUX",
         font(MONO, 26), (255, 214, 0, 255), "mm", tracking=3)
    text(img, (W // 2, 1294), URL + "  *  " + HANDLE,
         font(MONO, 19), (243, 239, 230, 255), "mm", tracking=1)
    img = scanlines(img, step=6, alpha=34)
    finish(img, "flyer-sunburst-1080x1350.png", do_grain=False)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    flyer_acid()
    flyer_chrome()
    flyer_xerox()
    flyer_sunburst()


if __name__ == "__main__":
    main()
