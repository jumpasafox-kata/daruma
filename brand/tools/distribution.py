#!/usr/bin/env python3
"""Distribution art for Daruma Tauri: document icons, volume icon, DMG backdrop, Info.plist.

    python3 brand/tools/distribution.py

Writes, relative to brand/:
  daruma-doc-project.svg, daruma-doc-bank.svg, daruma-dmg-bg.svg
  dist/png/            document icons 16–512, DMG backdrop 1x + 2x
  dist/DarumaVolume.icns
  dist/Info.plist      the real UTI + document-type declaration
  daruma-distribution.html

Reuses build.py so the document icons are lit by the same shell, and the app icon
stays the single source of truth for the volume icon.
"""

import base64
import os
import shutil
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import build  # noqa: E402

BRAND = build.BRAND
DIST = os.path.join(BRAND, "dist")
PNG = os.path.join(DIST, "png")
EGG = build.EGG

DOC_SIZES = (16, 32, 64, 128, 256, 512, 1024)

PAPER = ("M232 178 C232 150 250 133 278 133 L663 133 L792 262 L792 818 "
         "C792 846 774 864 746 864 L278 864 C250 864 232 846 232 818 Z")
FOLD = "M663 133 L792 262 L663 262 Z"

DOC_DEFS = """<defs>
<linearGradient id="paperG" x1="0" y1="0" x2="0.35" y2="1">
  <stop offset="0" stop-color="#ffffff"/>
  <stop offset=".55" stop-color="#fbf8f2"/>
  <stop offset="1" stop-color="#eee9df"/>
</linearGradient>
<linearGradient id="foldG" x1="0" y1="0" x2="1" y2="1">
  <stop offset="0" stop-color="#e6e0d4"/>
  <stop offset="1" stop-color="#cfc8ba"/>
</linearGradient>
<linearGradient id="docDark" x1="0" y1="0" x2="0" y2="1">
  <stop offset="0" stop-color="#3b3833"/>
  <stop offset=".5" stop-color="#1e1c19"/>
  <stop offset="1" stop-color="#100f0e"/>
</linearGradient>
<radialGradient id="docRed" cx=".36" cy=".3" r=".78">
  <stop offset="0" stop-color="#e8564a"/>
  <stop offset=".55" stop-color="#c62f26"/>
  <stop offset="1" stop-color="#8f1a13"/>
</radialGradient>
<filter id="blur24"><feGaussianBlur stdDeviation="24"/></filter>
<filter id="blur12"><feGaussianBlur stdDeviation="12"/></filter>
<filter id="blur6"><feGaussianBlur stdDeviation="6"/></filter>
<filter id="blur3"><feGaussianBlur stdDeviation="3"/></filter>
</defs>"""


def project_glyph():
    """The daruma portrait: silhouette, one painted eye, grille slots cut out of it."""
    slots = "".join(
        f'<rect x="449" y="{522 + 16 * i}" width="126" height="8" rx="4" fill="#000"/>'
        for i in range(4)
    )
    return f"""<mask id="cut">
  <rect width="1024" height="1024" fill="#fff"/>
  <circle cx="512" cy="432" r="52" fill="#000"/>
  {slots}
</mask>
<g mask="url(#cut)">
  <path d="{EGG}" transform="translate(512 470) scale(0.44) translate(-512 -522)" fill="#1c1a17"/>
</g>
<circle cx="512" cy="432" r="58" fill="#1c1a17"/>
<circle cx="512" cy="432" r="47" fill="#141211"/>
<circle cx="512" cy="432" r="47" fill="none" stroke="#ffffff" stroke-width="2" opacity=".14"/>
<circle cx="512" cy="432" r="37" fill="url(#docRed)"/>
<ellipse cx="503" cy="423" rx="10" ry="7" fill="#fff" opacity=".5" filter="url(#blur3)"/>
<ellipse cx="522" cy="441" rx="7" ry="4" fill="#ffb3a4" opacity=".4" filter="url(#blur3)"/>"""


def bank_glyph():
    """The kit: grille slats with the red playhead tick sitting in one of them."""
    bars = ""
    for y in (380, 452, 524):
        bars += (f'<rect x="336" y="{y + 10}" width="352" height="56" rx="28" fill="#000" '
                 f'opacity=".22" filter="url(#blur12)"/>'
                 f'<rect x="338" y="{y}" width="348" height="52" rx="26" fill="url(#docDark)"/>'
                 f'<rect x="350" y="{y + 4}" width="324" height="9" rx="4.5" fill="#ffffff" opacity=".22"/>'
                 f'<rect x="350" y="{y + 40}" width="324" height="5" rx="2.5" fill="#000000" opacity=".5"/>')
    return f"""{bars}
<ellipse cx="596" cy="550" rx="120" ry="26" fill="#c62f26" opacity=".20" filter="url(#blur24)"/>
<rect x="564" y="524" width="122" height="52" rx="26" fill="#c9302a"/>
<rect x="564" y="524" width="122" height="52" rx="26" fill="none" stroke="#7d1712" stroke-width="3" opacity=".55"/>
<rect x="578" y="528" width="88" height="9" rx="4.5" fill="#ffffff" opacity=".34"/>"""


def doc_svg(kind):
    glyph = project_glyph() if kind == "project" else bank_glyph()
    label = "Daruma project" if kind == "project" else "Daruma bank"
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024" role="img" aria-label="{label} document">
{DOC_DEFS}
<path d="{PAPER}" fill="#8d8577" opacity=".22" filter="url(#blur24)" transform="translate(0 26)"/>
<path d="{PAPER}" fill="url(#paperG)" stroke="#c5beb0" stroke-width="3.5"/>
<path d="{FOLD}" fill="url(#foldG)"/>
<path d="{FOLD}" fill="none" stroke="#bdb6a8" stroke-width="2"/>
<path d="M663 133 L663 262 L792 262" fill="none" stroke="#ffffff" stroke-width="3" opacity=".5"/>
<path d="M246 806 Q 512 826 778 806" fill="none" stroke="#d9d3c7" stroke-width="2" opacity=".5"/>
{glyph}
</svg>"""


BG_DEFS = """<defs>
<radialGradient id="sweep" cx=".5" cy=".34" r=".78">
  <stop offset="0" stop-color="#ffffff" stop-opacity=".9"/>
  <stop offset="1" stop-color="#ffffff" stop-opacity="0"/>
</radialGradient>
<linearGradient id="rule" x1="0" y1="0" x2="1" y2="1">
  <stop offset="0" stop-color="#e6e1d6" stop-opacity="0"/>
  <stop offset=".5" stop-color="#d9d3c6"/>
  <stop offset="1" stop-color="#e6e1d6" stop-opacity="0"/>
</linearGradient>
<pattern id="dots" width="16" height="16" patternUnits="userSpaceOnUse">
  <circle cx="1" cy="1" r=".9" fill="#c9c3b6" opacity=".34"/>
</pattern>
</defs>"""


def bg_svg():
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 660 420" width="1320" height="840">
{BG_DEFS}
<rect width="660" height="420" fill="#f7f5ef"/>
<rect width="660" height="420" fill="url(#dots)"/>
<rect width="660" height="420" fill="url(#sweep)"/>
<rect x="16" y="16" width="628" height="388" fill="none" stroke="#eae5da" stroke-width="2"/>

<text x="330" y="50" text-anchor="middle" font-family="Helvetica Neue, Helvetica, Arial, sans-serif"
      font-size="11" letter-spacing="5.5" fill="#8d867b">DARUMA TAURI</text>
<rect x="60" y="70" width="540" height="1" fill="url(#rule)"/>

<path d="M252 190 H 392" stroke="#b3271e" stroke-width="2" stroke-linecap="round" opacity=".55"/>
<path d="M380 180 L 396 190 L 380 200" fill="none" stroke="#b3271e" stroke-width="2"
      stroke-linecap="round" stroke-linejoin="round" opacity=".55"/>

<text x="330" y="326" text-anchor="middle" font-family="Helvetica Neue, Helvetica, Arial, sans-serif"
      font-size="13.5" fill="#4e4a43">Drag Daruma Tauri to Applications</text>
<text x="330" y="348" text-anchor="middle" font-family="Helvetica Neue, Helvetica, Arial, sans-serif"
      font-size="10.5" fill="#94908a">It runs from there, not from this window.</text>

<text x="330" y="400" text-anchor="middle" font-family="Helvetica Neue, Helvetica, Arial, sans-serif"
      font-size="9.5" letter-spacing="2" fill="#ada699">DARUMA TAURI</text>
</svg>"""


PLIST = """<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key>          <string>com.daruma.app</string>
    <key>CFBundleName</key>                <string>Daruma Tauri</string>
    <key>CFBundleDisplayName</key>         <string>Daruma Tauri</string>
    <key>CFBundleExecutable</key>          <string>Daruma</string>
    <key>CFBundleIconFile</key>            <string>Daruma</string>
    <key>CFBundlePackageType</key>         <string>APPL</string>
    <key>CFBundleShortVersionString</key>  <string>0.1.0</string>
    <key>CFBundleVersion</key>             <string>1</string>
    <key>LSMinimumSystemVersion</key>      <string>12.0</string>
    <key>LSApplicationCategoryType</key>   <string>public.app-category.music</string>
    <key>NSHighResolutionCapable</key>     <true/>

    <!-- What Daruma Tauri opens. Renaming a UTI after release breaks every saved file. -->
    <key>CFBundleDocumentTypes</key>
    <array>
        <dict>
            <key>CFBundleTypeName</key>            <string>Daruma Project</string>
            <key>CFBundleTypeRole</key>            <string>Editor</string>
            <key>LSHandlerRank</key>               <string>Owner</string>
            <key>LSItemContentTypes</key>          <array><string>com.daruma.project</string></array>
            <key>CFBundleTypeExtensions</key>      <array><string>drmi</string><string>drma</string></array>
            <key>CFBundleTypeMIMETypes</key>       <array><string>application/x-daruma-project</string></array>
            <key>CFBundleTypeIconFile</key>        <string>DarumaProject</string>
        </dict>
        <dict>
            <key>CFBundleTypeName</key>            <string>Daruma Bank</string>
            <key>CFBundleTypeRole</key>            <string>Editor</string>
            <key>LSHandlerRank</key>               <string>Owner</string>
            <key>LSItemContentTypes</key>          <array><string>com.daruma.bank</string></array>
            <key>CFBundleTypeExtensions</key>      <array><string>drbi</string></array>
            <key>CFBundleTypeIconFile</key>        <string>DarumaBank</string>
        </dict>
    </array>

    <key>UTExportedTypeDeclarations</key>
    <array>
        <dict>
            <key>UTTypeIdentifier</key>  <string>com.daruma.project</string>
            <key>UTTypeDescription</key> <string>Daruma Project</string>
            <key>UTTypeConformsTo</key>
            <array><string>public.data</string><string>public.content</string></array>
            <key>UTTypeIconFile</key>    <string>DarumaProject</string>
            <key>UTTypeTagSpecification</key>
            <dict>
                <key>public.filename-extension</key> <array><string>drmi</string><string>drma</string></array>
                <key>public.mime-type</key>          <string>application/x-daruma-project</string>
            </dict>
        </dict>
        <dict>
            <key>UTTypeIdentifier</key>  <string>com.daruma.bank</string>
            <key>UTTypeDescription</key> <string>Daruma Bank</string>
            <key>UTTypeConformsTo</key>
            <array><string>public.data</string><string>public.content</string></array>
            <key>UTTypeIconFile</key>    <string>DarumaBank</string>
            <key>UTTypeTagSpecification</key>
            <dict>
                <key>public.filename-extension</key> <array><string>drbi</string></array>
                <key>public.mime-type</key>          <string>application/x-daruma-bank</string>
            </dict>
        </dict>
    </array>
</dict>
</plist>
"""


def png_data(name, path_dir=PNG):
    with open(os.path.join(path_dir, name), "rb") as f:
        return "data:image/png;base64," + base64.b64encode(f.read()).decode()


def main():
    os.makedirs(PNG, exist_ok=True)
    tmp = os.path.join(BRAND, ".build-dist")
    shutil.rmtree(tmp, ignore_errors=True)
    os.makedirs(tmp)

    docs = {"daruma-doc-project.svg": doc_svg("project"),
            "daruma-doc-bank.svg": doc_svg("bank"),
            "daruma-dmg-bg.svg": bg_svg()}
    for name, svg in docs.items():
        with open(os.path.join(BRAND, name), "w", encoding="utf-8") as f:
            f.write(svg)

    for kind in ("project", "bank"):
        master = build.render(f"daruma-doc-{kind}.svg", tmp)
        for size in DOC_SIZES:
            build.resize(master, size, os.path.join(PNG, f"daruma-doc-{kind}-{size}.png"))

    # backdrop: opaque, so no alpha recovery; render big and let sips downscale
    build.run(["sips", "-s", "format", "png", os.path.join(BRAND, "daruma-dmg-bg.svg"),
               "--out", os.path.join(tmp, "bg.png")])
    bg_src = os.path.join(tmp, "bg.png")
    build.run(["sips", "-z", "420", "660", bg_src, "--out", os.path.join(PNG, "dmg-background.png")])
    build.run(["sips", "-z", "840", "1320", bg_src, "--out", os.path.join(PNG, "dmg-background@2x.png")])
    # Finder draws a DMG backdrop at its natural point size and never scales it, so a
    # lone 1320×840 sheet shows up twice too big and a lone 660×420 one is soft on
    # Retina. One multi-representation TIFF carries both (72 dpi for 1x, 144 dpi for
    # 2x) and Finder picks the 2x rendition on a Retina screen. This is what
    # bundle.macOS.dmg.background points at.
    build.run(["tiffutil", "-cathidpicheck",
               os.path.join(PNG, "dmg-background.png"),
               os.path.join(PNG, "dmg-background@2x.png"),
               "-out", os.path.join(PNG, "dmg-background.tiff")])

    for kind, icns in (("project", "DarumaProject"), ("bank", "DarumaBank")):
        set_dir = os.path.join(DIST, icns + ".iconset")
        shutil.rmtree(set_dir, ignore_errors=True)
        os.makedirs(set_dir)
        for name, size in {"icon_16x16.png": 16, "icon_16x16@2x.png": 32, "icon_32x32.png": 32,
                           "icon_32x32@2x.png": 64, "icon_128x128.png": 128,
                           "icon_128x128@2x.png": 256, "icon_256x256.png": 256,
                           "icon_256x256@2x.png": 512, "icon_512x512.png": 512,
                           "icon_512x512@2x.png": 1024}.items():
            shutil.copy(os.path.join(PNG, f"daruma-doc-{kind}-{size}.png"),
                        os.path.join(set_dir, name))
        build.run(["iconutil", "-c", "icns", set_dir, "-o", os.path.join(DIST, icns + ".icns")])
        shutil.rmtree(set_dir, ignore_errors=True)

    # volume icon: same mark as the app, so the disk reads as Daruma in Finder
    iconset = os.path.join(DIST, "DarumaVolume.iconset")
    shutil.rmtree(iconset, ignore_errors=True)
    os.makedirs(iconset)
    mapping = {
        "icon_16x16.png": 16, "icon_16x16@2x.png": 32, "icon_32x32.png": 32,
        "icon_32x32@2x.png": 64, "icon_128x128.png": 128, "icon_128x128@2x.png": 256,
        "icon_256x256.png": 256, "icon_256x256@2x.png": 512, "icon_512x512.png": 512,
        "icon_512x512@2x.png": 1024,
    }
    for name, size in mapping.items():
        shutil.copy(os.path.join(BRAND, "png", f"daruma-icon-{build.APP_ICON_STATE}-{size}.png"),
                    os.path.join(iconset, name))
    build.run(["iconutil", "-c", "icns", iconset, "-o", os.path.join(DIST, "DarumaVolume.icns")])
    shutil.rmtree(iconset, ignore_errors=True)

    with open(os.path.join(DIST, "Info.plist"), "w", encoding="utf-8") as f:
        f.write(PLIST)

    shutil.rmtree(tmp, ignore_errors=True)
    write_page()
    print("built: doc icons, dmg backdrop, volume icns, Info.plist, daruma-distribution.html")


def write_page():
    app = png_data(f"daruma-icon-{build.APP_ICON_STATE}-128.png", os.path.join(BRAND, "png"))
    app64 = png_data(f"daruma-icon-{build.APP_ICON_STATE}-64.png", os.path.join(BRAND, "png"))
    doc64 = png_data("daruma-doc-project-64.png")
    bank64 = png_data("daruma-doc-bank-64.png")
    doc16 = png_data("daruma-doc-project-16.png")
    bank16 = png_data("daruma-doc-bank-16.png")
    bg = png_data("dmg-background@2x.png")

    folder = ('<svg width="128" height="128" viewBox="0 0 128 128" aria-label="Applications folder">'
              '<defs><linearGradient id="fg" x1="0" y1="0" x2="0" y2="1">'
              '<stop offset="0" stop-color="#dfe6ee"/><stop offset="1" stop-color="#b9c6d4"/>'
              '</linearGradient></defs>'
              '<path d="M12 34 h38 l8 10 h58 a6 6 0 0 1 6 6 v56 a6 6 0 0 1 -6 6 H12 a6 6 0 0 1 -6 -6 '
              'V40 a6 6 0 0 1 6 -6 z" fill="url(#fg)" stroke="#9aa9b9" stroke-width="2"/>'
              '<path d="M12 52 h104" stroke="#ffffff" stroke-width="2" opacity=".6"/></svg>')

    html = f"""<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Daruma Tauri — distribution</title>
<style>
  :root {{ --paper:#f7f5f0; --ink:#1b1a18; --dim:#6f6a61; --line:#ddd8ce; --red:#b3271e; }}
  * {{ box-sizing:border-box; }}
  body {{ margin:0; padding:clamp(26px,4vw,56px) clamp(20px,4vw,48px) 80px; background:var(--paper); color:var(--ink);
         font-family:"Charter","Iowan Old Style",Georgia,serif; -webkit-font-smoothing:antialiased; }}
  .wrap {{ max-width:660px; margin:0 auto; }}
  .kicker {{ font:600 10px/1 "SF Mono",ui-monospace,monospace; letter-spacing:.22em;
            text-transform:uppercase; color:var(--red); margin:0 0 14px; }}
  h1 {{ font-size:46px; line-height:1.03; letter-spacing:-.02em; margin:0 0 16px; font-weight:600; }}
  .lede {{ font-size:16.5px; line-height:1.5; color:#3b3831; max-width:660px; margin:0 0 34px; }}
  h2 {{ font:600 10px/1 "SF Mono",ui-monospace,monospace; letter-spacing:.18em;
       text-transform:uppercase; color:var(--red); margin:44px 0 14px; }}
  h2:first-of-type {{ margin-top:0; }}

  .finder {{ container-type:inline-size; width:100%; max-width:660px; border-radius:11px;
            overflow:hidden; background:#f7f5ef;
            box-shadow:0 26px 60px rgba(60,50,35,.20), 0 2px 6px rgba(60,50,35,.12); }}
  .bar {{ height:36px; background:#efebe2; display:flex; align-items:center; gap:8px; padding:0 13px;
         border-bottom:1px solid #ded9cd; }}
  .dot {{ width:12px; height:12px; border-radius:50%; background:#d8d2c6; }}
  .bar .title {{ flex:1; text-align:center; font:500 12px/1 -apple-system,"SF Pro Text",sans-serif;
                color:#6c665c; margin-right:40px; }}
  .canvas {{ position:relative; width:100%; aspect-ratio:660 / 420; }}
  .canvas img.bg {{ position:absolute; inset:0; width:100%; height:100%; }}
  .slot {{ position:absolute; width:19.394%; }}
  .slot img, .slot svg {{ width:100%; height:auto; display:block; }}
  .slotname {{ position:absolute; width:19.394%; text-align:center;
              font:500 1.667cqw/1.2 -apple-system,"SF Pro Text",sans-serif; color:#3a3631; }}
  .app {{ left:15.303%; top:30%; }}
  .appname {{ left:15.303%; top:62.4%; }}
  .apps {{ left:65.303%; top:30%; }}
  .appsname {{ left:65.303%; top:62.4%; }}

  .files {{ display:flex; flex-direction:column; gap:16px; margin:0 0 8px; }}
  .file {{ display:flex; align-items:center; gap:14px; }}
  .fname {{ font:500 14px/1.35 -apple-system,"SF Pro Text",sans-serif; }}
  .fkind {{ font:400 11.5px/1.4 "SF Mono",ui-monospace,monospace; color:var(--dim); }}
  .strip {{ display:flex; align-items:flex-end; gap:26px; margin:22px 0 0; }}
  .strip figure {{ margin:0; text-align:center; }}
  .strip figcaption {{ font:400 10px/1 "SF Mono",ui-monospace,monospace; color:#a49d92;
                      margin-top:8px; }}

  table.uti {{ border-collapse:collapse; font:400 12px/1.6 "SF Mono",ui-monospace,monospace; }}
  table.uti th {{ text-align:left; color:var(--dim); font-weight:600; padding:0 24px 8px 0;
                 border-bottom:1px solid var(--line); }}
  table.uti td {{ padding:9px 24px 9px 0; border-bottom:1px solid #ebe6db; color:#3f3c36; }}
  table.uti td:first-child {{ color:var(--red); }}

  pre {{ background:#fffdf8; border:1px solid #e3ddd1; border-radius:8px; padding:18px 20px;
        overflow:auto; font:400 11px/1.65 "SF Mono",ui-monospace,monospace; color:#4a463f;
        max-width:100%; }}
  p.note {{ font-size:13.5px; line-height:1.55; color:#4c4842; margin:10px 0 0; max-width:660px; }}
</style></head><body>
<div class="wrap">
<p class="kicker">Daruma Tauri &nbsp;·&nbsp; distribution</p>
<h1>Out of the folder, into Applications</h1>
<p class="lede">One disk image, one drag. The volume carries its own icon, the window is a still
frame with exactly one instruction, and both Daruma file types are declared in the bundle so the
Finder paints them before the app has ever run.</p>

<h2>The mounted volume</h2>
<div class="finder">
  <div class="bar"><span class="dot"></span><span class="dot"></span><span class="dot"></span>
    <span class="title">Daruma Tauri 0.1.0</span></div>
  <div class="canvas">
    <img class="bg" src="{bg}" alt="">
    <div class="slot app"><img src="{app}" alt="Daruma Tauri app icon"></div>
    <div class="slotname appname">Daruma Tauri</div>
    <div class="slot apps">{folder}</div>
    <div class="slotname appsname">Applications</div>
  </div>
</div>
<p class="note">Window 660 × 420, icons at 128 px, background and positions written by
<code>dist/make-dmg.sh</code>. The Applications folder here is a symlink, drawn in system grey —
that icon comes from macOS, not from us.</p>

<h2>What Daruma Tauri opens</h2>
<div class="files">
  <div class="file"><img width="64" height="64" src="{doc64}" alt="">
    <div class="fmeta"><div class="fname">night-drive.drmi</div>
    <div class="fkind">Daruma Project · 2.4 MB</div></div></div>
  <div class="file"><img width="64" height="64" src="{bank64}" alt="">
    <div class="fmeta"><div class="fname">kit-808.drbi</div>
    <div class="fkind">Daruma Bank · 18 MB</div></div></div>
</div>
<div class="strip">
  <figure><img width="32" height="32" src="{doc64}" alt=""><figcaption>32</figcaption></figure>
  <figure><img width="16" height="16" src="{doc16}" alt=""><figcaption>16</figcaption></figure>
  <figure><img width="32" height="32" src="{bank64}" alt=""><figcaption>32</figcaption></figure>
  <figure><img width="16" height="16" src="{bank16}" alt=""><figcaption>16</figcaption></figure>
  <figure><img width="64" height="64" src="{app64}" alt=""><figcaption>app 64</figcaption></figure>
</div>
<p class="note">The document is a sheet with the daruma portrait on it; the bank is the grille,
because a bank is slots. Both stay readable at 16 px — the silhouette is the identifier, the red
eye is the one thing that has to survive every size.</p>

<h2>Uniform type identifiers</h2>
<table class="uti">
  <tr><th>identifier</th><th>extension</th><th>mime</th><th>conforms to</th></tr>
  <tr><td>com.daruma.project</td><td>.drmi, .drma</td><td>application/x-daruma-project</td><td>public.data</td></tr>
  <tr><td>com.daruma.bank</td><td>.drbi</td><td>application/x-daruma-bank</td><td>public.data</td></tr>
</table>
<p class="note">Exported, not imported: Daruma Tauri is the owner of both. The MIME types mirror what
goes over a network, so a <code>.drmi</code> posted to a server still arrives as a Daruma project.
Renaming an identifier after release orphans every file ever saved with the old one.</p>

<h2>Info.plist</h2>
<pre>{PLIST.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")}</pre>
</div>
</body></html>"""

    out = os.path.join(BRAND, "daruma-distribution.html")
    with open(out, "w", encoding="utf-8") as f:
        f.write(html)
    print(f"wrote {out} ({len(html) / 1024:.0f} KB)")


if __name__ == "__main__":
    main()
