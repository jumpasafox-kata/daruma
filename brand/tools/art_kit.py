#!/usr/bin/env python3
"""Shared palette, type, and compositing helpers for Daruma distribution art.

Used by gumroad_art.py, itch_art.py and social_art.py. The mascot source is
always the one-eyed idle app icon; this module only composites it, never
redraws it.
"""

from pathlib import Path
from typing import Optional

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parents[2]
ICON = ROOT / "brand" / "png" / "daruma-icon-idle-1024.png"

INK = (23, 21, 18)
GLOW = (86, 66, 44, 150)
WARM = (243, 239, 230)
MUTED = (166, 157, 142)
RED = (208, 52, 44)
LINE = (54, 48, 40)
GEORGIA = "/System/Library/Fonts/Supplemental/Georgia.ttf"
ARIAL = "/System/Library/Fonts/Supplemental/Arial.ttf"


def font(path: str, size: int) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype(path, size)


def background(w: int, h: int, cx: int, cy: int, r: int,
               inset: Optional[int] = 36) -> Image.Image:
    img = Image.new("RGB", (w, h), INK)
    glow = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    g = ImageDraw.Draw(glow)
    g.ellipse((cx - r, cy - r, cx + r, cy + r), fill=GLOW)
    glow = glow.filter(ImageFilter.GaussianBlur(r * 0.28))
    img = Image.alpha_composite(img.convert("RGBA"), glow).convert("RGB")
    if inset is not None:
        d = ImageDraw.Draw(img)
        d.rectangle((inset, inset, w - inset - 1, h - inset - 1), outline=LINE, width=1)
    return img


def add_icon(img: Image.Image, size: int, xy: tuple[int, int]) -> Image.Image:
    icon = Image.open(ICON).convert("RGBA").resize((size, size), Image.LANCZOS)
    base = img.convert("RGBA")
    base.alpha_composite(icon, xy)
    return base.convert("RGB")


def spaced(draw: ImageDraw.ImageDraw, xy: tuple[int, int], text: str,
           f: ImageFont.FreeTypeFont, fill: tuple[int, int, int], tracking: float) -> None:
    x, y = xy
    for ch in text:
        draw.text((x, y), ch, font=f, fill=fill, anchor="ls")
        x += f.getlength(ch) + tracking


def spaced_center(draw: ImageDraw.ImageDraw, xy: tuple[int, int], text: str,
                  f: ImageFont.FreeTypeFont, fill: tuple[int, int, int], tracking: float) -> None:
    cx, y = xy
    width = sum(f.getlength(ch) for ch in text) + tracking * (len(text) - 1)
    spaced(draw, (round(cx - width / 2), y), text, f, fill, tracking)
