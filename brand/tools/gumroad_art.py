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
VERSION = "0.3.0"
DMG_LABEL = "14 MB"


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    title = font(GEORGIA, 104)
    body = font(GEORGIA, 40)
    kicker = font(ARIAL, 18)
    small = font(ARIAL, 18)
    badge = font(ARIAL, 20)
    tiny = font(ARIAL, 17)

    cover = background(1280, 720, 350, 360, 340)
    cover = add_icon(cover, 620, (36, 46))
    d = ImageDraw.Draw(cover)
    d.text((680, 260), "DARUMA", font=title, fill=WARM, anchor="ls")
    spaced(d, (682, 304), "MICROTONAL TRACKER SEQUENCER", kicker, RED, 3.2)
    d.rectangle((682, 332, 782, 336), fill=RED)
    d.text((680, 416), "Any-EDO tuning.", font=body, fill=WARM, anchor="ls")
    d.text((680, 472), "Every degree.", font=body, fill=WARM, anchor="ls")
    d.text((682, 570), "macOS 12+  \u00b7  Apple silicon & Intel", font=small, fill=MUTED, anchor="ls")
    d.rounded_rectangle((680, 612, 806, 660), radius=10, fill=RED)
    d.text((743, 638), "FREE", font=badge, fill=WARM, anchor="mm")
    d.text((824, 640), f"{VERSION}  \u00b7  {DMG_LABEL}", font=tiny, fill=MUTED, anchor="lm")
    cover.save(OUT / "cover-1280x720.png", "PNG", optimize=True)

    thumb = background(1024, 1024, 512, 470, 420)
    thumb = add_icon(thumb, 760, (132, 30))
    d = ImageDraw.Draw(thumb)
    d.text((512, 900), "DARUMA", font=font(GEORGIA, 48), fill=WARM, anchor="ms")
    d.rectangle((482, 922, 542, 926), fill=RED)
    d.text((512, 970), f"FREE  \u00b7  {VERSION}", font=font(ARIAL, 18), fill=MUTED, anchor="ms")
    thumb.save(OUT / "thumbnail-1024.png", "PNG", optimize=True)

    for path in (OUT / "cover-1280x720.png", OUT / "thumbnail-1024.png"):
        im = Image.open(path)
        print(f"wrote {path.relative_to(ROOT)} {im.size[0]}x{im.size[1]} {path.stat().st_size} bytes")


if __name__ == "__main__":
    main()
