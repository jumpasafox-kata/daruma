#!/usr/bin/env python3
"""Episode scripts for the four Daruma tutorial videos.

Each episode is a list of (start, length, scene) tuples. Times are seconds and
must cover the episode duration with no gap. Crops, overlays and pointer points
are in CSS pixels of the 1440x900 app window (the stills are captured at 2x).

A Still('name', crop) carries its own crop box. A Seq(...) is a pre-clipped
frame sequence, so its scene also passes crop=(x0, y0, x1, y1) next to the
source; DemoScene maps overlay boxes through that crop and checks that they
stay inside it. Captions, headlines and chip labels are here; the end-card copy
is in scenes.py (EndScene).
"""
from vgfx import *
from scenes import S, STYLES, FORMATS, make_step, Card, Still, Seq

EPISODES = ('01', '02', '03', '04')


def SC(text, style, size, color):
    fp, _ = STYLES[style]
    return (text, fp, size, color)


def hook_segs(ep_no, fmt):
    v = fmt['vert']
    if ep_no == '01':
        hs = 86 if v else 88
        return [S('An octave has 12 notes.\n', 'gw', hs), S('This one has ', 'gw', hs), SC('31.', 'gi', hs, RED)]
    if ep_no == '02':
        hs = 110 if v else 120
        return [S('Every chord\n', 'gw', hs), SC('has a shape.', 'gi', hs, RED)]
    if ep_no == '03':
        hs = 98 if v else 104
        return [S('A keyboard that\n', 'gw', hs), S('never runs out\n', 'gw', hs), SC('of room.', 'gi', hs, RED)]
    if ep_no == '04':
        hs = 100 if v else 108
        return [S('A 4-bar loop.\n', 'gw', hs), S('A ', 'gw', hs), SC('112-bar', 'gi', hs, RED), S(' track.', 'gw', hs)]
    raise SystemExit(f'unknown episode {ep_no!r}: choose one of {", ".join(EPISODES)}')


HOOK_SUB = {
    '01': 'Start from sound, not from an empty grid.',
    '02': 'The wheel turns intervals into a row.',
    '03': 'One turn is one octave. Press \u2318J.',
    '04': 'Take Techno 01 apart.',
}
HOOK_LISS = {'01': (3, 4, 1.2), '02': (2, 3, 0.9), '03': (5, 3, 0.5), '04': (4, 7, 1.5)}


def ep(no, fmtkey):
    if no not in EPISODES:
        raise SystemExit(f'unknown episode {no!r}: choose one of {", ".join(EPISODES)}')
    if fmtkey not in FORMATS:
        raise SystemExit(f'unknown format {fmtkey!r}: use v (1080x1920) or h (1920x1080)')
    fmt = FORMATS[fmtkey]
    v = fmt['vert']
    hsz = 84 if v else 78      # demo headline size
    csz = 40 if v else 36      # caption size
    P = lambda text, t=None, style='aw': ({'segs': [S(text, style, csz)]} if t is None else {'segs': [S(text, style, csz)], 't': t})

    if no == '01':
        info = dict(no='01', slug='hear-the-tuning', short='HEAR THE TUNING', dur=23.4, audio='ep1')
        seq31 = Seq('p31', 55, fps=9.0, start=0, loop=False)
        seq53 = Seq('p53', 50, fps=9.0, start=0, loop=False)
        scenes = [
            (0.0, 2.8, dict(type='hook')),
            (2.8, 6.2, dict(type='demo', step=('1', 'PRESS SPACE'), head=[S('Press Space. Listen.', 'gw', hsz)],
                            src=seq31, crop=(293, 43, 1257, 460), zoom=(1.0, 1.035), focus=(0.5, 0.42),
                            paras=[P('Daruma opens on a 31-EDO song. 31 equal steps fill one\u00a0octave.')],
                            keys=[('Space', 'play / stop')])),
            (9.0, 5.6, dict(type='tuning', paras=[P('A semitone is 100 cents. Each step here is 38.71 cents.')])),
            (14.6, 5.6, dict(type='demo', step=('3', 'CHANGE THE TUNING'), head=[S('Change the tuning.', 'gw', hsz)],
                             src=seq53, crop=(293, 43, 1257, 460), zoom=(1.0, 1.035), focus=(0.5, 0.42),
                             paras=[P('Pick 53-EDO. Or 12. Or load your own scale. Every note changes with the tuning.')],
                             chips=[dict(t=0.0, items=[('12-EDO', False), ('31-EDO', False), ('53-EDO', True)])])),
            (20.2, 3.2, dict(type='end')),
        ]
        return info, scenes

    if no == '02':
        info = dict(no='02', slug='chord-wheel', short='CHORD WHEEL', dur=26.8, audio='ep2')
        wheel_crop = (611, 82, 1374, 588)
        scenes = [
            (0.0, 2.6, dict(type='hook')),
            (2.6, 3.8, dict(type='demo', step=('1', 'OPEN THE WHEEL'), head=[S('Open the wheel.', 'gw', hsz)],
                            src=Still('chord-cursor', (293, 43, 1257, 300)),
                            zoom=(1.0, 1.04), focus=(0.32, 0.26),
                            overlays=[dict(spot=(566, 44, 722, 92), rings=[(588, 50, 706, 80)], t0=0.3, fin=0.3, dim=95),
                                      dict(ptr=[(0.0, 720, 156), (0.85, 682, 74), (2.4, 682, 74), (3.2, 682, 74)], clicks=[0.95], t0=0.25)],
                            paras=[P('Click Chord, or press \u2318K.')],
                            keys=[('\u2318K', 'Chordomat')])),
            (6.4, 5.8, dict(type='demo', step=('2', 'HOVER A SHAPE'), head=[S('Hover a shape.', 'gw', hsz)],
                            src=Still('wheel-maj', wheel_crop),
                            zoom=(1.0, 1.03), focus=(0.42, 0.42),
                            overlays=[dict(rings=[(1090, 178, 1362, 195)], t0=2.7, fin=0.3, ring_color=RED_HOT, ring_r=8, ring_w=3)],
                            paras=[P('Hover a shape. The wheel draws it as a figure.', t=0.3),
                                   P('In 31-EDO its third is 387 cents. A pure third is 386.3. Very close.', t=2.7)],
                            keys=[('\u2190 \u2192', 'walk the shapes')])),
            (12.2, 3.6, dict(type='demo', step=('3', 'WALK THE RING'), head=[S('Walk the ring.', 'gw', hsz)],
                             src=Still('wheel-min', wheel_crop), zoom=(1.0, 1.03), focus=(0.42, 0.42),
                             paras=[P('Arrow keys walk the ring. Rest on a shape and Daruma plays it.')],
                             keys=[('\u2190 \u2192', 'walk'), ('Enter', 'write it')])),
            (15.8, 3.8, dict(type='demo', step=('4', 'WRITE IT'), head=[S('Write it.', 'gw', hsz)],
                             src=Still('chord-roll', (293, 43, 1257, 464)),
                             zoom=(1.0, 1.035), focus=(0.42, 0.46),
                             overlays=[dict(spot=(372, 258, 938, 370), rings=[(379, 266, 423, 362), (661, 266, 704, 362), (887, 266, 931, 362)], t0=0.35, fin=0.3, dim=88)],
                             paras=[P('Click a shape. Daruma writes all three notes on the selected track at the cursor.', t=0.3),
                                    P('The Scroll view shows them\u00a0as\u00a0bars.', t=2.0)],
                             keys=[('\u23183', 'Scroll view')])),
            (19.6, 4.0, dict(type='demo', step=('5', 'CHANGE THE TUNING'), head=[S('Change the tuning.', 'gw', hsz)],
                             src=Still('wheel-12edo-maj', (584, 82, 1384, 592)),
                             zoom=(1.0, 1.03), focus=(0.42, 0.42),
                             paras=[P('In 12-EDO the third is 400 cents. Same shape, new figure.')],
                             chips=[dict(t=0.0, items=[('31-EDO \u00b7 387\u00a2', False), ('12-EDO \u00b7 400\u00a2', True)])])),
            (23.6, 3.2, dict(type='end')),
        ]
        return info, scenes

    if no == '03':
        info = dict(no='03', slug='spiral-keyboard', short='SPIRAL KEYBOARD', dur=23.0, audio='ep3')
        sp_crop = (648, 81, 1434, 599)
        scenes = [
            (0.0, 2.5, dict(type='hook')),
            (2.5, 3.7, dict(type='demo', step=('1', 'OPEN THE SPIRAL'), head=[S('Open the spiral.', 'gw', hsz)],
                            src=Still('spiral-open', sp_crop), zoom=(1.0, 1.03), focus=(0.5, 0.9),
                            paras=[P('Click Spiral, or press \u2318J.')],
                            keys=[('\u2318J', 'Spiral')])),
            (6.2, 4.8, dict(type='demo', step=('2', 'ONE TURN, ONE OCTAVE'), head=[S('One turn, one octave.', 'gw', hsz)],
                            src=Seq('spiralwalk2', 16, fps=5.5, start=0, loop=True), crop=sp_crop,
                            zoom=(1.0, 1.02), focus=(0.5, 0.9),
                            paras=[P('One turn is one octave. 31 keys per turn.', t=0.3),
                                   P('Walk the keys with [ and ].', t=2.3)],
                            keys=[('[  ]', 'walk the keys')])),
            (11.0, 4.2, dict(type='demo', step=('3', 'JUMP AN OCTAVE'), head=[S('Jump an octave.', 'gw', hsz)],
                             src=Still('spiral-octave', sp_crop), zoom=(1.0, 1.03), focus=(0.5, 0.9),
                             paras=[P('Press { or } to jump one octave. The window follows.')],
                             keys=[('{  }', 'jump an octave')])),
            (15.2, 4.6, dict(type='demo', step=('4', 'CLICK TO WRITE'), head=[S('Click to write.', 'gw', hsz)],
                             src=Still('spiral-write-2', sp_crop), zoom=(1.0, 1.03), focus=(0.5, 0.9),
                             paras=[P('Click a key to write it at the cursor.', t=0.3),
                                    P('The keys on this row light up.', t=1.9)])),
            (19.8, 3.2, dict(type='end')),
        ]
        return info, scenes

    info = dict(no='04', slug='techno-01', short='TECHNO 01', dur=22.4, audio='ep4')
    scenes = [
        (0.0, 2.6, dict(type='hook')),
        (2.6, 5.0, dict(type='demo', step=('1', 'MEET THE PATTERNS'), head=[S('Four patterns.', 'gw', hsz)],
                        src=Still('techno-grid', (293, 146, 1257, 462)),
                        zoom=(1.0, 1.03), focus=(0.5, 0.38),
                        paras=[P('A: kick and hats. B\u00a0adds\u00a0clap\u00a0and\u00a0bass.', t=0.3),
                               P('C is the full four-bar loop. D\u00a0is\u00a0the\u00a0break.', t=1.6)],
                        chips=[dict(t=0.0, items=[('A Intro', False), ('B Groove', False), ('C Drop', False), ('D Break', False)])])),
        (7.6, 5.8, dict(type='arranger', paras=[P('A \u00d74, B \u00d74, C \u00d78,\nD \u00d74, C \u00d74, A \u00d74.', t=0.35),
                                                  P('28 slots. 112 bars. One song.', t=2.0)])),
        (13.4, 5.8, dict(type='demo', step=('3', 'CHANGE ONE NOTE'), head=[S('Change one note.', 'gw', hsz)],
                         src=Still('techno-setup', (293, 146, 1257, 466)),
                         zoom=(1.0, 1.012), focus=(0.532, 0.5),
                         overlays=[dict(spot=(500, 404, 1080, 458), rings=[(783, 425, 823, 456)], t0=0.35, fin=0.3, dim=92, ring_color=ORANGE, ring_w=3, ring_r=7, ring_glow=False)],
                         paras=[P("Try the guide's edit: Pattern C, Bass, row 22.", t=0.3),
                                P('Retype Bb2 as C2. Then press\u00a0Space.', t=1.9)])),
        (19.2, 3.2, dict(type='end')),
    ]
    return info, scenes
