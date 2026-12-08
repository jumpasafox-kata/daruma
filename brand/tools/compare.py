#!/usr/bin/env python3
"""Build brand/daruma-vs-amora.html — the mark at several sizes beside the Amora set.

Self-contained (base64), because the preview only serves a single html file.
"""
import base64
import io
import os

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
BRAND = os.path.dirname(HERE)
ROOT = os.path.dirname(BRAND)
AMRA = os.path.join(ROOT, "inspiration", "icons-png", "amra")

SIZES = [128, 64, 32, 16]

COLS = [
    ("Daruma", "one eye", os.path.join(BRAND, "png", "daruma-idle-512.png")),
    ("Daruma", "achieved", os.path.join(BRAND, "png", "daruma-achieved-512.png")),
    ("Trash Full", "Amora", os.path.join(AMRA, "Trash Full.png")),
    ("Audio Application", "Amora", os.path.join(AMRA, "Audio Application.png")),
    ("Computer Red", "Amora", os.path.join(AMRA, "Computer Red.png")),
    ("Folder - Music", "Amora", os.path.join(AMRA, "Folder - Music.png")),
]


def b64(path, size):
    im = Image.open(path).convert("RGBA").resize((size, size), Image.LANCZOS)
    buf = io.BytesIO()
    im.save(buf, "PNG")
    return base64.b64encode(buf.getvalue()).decode()


def midshell(path):
    """Mean of the plain shell: opaque, mid luminance, low chroma. Ignores lights and darks."""
    im = Image.open(path).convert("RGBA")
    w, h = im.size
    px = im.load()
    acc = []
    for y in range(h):
        for x in range(w):
            r, g, b, a = px[x, y]
            if a < 250:
                continue
            lum = .2126 * r + .7152 * g + .0722 * b
            if not (150 <= lum <= 245):
                continue
            if max(r, g, b) - min(r, g, b) > 30:
                continue
            acc.append((r, g, b))
    n = len(acc)
    return (sum(p[0] for p in acc) / n, sum(p[1] for p in acc) / n, sum(p[2] for p in acc) / n)


HEAD = """<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Daruma beside Amora</title>
<style>
  :root { --paper:#f7f5f0; --ink:#1b1a18; --dim:#6f6a61; --line:#ddd8ce; --red:#b3271e; }
  * { box-sizing:border-box; }
  body { margin:0; padding:56px 48px 72px; background:var(--paper); color:var(--ink);
         font-family:"Charter","Iowan Old Style",Georgia,serif; -webkit-font-smoothing:antialiased; }
  .kicker { font:600 10px/1 "SF Mono",ui-monospace,monospace; letter-spacing:.22em;
            text-transform:uppercase; color:var(--red); margin:0 0 14px; }
  h1 { font-size:44px; line-height:1.04; letter-spacing:-.018em; margin:0 0 16px; font-weight:600; }
  .lede { font-size:16.5px; line-height:1.5; color:#3b3831; max-width:60ch; margin:0 0 30px; }
  table { border-collapse:collapse; margin:0 0 26px; }
  th, td { padding:0; border:0; }
  thead th { font:600 10px/1.3 "SF Mono",ui-monospace,monospace; letter-spacing:.1em;
             text-transform:uppercase; color:var(--dim); padding:0 0 12px; text-align:left;
             vertical-align:bottom; }
  thead th span { display:block; font-size:9px; letter-spacing:.14em; color:#a49d92; }
  tbody th { font:500 10px/1 "SF Mono",ui-monospace,monospace; color:var(--dim);
             width:56px; text-align:left; vertical-align:middle; }
  td.cell { width:150px; height:150px; vertical-align:middle; }
  td.cell img { display:block; margin:0 auto; }
  tbody tr + tr td, tbody tr + tr th { border-top:1px solid var(--line); }
  .row-note { font:400 10px/1 "SF Mono",ui-monospace,monospace; color:#a49d92; }
  .facts { border-top:1px solid var(--line); padding-top:18px; max-width:78ch; }
  .facts table { font:400 12px/1.9 "SF Mono",ui-monospace,monospace; }
  .facts td { padding:0 26px 0 0; color:#43403a; }
  .facts td:first-child { color:var(--dim); }
  .swatches { display:flex; gap:0; margin:6px 0 0; }
  .sw { width:34px; height:34px; border:1px solid rgba(0,0,0,.08); }
  h2 { font:600 10px/1 "SF Mono",ui-monospace,monospace; letter-spacing:.18em;
       text-transform:uppercase; color:var(--red); margin:34px 0 10px; }
  p.small { font-size:13.5px; line-height:1.55; color:#4c4842; margin:0; max-width:70ch; }
</style></head><body>
<p class="kicker">Daruma &nbsp;·&nbsp; colour match</p>
<h1>Daruma beside Amora</h1>
<p class="lede">The shell is a warm studio white: a warm key light, a neutral fill, and a
peach bounce off the floor. Amora keeps its plastic almost perfectly neutral, so the warmth
here is deliberately small — enough to sit with the set, not enough to read as cream.</p>
"""


def main():
    rows = []
    for size in SIZES:
        cells = "".join(
            f'<td class="cell"><img width="{size}" height="{size}" alt="{name} {sub} at {size}px" '
            f'src="data:image/png;base64,{b64(path, size)}"></td>'
            for name, sub, path in COLS
        )
        note = "icon grid" if size >= 64 else "menu / toolbar"
        rows.append(f'<tr><th>{size}<span class="row-note"></span></th>{cells}</tr>')

    head_cells = "".join(f"<th>{name}<span>{sub}</span></th>" for name, sub, _ in COLS)

    mine = midshell(COLS[0][2])
    trash = midshell(COLS[2][2])
    aud = midshell(COLS[3][2])

    def fmt(c):
        return f"{c[0]:.0f} · {c[1]:.0f} · {c[2]:.0f}"

    def warm(c):
        return f"R−B {c[0] - c[2]:+.0f}"

    html = HEAD
    html += f"<table><thead><tr><th></th>{head_cells}</tr></thead><tbody>{''.join(rows)}</tbody></table>"

    html += "<h2>Plain shell, measured</h2>"
    html += '<div class="facts"><table>'
    html += f"<tr><td>Daruma</td><td>{fmt(mine)}</td><td>{warm(mine)}</td><td>warm key, neutral fill</td></tr>"
    html += f"<tr><td>Trash Full</td><td>{fmt(trash)}</td><td>{warm(trash)}</td><td>reference</td></tr>"
    html += f"<tr><td>Audio Application</td><td>{fmt(aud)}</td><td>{warm(aud)}</td><td>reference</td></tr>"
    html += "</table></div>"
    html += '<p class="small" style="margin-top:10px">Opaque pixels only, mid luminance, low chroma — ' \
            'so lights, darks and the red eye are excluded. Amora sits at roughly neutral; Daruma ' \
            'sits a few points warm of it, which is the whole point.</p>'

    html += "<h2>Ramp</h2>"
    html += ('<div class="swatches">'
             + "".join(f'<div class="sw" style="background:{c}"></div>' for c in
                       ["#fefefc", "#f6f3ec", "#e6e3db", "#d3d0c9", "#b8b5af", "#57554f"])
             + "</div>")
    html += ('<p class="small" style="margin-top:10px">Highlight → mid → shadow → skirt, then the '
             'bounce and the floor shade. Shadows are neutral on purpose: a brown shadow is what '
             'made the earlier shell look like dirty plastic rather than white plastic in shade.</p>')

    html += "</body></html>"

    out = os.path.join(BRAND, "daruma-vs-amora.html")
    with open(out, "w", encoding="utf-8") as f:
        f.write(html)
    print(f"wrote {out} ({len(html) / 1024:.0f} KB)")
    print(f"mid-shell  Daruma {fmt(mine)} {warm(mine)}   Trash Full {fmt(trash)} {warm(trash)}")


if __name__ == "__main__":
    main()
