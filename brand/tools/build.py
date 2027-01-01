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
  darumaz-icon.svg, png/darumaz-icon-*.png, Darumaz.icns,
  Darumaz.ico, darumaz-preview.html   (the red Daruma B-type app icon)
  daruma-rusty-icon.svg, png/daruma-rusty-icon-*.png, DarumaRusty.icns,
  DarumaRusty.ico, daruma-rusty-preview.html   (the crab Daruma Rusty icon)

Daruma tradition: the doll is bought with two blank eyes, one is painted when the goal
is set, the second when it is reached. So both sockets are always drawn and the states
carry only the paint: `closed` paints neither (distribution art only), `idle`/`playing` paint the
doll's own left eye, `achieved` paints both (export and save dialogs).
"""

import base64
import math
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
# Daruma B-type theme is its own red-lacquer daruma in a bold sumi-ink print style:
# a cream face plate, heavy ink brows and moustache, gold whisker fans and a
# brushed dream kanji on the chest, with the first eye painted on the doll's
# left (viewer's right) and the other socket left ivory. The mascot rule (first
# eye at cx=624, empty socket at cx=400, both r=112) and the macOS icon grid
# stay shared; only the Daruma B-type icon and Blood splash use it.
DARUMA = {
    "shell": ("#fefefd", "#fdfcfa", "#f6f5f1", "#e8e6e2", "#d5d3cf", "#bab8b4"),
    "edge": "#9a9489",
    "inner_shadow": "#6b665c",
    "socket_floor": "#f7f4ed",
    "socket_rim": "#6f6a60",
    "socket_shade": "#c8c2b5",
    "socket_glint": "#fffdf7",
}

DARUMAZ = {
    "traditional": True,
    "shell": ("#f15344", "#e43a31", "#d52d28", "#ba2621", "#9b1d19", "#781410"),
    "edge": "#2a1511",
    "inner_shadow": "#4a1510",
}

# The Daruma Rusty app icon: a crab-shaped daruma forged from rusted iron, with
# verdigris patina on the claws and legs. Rust is the tradition here: the shell
# is oxidised copper-orange, the joints and pincers carry green copper salts,
# and the first eye is painted ember-orange on the doll's left (viewer's right)
# while the viewer's-left socket stays blank ivory. It fills the whole canvas
# with a compact art box so its claws and legs read at full size in the Dock.
RUSTY_BODY = ("M512 292 C 676 292 782 396 782 542 C 782 670 670 760 512 760 "
              "C 354 760 242 670 242 542 C 242 396 348 292 512 292 Z")
RUSTY_ART_BOX = (36.0, 24.0, 988.0, 994.0)
RUSTY = {
    "crab": True,
    "shell": ("#ffc483", "#f18a45", "#d75c28", "#a83c1a", "#772813", "#4b180e"),
    "edge": "#28140e",
    "inner_shadow": "#3d170c",
    "socket_floor": "#f5ebd7",
    "socket_rim": "#3e685d",
    "socket_shade": "#c8b696",
    "socket_glint": "#fffdf6",
    "art_box": RUSTY_ART_BOX,
}


def defs(theme=DARUMA):
    sh = theme["shell"]
    extra = ""
    if theme.get("crab"):
        extra = """
<clipPath id="rustyClip"><path d="{body}"/></clipPath>
<linearGradient id="rustClaw" x1="0.12" y1="0" x2="0.82" y2="1">
  <stop offset="0" stop-color="#ffd394"/><stop offset=".22" stop-color="#f58d47"/>
  <stop offset=".52" stop-color="#d65a26"/><stop offset=".78" stop-color="#9d3718"/>
  <stop offset="1" stop-color="#682311"/>
</linearGradient>
<linearGradient id="patina" x1="0.1" y1="0" x2="0.85" y2="1">
  <stop offset="0" stop-color="#d8f2e5"/><stop offset=".25" stop-color="#91d0bb"/>
  <stop offset=".55" stop-color="#579d8c"/><stop offset=".82" stop-color="#316f66"/>
  <stop offset="1" stop-color="#1c4844"/>
</linearGradient>
<radialGradient id="faceCreamRust" cx=".35" cy=".24" r=".95">
  <stop offset="0" stop-color="#fffdf4"/><stop offset=".42" stop-color="#f9ead1"/>
  <stop offset=".8" stop-color="#e4caa3"/><stop offset="1" stop-color="#c8a87c"/>
</radialGradient>
<radialGradient id="rustEye" cx=".35" cy=".28" r=".9">
  <stop offset="0" stop-color="#ffe7aa"/><stop offset=".22" stop-color="#ffb158"/>
  <stop offset=".55" stop-color="#f26926"/><stop offset=".82" stop-color="#b53813"/>
  <stop offset="1" stop-color="#59160b"/>
</radialGradient>
<radialGradient id="rustCore" cx=".36" cy=".3" r=".86">
  <stop offset="0" stop-color="#4e1d10"/><stop offset=".55" stop-color="#250d07"/>
  <stop offset="1" stop-color="#100403"/>
</radialGradient>
<radialGradient id="blankEye" cx=".34" cy=".28" r=".9">
  <stop offset="0" stop-color="#fffdf7"/><stop offset=".55" stop-color="#f4ead7"/>
  <stop offset=".86" stop-color="#d8c6a7"/><stop offset="1" stop-color="#b3a182"/>
</radialGradient>""".format(body=RUSTY_BODY)
    elif theme.get("traditional"):
        extra = """
<linearGradient id="goldLeaf" x1="0.05" y1="0" x2="0.75" y2="1">
  <stop offset="0" stop-color="#fff0b8"/><stop offset=".22" stop-color="#e8bb62"/>
  <stop offset=".52" stop-color="#b77a2a"/><stop offset=".76" stop-color="#f3d27f"/>
  <stop offset="1" stop-color="#9a5f1e"/>
</linearGradient>
<radialGradient id="goldDisc" cx=".32" cy=".24" r=".9">
  <stop offset="0" stop-color="#fff3c4"/><stop offset=".45" stop-color="#e6b45a"/>
  <stop offset=".82" stop-color="#a86c25"/><stop offset="1" stop-color="#744312"/>
</radialGradient>
<radialGradient id="faceCream" cx=".38" cy=".28" r=".92">
  <stop offset="0" stop-color="#fff8ea"/><stop offset=".5" stop-color="#f6dfc1"/>
  <stop offset=".86" stop-color="#eccda8"/><stop offset="1" stop-color="#dab68d"/>
</radialGradient>
<radialGradient id="eyeIvory" cx=".36" cy=".3" r=".86">
  <stop offset="0" stop-color="#fffdf6"/><stop offset=".58" stop-color="#fbf2e2"/>
  <stop offset=".9" stop-color="#e9d6b8"/><stop offset="1" stop-color="#d8be99"/>
</radialGradient>
<radialGradient id="inkEye" cx=".34" cy=".28" r=".88">
  <stop offset="0" stop-color="#5a2c20"/><stop offset=".34" stop-color="#281510"/>
  <stop offset=".72" stop-color="#120a08"/><stop offset="1" stop-color="#080404"/>
</radialGradient>"""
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
  <feGaussianBlur stdDeviation="16"/></filter>{extra}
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


def darumaz_eye(cx: float, cy: float, r: float, state: str, painted: bool,
                theme=DARUMAZ) -> str:
    """A Daruma B-type eye in bold sumi ink: a heavy ink rim around an ivory lens.
    The blank first socket is plain ivory with a recessed ring; the painted eye
    gains an inner ink ring, a deep ink pupil with a star glint at the same
    centre and radius."""
    glow = ".55" if state == "playing" else (".30" if state == "achieved" else ".20")
    detail = ""
    if painted:
        detail = f"""
  <circle cx="{cx}" cy="{cy}" r="{r * 0.84:.0f}" fill="none" stroke="#2a1511" stroke-width="{r * 0.065:.0f}" opacity=".92"/>
  <circle cx="{cx}" cy="{cy}" r="{r * 0.58:.0f}" fill="url(#inkEye)"/>
  <path d="M{cx + 8} {cy - 30} L {cx + 13} {cy - 13} L {cx + 30} {cy - 8} L {cx + 13} {cy - 3} L {cx + 8} {cy + 14} L {cx + 3} {cy - 3} L {cx - 14} {cy - 8} L {cx + 3} {cy - 13} Z" fill="#fff6e7" opacity=".96"/>
  <ellipse cx="{cx - 23}" cy="{cy - 22}" rx="10" ry="7" fill="#ffe8d4" opacity=".55" transform="rotate(-28 {cx - 23} {cy - 22})"/>
  <path d="M{cx - r * 0.70:.0f} {cy + r * 0.50:.0f} C {cx - r * 0.52:.0f} {cy + r * 0.72:.0f} {cx - r * 0.18:.0f} {cy + r * 0.82:.0f} {cx + r * 0.08:.0f} {cy + r * 0.80:.0f}" fill="none" stroke="#c9856a" stroke-width="5" opacity=".38" filter="url(#blur3)"/>
"""
    else:
        detail = f"""
  <circle cx="{cx}" cy="{cy}" r="{r * 0.76:.0f}" fill="none" stroke="#cfb18b" stroke-width="{r * 0.085:.0f}" opacity=".85"/>
  <path d="M{cx - r * 0.62:.0f} {cy + r * 0.38:.0f} A {r * 0.74:.0f} {r * 0.74:.0f} 0 0 0 {cx + r * 0.62:.0f} {cy + r * 0.38:.0f}" fill="none" stroke="#d8bf9b" stroke-width="8" opacity=".7"/>
  <ellipse cx="{cx - r * 0.26:.0f}" cy="{cy - r * 0.28:.0f}" rx="{r * 0.28:.0f}" ry="{r * 0.18:.0f}" fill="#fffdf6" opacity=".55" filter="url(#blur3)"/>
"""
    return f"""<g data-eye="{'painted' if painted else 'blank'}">
  <ellipse cx="{cx}" cy="{cy + 15:.0f}" rx="{r * 0.96:.0f}" ry="{r * 0.30:.0f}" fill="#2b0a09" opacity=".22" filter="url(#blur12)"/>
  <circle cx="{cx}" cy="{cy}" r="{r * 0.34:.0f}" fill="#d53a2d" opacity="{glow}" filter="url(#blur16)"/>
  <circle cx="{cx}" cy="{cy}" r="{r + 11}" fill="#2a1511"/>
  <circle cx="{cx}" cy="{cy}" r="{r}" fill="url(#eyeIvory)"/>
  <path d="M{cx - r * 0.82:.0f} {cy - r * 0.32:.0f} A {r * 0.88:.0f} {r * 0.88:.0f} 0 0 1 {cx + r * 0.10:.0f} {cy - r * 0.87:.0f}" fill="none" stroke="#fffdf4" stroke-width="6" opacity=".55" filter="url(#blur3)"/>
{detail}</g>"""


def darumaz_bot(state="idle", theme=DARUMAZ, shadow=True):
    """The redesigned Daruma B-type icon: a bold sumi-ink red daruma with a cream
    face plate, heavy arched brows, curled moustache, gold whisker fans and a
    brushed dream kanji on the chest. The first eye is painted in ink on the
    doll's left (viewer's right); the viewer's left socket stays blank ivory.
    Egg, finial, feet and the macOS icon grid stay the Daruma family silhouette."""
    closed = state == "closed"
    achieved = state == "achieved"
    if achieved:
        eyes = (darumaz_eye(400, 448, 112, state, True, theme)
                + darumaz_eye(624, 448, 112, state, True, theme))
    elif closed:
        eyes = (darumaz_eye(400, 448, 112, state, False, theme)
                + darumaz_eye(624, 448, 112, state, False, theme))
    else:
        eyes = (darumaz_eye(400, 448, 112, state, False, theme)
                + darumaz_eye(624, 448, 112, state, True, theme))
    ink = theme["edge"]
    whiskers = (
        "M 320 686 C 294 714 276 748 270 786 "
        "M 338 700 C 316 728 300 760 294 798 "
        "M 356 716 C 338 742 326 770 320 800 "
        "M 704 686 C 730 714 748 748 754 786 "
        "M 686 700 C 708 728 724 760 730 798 "
        "M 668 716 C 686 742 698 770 704 800"
    )
    shadow_svg = """
  <ellipse cx="512" cy="908" rx="294" ry="28" fill="#2a1511" opacity=".20" filter="url(#blur24)"/>
  <ellipse cx="512" cy="899" rx="196" ry="14" fill="#2a1511" opacity=".24" filter="url(#blur12)"/>
  <ellipse cx="512" cy="893" rx="132" ry="8" fill="#2a1511" opacity=".30" filter="url(#blur6)"/>""" if shadow else ""
    return f"""<g>
{shadow_svg}

  <path d="{EGG}" fill="url(#shell)" stroke="{ink}" stroke-width="12" stroke-linejoin="round"/>
  <g clip-path="url(#eggClip)">
    <rect x="180" y="120" width="700" height="820" fill="url(#formLight)" opacity=".55"/>
    <rect x="180" y="560" width="700" height="380" fill="url(#bottomShade)" opacity=".55"/>
    <path d="{EGG}" fill="none" stroke="{theme['inner_shadow']}" stroke-width="30" opacity=".24" filter="url(#blur12)"/>
    <ellipse cx="334" cy="336" rx="52" ry="92" fill="#ffd7c2" opacity=".24" filter="url(#blur12)" transform="rotate(-12 334 336)"/>
    <ellipse cx="318" cy="300" rx="16" ry="36" fill="#fff8ea" opacity=".30" filter="url(#blur6)" transform="rotate(-12 318 300)"/>
  </g>

  <ellipse cx="512" cy="194" rx="30" ry="7" fill="#3a0b0a" opacity=".35" filter="url(#blur6)"/>
  <circle cx="512" cy="170" r="26" fill="{ink}"/>
  <circle cx="512" cy="170" r="20" fill="url(#goldDisc)"/>
  <circle cx="512" cy="170" r="8" fill="{ink}"/>
  <ellipse cx="506" cy="163" rx="6" ry="4" fill="#fff8e3" opacity=".72" filter="url(#blur3)"/>

  <rect x="348" y="846" width="112" height="40" rx="20" fill="#24130f"/>
  <rect x="564" y="846" width="112" height="40" rx="20" fill="#24130f"/>
  <path d="M 364 855 H 444" fill="none" stroke="url(#goldLeaf)" stroke-width="4" stroke-linecap="round" opacity=".75"/>
  <path d="M 580 855 H 660" fill="none" stroke="url(#goldLeaf)" stroke-width="4" stroke-linecap="round" opacity=".75"/>

  <rect x="246" y="272" width="532" height="386" rx="108" fill="{ink}"/>
  <rect x="262" y="288" width="500" height="354" rx="94" fill="url(#faceCream)"/>
  <rect x="270" y="296" width="484" height="338" rx="86" fill="none" stroke="#b47a52" stroke-width="3" opacity=".45"/>
  <ellipse cx="512" cy="356" rx="204" ry="62" fill="#fff8ea" opacity=".22" filter="url(#blur12)"/>

  <g fill="none" stroke="#4a2a1c" stroke-linecap="round" stroke-linejoin="round">
    <path d="M 498 322 C 474 296 432 290 392 300 C 352 310 320 334 300 368" stroke-width="22"/>
    <path d="M 526 322 C 550 296 592 290 632 300 C 672 310 704 334 724 368" stroke-width="22"/>
    <path d="M 478 314 C 454 302 426 302 402 310" stroke-width="9"/>
    <path d="M 546 314 C 570 302 598 302 622 310" stroke-width="9"/>
    <path d="M 498 320 C 503 306 510 304 512 318 C 514 304 521 306 526 320" stroke-width="11"/>
  </g>

  {eyes}

  <g fill="none" stroke="#3a2118" stroke-linecap="round">
    <path d="M 512 578 V 594" stroke-width="8"/>
    <path d="M 502 590 C 498 578 503 572 509 579" stroke-width="8"/>
    <path d="M 522 590 C 526 578 521 572 515 579" stroke-width="8"/>
  </g>
  <g fill="none" stroke="#24130f" stroke-linecap="round" stroke-linejoin="round" stroke-width="21">
    <path d="M 502 600 C 480 609 452 604 430 590 C 404 574 374 572 350 584 C 336 591 330 602 336 610 C 342 618 356 616 360 606"/>
    <path d="M 522 600 C 544 609 572 604 594 590 C 620 574 650 572 674 584 C 688 591 694 602 688 610 C 682 618 668 616 664 606"/>
  </g>
  <path d="M 472 612 Q 512 636 552 612" fill="none" stroke="#24130f" stroke-width="19" stroke-linecap="round"/>
  <path d="M 472 612 Q 512 636 552 612" fill="none" stroke="#b5211c" stroke-width="11" stroke-linecap="round"/>

  <g fill="none" stroke-linecap="round" stroke-linejoin="round">
    <path d="{whiskers}" stroke="{ink}" stroke-width="30"/>
    <path d="{whiskers}" stroke="url(#goldLeaf)" stroke-width="17"/>
    <g stroke="#ffe37a" stroke-width="4" opacity=".8">
      <path d="M 322 694 C 298 720 282 750 276 780"/>
      <path d="M 702 694 C 726 720 742 750 748 780"/>
    </g>
  </g>

  <g fill="none" stroke="#24130f" stroke-linecap="round" stroke-linejoin="round">
    <path d="M 456 716 H 568" stroke-width="14"/>
    <path d="M 484 700 V 732" stroke-width="13"/>
    <path d="M 540 700 V 732" stroke-width="13"/>
    <rect x="446" y="742" width="132" height="52" rx="8" stroke-width="13"/>
    <path d="M 490 744 V 792" stroke-width="10"/>
    <path d="M 534 744 V 792" stroke-width="10"/>
    <path d="M 444 812 H 580" stroke-width="14"/>
    <path d="M 448 806 V 824" stroke-width="11"/>
    <path d="M 576 806 V 824" stroke-width="11"/>
    <path d="M 500 820 L 464 860" stroke-width="14"/>
    <path d="M 492 828 C 522 820 550 826 546 842 C 542 854 528 862 510 866" stroke-width="14"/>
    <path d="M 512 838 L 534 854" stroke-width="11"/>
  </g>
</g>"""


def _limb(points, color, outer=30, inner=16, knobs=None, tip=False):
    """A jointed crab limb: ink outline, coloured core, knuckle rings and an
    optional tapered tip. The stroke ends at the second-last joint so the tip
    polygon gives a clean point instead of a blunt cap."""
    stroke_pts = points[:-1] if tip else points
    d = "M " + " L ".join(f"{x:.0f} {y:.0f}" for x, y in stroke_pts)
    out = [
        f'<path d="{d}" fill="none" stroke="#28140e" stroke-width="{outer}" stroke-linecap="round" stroke-linejoin="round"/>',
        f'<path d="{d}" fill="none" stroke="{color}" stroke-width="{inner}" stroke-linecap="round" stroke-linejoin="round"/>',
    ]
    if knobs is None:
        knobs = points[1:-1] if tip else points[1:]
    for x, y in knobs:
        out.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="{outer * 0.62:.0f}" fill="#28140e"/>')
        out.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="{inner * 0.86:.0f}" fill="{color}"/>')
        out.append(f'<circle cx="{x - outer * 0.12:.0f}" cy="{y - outer * 0.16:.0f}" r="{inner * 0.24:.0f}" fill="#ffe0b0" opacity=".6"/>')
    if tip:
        (ax, ay), (bx, by) = points[-2], points[-1]
        dx, dy = bx - ax, by - ay
        length = math.hypot(dx, dy) or 1.0
        ux, uy = dx / length, dy / length
        px, py = -uy, ux
        half = outer * 0.56
        base_x, base_y = ax - ux * outer * 0.30, ay - uy * outer * 0.30
        p1 = (base_x + px * half, base_y + py * half)
        p2 = (base_x - px * half, base_y - py * half)
        out.append(f'<polygon points="{p1[0]:.0f},{p1[1]:.0f} {p2[0]:.0f},{p2[1]:.0f} {bx:.0f},{by:.0f}" fill="#28140e"/>')
        inner_half = inner * 0.50
        q1 = (base_x + px * inner_half + ux * outer * 0.24, base_y + py * inner_half + uy * outer * 0.24)
        q2 = (base_x - px * inner_half + ux * outer * 0.24, base_y - py * inner_half + uy * outer * 0.24)
        tip_inner = (ax + ux * length * 0.84, ay + uy * length * 0.84)
        out.append(f'<polygon points="{q1[0]:.0f},{q1[1]:.0f} {q2[0]:.0f},{q2[1]:.0f} {tip_inner[0]:.0f},{tip_inner[1]:.0f}" fill="{color}"/>')
    return "".join(out)


def rusty_eye(cx, cy, r, state, painted):
    """A crab-daruma eye: ivory lens with a copper bezel. The painted eye is a
    molten rust-orange iris with a deep iron pupil and glint; the blank socket
    keeps the verdigris recessed ring and the same centre and radius."""
    glow = ".55" if state == "playing" else (".38" if state == "achieved" else ".26")
    if painted:
        detail = f"""
  <circle cx="{cx}" cy="{cy}" r="{r * 0.64:.0f}" fill="url(#rustEye)"/>
  <circle cx="{cx}" cy="{cy}" r="{r * 0.64:.0f}" fill="none" stroke="#2a130d" stroke-width="{max(4, r * 0.065):.0f}" opacity=".72"/>
  <circle cx="{cx}" cy="{cy}" r="{r * 0.31:.0f}" fill="url(#rustCore)"/>
  <circle cx="{cx}" cy="{cy}" r="{r * 0.18:.0f}" fill="none" stroke="#ff9a4a" stroke-width="3" opacity=".35"/>
  <ellipse cx="{cx - r * 0.24:.0f}" cy="{cy - r * 0.28:.0f}" rx="{r * 0.17:.0f}" ry="{r * 0.12:.0f}" fill="#fff8e8" opacity=".96" transform="rotate(-28 {cx - r * 0.24:.0f} {cy - r * 0.28:.0f})"/>
  <circle cx="{cx + r * 0.22:.0f}" cy="{cy + r * 0.25:.0f}" r="{r * 0.07:.0f}" fill="#ffd5a6" opacity=".65"/>"""
    else:
        detail = f"""
  <circle cx="{cx}" cy="{cy}" r="{r * 0.64:.0f}" fill="url(#blankEye)"/>
  <circle cx="{cx}" cy="{cy}" r="{r * 0.56:.0f}" fill="none" stroke="{RUSTY['socket_rim']}" stroke-width="{max(5, r * 0.09):.0f}" opacity=".8"/>
  <circle cx="{cx}" cy="{cy}" r="{r * 0.34:.0f}" fill="{RUSTY['socket_floor']}"/>
  <circle cx="{cx}" cy="{cy}" r="{r * 0.34:.0f}" fill="url(#lensEdge)" opacity=".7"/>
  <ellipse cx="{cx - r * 0.15:.0f}" cy="{cy - r * 0.18:.0f}" rx="{r * 0.14:.0f}" ry="{r * 0.09:.0f}" fill="#ffffff" opacity=".8" filter="url(#blur3)"/>"""
    return f"""<g data-eye="{'painted' if painted else 'blank'}">
  <circle cx="{cx}" cy="{cy}" r="{r * 0.8:.0f}" fill="#ff7a2a" opacity="{glow}" filter="url(#blur16)"/>
  <ellipse cx="{cx}" cy="{cy + r * 0.16:.0f}" rx="{r * 0.98:.0f}" ry="{r * 0.28:.0f}" fill="#1f0c08" opacity=".28" filter="url(#blur12)"/>
  <circle cx="{cx}" cy="{cy}" r="{r + 13}" fill="#28140e"/>
  <circle cx="{cx}" cy="{cy}" r="{r}" fill="url(#faceCreamRust)"/>
  <circle cx="{cx}" cy="{cy}" r="{r}" fill="none" stroke="#fff4dd" stroke-width="5" opacity=".4"/>
  <circle cx="{cx}" cy="{cy}" r="{r + 5}" fill="none" stroke="url(#patina)" stroke-width="7" opacity=".9"/>
{detail}
</g>"""


def rusty_bot(state="idle", theme=RUSTY, shadow=True):
    """Daruma Rusty's crab-daruma: a rust-orange iron carapace with a cream
    daruma face, heavy iron brows, crab claws raised on both sides, four jointed
    patina-green legs per side, and the same one-eye-first rule: the viewer's
    right eye is painted in ember rust, the viewer's left socket stays blank."""
    closed = state == "closed"
    achieved = state == "achieved"
    if achieved:
        eyes = (rusty_eye(394, 480, 86, state, True) + rusty_eye(630, 480, 86, state, True))
    elif closed:
        eyes = (rusty_eye(394, 480, 86, state, False) + rusty_eye(630, 480, 86, state, False))
    else:
        eyes = (rusty_eye(394, 480, 86, state, False) + rusty_eye(630, 480, 86, state, True))

    legs_left = (
        [(334, 530), (228, 502), (136, 552), (62, 660)],
        [(328, 594), (204, 602), (108, 680), (54, 804)],
        [(342, 664), (218, 704), (136, 802), (104, 922)],
        [(390, 728), (298, 790), (228, 882), (256, 990)],
    )
    legs = "".join(_limb(pts, "url(#patina)", outer=32, inner=17, tip=True) for pts in legs_left)
    arm = _limb([(326, 520), (256, 438), (202, 348)], "url(#patina)", outer=54, inner=32, knobs=[(256, 438)])
    claw = f"""<g>
  {arm}
  <path d="M 118 226 C 78 180 70 112 110 66 C 148 22 224 16 286 46 C 310 58 318 84 300 102 C 276 86 240 90 212 112 C 180 138 166 180 172 216 C 176 236 160 250 140 252 C 126 252 120 244 118 226 Z" fill="url(#rustClaw)" stroke="#28140e" stroke-width="13" stroke-linejoin="round"/>
  <path d="M 126 204 C 96 164 94 110 126 76 C 156 44 214 34 264 52" fill="none" stroke="#ffe0b0" stroke-width="8" stroke-linecap="round" opacity=".55"/>
  <path d="M 172 296 C 218 292 264 268 296 234 C 314 212 306 184 280 178 C 252 172 220 190 200 216 C 186 236 178 270 172 296 Z" fill="url(#patina)" stroke="#28140e" stroke-width="13" stroke-linejoin="round"/>
  <path d="M 198 266 C 228 252 258 230 278 204" fill="none" stroke="#d8f2e5" stroke-width="7" stroke-linecap="round" opacity=".55"/>
  <ellipse cx="154" cy="266" rx="88" ry="72" transform="rotate(-28 154 266)" fill="url(#rustClaw)" stroke="#28140e" stroke-width="14"/>
  <path d="M 94 246 C 112 214 144 192 184 184" fill="none" stroke="#ffe3b8" stroke-width="9" stroke-linecap="round" opacity=".6"/>
  <circle cx="112" cy="282" r="14" fill="#7a2b15" opacity=".5"/>
  <circle cx="184" cy="312" r="9" fill="#4b8d7d" opacity=".7"/>
  <circle cx="92" cy="242" r="9" fill="#7a2b15" opacity=".45"/>
  <circle cx="160" cy="166" r="10" fill="#4b8d7d" opacity=".65"/>
  <circle cx="220" cy="244" r="7" fill="#ffe0b0" opacity=".6"/>
  <circle cx="252" cy="62" r="8" fill="#7a2b15" opacity=".45"/>
  <circle cx="296" cy="76" r="6" fill="#ffd9a6" opacity=".65"/>
</g>"""
    claws = claw + f'<g transform="translate(1024 0) scale(-1 1)">{claw}</g>'
    mirrored_legs = legs + f'<g transform="translate(1024 0) scale(-1 1)">{legs}</g>'
    eyestalk = f"""<g>
  <path d="M 458 312 L 428 248" fill="none" stroke="#28140e" stroke-width="24" stroke-linecap="round"/>
  <path d="M 458 312 L 428 248" fill="none" stroke="url(#patina)" stroke-width="12" stroke-linecap="round"/>
  <circle cx="424" cy="238" r="25" fill="#28140e"/>
  <circle cx="424" cy="238" r="16" fill="url(#patina)"/>
  <circle cx="419" cy="232" r="6" fill="#fff4dd" opacity=".8"/>
</g>"""
    eyestalks = eyestalk + f'<g transform="translate(1024 0) scale(-1 1)">{eyestalk}</g>'
    shadow_svg = """
  <ellipse cx="512" cy="956" rx="318" ry="28" fill="#28140e" opacity=".20" filter="url(#blur24)"/>""" if shadow else ""

    return f"""<g>
{shadow_svg}
  {mirrored_legs}
  {claws}
  {eyestalks}

  <g>
    <path d="{RUSTY_BODY}" fill="url(#shell)" stroke="{theme['edge']}" stroke-width="14" stroke-linejoin="round"/>
    <g clip-path="url(#rustyClip)">
      <rect x="210" y="270" width="604" height="510" fill="url(#formLight)" opacity=".55"/>
      <ellipse cx="512" cy="748" rx="304" ry="150" fill="url(#bottomShade)" opacity=".75"/>
      <path d="{RUSTY_BODY}" fill="none" stroke="{theme['inner_shadow']}" stroke-width="36" opacity=".28" filter="url(#blur12)"/>
      <ellipse cx="390" cy="378" rx="110" ry="76" fill="#ffe0b0" opacity=".32" filter="url(#blur12)" transform="rotate(-16 390 378)"/>
      <ellipse cx="670" cy="606" rx="86" ry="112" fill="#7a2b15" opacity=".20" filter="url(#blur12)"/>
      <circle cx="300" cy="560" r="40" fill="#5a9d8c" opacity=".45" filter="url(#blur6)"/>
      <circle cx="722" cy="528" r="32" fill="#5a9d8c" opacity=".42" filter="url(#blur6)"/>
      <circle cx="262" cy="630" r="18" fill="#4b8d7d" opacity=".55"/>
      <circle cx="756" cy="596" r="15" fill="#4b8d7d" opacity=".5"/>
      <circle cx="322" cy="350" r="14" fill="#4b8d7d" opacity=".55"/>
      <circle cx="704" cy="342" r="11" fill="#4b8d7d" opacity=".5"/>
      <ellipse cx="512" cy="508" rx="60" ry="190" fill="#fff4dd" opacity=".12" filter="url(#blur12)"/>
    </g>

    <path d="M 512 292 C 428 300 360 328 314 378" fill="none" stroke="#28140e" stroke-width="7" opacity=".34" stroke-linecap="round"/>
    <path d="M 512 292 C 596 300 664 328 710 378" fill="none" stroke="#28140e" stroke-width="7" opacity=".34" stroke-linecap="round"/>
    <path d="M 512 292 C 500 312 488 326 470 338" fill="none" stroke="#28140e" stroke-width="7" opacity=".28" stroke-linecap="round"/>
    <path d="M 512 292 C 524 312 536 326 554 338" fill="none" stroke="#28140e" stroke-width="7" opacity=".28" stroke-linecap="round"/>
    <circle cx="442" cy="322" r="9" fill="#28140e"/><circle cx="442" cy="322" r="5" fill="url(#patina)"/>
    <circle cx="512" cy="304" r="10" fill="#28140e"/><circle cx="512" cy="304" r="6" fill="url(#patina)"/>
    <circle cx="582" cy="322" r="9" fill="#28140e"/><circle cx="582" cy="322" r="5" fill="url(#patina)"/>

    <rect x="286" y="330" width="452" height="380" rx="136" fill="#28140e"/>
    <rect x="300" y="344" width="424" height="352" rx="122" fill="url(#faceCreamRust)"/>
    <rect x="308" y="352" width="408" height="336" rx="114" fill="none" stroke="#a87548" stroke-width="4" opacity=".45"/>
    <ellipse cx="512" cy="402" rx="176" ry="48" fill="#fffdf4" opacity=".2" filter="url(#blur12)"/>

    {eyes}

    <g fill="none" stroke="#28140e" stroke-linecap="round" stroke-linejoin="round">
      <path d="M 272 362 C 326 326 398 334 458 398" stroke-width="26"/>
      <path d="M 752 362 C 698 326 626 334 566 398" stroke-width="26"/>
    </g>
    <g fill="none" stroke="#a94a26" stroke-linecap="round" stroke-linejoin="round" opacity=".55">
      <path d="M 290 350 C 338 322 396 330 446 380" stroke-width="7"/>
      <path d="M 734 350 C 686 322 628 330 578 380" stroke-width="7"/>
    </g>

    <g fill="none" stroke="#28140e" stroke-linecap="round" stroke-linejoin="round">
      <path d="M 500 620 C 474 638 438 636 408 612 C 384 592 348 592 330 612 C 320 626 332 640 348 638 C 358 636 362 626 354 620" stroke-width="20"/>
      <path d="M 524 620 C 550 638 586 636 616 612 C 640 592 676 592 694 612 C 704 626 692 640 676 638 C 666 636 662 626 670 620" stroke-width="20"/>
    </g>
    <g fill="none" stroke="#ffd9a6" stroke-linecap="round" opacity=".45">
      <path d="M 498 612 C 472 626 438 622 410 600" stroke-width="5"/>
      <path d="M 526 612 C 552 626 586 622 614 600" stroke-width="5"/>
    </g>

    <path d="M 446 662 Q 512 690 578 662 L 568 692 Q 512 724 456 692 Z" fill="url(#patina)" stroke="#28140e" stroke-width="11" stroke-linejoin="round"/>
    <path d="M 480 678 V 704 M 512 684 V 714 M 544 678 V 704" fill="none" stroke="#f9ead1" stroke-width="6" stroke-linecap="round" opacity=".8"/>
    <circle cx="330" cy="668" r="12" fill="#28140e"/><circle cx="330" cy="668" r="6" fill="url(#patina)"/>
    <circle cx="694" cy="668" r="12" fill="#28140e"/><circle cx="694" cy="668" r="6" fill="url(#patina)"/>
  </g>
</g>"""


def bot(state="idle", theme=DARUMA, shadow=True):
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

    shadow_svg = """
  <ellipse cx="512" cy="908" rx="308" ry="34" fill="#6c6963" opacity=".18" filter="url(#blur24)"/>
  <ellipse cx="512" cy="899" rx="214" ry="17" fill="#46443e" opacity=".24" filter="url(#blur12)"/>
  <ellipse cx="512" cy="893" rx="152" ry="9" fill="#171614" opacity=".32" filter="url(#blur6)"/>""" if shadow else ""
    return f"""<g>
{shadow_svg}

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

# The macOS icon grid's 824-of-1024 shape box still looked small for a
# transparent silhouette beside full-bleed rounded-square app icons. All three
# app icons (Daruma, Daruma B-type and Daruma Rusty) now fill a 984 px box with only
# 20 px of canvas margin, and the icon version drops the loose ground shadow so
# the silhouette can sit close to the edge without clipping. The marks keep
# their own contact shadow; only the bundle icons are scaled up.
ICON_BOX = (20.0, 20.0, 1004.0, 1004.0)

# Optical lift: a tiny bit high so the feet and claws still have breathing room
# at the bottom edge while the mass reads centred in the Dock tile.
ICON_RAISE = 6.0


def icon_art(state, theme=DARUMA):
    """The mascot laid out for the Dock: silhouette in the icon box, centred,
    with the loose ground shadow left off so it can fill the canvas."""
    ax0, ay0, ax1, ay1 = theme.get("art_box", ART_BOX)
    gx0, gy0, gx1, gy1 = ICON_BOX
    scale = min((gx1 - gx0) / (ax1 - ax0), (gy1 - gy0) / (ay1 - ay0))
    tx = (gx0 + gx1) / 2 - scale * (ax0 + ax1) / 2
    ty = (gy0 + gy1) / 2 - scale * (ay0 + ay1) / 2 - ICON_RAISE
    if theme.get("crab"):
        art = rusty_bot(state, theme, shadow=False)
    elif theme.get("traditional"):
        art = darumaz_bot(state, theme, shadow=False)
    else:
        art = bot(state, theme, shadow=False)
    return (f'<g transform="translate({tx:.2f} {ty:.2f}) scale({scale:.4f})">'
            f'{art}</g>')


def icon_svg(state, theme=DARUMA, label="Daruma app icon"):
    """The bundle icon: the mascot alone on transparency, filling the 984 px icon
    box so it reads at full size in the Dock. There is no plate behind it."""
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024" role="img" aria-label="{label}">
{defs(theme)}
{icon_art(state, theme)}
</svg>"""


def mark_svg(state, theme=DARUMA):
    if theme.get("crab"):
        art = rusty_bot(state, theme)
    elif theme.get("traditional"):
        art = darumaz_bot(state, theme)
    else:
        art = bot(state, theme)
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024">
{defs(theme)}
{art}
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

# Each variant's app icon is its own master and PNG ladder; idle is the app icon.
DARUMAZ_ICON_SVG = "darumaz-icon.svg"
RUSTY_ICON_SVG = "daruma-rusty-icon.svg"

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
    # The Daruma B-type app icon: its own red-lacquer daruma with gold trim, an ivory
    # blank first socket and an ink-painted first eye on the doll's left
    # (viewer's right), so it reads apart from Daruma in the Dock. An app icon
    # is the idle state; the SVG is its master, the PNG ladder carries 16-1024.
    files[DARUMAZ_ICON_SVG] = icon_svg(APP_ICON_STATE, DARUMAZ, "Daruma B-type app icon")
    # The Daruma Rusty app icon: a crab-shaped daruma in rust and verdigris.
    files[RUSTY_ICON_SVG] = icon_svg(APP_ICON_STATE, RUSTY, "Daruma Rusty app icon")

    # The one-eyed states keep the empty socket; only the paint changes.
    for name in ("daruma-idle.svg", "daruma-playing.svg"):
        assert files[name].count('fill="#f7f4ed"') == 1, f"{name} lost its empty socket"
    assert files["daruma-achieved.svg"].count('fill="#f7f4ed"') == 0
    assert files[DARUMAZ_ICON_SVG].count('data-eye="blank"') == 1, "darumaz-icon lost its blank first socket"
    assert files[DARUMAZ_ICON_SVG].count('data-eye="painted"') == 1, "darumaz-icon lost its painted first eye"
    for marker in ('cx="400" cy="448" r="112"', 'cx="624" cy="448" r="112"'):
        assert marker in files[DARUMAZ_ICON_SVG], f"darumaz-icon moved an eye: {marker}"
    assert files[RUSTY_ICON_SVG].count('data-eye="blank"') == 1, "daruma-rusty-icon lost its blank first socket"
    assert files[RUSTY_ICON_SVG].count('data-eye="painted"') == 1, "daruma-rusty-icon lost its painted first eye"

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
        resize(rendered[DARUMAZ_ICON_SVG], size, os.path.join(png, f"darumaz-icon-{size}.png"))
    for size in ICON_SIZES:
        resize(rendered[RUSTY_ICON_SVG], size, os.path.join(png, f"daruma-rusty-icon-{size}.png"))

    build_icns(png, f"daruma-icon-{APP_ICON_STATE}", "Daruma.iconset", "Daruma.icns")
    write_ico(os.path.join(png, f"daruma-icon-{APP_ICON_STATE}-1024.png"),
              os.path.join(BRAND, "Daruma.ico"))
    build_icns(png, "darumaz-icon", "Darumaz.iconset", "Darumaz.icns")
    write_ico(os.path.join(png, "darumaz-icon-1024.png"),
              os.path.join(BRAND, "Darumaz.ico"))
    build_icns(png, "daruma-rusty-icon", "DarumaRusty.iconset", "DarumaRusty.icns")
    write_ico(os.path.join(png, "daruma-rusty-icon-1024.png"),
              os.path.join(BRAND, "DarumaRusty.ico"))
    shutil.rmtree(tmp, ignore_errors=True)

    write_preview(png)
    write_darumaz_preview(png)
    write_rusty_preview(png)
    print("built:", len(os.listdir(png)), "png files, Daruma.icns, Daruma.ico, Darumaz.icns, "
          "Darumaz.ico, DarumaRusty.icns, DarumaRusty.ico, daruma-preview.html, "
          "darumaz-preview.html, daruma-rusty-preview.html")


def write_darumaz_preview(png):
    """brand/darumaz-preview.html: the Daruma and Daruma B-type app icons side by side."""
    def p(name):
        with open(os.path.join(png, name), "rb") as f:
            return "data:image/png;base64," + base64.b64encode(f.read()).decode()

    ladder = "".join(
        f'<figure><img src="{p(f"darumaz-icon-{n}.png")}" width="{n}" height="{n}" alt="">'
        f'<figcaption>{n}</figcaption></figure>' for n in (128, 64, 32, 16))
    html = f"""<!DOCTYPE html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Daruma B-type — app icon</title>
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

<div class="kicker">Daruma B-type · app icon</div>
<h1>One wish, one painted eye</h1>
<p class="lede">A daruma comes with two blank eyes. When you make a wish you paint the doll's left eye —
   <b>the eye on your right as it faces you</b> — and leave the other socket empty until the wish comes true.
   Daruma B-type wears a bold sumi-ink red shell with a cream face plate, heavy arched brows, a curled moustache,
   gold whisker fans and a brushed 夢 on the chest. The first eye is painted in ink; the viewer's left socket
   stays blank ivory. No plate, the same macOS grid, the same egg silhouette, finial, feet and eye centres
   as Daruma.</p>

<div class="pair">
  <figure><img src="{p('daruma-icon-idle-512.png')}" alt="Daruma app icon"><figcaption><b>Daruma</b>warm-neutral shell, one painted eye</figcaption></figure>
  <figure><img src="{p('darumaz-icon-512.png')}" alt="Daruma B-type app icon"><figcaption><b>Daruma B-type</b>sumi-ink red, gold whiskers, ink-painted first eye</figcaption></figure>
</div>

<h2 class="sec">The Daruma B-type size ladder</h2>
<p>Real raster exports from <code>darumaz-icon.svg</code>. The 16 px is the honest test.</p>
<div class="ladder">{ladder}</div>

<h2 class="sec">In the Dock</h2>
<p>Both icons at 64 px, on a dark and a light Dock strip.</p>
<div class="dock dark"><img src="{p('daruma-icon-idle-64.png')}" alt="Daruma"><img src="{p('darumaz-icon-64.png')}" alt="Daruma B-type"><span>Daruma · Daruma B-type</span></div>
<div class="dock light"><img src="{p('daruma-icon-idle-64.png')}" alt="Daruma"><img src="{p('darumaz-icon-64.png')}" alt="Daruma B-type"><span>Daruma · Daruma B-type</span></div>

<footer>Built by <code>brand/tools/build.py</code>: <code>brand/darumaz-icon.svg</code>,
   <code>brand/png/darumaz-icon-*</code> (16–1024), <code>brand/Darumaz.icns</code>,
   <code>brand/Darumaz.ico</code>. The standard Daruma icon is unchanged.</footer>
</div></body></html>"""
    out = os.path.join(BRAND, "darumaz-preview.html")
    with open(out, "w", encoding="utf-8") as f:
        f.write(html)
    print("wrote", out)


def write_rusty_preview(png):
    """brand/daruma-rusty-preview.html: the crab icon and its Dock strip."""
    def p(name):
        with open(os.path.join(png, name), "rb") as f:
            return "data:image/png;base64," + base64.b64encode(f.read()).decode()

    ladder = "".join(
        f'<figure><img src="{p(f"daruma-rusty-icon-{n}.png")}" width="{n}" height="{n}" alt="">'
        f'<figcaption>{n}</figcaption></figure>' for n in (256, 128, 64, 32, 16))
    html = f"""<!DOCTYPE html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Daruma Rusty — app icon</title>
<style>
 :root {{ --paper:#f0ede6; --card:#fff; --ink:#141312; --muted:#6f6a62; --line:#dcd7cd; --red:#c65424; }}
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
 .hero {{ display:grid; grid-template-columns:minmax(180px,300px) 1fr; gap:28px; align-items:center;
          background:var(--card); border:1px solid var(--line); border-radius:20px; padding:26px; }}
 .hero img {{ width:100%; height:auto; }}
 .hero h2 {{ font-family:ui-serif, Georgia, serif; font-size:21px; margin:0 0 8px; font-weight:600; }}
 .hero p {{ margin:0 0 9px; font-size:13.5px; color:var(--muted); }}
 .hero p b {{ color:var(--ink); }}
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
 @media (max-width:700px) {{ .hero {{ grid-template-columns:1fr; }} }}
</style></head><body><div class="wrap">

<div class="kicker">Daruma Rusty · app icon</div>
<h1>A crab-shaped daruma, forged in rust</h1>
<p class="lede">Daruma Rusty turns the daruma doll into a crab to honour the tradition of rust:
   an oxidised copper-orange carapace, verdigris-green pincers and jointed legs, a cream daruma face
   with heavy iron brows and the first ember eye painted on the doll's left — the eye on your right as it
   faces you. The viewer's left socket stays blank ivory. All three app icons now fill 984 px of the 1024
   canvas and drop the loose ground shadow so they read at full size in the macOS Dock.</p>

<div class="hero">
  <img src="{p('daruma-rusty-icon-512.png')}" alt="Daruma Rusty app icon">
  <div>
    <h2>Rust and patina</h2>
    <p><b>Silhouette:</b> raised pincers, four jointed legs on each side, two eye stalks and a broad iron carapace.</p>
    <p><b>Daruma rule:</b> both sockets always exist; only the first eye is painted. One wish, one eye.</p>
    <p><b>Dock size:</b> 984 px of 1024 (96.1%), up from the old 824 px grid box, with no plate behind the art.</p>
  </div>
</div>

<h2 class="sec">The Daruma Rusty size ladder</h2>
<p>Real raster exports from <code>daruma-rusty-icon.svg</code>. The 16 px is the honest test.</p>
<div class="ladder">{ladder}</div>

<h2 class="sec">In the Dock</h2>
<p>All three app icons at 64 px, on a dark and a light Dock strip.</p>
<div class="dock dark"><img src="{p('daruma-icon-idle-64.png')}" alt="Daruma Tauri"><img src="{p('darumaz-icon-64.png')}" alt="Daruma B-type"><img src="{p('daruma-rusty-icon-64.png')}" alt="Daruma Rusty"><span>Daruma Tauri · Daruma B-type · Daruma Rusty</span></div>
<div class="dock light"><img src="{p('daruma-icon-idle-64.png')}" alt="Daruma Tauri"><img src="{p('darumaz-icon-64.png')}" alt="Daruma B-type"><img src="{p('daruma-rusty-icon-64.png')}" alt="Daruma Rusty"><span>Daruma Tauri · Daruma B-type · Daruma Rusty</span></div>

<footer>Built by <code>brand/tools/build.py</code>: <code>brand/daruma-rusty-icon.svg</code>,
   <code>brand/png/daruma-rusty-icon-*</code> (16–1024), <code>brand/DarumaRusty.icns</code>,
   <code>brand/DarumaRusty.ico</code>.</footer>
</div></body></html>"""
    out = os.path.join(BRAND, "daruma-rusty-preview.html")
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
