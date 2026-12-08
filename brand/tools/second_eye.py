#!/usr/bin/env python3
"""Build brand/daruma-second-eye.html — the one-eye / two-eye rule and the export dialog mock.

    python3 brand/tools/second_eye.py     (run after build.py)

Reads brand/png/, writes a self-contained page with every image inlined.
"""

import base64
import os

BRAND = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PNG = os.path.join(BRAND, "png")


def d(name):
    with open(os.path.join(PNG, name), "rb") as f:
        return "data:image/png;base64," + base64.b64encode(f.read()).decode()


def main():
    one = d("daruma-idle-512.png")
    two = d("daruma-achieved-512.png")

    html = f"""<!DOCTYPE html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Daruma — the second eye</title>
<style>
 :root {{ --paper:#f0ede6; --card:#fff; --ink:#141312; --muted:#6f6a62; --line:#dcd7cd; --red:#d0342c; }}
 * {{ box-sizing:border-box; }}
 body {{ margin:0; padding:40px 24px 60px; background:var(--paper); color:var(--ink);
        font:15px/1.55 -apple-system, BlinkMacSystemFont, "Helvetica Neue", Helvetica, Arial, sans-serif; }}
 .wrap {{ max-width:1060px; margin:0 auto; }}
 .kicker {{ font-family:ui-monospace, Menlo, monospace; font-size:11px; letter-spacing:.16em;
            text-transform:uppercase; color:var(--red); }}
 h1 {{ font-family:ui-serif, Georgia, serif; font-size:clamp(30px,4vw,44px); font-weight:600;
       letter-spacing:-0.02em; margin:8px 0 10px; }}
 .lede {{ color:var(--muted); max-width:70ch; margin:0 0 22px; }}
 .lede b {{ color:var(--ink); }}
 .paircard {{ display:grid; grid-template-columns:1fr 1fr; background:var(--card);
              border:1px solid var(--line); border-radius:18px; overflow:hidden; }}
 .half {{ padding:22px; text-align:center; }}
 .half + .half {{ border-left:1px solid var(--line); }}
 .half img {{ width:190px; height:190px; }}
 .half h3 {{ font-family:ui-serif, Georgia, serif; font-size:17px; margin:4px 0 4px; }}
 .half p {{ margin:0; font-size:12.5px; color:var(--muted); }}
 .tagline {{ display:inline-block; font-family:ui-monospace, Menlo, monospace; font-size:10px;
             letter-spacing:.1em; text-transform:uppercase; color:var(--red); }}
 h2.sec {{ font-family:ui-serif, Georgia, serif; font-size:20px; font-weight:600; margin:34px 0 6px; }}
 h2.sec + p {{ color:var(--muted); font-size:13.5px; margin:0 0 16px; max-width:74ch; }}
 .dialog {{ background:#e9e4da; border:1px solid #c9c3b6; border-radius:12px; overflow:hidden;
            box-shadow:0 18px 40px rgba(40,35,28,.16), inset 0 2px 0 rgba(255,255,255,.75);
            max-width:540px; }}
 .dialog .bar {{ height:32px; background:linear-gradient(#f7f4ee,#e3ded3); border-bottom:1px solid #c9c3b6;
                 display:flex; align-items:center; gap:7px; padding:0 12px; }}
 .dot {{ width:11px; height:11px; border-radius:50%; background:#c9c3b6; }}
 .dialog .body {{ padding:16px 18px 18px; }}
 .row {{ display:flex; gap:13px; align-items:flex-start; }}
 .row img {{ width:56px; height:56px; }}
 h4 {{ margin:0 0 2px; font-size:14px; }}
 small {{ color:#6f6a62; font-size:11.5px; font-family:ui-monospace, Menlo, monospace; }}
 .files {{ margin:13px 0 0; border:1px solid #cfc9bc; border-radius:8px; background:#fff; }}
 .files div {{ display:flex; justify-content:space-between; padding:6px 11px; font-size:12px;
               border-bottom:1px solid #e7e2d7; }}
 .files div:last-child {{ border-bottom:0; }}
 .files span:last-child {{ color:#8b857a; font-family:ui-monospace, Menlo, monospace; font-size:11px; }}
 .prog {{ margin-top:12px; height:8px; border-radius:5px; background:#d6d0c2; overflow:hidden; }}
 .prog i {{ display:block; height:100%; width:72%; background:linear-gradient(90deg,#e2452f,#b3231a); }}
 .btns {{ display:flex; gap:8px; justify-content:flex-end; margin-top:14px; }}
 .btn {{ font-size:12.5px; padding:6px 14px; border-radius:7px; border:1px solid #c2bcae;
         background:linear-gradient(#fff,#eee9de); }}
 .btn.primary {{ background:linear-gradient(#3a3a3a,#1c1c1c); color:#fff; border-color:#111; }}
 .notes {{ display:grid; grid-template-columns:repeat(auto-fit,minmax(230px,1fr)); gap:14px; margin-top:18px; }}
 .note {{ background:var(--card); border:1px solid var(--line); border-radius:14px; padding:16px; }}
 .note h3 {{ margin:0 0 5px; font-size:12px; font-family:ui-monospace, Menlo, monospace;
             letter-spacing:.06em; text-transform:uppercase; color:var(--red); }}
 .note p {{ margin:0; font-size:13px; color:var(--muted); }}
 .note p b {{ color:var(--ink); }}
 .iconrow {{ display:flex; gap:18px; align-items:flex-end; background:var(--card); border:1px solid var(--line);
             border-radius:18px; padding:20px; flex-wrap:wrap; }}
 .iconrow figure {{ margin:0; text-align:center; }}
 .iconrow img {{ width:96px; height:96px; }}
 .iconrow figcaption {{ font-size:10.5px; color:var(--muted); font-family:ui-monospace, Menlo, monospace; margin-top:6px; }}
 footer {{ margin-top:28px; color:var(--muted); font-size:11.5px; }}
 code {{ font-family:ui-monospace, Menlo, monospace; font-size:11.5px; background:#e5e0d4;
         padding:1px 5px; border-radius:4px; }}
 @media (max-width:700px) {{ .paircard {{ grid-template-columns:1fr; }} .half + .half {{ border-left:0; border-top:1px solid var(--line); }} }}
</style></head><body><div class="wrap">

<div class="kicker">Daruma · mascot rule</div>
<h1>The second eye</h1>
<p class="lede">A daruma is sold with blank eyes. You paint one when you set a goal and the second when you
   reach it — starting with the doll's own left eye, the one on your <b>right</b> as it faces you. So the mark
   ships <b>one-eyed</b> on that side, and finishing something paints the other — a state, not a second drawing.</p>

<div class="paircard">
  <div class="half">
    <img src="{one}" alt="Daruma with one eye">
    <span class="tagline">goal set</span>
    <h3>One eye</h3>
    <p>The default. App icon, dock, empty state, in progress.</p>
  </div>
  <div class="half">
    <img src="{two}" alt="Daruma with two eyes">
    <span class="tagline">achieved</span>
    <h3>Two eyes</h3>
    <p>Both lenses the same as the first, meeting at the centre seam — the same eye, painted twice.</p>
  </div>
</div>

<h2 class="sec">Export is where it happens</h2>
<p>The moment a file is actually written. The bot sits left of the dialog title at 56 px, where the second eye
   still reads.</p>

<div class="dialog">
  <div class="bar"><span class="dot"></span><span class="dot"></span><span class="dot"></span></div>
  <div class="body">
    <div class="row">
      <img src="{d('daruma-achieved-512.png')}" alt="">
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

<div class="notes">
  <div class="note"><h3>Trigger</h3><p>On <b>successful write</b>, not on dialog open. An eye that lights up
     before the file lands means nothing.</p></div>
  <div class="note"><h3>Reset</h3><p>Painted on in one stroke when the write lands, and left painted while the
     export sheet is open. Closing the sheet — or opening it again — starts the next
     goal blank-eyed.</p></div>
  <div class="note"><h3>Failure</h3><p>If the export fails the eye stays unpainted. Never paint it for an error
     state; that breaks the metaphor.</p></div>
</div>

<h2 class="sec">As an icon</h2>
<p>The achieved state ships as its own export set, so a completed project can carry the two-eyed mark in a
   title bar or share card.</p>
<div class="iconrow">
  <figure><img src="{d('daruma-icon-idle-128.png')}" alt=""><figcaption>idle</figcaption></figure>
  <figure><img src="{d('daruma-icon-achieved-128.png')}" alt=""><figcaption>achieved</figcaption></figure>
  <figure><img src="{d('daruma-icon-achieved-64.png')}" alt=""><figcaption>64</figcaption></figure>
  <figure><img src="{d('daruma-icon-achieved-32.png')}" alt=""><figcaption>32</figcaption></figure>
  <figure><img src="{d('daruma-icon-achieved-16.png')}" alt=""><figcaption>16</figcaption></figure>
</div>

<footer>Assets in <code>brand/png/</code>: <code>daruma-icon-achieved-*</code> at 1024→16 and
   <code>daruma-achieved-512.png</code> for the mark. Rebuild: <code>python3 brand/tools/build.py</code>,
   then <code>python3 brand/tools/second_eye.py</code>.</footer>
</div></body></html>"""

    out = os.path.join(BRAND, "daruma-second-eye.html")
    with open(out, "w", encoding="utf-8") as f:
        f.write(html)
    print("wrote", out, round(len(html) / 1024), "KB")


if __name__ == "__main__":
    main()
