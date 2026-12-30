#!/usr/bin/env python3
"""Build the Daruma icon set from one source of truth.

    python3 brand/tools/build.py

Writes, relative to brand/:
  daruma-icon-{closed,idle,playing,achieved}.svg
  daruma-{closed,idle,playing,achieved}.svg
  daruma-menu-mono.svg
  png/daruma-*.png
  Daruma.icns
  Daruma.ico
  daruma-preview.html   (self-contained: images inlined as base64)
  daruma-blood-icon.svg, png/daruma-blood-icon-*.png, DarumaBlood.icns,
  DarumaBlood.ico, daruma-blood-preview.html   (the red Blood app icon)

Daruma tradition: the doll is bought with two blank eyes, one is painted when the goal
is set, the second when it is reached. So both sockets are always drawn and the states
carry only the paint: `closed` paints neither (distribution art only), `idle`/`playing` paint the
doll's own left eye, `achieved` paints both (export and save dialogs).
"""

import base64
import os
import shutil
import subprocess
import sys

from PIL import Image, ImageChops, ImageOps

BRAND = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ROOT = os.path.dirname(BRAND)
AMORA = os.path.join(ROOT, "inspiration", "icons-png", "amra")

EGG = ("M512 156 C 704 156 804 336 804 528 C 804 752 676 888 512 888 "
       "C 348 888 220 752 220 528 C 220 336 320 156 512 156 Z")

# ---------------------------------------------------------------- paint system
#
# The Daruma theme is the measured warm-neutral shell (see HANDOFF.md). The
# Blood theme is the same doll in red lacquer: the app icon of the Daruma-in-
# Blood build, recolored so it reads apart from Daruma in the Dock. Geometry,
# the mascot rule and the icon grid are shared; only the shell and the empty
# socket's enamel change, and the red eye and tick stay the state colour.
DARUMA = {
    "shell": ("#fefefd", "#fdfcfa", "#f6f5f1", "#e8e6e2", "#d5d3cf", "#bab8b4"),
    "edge": "#9a9489",
    "inner_shadow": "#6b665c",
    "socket_floor": "#f7f4ed",
    "socket_rim": "#6f6a60",
    "socket_shade": "#c8c2b5",
    "socket_glint": "#fffdf7",
}

BLOOD = {
    "shell": ("#ef5148", "#e03b35", "#c92925", "#a41b1b", "#7e1114", "#540a0d"),
    "edge": "#5c1012",
    "inner_shadow": "#3a3634",
    "socket_floor": "#e85e55",
    "socket_rim": "#4a0d0d",
    "socket_shade": "#8f1d1b",
    "socket_glint": "#ffd6ce",
}


def defs(theme=DARUMA):
    sh = theme["shell"]
    return f"""<defs>
<clipPath id="eggClip"><path d="{EGG}"/></clipPath>

<linearGradient id="tile" x1="0" y1="0" x2="0.3" y2="1">
  <stop offset="0" stop-color="#ffffff"/><stop offset=".5" stop-color="#f8f5ee"/>
  <stop offset="1" stop-color="#e8e3d8"/>
</linearGradient>
<radialGradient id="tileLight" cx=".32" cy=".18" r=".9">
  <stop offset="0" stop-color="#ffffff" stop-opacity=".85"/>
  <stop offset="1" stop-color="#ffffff" stop-opacity="0"/>
</radialGradient>

<linearGradient id="shell" x1="0.12" y1="0" x2="0.62" y2="1">
  <stop offset="0" stop-color="{sh[0]}"/>
  <stop offset=".3" stop-color="{sh[1]}"/>
  <stop offset=".58" stop-color="{sh[2]}"/>
  <stop offset=".82" stop-color="{sh[3]}"/>
  <stop offset="0.94" stop-color="{sh[4]}"/>
  <stop offset="1" stop-color="{sh[5]}"/>
</linearGradient>
<radialGradient id="formLight" cx=".3" cy=".2" r=".62">
  <stop offset="0" stop-color="#ffffff" stop-opacity=".50"/>
  <stop offset=".55" stop-color="#fdfaf3" stop-opacity=".15"/>
  <stop offset="1" stop-color="#ffffff" stop-opacity="0"/>
</radialGradient>
<linearGradient id="bottomShade" x1="0" y1="0" x2="0" y2="1">
  <stop offset="0" stop-color="#6a6862" stop-opacity="0"/>
  <stop offset=".55" stop-color="#6a6862" stop-opacity=".11"/>
  <stop offset="1" stop-color="#57554f" stop-opacity=".30"/>
</linearGradient>
<linearGradient id="rightBounce" x1="0" y1="0" x2="1" y2="0">
  <stop offset="0" stop-color="#fff0d6" stop-opacity="0"/>
  <stop offset=".62" stop-color="#fff0d6" stop-opacity=".20"/>
  <stop offset="1" stop-color="#fff0d6" stop-opacity=".34"/>
</linearGradient>

<linearGradient id="metal" x1="0" y1="0" x2="0.35" y2="1">
  <stop offset="0" stop-color="#f2f0ea"/><stop offset=".18" stop-color="#a8a49b"/>
  <stop offset=".38" stop-color="#e6e2d8"/><stop offset=".6" stop-color="#8e8a81"/>
  <stop offset=".8" stop-color="#d8d4c9"/><stop offset="1" stop-color="#787469"/>
</linearGradient>
<linearGradient id="dark" x1="0.1" y1="0" x2="0.3" y2="1">
  <stop offset="0" stop-color="#5f5f5f"/><stop offset=".22" stop-color="#2a2a2a"/>
  <stop offset=".72" stop-color="#141414"/><stop offset="1" stop-color="#080808"/>
</linearGradient>
<radialGradient id="bezel" cx=".36" cy=".26" r=".86">
  <stop offset="0" stop-color="#6a6a6a"/><stop offset=".45" stop-color="#2b2b2b"/>
  <stop offset=".82" stop-color="#131313"/><stop offset="1" stop-color="#060606"/>
</radialGradient>
<radialGradient id="lens" cx=".32" cy=".22" r=".9">
  <stop offset="0" stop-color="#ffffff"/><stop offset=".38" stop-color="#fdfbf7"/>
  <stop offset=".72" stop-color="#ebe7df"/><stop offset=".92" stop-color="#d4cfc7"/>
  <stop offset="1" stop-color="#beb9b1"/>
</radialGradient>
<radialGradient id="lensEdge" cx=".5" cy=".5" r=".5">
  <stop offset=".62" stop-color="#000000" stop-opacity="0"/>
  <stop offset=".88" stop-color="#6a6357" stop-opacity=".28"/>
  <stop offset="1" stop-color="#3d382f" stop-opacity=".5"/>
</radialGradient>
<radialGradient id="socket" cx=".46" cy=".34" r=".68">
  <stop offset="0" stop-color="#5d211a"/><stop offset=".5" stop-color="#33110d"/>
  <stop offset="1" stop-color="#100403"/>
</radialGradient>
<radialGradient id="redG" cx=".33" cy=".24" r=".86">
  <stop offset="0" stop-color="#ffc3b0"/><stop offset=".22" stop-color="#f0563a"/>
  <stop offset=".55" stop-color="#cf2d1f"/><stop offset=".84" stop-color="#9d1a13"/>
  <stop offset="1" stop-color="#6d0f0a"/>
</radialGradient>
<radialGradient id="caustic" cx=".5" cy=".5" r=".5">
  <stop offset="0" stop-color="#d94a34" stop-opacity=".22"/>
  <stop offset="1" stop-color="#d94a34" stop-opacity="0"/>
</radialGradient>

<filter id="blur24" x="-50%" y="-50%" width="200%" height="200%">
  <feGaussianBlur stdDeviation="24"/></filter>
<filter id="blur12" x="-50%" y="-50%" width="200%" height="200%">
  <feGaussianBlur stdDeviation="12"/></filter>
<filter id="blur6" x="-60%" y="-60%" width="220%" height="220%">
  <feGaussianBlur stdDeviation="6"/></filter>
<filter id="blur3" x="-70%" y="-70%" width="240%" height="240%">
  <feGaussianBlur stdDeviation="3"/></filter>
<filter id="blur16" x="-90%" y="-90%" width="280%" height="280%">
  <feGaussianBlur stdDeviation="16"/></filter>
</defs>"""


def eye(cx: float, cy: float, r: float, state: str, painted: bool = True,
        theme=DARUMA) -> str:
    """One eye as the doll comes: machined bezel and glass lens, and then either
    the enamelled dome painted in, or — an unpainted eye — the blank socket the
    brush has not reached yet."""
    playing = state == "playing"
    achieved = state == "achieved"
    glow = ".65" if playing else (".42" if achieved else ".30")
    pupil_r = r * 0.28
    socket_r = r * 0.40
    if painted:
        dome = f"""
  <circle cx="{cx}" cy="{cy}" r="{socket_r:.0f}" fill="url(#socket)"/>
  <circle cx="{cx}" cy="{cy}" r="{socket_r:.0f}" fill="#d93a2b" opacity="{glow}" filter="url(#blur16)"/>
  <circle cx="{cx}" cy="{cy}" r="{socket_r * 0.9:.0f}" fill="none" stroke="#000000" stroke-width="5" opacity=".45" filter="url(#blur3)"/>
  <circle cx="{cx}" cy="{cy}" r="{pupil_r:.0f}" fill="url(#redG)"/>
  <path d="M{cx - pupil_r * 0.72:.0f} {cy + pupil_r * 0.62:.0f} A {pupil_r * 0.9:.0f} {pupil_r * 0.9:.0f} 0 0 0 {cx + pupil_r * 0.72:.0f} {cy + pupil_r * 0.62:.0f}"
        fill="none" stroke="#ffb9a6" stroke-width="5" opacity=".55" filter="url(#blur3)"/>
  <ellipse cx="{cx - pupil_r * 0.34:.0f}" cy="{cy - pupil_r * 0.4:.0f}" rx="{pupil_r * 0.3:.0f}" ry="{pupil_r * 0.24:.0f}"
        fill="#fff3ec" opacity="1" filter="url(#blur3)"/>
  <ellipse cx="{cx + pupil_r * 0.3:.0f}" cy="{cy + pupil_r * 0.36:.0f}" rx="{pupil_r * 0.16:.0f}" ry="{pupil_r * 0.1:.0f}"
        fill="#ffd9c9" opacity="1" transform="rotate(-24 {cx + pupil_r * 0.3:.0f} {cy + pupil_r * 0.36:.0f})"/>"""
    else:
        # The socket the brush has not reached: the same recess, left in the
        # shell's own enamel. A daruma is bought with two blank eyes, so this is
        # a state the doll can be in, not a missing eye.
        dome = f"""
  <circle cx="{cx}" cy="{cy}" r="{socket_r:.0f}" fill="{theme['socket_floor']}"/>
  <circle cx="{cx}" cy="{cy}" r="{socket_r:.0f}" fill="url(#lensEdge)" opacity=".7"/>
  <circle cx="{cx}" cy="{cy}" r="{socket_r * 0.92:.0f}" fill="none" stroke="{theme['socket_rim']}" stroke-width="6" opacity=".22" filter="url(#blur3)"/>
  <ellipse cx="{cx}" cy="{cy + socket_r * 0.26:.0f}" rx="{socket_r * 0.62:.0f}" ry="{socket_r * 0.3:.0f}"
        fill="{theme['socket_shade']}" opacity=".45" filter="url(#blur6)"/>
  <ellipse cx="{cx - socket_r * 0.2:.0f}" cy="{cy - socket_r * 0.3:.0f}" rx="{socket_r * 0.34:.0f}" ry="{socket_r * 0.26:.0f}"
        fill="{theme['socket_glint']}" opacity=".5" filter="url(#blur3)"/>"""
    return f"""<g>
  <circle cx="{cx}" cy="{cy + 6}" r="{r + 10}" fill="#3a352d" opacity=".18" filter="url(#blur6)"/>
  <circle cx="{cx}" cy="{cy}" r="{r + 8}" fill="#151515"/>
  <circle cx="{cx}" cy="{cy}" r="{r + 8}" fill="none" stroke="#ffffff" stroke-width="3" opacity=".4"/>
  <circle cx="{cx}" cy="{cy}" r="{r}" fill="none" stroke="url(#metal)" stroke-width="7"/>
  <circle cx="{cx}" cy="{cy}" r="{r - 9}" fill="url(#bezel)"/>
  <circle cx="{cx}" cy="{cy}" r="{r - 9}" fill="none" stroke="#000000" stroke-width="3" opacity=".55"/>
  <circle cx="{cx}" cy="{cy}" r="{r - 20}" fill="url(#lens)"/>
  <circle cx="{cx}" cy="{cy}" r="{r - 20}" fill="url(#lensEdge)"/>
  <circle cx="{cx}" cy="{cy}" r="{r - 20}" fill="none" stroke="#ffffff" stroke-width="2.5" opacity=".7"/>
  <path d="M{cx - (r - 44):.0f} {cy - (r - 46):.0f} A {r - 30} {r - 30} 0 0 1 {cx + 22:.0f} {cy - (r - 30):.0f}"
        fill="none" stroke="#ffffff" stroke-width="9" opacity=".75" filter="url(#blur3)"/>
  <path d="M{cx - 40:.0f} {cy + (r - 46):.0f} A {r - 34} {r - 34} 0 0 0 {cx + 40:.0f} {cy + (r - 50):.0f}"
        fill="none" stroke="#fff6e8" stroke-width="7" opacity=".5" filter="url(#blur3)"/>
{dome}
</g>"""


def bot(state="idle", theme=DARUMA):
    closed = state == "closed"
    playing = state == "playing"
    achieved = state == "achieved"
    tick_w = 64 if playing else 44
    tick_op = "0" if closed else "1"
    tick_x = 368

    # The doll's own left eye - the one on your right as it faces you - is the
    # one painted first. The other socket stays visible and empty: the recess is
    # part of the face in every state, and only the paint changes.
    if achieved:
        eyes = eye(400, 448, 112, state, True, theme) + eye(624, 448, 112, state, True, theme)
    elif closed:
        eyes = eye(400, 448, 112, state, False, theme) + eye(624, 448, 112, state, False, theme)
    else:
        eyes = eye(400, 448, 112, state, False, theme) + eye(624, 448, 112, state, True, theme)

    slats = ""
    for y in (624, 660, 696, 732):
        slats += (f'<rect x="366" y="{y + 20}" width="292" height="8" rx="4" fill="#7d786e" opacity=".28" filter="url(#blur6)"/>'
                  f'<rect x="368" y="{y}" width="288" height="18" rx="9" fill="url(#dark)"/>'
                  f'<rect x="374" y="{y + 1}" width="276" height="5" rx="2.5" fill="#ffffff" opacity=".2"/>'
                  f'<rect x="374" y="{y + 13}" width="276" height="3" rx="1.5" fill="#000000" opacity=".55"/>')

    return f"""<g>
  <ellipse cx="512" cy="908" rx="308" ry="34" fill="#6c6963" opacity=".18" filter="url(#blur24)"/>
  <ellipse cx="512" cy="899" rx="214" ry="17" fill="#46443e" opacity=".24" filter="url(#blur12)"/>
  <ellipse cx="512" cy="893" rx="152" ry="9" fill="#171614" opacity=".32" filter="url(#blur6)"/>

  <path d="{EGG}" fill="url(#shell)" stroke="{theme['edge']}" stroke-width="3"/>
  <g clip-path="url(#eggClip)">
    <rect x="180" y="120" width="700" height="820" fill="url(#formLight)"/>
    <ellipse cx="772" cy="520" rx="120" ry="310" fill="url(#rightBounce)"/>
    <rect x="180" y="560" width="700" height="380" fill="url(#bottomShade)"/>
    <path d="{EGG}" fill="none" stroke="{theme['inner_shadow']}" stroke-width="34" opacity=".32" filter="url(#blur12)"/>
    <path d="{EGG}" fill="none" stroke="#fffdf6" stroke-width="9" opacity=".34" filter="url(#blur6)"/>
    <ellipse cx="332" cy="340" rx="66" ry="104" fill="#fffdf4" opacity=".34" filter="url(#blur12)" transform="rotate(-9 332 340)"/>
    <ellipse cx="356" cy="300" rx="20" ry="42" fill="#ffffff" opacity=".62" filter="url(#blur3)" transform="rotate(-9 356 300)"/>
    <path d="M754 350 C 790 440 788 570 748 668" fill="none" stroke="#fffdf4" stroke-width="12" opacity=".6" filter="url(#blur6)"/>
    <ellipse cx="512" cy="300" rx="210" ry="120" fill="#ffeedd" opacity=".18" filter="url(#blur24)"/>
  </g>

  <path d="M250 318 C 336 276 688 276 774 318" fill="none" stroke="#8a857b" stroke-width="5" opacity=".5"/>
  <path d="M250 329 C 336 287 688 287 774 329" fill="none" stroke="#ffffff" stroke-width="4" opacity=".75"/>
  <path d="M256 340 C 340 298 684 298 768 340" fill="none" stroke="#9d988d" stroke-width="6" opacity=".22" filter="url(#blur3)"/>

  <circle cx="512" cy="170" r="26" fill="url(#dark)"/>
  <circle cx="512" cy="170" r="26" fill="none" stroke="#000000" stroke-width="2" opacity=".4"/>
  <ellipse cx="505" cy="162" rx="8" ry="6" fill="#ffffff" opacity=".45" filter="url(#blur3)"/>
  <ellipse cx="512" cy="196" rx="34" ry="8" fill="#8b857a" opacity=".28" filter="url(#blur6)"/>

  {eyes}
  <ellipse cx="624" cy="592" rx="70" ry="14" fill="#d94a34" opacity="{0 if closed else '.16'}" filter="url(#blur16)"/>

  {slats}
  <rect x="{tick_x}" y="696" width="{tick_w}" height="18" rx="9" fill="url(#redG)" opacity="{tick_op}"/>
  <ellipse cx="{tick_x + tick_w / 2:.0f}" cy="705" rx="{tick_w * 0.7:.0f}" ry="12" fill="#d94a34" opacity="{0 if closed else '.22'}" filter="url(#blur16)"/>

  <circle cx="354" cy="612" r="8" fill="url(#metal)"/><circle cx="670" cy="612" r="8" fill="url(#metal)"/>
  <circle cx="354" cy="612" r="8" fill="none" stroke="#000" stroke-width="1.5" opacity=".45"/>
  <circle cx="670" cy="612" r="8" fill="none" stroke="#000" stroke-width="1.5" opacity=".45"/>
  <path d="M350 612 h8" stroke="#000000" stroke-width="2" opacity=".55"/>
  <path d="M666 612 h8" stroke="#000000" stroke-width="2" opacity=".55"/>

  <circle cx="756" cy="648" r="17" fill="#0f0f0f"/>
  <circle cx="756" cy="648" r="17" fill="none" stroke="url(#metal)" stroke-width="3.5"/>
  <circle cx="756" cy="648" r="11" fill="#000000"/>
  <ellipse cx="750" cy="642" rx="5" ry="4" fill="#ffffff" opacity=".28" filter="url(#blur3)"/>

  <rect x="592" y="806" width="62" height="8" rx="4" fill="#b6b1a6"/>
  <rect x="592" y="806" width="62" height="8" rx="4" fill="none" stroke="#ffffff" stroke-width="1.5" opacity=".5"/>

  <rect x="346" y="846" width="122" height="54" rx="27" fill="#241f19" opacity=".32" filter="url(#blur6)"/>
  <rect x="556" y="846" width="122" height="54" rx="27" fill="#241f19" opacity=".32" filter="url(#blur6)"/>
  <rect x="352" y="838" width="112" height="52" rx="26" fill="url(#dark)"/>
  <rect x="352" y="838" width="112" height="52" rx="26" fill="none" stroke="#000" stroke-width="2" opacity=".35"/>
  <rect x="352" y="840" width="112" height="7" rx="3.5" fill="#ffffff" opacity=".26"/>
  <rect x="356" y="876" width="104" height="5" rx="2.5" fill="#000000" opacity=".5"/>
  <rect x="560" y="838" width="112" height="52" rx="26" fill="url(#dark)"/>
  <rect x="560" y="838" width="112" height="52" rx="26" fill="none" stroke="#000" stroke-width="2" opacity=".35"/>
  <rect x="560" y="840" width="112" height="7" rx="3.5" fill="#ffffff" opacity=".26"/>
  <rect x="564" y="876" width="104" height="5" rx="2.5" fill="#000000" opacity=".5"/>
</g>"""


# The doll's silhouette on the 1024 canvas, before an icon scales him: the egg
# (x 220-804, y 156-888), the antenna above it (top 144) and nothing of the
# contact shadow - a shadow is not the silhouette, and the grid leaves room for
# one outside the shape.
ART_BOX = (220.0, 144.0, 804.0, 888.0)

# macOS' icon grid. The shape an app's icon fills is 824 of the 1024 canvas,
# centred, which leaves 100 px on each side for the shadow. A transparent icon
# has to fill that box too: laid out at its natural size the doll came to only
# 744 px tall, so in the Dock he read a tenth smaller than every plate beside
# him. The grid is the size reference, not the canvas.
ICON_BOX = (100.0, 100.0, 924.0, 924.0)

# Raised this much once on the grid, because the contact shadow hangs ~100 art
# px below the feet: centred by silhouette alone it ran off the bottom of the
# canvas and got clipped at small sizes. Icons are optically centred a little
# high anyway, so this is also where the eye wants him.
ICON_RAISE = 14.0


def icon_art(state, theme=DARUMA):
    """The doll laid out on the grid: silhouette in the shape box, centred."""
    ax0, ay0, ax1, ay1 = ART_BOX
    gx0, gy0, gx1, gy1 = ICON_BOX
    scale = min((gx1 - gx0) / (ax1 - ax0), (gy1 - gy0) / (ay1 - ay0))
    tx = (gx0 + gx1) / 2 - scale * (ax0 + ax1) / 2
    ty = (gy0 + gy1) / 2 - scale * (ay0 + ay1) / 2 - ICON_RAISE
    return (f'<g transform="translate({tx:.2f} {ty:.2f}) scale({scale:.4f})">'
            f'{bot(state, theme)}</g>')


def icon_svg(state, theme=DARUMA, label="Daruma app icon"):
    """The bundle icon: the doll alone on transparency, on the macOS grid. There
    is no plate behind him - the icon used to sit on a white rounded tile, which
    looked like a white square wherever the system put it - so he has to fill the
    grid's shape box himself to read at his neighbours' size."""
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024" role="img" aria-label="{label}">
{defs(theme)}
{icon_art(state, theme)}
</svg>"""


def mark_svg(state, theme=DARUMA):
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024">
{defs(theme)}
{bot(state, theme)}
</svg>"""


MONO = f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024">
<mask id="cut">
  <rect width="1024" height="1024" fill="#fff"/>
  <circle cx="624" cy="448" r="80" fill="#000"/>
  <rect x="368" y="624" width="288" height="18" rx="9" fill="#000"/>
  <rect x="368" y="660" width="288" height="18" rx="9" fill="#000"/>
  <rect x="368" y="696" width="288" height="18" rx="9" fill="#000"/>
  <rect x="368" y="732" width="288" height="18" rx="9" fill="#000"/>
</mask>
<g mask="url(#cut)">
  <path d="{EGG}" fill="#111"/>
  <circle cx="624" cy="448" r="120" fill="#111"/>
  <rect x="352" y="838" width="112" height="52" rx="26" fill="#111"/>
  <rect x="560" y="838" width="112" height="52" rx="26" fill="#111"/>
  <circle cx="512" cy="170" r="26" fill="#111"/>
</g>
</svg>"""


def run(cmd):
    subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def _quicklook(svg_path, tmp):
    run(["qlmanage", "-t", "-s", "1024", "-o", tmp, svg_path])
    out = os.path.join(tmp, os.path.basename(svg_path) + ".png")
    if not os.path.exists(out):
        sys.exit(f"render failed for {svg_path}")
    return out


def render(svg_name, tmp):
    """SVG -> transparent 1024 PNG.

    Quick Look (WebKit) is the only available rasteriser that honours gradients, filters and
    clip paths, but it composites transparency onto white. So render twice — over white and
    over black — and recover alpha:  a = 1 - (c_on_white - c_on_black),  colour = c_on_black / a.
    Interior pixels are unaffected; only the boundary is solved.
    """
    svg_path = os.path.join(BRAND, svg_name)
    src = open(svg_path, encoding="utf-8").read()

    white_png = _quicklook(svg_path, tmp)

    cut = src.index(">") + 1
    black_svg = os.path.join(tmp, "black_" + svg_name)
    with open(black_svg, "w", encoding="utf-8") as f:
        f.write(src[:cut] + '<rect x="0" y="0" width="1024" height="1024" fill="#000000"/>' + src[cut:])
    black_png = _quicklook(black_svg, tmp)

    over_white = Image.open(white_png).convert("RGB")
    over_black = Image.open(black_png).convert("RGB")
    alpha = ImageOps.invert(ImageChops.subtract(over_white, over_black).convert("L"))

    out = over_black.convert("RGBA")
    out.putalpha(alpha)
    px, kpx, apx = out.load(), over_black.load(), alpha.load()
    w, h = out.size
    for y in range(h):
        for x in range(w):
            a = apx[x, y]
            if a == 255:
                continue
            if a < 2:
                px[x, y] = (0, 0, 0, 0)
                continue
            f = 255.0 / a
            k = kpx[x, y]
            px[x, y] = (min(255, round(k[0] * f)), min(255, round(k[1] * f)),
                        min(255, round(k[2] * f)), a)

    dest = os.path.join(tmp, svg_name + ".png")
    out.save(dest)
    return dest


def resize(src, size, dest):
    run(["sips", "-z", str(size), str(size), src, "--out", dest])


def write_ico(src, dest, sizes=(16, 24, 32, 48, 64, 128, 256)):
    """Windows' icon is the same one-eyed art as the .icns: Explorer, the
    taskbar and Alt-Tab pick the size they want out of one file. Pillow packs
    the frames, so the .ico is generated here like every other output."""
    art = Image.open(src).convert("RGBA")
    art.save(dest, format="ICO", sizes=[(size, size) for size in sizes])


STATES = ("closed", "idle", "playing", "achieved")

# The bundle icon is the one-eyed mascot: first eye painted, empty socket opposite.
APP_ICON_STATE = "idle"

ICON_SIZES = (16, 32, 64, 128, 256, 512, 1024)

# The Blood app icon is its own master and PNG ladder; the idle state is the app icon.
BLOOD_ICON_SVG = "daruma-blood-icon.svg"

ICONSET = {
    "icon_16x16.png": 16, "icon_16x16@2x.png": 32, "icon_32x32.png": 32,
    "icon_32x32@2x.png": 64, "icon_128x128.png": 128, "icon_128x128@2x.png": 256,
    "icon_256x256.png": 256, "icon_256x256@2x.png": 512, "icon_512x512.png": 512,
    "icon_512x512@2x.png": 1024,
}


def build_icns(png, prefix, iconset_name, icns_name):
    """Pack one icon ladder into brand/<iconset_name> and brand/<icns_name>."""
    iconset = os.path.join(BRAND, iconset_name)
    shutil.rmtree(iconset, ignore_errors=True)
    os.makedirs(iconset)
    for name, size in ICONSET.items():
        shutil.copy(os.path.join(png, f"{prefix}-{size}.png"), os.path.join(iconset, name))
    run(["iconutil", "-c", "icns", iconset, "-o", os.path.join(BRAND, icns_name)])


def main():
    png = os.path.join(BRAND, "png")
    tmp = os.path.join(BRAND, ".build")
    shutil.rmtree(tmp, ignore_errors=True)
    os.makedirs(tmp)
    os.makedirs(png, exist_ok=True)
    for stale in os.listdir(png):           # the build owns this folder
        if stale.endswith(".png"):
            os.remove(os.path.join(png, stale))

    files = {"daruma-menu-mono.svg": MONO}
    for state in STATES:
        files[f"daruma-{state}.svg"] = mark_svg(state)
        files[f"daruma-icon-{state}.svg"] = icon_svg(state)
    # The Blood app icon: the same one-eyed doll in red lacquer, so the
    # Daruma-in-Blood build reads apart from Daruma in the Dock. An app icon
    # is the idle state; the SVG is its master, the PNG ladder carries 16-1024.
    files[BLOOD_ICON_SVG] = icon_svg(APP_ICON_STATE, BLOOD, "Daruma in Blood app icon")

    # The one-eyed states keep the empty socket; only the paint changes.
    for name in ("daruma-idle.svg", "daruma-playing.svg"):
        assert files[name].count('fill="#f7f4ed"') == 1, f"{name} lost its empty socket"
    assert files["daruma-achieved.svg"].count('fill="#f7f4ed"') == 0
    assert files[BLOOD_ICON_SVG].count('fill="#e85e55"') == 1, "daruma-blood-icon lost its empty socket"

    for name, svg in files.items():
        with open(os.path.join(BRAND, name), "w", encoding="utf-8") as f:
            f.write(svg)

    rendered = {name: render(name, tmp) for name in files}

    for state in STATES:
        for size in ICON_SIZES:
            resize(rendered[f"daruma-icon-{state}.svg"], size,
                   os.path.join(png, f"daruma-icon-{state}-{size}.png"))
        resize(rendered[f"daruma-{state}.svg"], 512, os.path.join(png, f"daruma-{state}-512.png"))
        # The mark on its own, tile-free: this is what the app's dialogs and the
        # header use, so they never carry the icon's white plate.
        resize(rendered[f"daruma-{state}.svg"], 128, os.path.join(png, f"daruma-{state}-128.png"))
    for size in (18, 36, 64, 128):
        resize(rendered["daruma-menu-mono.svg"], size, os.path.join(png, f"daruma-menu-mono-{size}.png"))
    for size in ICON_SIZES:
        resize(rendered[BLOOD_ICON_SVG], size, os.path.join(png, f"daruma-blood-icon-{size}.png"))

    build_icns(png, f"daruma-icon-{APP_ICON_STATE}", "Daruma.iconset", "Daruma.icns")
    write_ico(os.path.join(png, f"daruma-icon-{APP_ICON_STATE}-1024.png"),
              os.path.join(BRAND, "Daruma.ico"))
    build_icns(png, "daruma-blood-icon", "DarumaBlood.iconset", "DarumaBlood.icns")
    write_ico(os.path.join(png, "daruma-blood-icon-1024.png"),
              os.path.join(BRAND, "DarumaBlood.ico"))
    shutil.rmtree(tmp, ignore_errors=True)

    write_preview(png)
    write_blood_preview(png)
    print("built:", len(os.listdir(png)), "png files, Daruma.icns, Daruma.ico, DarumaBlood.icns,"
          "DarumaBlood.ico, daruma-preview.html, daruma-blood-preview.html")


def write_blood_preview(png):
    """brand/daruma-blood-preview.html: the Daruma and Blood app icons side by side."""
    def p(name):
        with open(os.path.join(png, name), "rb") as f:
            return "data:image/png;base64," + base64.b64encode(f.read()).decode()

    ladder = "".join(
        f'<figure><img src="{p(f"daruma-blood-icon-{n}.png")}" width="{n}" height="{n}" alt="">'
        f'<figcaption>{n}</figcaption></figure>' for n in (128, 64, 32, 16))
    html = f"""<!DOCTYPE html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Daruma in Blood — app icon</title>
<style>
 :root {{ --paper:#f0ede6; --card:#fff; --ink:#141312; --muted:#6f6a62; --line:#dcd7cd; --red:#d0342c; }}
 * {{ box-sizing:border-box; }}
 body {{ margin:0; padding:40px 24px 64px; background:var(--paper); color:var(--ink);
        font:15px/1.55 -apple-system, BlinkMacSystemFont, "Helvetica Neue", Helvetica, Arial, sans-serif; }}
 .wrap {{ max-width:980px; margin:0 auto; }}
 .kicker {{ font-family:ui-monospace, Menlo, monospace; font-size:11px; letter-spacing:.16em;
            text-transform:uppercase; color:var(--red); }}
 h1 {{ font-family:ui-serif, Georgia, serif; font-size:clamp(32px,4.4vw,48px); font-weight:600;
       letter-spacing:-0.02em; margin:8px 0 10px; }}
 .lede {{ color:var(--muted); max-width:72ch; margin:0 0 24px; }}
 .lede b {{ color:var(--ink); }}
 .pair {{ display:grid; grid-template-columns:1fr 1fr; gap:16px; }}
 .pair figure {{ margin:0; background:var(--card); border:1px solid var(--line); border-radius:20px;
                 padding:22px; text-align:center; }}
 .pair img {{ width:220px; height:220px; }}
 .pair figcaption {{ font-size:13px; color:var(--muted); margin-top:6px; }}
 .pair b {{ display:block; font-family:ui-serif, Georgia, serif; font-size:19px; color:var(--ink); margin-bottom:2px; }}
 h2.sec {{ font-family:ui-serif, Georgia, serif; font-size:20px; font-weight:600; margin:34px 0 6px; }}
 h2.sec + p {{ color:var(--muted); font-size:13.5px; margin:0 0 14px; max-width:74ch; }}
 .ladder {{ display:flex; align-items:flex-end; gap:26px; background:var(--card); border:1px solid var(--line);
            border-radius:18px; padding:24px; flex-wrap:wrap; }}
 .ladder figure {{ margin:0; text-align:center; }}
 .ladder figcaption {{ font-family:ui-monospace, Menlo, monospace; font-size:10px; color:var(--muted); margin-top:8px; }}
 .dock {{ display:flex; gap:18px; align-items:center; justify-content:center; border-radius:18px; padding:18px 22px; flex-wrap:wrap; }}
 .dock.dark {{ background:#2b2a28; border:1px solid #1c1b19; }}
 .dock.light {{ background:#fff; border:1px solid var(--line); margin-top:12px; }}
 .dock img {{ width:64px; height:64px; }}
 .dock span {{ font-family:ui-monospace, Menlo, monospace; font-size:10px; letter-spacing:.06em;
               text-transform:uppercase; color:#b9b2a6; margin-left:8px; }}
 .dock.light span {{ color:#8b857a; }}
 footer {{ margin-top:28px; color:var(--muted); font-size:11.5px; }}
 code {{ font-family:ui-monospace, Menlo, monospace; font-size:11.5px; background:#e5e0d4;
         padding:1px 5px; border-radius:4px; }}
 @media (max-width:700px) {{ .pair {{ grid-template-columns:1fr; }} }}
</style></head><body><div class="wrap">

<div class="kicker">Daruma in Blood · app icon</div>
<h1>One doll, two lacquers</h1>
<p class="lede">The Blood build keeps the same daruma and the same rule — <b>one eye painted, the empty socket
   opposite</b> — but wears a red lacquer shell so it reads apart from Daruma in the Dock. No plate, the same
   macOS grid, the same geometry. The empty socket is a recess in the red enamel, not a second pale eye;
   the red eye and tick still carry the state.</p>

<div class="pair">
  <figure><img src="{p('daruma-icon-idle-512.png')}" alt="Daruma app icon"><figcaption><b>Daruma</b>warm-neutral shell, one painted eye</figcaption></figure>
  <figure><img src="{p('daruma-blood-icon-512.png')}" alt="Daruma in Blood app icon"><figcaption><b>Daruma in Blood</b>red lacquer shell, one painted eye</figcaption></figure>
</div>

<h2 class="sec">The Blood size ladder</h2>
<p>Real raster exports from <code>daruma-blood-icon.svg</code>. The 16 px is the honest test.</p>
<div class="ladder">{ladder}</div>

<h2 class="sec">In the Dock</h2>
<p>Both icons at 64 px, on a dark and a light Dock strip.</p>
<div class="dock dark"><img src="{p('daruma-icon-idle-64.png')}" alt="Daruma"><img src="{p('daruma-blood-icon-64.png')}" alt="Daruma in Blood"><span>Daruma · Blood</span></div>
<div class="dock light"><img src="{p('daruma-icon-idle-64.png')}" alt="Daruma"><img src="{p('daruma-blood-icon-64.png')}" alt="Daruma in Blood"><span>Daruma · Blood</span></div>

<footer>Built by <code>brand/tools/build.py</code>: <code>brand/daruma-blood-icon.svg</code>,
   <code>brand/png/daruma-blood-icon-*</code> (16–1024), <code>brand/DarumaBlood.icns</code>,
   <code>brand/DarumaBlood.ico</code>. The standard Daruma icon is unchanged.</footer>
</div></body></html>"""
    out = os.path.join(BRAND, "daruma-blood-preview.html")
    with open(out, "w", encoding="utf-8") as f:
        f.write(html)
    print("wrote", out)


def write_preview(png):
    def d(path):
        with open(path, "rb") as f:
            return "data:image/png;base64," + base64.b64encode(f.read()).decode()

    def p(name):
        return d(os.path.join(png, name))

    ladder = "".join(
        f'<figure><img src="{p(f"daruma-icon-idle-{n}.png")}" width="{n}" height="{n}" alt="">'
        f'<figcaption>{n}</figcaption></figure>' for n in (256, 128, 64, 32, 16))
    cards = "".join(
        f'<figure class="state"><img src="{p(f"daruma-{s}-512.png")}" alt="{t}">'
        f'<figcaption><b>{t}</b>{dsc}</figcaption></figure>'
        for s, t, dsc in (
            ("closed", "Closed", "Empty sockets, tick dark. How a daruma is bought; no longer the icon."),
            ("idle", "Idle", "One eye painted, the empty socket opposite. The window mascot and the icon."),
            ("playing", "Playing", "One eye painted, the empty socket opposite; eye glow widens, tick runs full width."),
            ("achieved", "Achieved", "Both eyes painted. Export and save dialogs."),
        ))
    def reference(name):
        path = os.path.join(AMORA, name + ".png")
        if not os.path.isfile(path):
            # `inspiration/` is reference-only and not in the repository, so a
            # fresh clone builds without these figures instead of failing at
            # the last step.
            return ""
        return (f'<figure><img src="{d(path)}" alt="{name}">'
                f'<figcaption>{name}</figcaption></figure>')

    refs = "".join(reference(n)
                   for n in ("Audio Application", "Computer Red", "Trash Full"))

    html = f"""<!DOCTYPE html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Daruma — icon and mascot</title>
<style>
 :root {{ --paper:#f0ede6; --card:#fff; --ink:#141312; --muted:#6f6a62; --line:#dcd7cd; --red:#d0342c; }}
 * {{ box-sizing:border-box; }}
 body {{ margin:0; padding:40px 24px 64px; background:var(--paper); color:var(--ink);
        font:15px/1.55 -apple-system, BlinkMacSystemFont, "Helvetica Neue", Helvetica, Arial, sans-serif; }}
 .wrap {{ max-width:1120px; margin:0 auto; }}
 .kicker {{ font-family:ui-monospace, Menlo, monospace; font-size:11px; letter-spacing:.16em;
            text-transform:uppercase; color:var(--red); }}
 h1 {{ font-family:ui-serif, Georgia, serif; font-size:clamp(32px,4.4vw,52px); font-weight:600;
       letter-spacing:-0.02em; margin:8px 0; }}
 .lede {{ color:var(--muted); max-width:72ch; margin:0; }}
 .lede b {{ color:var(--ink); }}
 .hero {{ display:grid; grid-template-columns:minmax(200px,320px) 1fr; gap:28px; align-items:center;
          background:var(--card); border:1px solid var(--line); border-radius:20px; padding:26px; margin:24px 0 0; }}
 .hero img {{ width:100%; height:auto; }}
 .hero h2 {{ font-family:ui-serif, Georgia, serif; font-size:21px; margin:0 0 8px; font-weight:600; }}
 .hero p {{ margin:0 0 9px; font-size:13.5px; color:var(--muted); }}
 .hero p b {{ color:var(--ink); }}
 h2.sec {{ font-family:ui-serif, Georgia, serif; font-size:20px; font-weight:600; margin:36px 0 6px; }}
 h2.sec + p {{ color:var(--muted); font-size:13.5px; margin:0 0 14px; max-width:74ch; }}
 .ladder {{ display:flex; align-items:flex-end; gap:26px; background:var(--card); border:1px solid var(--line);
            border-radius:18px; padding:24px; flex-wrap:wrap; }}
 .ladder figure {{ margin:0; text-align:center; }}
 .ladder figcaption {{ font-family:ui-monospace, Menlo, monospace; font-size:10px; color:var(--muted); margin-top:8px; }}
 .states {{ display:grid; grid-template-columns:repeat(auto-fit,minmax(170px,1fr)); gap:14px; }}
 .state {{ margin:0; background:var(--card); border:1px solid var(--line); border-radius:18px;
           padding:16px; text-align:center; }}
 .state img {{ width:118px; height:118px; }}
 .state figcaption {{ font-size:12.5px; color:var(--muted); }}
 .state b {{ display:block; font-size:14px; color:var(--ink); margin:6px 0 3px; }}
 .tradition {{ display:grid; grid-template-columns:1fr 1fr; gap:18px; align-items:center;
               background:var(--card); border:1px solid var(--line); border-radius:18px; padding:24px; }}
 .tradition .pair {{ display:flex; gap:10px; justify-content:center; align-items:flex-end; }}
 .tradition img {{ width:130px; height:130px; }}
 .tradition .cap {{ text-align:center; font-size:10.5px; color:var(--muted);
                    font-family:ui-monospace, Menlo, monospace; }}
 .tradition h3 {{ font-family:ui-serif, Georgia, serif; font-size:18px; margin:0 0 8px; }}
 .tradition p {{ margin:0 0 8px; font-size:13.5px; color:var(--muted); }}
 .tradition p b {{ color:var(--ink); }}
 .dialog {{ background:#e9e4da; border:1px solid #c9c3b6; border-radius:12px; padding:0; overflow:hidden;
            box-shadow:0 18px 40px rgba(40,35,28,.18), 0 2px 0 rgba(255,255,255,.7) inset; max-width:560px; }}
 .dialog .bar {{ height:34px; background:linear-gradient(#f6f3ec,#e3ded3); border-bottom:1px solid #c9c3b6;
                 display:flex; align-items:center; gap:7px; padding:0 12px; }}
 .dot {{ width:11px; height:11px; border-radius:50%; background:#c9c3b6; }}
 .dialog .body {{ padding:18px 20px 20px; }}
 .dialog .row {{ display:flex; gap:14px; align-items:flex-start; }}
 .dialog img.mark {{ width:56px; height:56px; }}
 .dialog h4 {{ margin:0 0 2px; font-size:14px; }}
 .dialog small {{ color:#6f6a62; font-size:11.5px; font-family:ui-monospace, Menlo, monospace; }}
 .files {{ margin:14px 0 0; border:1px solid #cfc9bc; border-radius:8px; background:#fff; }}
 .files div {{ display:flex; justify-content:space-between; padding:7px 11px; font-size:12px;
               border-bottom:1px solid #e7e2d7; }}
 .files div:last-child {{ border-bottom:0; }}
 .files span:last-child {{ color:#8b857a; font-family:ui-monospace, Menlo, monospace; font-size:11px; }}
 .prog {{ margin-top:14px; height:8px; border-radius:5px; background:#d6d0c2; overflow:hidden; }}
 .prog i {{ display:block; height:100%; width:72%; background:linear-gradient(90deg,#e2452f,#b3231a); }}
 .btns {{ display:flex; gap:8px; justify-content:flex-end; margin-top:16px; }}
 .btn {{ font-size:12.5px; padding:6px 14px; border-radius:7px; border:1px solid #c2bcae;
         background:linear-gradient(#ffffff,#eee9de); }}
 .btn.primary {{ background:linear-gradient(#3a3a3a,#1c1c1c); color:#fff; border-color:#111; }}
 .bars {{ display:grid; gap:12px; }}
 .bar2 {{ display:flex; align-items:center; gap:14px; padding:10px 16px; border-radius:12px; border:1px solid var(--line); }}
 .bar2.dark {{ background:#1b1a18; border-color:#1b1a18; }}
 .bar2.light {{ background:#fff; }}
 .bar2 img {{ width:18px; height:18px; }}
 .bar2.dark img {{ filter:invert(1); }}
 .bar2 span {{ font-family:ui-monospace, Menlo, monospace; font-size:11px; }}
 .bar2.dark span {{ color:#cfc8bb; }}
 .insitu {{ display:flex; gap:22px; flex-wrap:wrap; align-items:flex-end; background:var(--card);
            border:1px solid var(--line); border-radius:18px; padding:22px; }}
 .insitu figure {{ margin:0; text-align:center; }}
 .insitu img {{ width:108px; height:108px; }}
 .insitu figcaption {{ font-size:10.5px; color:var(--muted); font-family:ui-monospace, Menlo, monospace; margin-top:7px; }}
 .insitu .ours {{ background:#f0ede6; border-radius:14px; padding:4px; border:1px solid var(--line); }}
 footer {{ margin-top:30px; color:var(--muted); font-size:11.5px; }}
 code {{ font-family:ui-monospace, Menlo, monospace; font-size:11.5px; background:#e5e0d4;
         padding:1px 5px; border-radius:4px; }}
 @media (max-width:700px) {{ .hero, .tradition {{ grid-template-columns:1fr; }} }}
</style></head><body><div class="wrap">

<div class="kicker">Daruma · identity 02</div>
<h1>Daruma</h1>
<p class="lede">The project formerly called Edo Tracker. <b>Daruma Bot</b> is the mascot and the app icon.
   One painted eye means a goal is set and the empty socket stays opposite; the second eye is painted when it's done.</p>

<div class="hero">
  <img src="{p(f'daruma-icon-{APP_ICON_STATE}-512.png')}" alt="Daruma app icon">
  <div>
    <h2>What's locked</h2>
    <p><b>Form:</b> daruma egg, centre seam, two eye sockets, four-slat grille mouth, two feet, sensor nub.</p>
    <p><b>Depth pass:</b> clipped form-light and bottom occlusion inside the silhouette, a soft inner edge
       shadow, two speculars, a rim light down the right, machined bezel with brushed metal ring, glass lens
       with edge darkening and caustics, recessed grille slats that cast onto the shell, and a three-layer
       contact shadow.</p>
    <p><b>Red does the state:</b> painted eyes, eye glow and the grille tick carry closed / idle / playing / achieved.</p>
  </div>
</div>

<h2 class="sec">The size ladder</h2>
<p>Real raster exports, not CSS. The 16 px is the honest test.</p>
<div class="ladder">{ladder}</div>

<h2 class="sec">The two eyes</h2>
<p>The daruma tradition: the doll is bought with two blank eyes, one is painted when the goal is set, the
   second when it is reached. So the sockets are always there and the paint is the state — never a second
   drawing. The icon ships one-eyed — first eye painted, empty socket opposite — the mascot in the window is
   the same, and the export and save dialogs are two.</p>
<div class="tradition">
  <div>
    <div class="pair">
      <img src="{p('daruma-closed-512.png')}" alt="Empty sockets">
      <img src="{p('daruma-idle-512.png')}" alt="One eye">
      <img src="{p('daruma-achieved-512.png')}" alt="Two eyes">
    </div>
    <div class="pair"><span class="cap">closed</span><span class="cap">goal set</span><span class="cap">achieved</span></div>
  </div>
  <div>
    <h3>Export is the second eye</h3>
    <p><b>Trigger:</b> a finished export — file written, not just dialog opened. Showing it on success is the
       point; an eye that lights up before the write completes means nothing.</p>
    <p><b>Placement:</b> the bot sits left of the dialog title at 56 px, where the second eye still reads.</p>
    <p><b>Persistence:</b> keep it for the session, then let it fade back to one eye after a beat — a daruma
       doesn't stay finished forever, and the next goal starts with one eye.</p>
  </div>
</div>

<h2 class="sec">Export dialog, mocked</h2>
<p>Rough layout of how the achieved mark sits in the sheet. Not real UI — a sketch to argue the placement.</p>
<div class="dialog">
  <div class="bar"><span class="dot"></span><span class="dot"></span><span class="dot"></span></div>
  <div class="body">
    <div class="row">
      <img class="mark" src="{p('daruma-achieved-512.png')}" alt="">
      <div>
        <h4>Export Pattern</h4>
        <small>4 files · 96 rows · 44.1 kHz</small>
      </div>
    </div>
    <div class="files">
      <div><span>night-drive.xm</span><span>18 KB</span></div>
      <div><span>night-drive.wav</span><span>3.2 MB</span></div>
      <div><span>night-drive.mid</span><span>6 KB</span></div>
      <div><span>stems/</span><span>4 files</span></div>
    </div>
    <div class="prog"><i></i></div>
    <div class="btns"><span class="btn">Cancel</span><span class="btn primary">Export</span></div>
  </div>
</div>

<h2 class="sec">Mascot states</h2>
<div class="states">{cards}</div>

<h2 class="sec">Menu bar</h2>
<p>One-colour cut at 18 pt: egg silhouette with the eye and grille knocked out, so it inherits the system tint.</p>
<div class="bars">
  <div class="bar2 dark"><img src="{p('daruma-menu-mono-18.png')}" alt=""><span>Dark menu bar · template asset</span></div>
  <div class="bar2 light"><img src="{p('daruma-menu-mono-18.png')}" alt=""><span>Light menu bar · same asset</span></div>
</div>

<h2 class="sec">Neighbours</h2>
<p>Daruma at 108 px beside three real Amora icons.</p>
<div class="insitu">
  <figure class="ours"><img src="{p('daruma-icon-idle-128.png')}" alt="Daruma"><figcaption>Daruma</figcaption></figure>
  {refs}
</div>

<footer>Assets: <code>brand/*.svg</code> masters, <code>brand/png/</code>, <code>brand/Daruma.icns</code>.
   Rebuild with <code>python3 brand/tools/build.py</code>. Amora references © The Iconfactory / David Lanham.
</footer>
</div></body></html>"""
    with open(os.path.join(BRAND, "daruma-preview.html"), "w", encoding="utf-8") as f:
        f.write(html)


if __name__ == "__main__":
    main()
