#!/usr/bin/env python3
"""Build the itch.io cover from the existing Daruma app icon.

    python3 brand/tools/itch_art.py

Reads brand/png/daruma-icon-idle-1024.png (the one-eyed app icon) and writes
brand/dist/itch/cover-630x500.png. The cover is 315:250 and names every
desktop platform. The mascot is not redrawn or changed; this only composites
the existing icon with storefront type.
"""

import json

from PIL import ImageDraw

from art_kit import (ARIAL, GEORGIA, MUTED, RED, ROOT, WARM, add_icon,
                     background, font, spaced)

OUT = ROOT / "brand" / "dist" / "itch"
VERSION = json.loads((ROOT / "package.json").read_text(encoding="utf-8"))["version"]


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    title = font(GEORGIA, 66)
    body = font(GEORGIA, 32)
    kicker = font(ARIAL, 13.5)
    platform = font(ARIAL, 18)
    badge = font(ARIAL, 18)
    tiny = font(ARIAL, 15)

    cover = background(630, 500, 165, 255, 215, inset=20)
    cover = add_icon(cover, 330, (-4, 86))
    d = ImageDraw.Draw(cover)
    d.text((278, 172), "DARUMA", font=title, fill=WARM, anchor="ls")
    spaced(d, (280, 204), "TRIFECTA  \u00b7  MICROTONAL TRACKER", kicker, RED, 1.8)
    d.rectangle((280, 222, 376, 226), fill=RED)
    d.text((278, 294), "Any-EDO tuning.", font=body, fill=WARM, anchor="ls")
    d.text((278, 338), "Every degree.", font=body, fill=WARM, anchor="ls")
    d.text((280, 398), "macOS 12+  \u00b7  Windows  \u00b7  Linux",
           font=platform, fill=WARM, anchor="ls")
    d.rounded_rectangle((280, 421, 382, 461), radius=9, fill=RED)
    d.text((331, 442), "FREE", font=badge, fill=WARM, anchor="mm")
    d.text((394, 442), f"{VERSION}  \u00b7  GPL-3.0-or-later",
           font=tiny, fill=MUTED, anchor="lm")

    path = OUT / "cover-630x500.png"
    cover.save(path, "PNG", optimize=True)
    print(f"wrote {path.relative_to(ROOT)} {cover.size[0]}x{cover.size[1]} {path.stat().st_size} bytes")


if __name__ == "__main__":
    main()
