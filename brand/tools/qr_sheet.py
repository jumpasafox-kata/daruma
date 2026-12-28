#!/usr/bin/env python3
"""QR sheet for every Daruma link online.

Builds one poster (ink background, warm cards, one-eyed idle mascot, brand
palette from art_kit.py) plus one clean PNG per link, a PDF and links.txt.
Only links that exist in this repository are included. The Gitee mirror is
still private; its card says so.

    python3 brand/tools/qr_sheet.py --out "$HOME/Desktop/Daruma QR"
"""

import argparse
from pathlib import Path

import segno
from PIL import Image, ImageDraw

from art_kit import ARIAL, GEORGIA, INK, LINE, MUTED, RED, WARM, add_icon, background, font, spaced

LINKS = [
    {
        "slug": "project-page",
        "eyebrow": "Project page",
        "title": "Daruma online",
        "desc": "News, downloads and links to every build.",
        "url": "https://daruma-releases.vercel.app/",
    },
    {
        "slug": "github-releases",
        "eyebrow": "All builds",
        "title": "GitHub Releases",
        "desc": "macOS, Windows and Linux builds, source and SHA256SUMS.",
        "url": "https://github.com/jumpasafox-kata/daruma/releases",
    },
    {
        "slug": "github-repo",
        "eyebrow": "Source code",
        "title": "GitHub repository",
        "desc": "Source, issues and history. GPL-3.0-or-later.",
        "url": "https://github.com/jumpasafox-kata/daruma",
    },
    {
        "slug": "yandex-disk",
        "eyebrow": "Mirror",
        "title": "Yandex Disk",
        "desc": "Earlier macOS, Linux and source files. Own SHA256SUMS. No Windows installer.",
        "url": "https://disk.yandex.ru/d/FoTy6WKyVnLP1A",
    },
    {
        "slug": "gumroad",
        "eyebrow": "Storefront",
        "title": "Gumroad",
        "desc": "Earlier macOS DMG and source archive. Checksums on the page.",
        "url": "https://strangeloops.gumroad.com/l/daruma",
    },
    {
        "slug": "gitee",
        "eyebrow": "Mirror · private",
        "title": "Gitee",
        "desc": "China copy, no Windows installer. Not public yet. Do not share until it opens.",
        "url": "https://gitee.com/jumpasafox/daruma-releases",
    },
]


def qr_matrix(url: str):
    return [[1 if c else 0 for c in row] for row in segno.make(url, error="q").matrix]


def qr_image(url: str, size: int, dark=INK, light=WARM, border: int = 4) -> Image.Image:
    m = qr_matrix(url)
    n = len(m)
    scale = max(1, size // (n + border * 2))
    total = scale * (n + border * 2)
    img = Image.new("RGB", (total, total), light)
    d = ImageDraw.Draw(img)
    for y, row in enumerate(m):
        for x, cell in enumerate(row):
            if cell:
                px = (x + border) * scale
                py = (y + border) * scale
                d.rectangle((px, py, px + scale - 1, py + scale - 1), fill=dark)
    return img


def wrap(text: str, f, width: int) -> list[str]:
    """Wrap text to width. Long URLs break at '/' or between characters."""
    lines, cur = [], ""
    for word in text.split():
        if f.getlength(word) <= width:
            trial = (cur + " " + word).strip()
            if f.getlength(trial) <= width or not cur:
                cur = trial
                continue
            lines.append(cur)
            cur = word
            continue
        if cur:
            lines.append(cur)
            cur = ""
        piece = ""
        for ch in word:
            if f.getlength(piece + ch) > width and piece:
                if ch == "/" or piece.endswith("/"):
                    lines.append(piece + ch)
                    piece = ""
                else:
                    lines.append(piece)
                    piece = ch
            else:
                piece += ch
        cur = piece
    if cur:
        lines.append(cur)
    return lines


def url_wrap(url: str, f, width: int) -> list[str]:
    """Wrap a URL after '/' so no segment breaks mid-word unless it is too long."""
    parts, seg = [], ""
    for ch in url:
        seg += ch
        if ch == "/":
            parts.append(seg)
            seg = ""
    if seg:
        parts.append(seg)
    lines, cur = [], ""
    for p in parts:
        if f.getlength(cur + p) <= width:
            cur += p
        else:
            if cur:
                lines.append(cur)
            cur = ""
            if f.getlength(p) <= width:
                cur = p
            else:
                for c in p:
                    if f.getlength(cur + c) > width and cur:
                        lines.append(cur)
                        cur = c
                    else:
                        cur += c
    if cur:
        lines.append(cur)
    return lines


def poster(out_png: Path) -> None:
    W, H = 1920, 2320
    img = background(W, H, 1480, 180, 760, inset=40)
    d = ImageDraw.Draw(img)

    # Header: mascot at the left, wordmark and tagline beside it.
    img = add_icon(img, 280, (104, 92))
    d = ImageDraw.Draw(img)
    spaced(d, (430, 172), "SCAN TO FIND DARUMA ONLINE", font(ARIAL, 26), RED, 3.2)
    d.text((424, 282), "Daruma", font=font(GEORGIA, 132), fill=WARM, anchor="ls")
    d.text((430, 344), "Microtonal tracker sequencer with any-EDO tuning. Free and open source.",
           font=font(ARIAL, 34), fill=MUTED, anchor="ls")
    d.line((104, 430, W - 104, 430), fill=LINE, width=2)

    # Cards: 2 columns x 3 rows.
    margin, gap, cw, ch = 80, 40, 860, 540
    top = 470
    qr_box = 420
    qr_pad = 44
    text_x_off = qr_pad + qr_box + 36
    text_w = cw - text_x_off - 40

    f_eye = font(ARIAL, 22)
    f_title = font(GEORGIA, 50)
    f_desc = font(ARIAL, 27)
    f_url = font(ARIAL, 20)

    for i, link in enumerate(LINKS):
        col, row = i % 2, i // 2
        x = margin + col * (cw + gap)
        y = top + row * (ch + gap)
        d.rounded_rectangle((x, y, x + cw, y + ch), radius=30, fill=WARM)
        # Thin red tab at the top-left edge of the card, like a seal stamp.
        d.rounded_rectangle((x + 34, y, x + 34 + 84, y + 10), radius=5, fill=RED)

        qr = qr_image(link["url"], qr_box)
        img.paste(qr, (x + qr_pad + (qr_box - qr.width) // 2,
                       y + (ch - qr.height) // 2))
        d = ImageDraw.Draw(img)

        # Text block, vertically centred beside the QR.
        title_lines = wrap(link["title"], f_title, text_w)
        desc_lines = wrap(link["desc"], f_desc, text_w)
        url_lines = url_wrap(link["url"].split("://", 1)[1].rstrip("/"), f_url, text_w)
        eye_h = 28
        title_lh = 58
        desc_lh = 38
        url_lh = 28
        total = eye_h + len(title_lines) * title_lh + 14 + len(desc_lines) * desc_lh + 22 + len(url_lines) * url_lh
        ty = y + (ch - total) // 2
        tx = x + text_x_off
        spaced(d, (tx, ty + 22), f"{i + 1:02d}  {link['eyebrow'].upper()}", f_eye, RED, 1.8)
        ty += eye_h
        for ln in title_lines:
            d.text((tx, ty + 46), ln, font=f_title, fill=INK, anchor="ls")
            ty += title_lh
        ty += 14
        for ln in desc_lines:
            d.text((tx, ty + 28), ln, font=f_desc, fill=MUTED, anchor="ls")
            ty += desc_lh
        ty += 22
        for ln in url_lines:
            d.text((tx, ty + 20), ln, font=f_url, fill=INK, anchor="ls")
            ty += url_lh

    # Footer.
    d.line((104, H - 112, W - 104, H - 112), fill=LINE, width=2)
    spaced(d, (104, H - 62), "DARUMA  ·  FREE AND OPEN SOURCE  ·  GPL-3.0-OR-LATER",
           font(ARIAL, 24), MUTED, 2.4)
    d.text((W - 104, H - 62), "github.com/jumpasafox-kata/daruma", font=font(ARIAL, 24),
           fill=MUTED, anchor="rs")

    img.save(out_png)
    img.save(out_png.with_suffix(".pdf"), "PDF", resolution=150.0)


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=str(Path.home() / "Desktop" / "Daruma QR"))
    args = ap.parse_args()
    out = Path(args.out)
    (out / "individual").mkdir(parents=True, exist_ok=True)

    poster(out / "daruma-qr-sheet.png")

    lines = ["Daruma links", "============", ""]
    for i, link in enumerate(LINKS):
        name = f"{i + 1:02d}-{link['slug']}"
        qr = qr_image(link["url"], 1024, border=4)
        qr.save(out / "individual" / f"{name}.png")
        lines.append(f"{i + 1:02d}  {link['title']}  ({link['eyebrow']})")
        lines.append(f"    {link['url']}")
        lines.append("")
    lines.append("Note: the Gitee mirror is still private. Do not share it until it is public.")
    (out / "links.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"wrote {out}")


if __name__ == "__main__":
    main()
