#!/usr/bin/env python3
"""Build the Daruma tutorial videos and their covers.

    python3 brand/tools/video/build.py all              # 8 videos + 8 covers
    python3 brand/tools/video/build.py one 02 v         # one video: v = 1080x1920, h = 1920x1080
    python3 brand/tools/video/build.py covers           # the 8 cover JPGs
    python3 brand/tools/video/build.py cover 02 v OUT   # one cover
    python3 brand/tools/video/build.py preview 02 v 5.5 11.6
    python3 brand/tools/video/build.py scenes           # scene table and layout bottoms

Videos go to brand/dist/video/<no>-<slug>_{9x16,16x9}.mp4 and covers to
brand/dist/video/covers/<no>-<slug>_{9x16,16x9}.jpg. Needs Pillow and ffmpeg.
Run it from the repo root or from anywhere: paths resolve from this file.
"""
import shutil
import subprocess
import sys
import time
from pathlib import Path

from PIL import Image

from vgfx import *                                   # noqa: F401,F403
from scenes import *                                 # noqa: F401,F403
from episodes import ep, hook_segs, HOOK_SUB, HOOK_LISS

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
DIST = ROOT / 'brand' / 'dist' / 'video'
PREV = DIST / 'preview'
COVERS = DIST / 'covers'
AUDIO = HERE / 'audio'
EPS = ['01', '02', '03', '04']
FORMAT_KEYS = ['v', 'h']
FPS = 30
XF = 0.40


def check_args(ep_no, fmtkey):
    if ep_no not in EPS:
        raise SystemExit(f"unknown episode {ep_no!r}: choose one of {', '.join(EPS)}")
    if fmtkey not in FORMAT_KEYS:
        raise SystemExit(f"unknown format {fmtkey!r}: use v (1080x1920) or h (1920x1080)")


def names(ep_no, fmtkey):
    """(info, stem) for one episode in one format, e.g. ('02-chord-wheel_9x16')."""
    info, _ = ep(ep_no, fmtkey)
    return info, f"{ep_no}-{info['slug']}_{'9x16' if fmtkey == 'v' else '16x9'}"


def find_audio(name):
    for ext in ('.flac', '.wav'):
        path = AUDIO / f'{name}{ext}'
        if path.exists():
            return path
    raise SystemExit(f'missing audio bed: {AUDIO / (name + ".flac")}')


def build_scenes(ep_no, fmtkey, verbose=True):
    fmt = FORMATS[fmtkey]
    info, specs = ep(ep_no, fmtkey)
    out = []
    for t0, d, spec in specs:
        ty = spec['type']
        if ty == 'hook':
            sc = HookScene(info, fmt, d, f"DARUMA \u00b7 TUTORIAL {info['no']}", hook_segs(info['no'], fmt), HOOK_SUB[info['no']], liss=HOOK_LISS[info['no']])
        elif ty == 'end':
            sc = EndScene(info, fmt, d, info['no'], liss=HOOK_LISS[info['no']])
        elif ty == 'tuning':
            sc = TuningScene(info, fmt, d, spec)
        elif ty == 'arranger':
            sc = ArrangerScene(info, fmt, d, spec)
        else:
            sc = DemoScene(info, fmt, d, spec)
        sc.prepare()
        out.append((t0, d, sc))
        if verbose:
            b = spec.get('_layout_bottom')
            print(f"  scene {ty:8s} t0={t0:5.2f} d={d:4.2f} layout_bottom={b if b is None else round(b)}")
    if abs(out[-1][0] + out[-1][1] - info['dur']) > 1e-6:
        print('  WARNING: scenes end at', out[-1][0] + out[-1][1], 'but dur is', info['dur'])
    return info, out


class Renderer:
    def __init__(self, info, scenes, fmt):
        self.info, self.scenes, self.fmt = info, scenes, fmt
        self._ends = {}

    def frame_at(self, t):
        scenes = self.scenes
        idx = len(scenes) - 1
        for i, (t0, d, sc) in enumerate(scenes):
            if t0 <= t < t0 + d:
                idx = i
                break
        t0, d, sc = scenes[idx]
        tl = t - t0
        fr = sc.frame(min(tl, d))
        if idx > 0 and tl < XF:
            if idx - 1 not in self._ends:
                pt0, pd, psc = scenes[idx - 1]
                self._ends[idx - 1] = psc.frame(pd).convert('RGB')
            prev = self._ends[idx - 1]
            a = ease_io(tl / XF)
            fr = Image.blend(prev, fr, a)
        return fr


def ffmpeg_cmd(info, W, H, audio, out_path, track):
    return ['ffmpeg', '-hide_banner', '-loglevel', 'error', '-y',
            '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-s', f'{W}x{H}', '-r', str(FPS), '-i', '-',
            '-i', str(audio), '-map', '0:v:0', '-map', '1:a:0',
            '-vf', 'scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709:range=tv',
            '-c:v', 'libx264', '-preset', 'slow', '-crf', '16', '-profile:v', 'high', '-level', '4.2', '-g', '60', '-bf', '2',
            '-x264-params', 'colorprim=bt709:transfer=bt709:colormatrix=bt709',
            '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709', '-color_range', 'tv',
            '-c:a', 'aac', '-b:a', '192k', '-ar', '48000', '-ac', '2', '-shortest', '-movflags', '+faststart',
            '-metadata', f"title=Daruma tutorial {info['no']} \u2014 {info['short'].title()}",
            '-metadata', 'artist=Daruma', '-metadata', 'album=Daruma Tutorials', '-metadata', f'track={track}/4',
            str(out_path)]


def render(ep_no, fmtkey, out_path=None, preview=None, cover=None):
    check_args(ep_no, fmtkey)
    fmt = FORMATS[fmtkey]
    W, H = fmt['W'], fmt['H']
    info, scenes = build_scenes(ep_no, fmtkey, verbose=preview is None and cover is None)
    ren = Renderer(info, scenes, fmt)
    if preview is not None:
        PREV.mkdir(parents=True, exist_ok=True)
        for t in preview:
            fr = ren.frame_at(float(t))
            p = PREV / f"{ep_no}_{fmtkey}_{float(t):05.2f}.png"
            fr.save(p)
            print('preview', p)
        return
    if cover is not None:
        # Hook final frame: the title card at full strength.
        sc = scenes[0][2]
        fr = sc.frame(scenes[0][1] - 0.02)
        if not fmt['vert']:
            fr = fr.resize((1280, 720), Image.LANCZOS)
        Path(cover).parent.mkdir(parents=True, exist_ok=True)
        fr.save(cover, quality=93, subsampling=1)
        print('cover', cover)
        return
    audio = find_audio(info['audio'])
    if shutil.which('ffmpeg') is None:
        raise SystemExit('ffmpeg not found on PATH')
    DIST.mkdir(parents=True, exist_ok=True)
    PREV.mkdir(parents=True, exist_ok=True)
    if out_path is None:
        out_path = DIST / f"{names(ep_no, fmtkey)[1]}.mp4"
    try:
        Path(out_path).parent.mkdir(parents=True, exist_ok=True)
    except OSError as e:
        raise SystemExit(f'cannot write {out_path}: {e}')
    total = int(round(info['dur'] * FPS))
    track = int(ep_no)
    log = open(PREV / f"ffmpeg-{ep_no}-{fmtkey}.log", 'w')
    ff = subprocess.Popen(ffmpeg_cmd(info, W, H, audio, out_path, track), stdin=subprocess.PIPE, stdout=log, stderr=log)
    t0 = time.time()
    try:
        for f in range(total):
            fr = ren.frame_at(f / FPS)
            ff.stdin.write(fr.tobytes())
            if f % 150 == 0:
                print(f"  {ep_no} {fmtkey} frame {f}/{total} ({time.time()-t0:.1f}s)", flush=True)
        ff.stdin.close()
    except BrokenPipeError:
        pass                      # ffmpeg stopped early; its log says why
    rc = ff.wait()
    log.close()
    if rc:
        tail = (PREV / f"ffmpeg-{ep_no}-{fmtkey}.log").read_text(errors='replace').strip().splitlines()[-6:]
        print(f"  FAILED {ep_no} {fmtkey} rc={rc}; ffmpeg log:")
        for line in tail:
            print('   ', line)
    else:
        print(f"  done {ep_no} {fmtkey} rc=0 frames={total} in {time.time()-t0:.1f}s -> {out_path}")
    return rc, out_path


def build_all():
    t0 = time.time()
    DIST.mkdir(parents=True, exist_ok=True)
    COVERS.mkdir(parents=True, exist_ok=True)
    failed = 0
    for ep_no in EPS:
        for fk in FORMAT_KEYS:
            rc, _ = render(ep_no, fk)
            failed += 1 if rc else 0
            render(ep_no, fk, cover=str(COVERS / f"{names(ep_no, fk)[1]}.jpg"))
    print(f"built {len(EPS) * 2} videos and {len(EPS) * 2} covers in {time.time()-t0:.0f}s -> {DIST}")
    if failed:
        raise SystemExit(f'{failed} render(s) failed; see {PREV}/ffmpeg-*.log')


if __name__ == '__main__':
    args = sys.argv[1:]
    cmd = args[0] if args else ''
    if cmd == 'preview' and len(args) >= 4:
        render(args[1], args[2], preview=args[3:])
    elif cmd == 'cover' and len(args) >= 3:
        out = args[3] if len(args) > 3 else str(COVERS / f"{names(args[1], args[2])[1]}.jpg")
        render(args[1], args[2], cover=out)
    elif cmd == 'covers':
        for ep_no in EPS:
            for fk in FORMAT_KEYS:
                render(ep_no, fk, cover=str(COVERS / f"{names(ep_no, fk)[1]}.jpg"))
    elif cmd == 'one' and len(args) >= 3:
        rc, _ = render(args[1], args[2], out_path=args[3] if len(args) > 3 else None)
        if rc:
            raise SystemExit(1)
    elif cmd == 'all':
        build_all()
    elif cmd == 'scenes':
        for no in EPS:
            for fk in FORMAT_KEYS:
                print(no, fk)
                build_scenes(no, fk)
    else:
        raise SystemExit(__doc__)
