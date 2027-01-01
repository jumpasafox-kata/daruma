#!/usr/bin/env python3
"""Build the Gumroad cover and thumbnail from the existing Daruma app icon.

    python3 brand/tools/gumroad_art.py

Reads brand/png/daruma-icon-idle-1024.png (the one-eyed app icon) and writes
brand/dist/gumroad/cover-1280x720.png and thumbnail-1024.png. The mascot is not
redrawn or changed; this only composites the existing icon with storefront type.
"""

from pathlib import Path

from PIL import Image, ImageDraw

from art_kit import (ARIAL, GEORGIA, MUTED, RED, ROOT, WARM, add_icon,
                     background, font, spaced)

OUT = ROOT / "brand" / "dist" / "gumroad"
VERSION = "0.5.0"
DMG_LABEL = "16 MB"


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    title = font(GEORGIA, 104)
    subtitle = font(GEORGIA, 62)
    body = font(GEORGIA, 34)
    detail = font(ARIAL, 20)
    kicker = font(ARIAL, 18)
    small = font(ARIAL, 18)
    badge = font(ARIAL, 20)
    tiny = font(ARIAL, 17)

    cover = background(1280, 720, 350, 360, 340)
    cover = add_icon(cover, 620, (36, 46))
    d = ImageDraw.Draw(cover)
    spaced(d, (682, 134), "MICROTONAL TRACKER  \u00b7  THREE APPS", kicker, MUTED, 2.6)
    d.text((680, 252), "DARUMA", font=title, fill=WARM, anchor="ls")
    d.text((680, 330), "TRIFECTA", font=subtitle, fill=RED, anchor="ls")
    d.rectangle((682, 356, 782, 360), fill=RED)
    d.text((680, 432), "Daruma Tauri is complete.", font=body, fill=WARM, anchor="ls")
    d.text((682, 472), "Rusty and B-type are experimental.", font=detail, fill=MUTED, anchor="ls")
    d.text((682, 566), "macOS 12+  \u00b7  Apple silicon & Intel", font=small, fill=MUTED, anchor="ls")
    d.rounded_rectangle((680, 606, 806, 654), radius=10, fill=RED)
    d.text((743, 632), "FREE", font=badge, fill=WARM, anchor="mm")
    d.text((824, 634), f"{VERSION}  \u00b7  {DMG_LABEL}", font=tiny, fill=MUTED, anchor="lm")
    cover.save(OUT / "cover-1280x720.png", "PNG", optimize=True)

    thumb = background(1024, 1024, 512, 470, 420)
    thumb = add_icon(thumb, 760, (132, 30))
    d = ImageDraw.Draw(thumb)
    d.text((512, 900), "DARUMA", font=font(GEORGIA, 48), fill=WARM, anchor="ms")
    d.rectangle((482, 918, 542, 922), fill=RED)
    d.text((512, 966), f"TRIFECTA  \u00b7  FREE  \u00b7  {VERSION}", font=font(ARIAL, 18), fill=MUTED, anchor="ms")
    thumb.save(OUT / "thumbnail-1024.png", "PNG", optimize=True)

    for path in (OUT / "cover-1280x720.png", OUT / "thumbnail-1024.png"):
        im = Image.open(path)
        print(f"wrote {path.relative_to(ROOT)} {im.size[0]}x{im.size[1]} {path.stat().st_size} bytes")


if __name__ == "__main__":
    main()
