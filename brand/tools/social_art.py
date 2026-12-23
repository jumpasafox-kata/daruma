#!/usr/bin/env python3
"""Build social profile images, banners, and a launch card for Daruma.

    python3 brand/tools/social_art.py

Reads brand/png/daruma-icon-idle-1024.png (the one-eyed app icon) and writes
PNG files to brand/dist/social/. The mascot is not redrawn or changed; this
only composites the existing icon with the existing storefront palette and type.
"""

import json
from pathlib import Path

from PIL import Image, ImageDraw

from art_kit import (ARIAL, GEORGIA, MUTED, RED, ROOT, WARM, add_icon,
                     background, font, spaced, spaced_center)

OUT = ROOT / "brand" / "dist" / "social"
VERSION = json.loads((ROOT / "package.json").read_text(encoding="utf-8"))["version"]
FREE_LINE = f"FREE {VERSION}  \u00b7  GPL-3.0-or-later"
OUTPUTS = (
    "avatar-1024.png",
    "avatar-512.png",
    "banner-1500x500.png",
    "banner-youtube-2048x1152.png",
    "launch-card-1080x1350.png",
)


def make_avatar() -> None:
    img = background(1024, 1024, 512, 470, 420, inset=None)
    img = add_icon(img, 800, (112, 20))
    img.save(OUT / "avatar-1024.png", "PNG", optimize=True)
    img.resize((512, 512), Image.LANCZOS).save(OUT / "avatar-512.png", "PNG", optimize=True)


def make_wide_banner() -> None:
    img = background(1500, 500, 430, 260, 360, inset=24)
    img = add_icon(img, 470, (35, 15))
    d = ImageDraw.Draw(img)
    d.text((560, 208), "DARUMA", font=font(GEORGIA, 116), fill=WARM, anchor="ls")
    spaced(d, (566, 258), "MICROTONAL TRACKER SEQUENCER", font(ARIAL, 23), RED, 4.0)
    d.rectangle((566, 278, 692, 282), fill=RED)
    d.text((560, 356), "Any-EDO tuning. Every degree.", font=font(GEORGIA, 46), fill=WARM, anchor="ls")
    d.text((566, 412), FREE_LINE,
           font=font(ARIAL, 21), fill=MUTED, anchor="ls")
    img.save(OUT / "banner-1500x500.png", "PNG", optimize=True)


def make_youtube_banner() -> None:
    img = background(2048, 1152, 1024, 520, 560, inset=40)
    img = add_icon(img, 330, (405, 391))
    d = ImageDraw.Draw(img)
    d.text((735, 566), "DARUMA", font=font(GEORGIA, 96), fill=WARM, anchor="ls")
    spaced(d, (739, 604), "MICROTONAL TRACKER SEQUENCER", font(ARIAL, 21), RED, 3.4)
    d.rectangle((739, 620, 859, 624), fill=RED)
    d.text((735, 680), "Any-EDO tuning. Every degree.", font=font(GEORGIA, 38), fill=WARM, anchor="ls")
    d.text((739, 720), FREE_LINE,
           font=font(ARIAL, 19), fill=MUTED, anchor="ls")
    img.save(OUT / "banner-youtube-2048x1152.png", "PNG", optimize=True)


def make_launch_card() -> None:
    img = background(1080, 1350, 540, 540, 480, inset=28)
    img = add_icon(img, 650, (215, 45))
    d = ImageDraw.Draw(img)
    d.text((540, 830), "DARUMA", font=font(GEORGIA, 100), fill=WARM, anchor="ms")
    spaced_center(d, (540, 888), "MICROTONAL TRACKER SEQUENCER", font(ARIAL, 22), RED, 3.6)
    d.rectangle((480, 910, 600, 914), fill=RED)
    d.text((540, 974), "Any-EDO tuning.", font=font(GEORGIA, 42), fill=WARM, anchor="ms")
    d.text((540, 1026), "Every degree.", font=font(GEORGIA, 42), fill=WARM, anchor="ms")
    d.text((540, 1166), FREE_LINE,
           font=font(ARIAL, 21), fill=MUTED, anchor="ms")
    d.text((540, 1214), "daruma-releases.vercel.app", font=font(ARIAL, 23), fill=WARM, anchor="ms")
    d.text((540, 1256), "@darumasequencer", font=font(ARIAL, 19), fill=MUTED, anchor="ms")
    img.save(OUT / "launch-card-1080x1350.png", "PNG", optimize=True)


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    make_avatar()
    make_wide_banner()
    make_youtube_banner()
    make_launch_card()
    for name in OUTPUTS:
        path = OUT / name
        im = Image.open(path)
        print(f"wrote {path.relative_to(ROOT)} {im.size[0]}x{im.size[1]} {path.stat().st_size} bytes")


if __name__ == "__main__":
    main()
