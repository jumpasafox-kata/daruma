#!/usr/bin/env python3
"""Build the English string catalog for the Daruma app interface.

The app translates rendered DOM text, titles, placeholders and labels with a
source-keyed catalog: `src/locales/en.json` holds the English strings in a fixed
order, and each `src/locales/<locale>.json` holds the same number of translated
strings in the same order. This script extracts the English strings from
index.html and the TypeScript UI sources so a new string only needs one place
to be collected and checked.

Usage:
  python3 scripts/i18n-catalog.py            # print coverage stats
  python3 scripts/i18n-catalog.py --write    # write src/locales/en.json
  python3 scripts/i18n-catalog.py --parts DIR [--count N]
                                             # write balanced part files (for translators)
"""

from __future__ import annotations

import argparse
import html
import json
import re
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "src" / "locales" / "en.json"

# Files whose strings are data or long-form prose, not interface copy.
SKIP_FILES = {
    "workflow.ts",        # long-form manual and workflow prose (docs/MANUAL.md)
    "stepfx.ts",          # FX command records, readouts and reference prose
    "score.ts",           # SVG/HTML print output
    "themes.ts",          # colour values
    "daruma-themes.ts",   # colour values
    "wavetable-data.ts",  # numeric tables
}
# In these files only phrases are collected; single words are proper names or notation.
TOKEN_SKIP_FILES = {
    "tuning.ts", "song.ts", "chords.ts", "pattern.ts", "demos.ts", "learn.ts", "tuningbank.ts",
}

# Single words that are keyboard names, file names, acronyms or brands: never translate.
STOP_TOKENS = set(
    """
    ArrowUp ArrowDown ArrowLeft ArrowRight Backspace CapsLock Control Delete End Enter Escape
    Home Insert PageDown PageUp Shift Space Tab Meta Alt Digit Numpad
    KeyA KeyB KeyC KeyD KeyE KeyF KeyG KeyH KeyI KeyJ KeyK KeyL KeyM KeyN KeyO KeyP KeyQ
    KeyR KeyS KeyT KeyU KeyV KeyW KeyX KeyY KeyZ
    ABCD DOMContentLoaded AbortError MThd MTrk RIFF DARUMA TAURI Daruma PolyMetatron
    Audio BPM EDO FX GPL LPB OCT STEP MIDI WAV AU VST3 CLAP OK Hz kHz dB ms CPU UI ID
    API JSON HTML CSS SVG PDF URL HTTP HTTPS TLS SHA macOS Windows Linux GitHub Discord
    YouTube Instagram TikTok Reddit
    """.split()
)

# The Help sheet is translated as whole HTML blocks by scripts/i18n-help.py and
# src/i18n.ts; its text stays out of the DOM-fragment catalog.
SKIP_HTML_IDS = {"help-modal"}
SKIP_HTML_TAGS = {"script", "style", "kbd", "code"}
# Tutorial guide lines that contain a semicolon; keep_key drops those on purpose.
HELP_GUIDE_LINES = (
    "A is drums and bass; B adds pad and lead.",
    "A is near-just Cm–Ab–Eb–Bb; B walks eight 38.7¢ steps.",
    "Scroll for the gates; Studio for Start and Length.",
    "A sweeps the pad filter; B adds the lead and send.",
    "Mixer: Drums and Tone VCAs; Automation: the lanes.",
    "A is kick and hats; B adds clap and bass; C is the full four-bar loop; D is the break.",
)

# Visible interface strings the token rules drop on purpose elsewhere: tutorial
# card notes with semicolons, hyphen/plus labels, and a few single words that
# are UI values (not names). The source literals stay where they are; these are
# collected here so they reach the catalog.
EXTRA_KEYS = (
    "About Daruma Tauri",
    "Hide Others",
    "Show All",
    "Quit Daruma Tauri",
    "Clear Lane…",
    "Preferences…",
    "File",
    "Open…",
    "Save As…",
    "Export…",
    "Export MIDI…",
    "Import MIDI…",
    "View",
    "Piano Scroll",
    "Vertical Arranger",
    "Chordomat",
    "Snail Keys",
    "Piano Keys",
    "Euclidean Generator…",
    "Automation Canvas…",
    "Automation Record",
    "New Pattern",
    "Duplicate Pattern",
    "Add to Order",
    "Remove from Order",
    "Follow Playhead",
    "Loop Song",
    "Loop Pattern",
    "Load Reference Video…",
    "Remove Reference Video",
    "Modulation Matrix",
    "Plugin Parameters…",
    "Test Note",
    "Plugin Browser…",
    "Workflow Guide",
    "Keyboard & Manual",
    "Help",
    "near-just chords in one cell, micro-time, gates and note echoes; open Scroll (⌘3) and Studio",
    "filter, fader and send automation, returns, VCAs and tempo; open Automation and the Mixer",
    "the guide’s 132 BPM four-bar loop and its 112-bar arrangement; open Arranger and Pattern",
    "Solo-safe",
    "+period",
    "−period",
    "off",
    "cut",
    "Computer keyboard note map",
    "Version {0} — Editing update",
    "Darkened keys are the ones a piano would call black; hover a key for its cents.",
    "octave",
    "period",
)


def unescape_js(s: str) -> str:
    out: list[str] = []
    i = 0
    while i < len(s):
        c = s[i]
        if c != "\\":
            out.append(c)
            i += 1
            continue
        if i + 1 >= len(s):
            out.append("\\")
            i += 1
            continue
        n = s[i + 1]
        if n == "n":
            out.append("\n")
            i += 2
        elif n == "t":
            out.append("\t")
            i += 2
        elif n == "r":
            out.append("\r")
            i += 2
        elif n == "u" and i + 2 < len(s) and s[i + 2] == "{":
            j = s.find("}", i + 3)
            try:
                out.append(chr(int(s[i + 3 : j], 16)))
            except Exception:
                pass
            i = j + 1
        elif n == "u" and i + 6 <= len(s):
            try:
                out.append(chr(int(s[i + 2 : i + 6], 16)))
            except Exception:
                out.append(n)
            i += 6
        elif n == "x" and i + 4 <= len(s):
            try:
                out.append(chr(int(s[i + 2 : i + 4], 16)))
            except Exception:
                out.append(n)
            i += 4
        elif n in "\\'\"`$":
            out.append(n)
            i += 2
        else:
            out.append(n)
            i += 2
    return "".join(out)


def scan_strings(src: str) -> list[tuple[str, str]]:
    """Return (quote, raw body) for each JS string literal and template literal."""
    i = 0
    n = len(src)
    out: list[tuple[str, str]] = []
    while i < n:
        c = src[i]
        if c == "/" and i + 1 < n and src[i + 1] == "/":
            j = src.find("\n", i)
            i = n if j < 0 else j
        elif c == "/" and i + 1 < n and src[i + 1] == "*":
            j = src.find("*/", i + 2)
            i = n if j < 0 else j + 2
        elif c in "'\"`":
            q = c
            j = i + 1
            buf: list[str] = []
            while j < n:
                d = src[j]
                if d == "\\":
                    buf.append(src[j : j + 2])
                    j += 2
                    continue
                if d == q:
                    break
                if q == "`" and d == "$" and j + 1 < n and src[j + 1] == "{":
                    depth = 1
                    k = j + 2
                    while k < n and depth:
                        if src[k] in "'\"`":
                            qq = src[k]
                            k += 1
                            while k < n:
                                if src[k] == "\\":
                                    k += 2
                                    continue
                                if src[k] == qq:
                                    k += 1
                                    break
                                k += 1
                            continue
                        if src[k] == "{":
                            depth += 1
                        elif src[k] == "}":
                            depth -= 1
                        k += 1
                    buf.append("\x00")
                    j = k
                    continue
                buf.append(d)
                j += 1
            out.append((q, "".join(buf)))
            i = j + 1
        else:
            i += 1
    return out


TAG_SPLIT = re.compile(r"<[^>]*>")


def fragments_from(s: str) -> list[str]:
    """Split an HTML string into the text fragments a DOM text node would hold."""
    if "<" not in s or ">" not in s:
        return [s]
    t = re.sub(r"<(style|script)[^>]*>.*?</\1>", " ", s, flags=re.S | re.I)
    return TAG_SPLIT.sub("\x01", t).split("\x01")


def normalize(s: str) -> str:
    return " ".join(s.split()).strip()


def renumber_placeholders(s: str) -> str:
    """Map the placeholders in one fragment to {0}, {1}, ... in order of use."""
    mapping: dict[str, str] = {}

    def sub(m: re.Match[str]) -> str:
        old = m.group(0)
        if old not in mapping:
            mapping[old] = "{%d}" % len(mapping)
        return mapping[old]

    return re.sub(r"\{\d+\}", sub, s)


def template_key(raw: str, q: str) -> str:
    if q == "`":
        parts = raw.split("\x00")
        out = parts[0]
        for i, p in enumerate(parts[1:]):
            out += "{%d}" % i + p
        s = out
    else:
        s = raw
    return unescape_js(s)


def keep_key(k: str, maxlen: int = 320) -> bool:
    if not k or len(k) > maxlen:
        return False
    if "\n" in k or "\t" in k or "\r" in k:
        return False
    if not re.search(r"[A-Za-z]{2,}", k):
        return False
    # Only numbered placeholders are allowed in braces.
    stripped = re.sub(r"\{\d+\}", "", k)
    if "{" in stripped or "}" in stripped:
        return False
    if "{" in k and len(re.findall(r"[A-Za-z]", stripped)) < 3:
        return False
    if not re.search(r"[A-Za-z]{2,}", stripped):
        return False
    if any(
        x in k
        for x in (
            "rgba(", "hsl(", "var(--", "url(", "=>", "function(", "stroke=", "font-size",
            "font-weight", 'class="', 'style="', "data-", "</", "/>", "\\u", "\\n", "\\t",
            "http://", "https://", "ws://",
        )
    ):
        return False
    if re.match(r"^[#.\[]", k):
        return False
    if re.search(r"\b\d+(?:\.\d+)?px\b", k):
        return False
    if re.search(r"[<>]", k):
        return False
    if k in STOP_TOKENS or k in ("DARUMA TAURI", "Daruma Tauri"):
        return False
    if " " not in k:
        if not re.fullmatch(r"[A-Z][A-Za-z]+…?", k):
            return False
        if k in STOP_TOKENS or k.isupper() or len(k) <= 2:
            return False
        return True
    if re.fullmatch(r"[\w./-]+", k):
        return False
    if re.fullmatch(r"[\w-]+\.[\w.-]+", k):
        return False
    if re.search(r"[=;]", stripped):
        return False
    if "monospace" in k or "ui-serif" in k or "system-ui" in k:
        return False
    if sum(ch.isalpha() for ch in stripped) < 2:
        return False
    return True


class IndexParser(HTMLParser):
    """Collect text nodes and translatable attributes outside skipped sections."""

    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.keys: list[str] = []
        self.stack: list[tuple[str, bool]] = []  # (tag, skip subtree)
        self.skip_depth = 0

    def _skipping(self) -> bool:
        return any(flag for _, flag in self.stack) or self.skip_depth > 0

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        d = {k: v for k, v in attrs}
        skip = tag in SKIP_HTML_TAGS or d.get("id") in SKIP_HTML_IDS
        self.stack.append((tag, skip))
        if tag in ("script", "style"):
            self.skip_depth += 1
        if not self._skipping():
            for k, v in attrs:
                if k in ("placeholder", "title", "aria-label") and v and re.search(r"[A-Za-z]{2,}", v):
                    self.keys.append(normalize(v))

    def handle_startendtag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        d = {k: v for k, v in attrs}
        if tag in SKIP_HTML_TAGS or d.get("id") in SKIP_HTML_IDS or self._skipping():
            return
        for k, v in attrs:
            if k in ("placeholder", "title", "aria-label") and v and re.search(r"[A-Za-z]{2,}", v):
                self.keys.append(normalize(v))

    def handle_endtag(self, tag: str) -> None:
        if tag in ("script", "style") and self.skip_depth:
            self.skip_depth -= 1
        for i in range(len(self.stack) - 1, -1, -1):
            if self.stack[i][0] == tag:
                del self.stack[i:]
                break

    def handle_data(self, data: str) -> None:
        if self._skipping():
            return
        s = normalize(data)
        if s and re.search(r"[A-Za-z]{2,}", s):
            self.keys.append(s)


def index_keys() -> set[str]:
    parser = IndexParser()
    parser.feed((ROOT / "index.html").read_text(encoding="utf-8"))
    keys = {k for k in parser.keys if keep_key(k, 500)}
    # <title> is outside the body parser view: translate it through the same catalog.
    for t in ("Daruma Tauri — microtonal tracker",):
        if keep_key(t, 500):
            keys.add(t)
    return keys


def ts_keys() -> dict[str, set[str]]:
    src_dir = ROOT / "src"
    out: dict[str, set[str]] = {}
    for path in sorted(src_dir.glob("*.ts")):
        f = path.name
        if f in SKIP_FILES:
            continue
        src = path.read_text(encoding="utf-8")
        keys: set[str] = set()
        for q, raw in scan_strings(src):
            s = template_key(raw, q)
            for frag in fragments_from(s):
                k = normalize(renumber_placeholders(html.unescape(frag)))
                if not k:
                    continue
                if k in ("Daruma Tauri — microtonal tracker",):
                    continue
                if f in TOKEN_SKIP_FILES and " " not in k:
                    continue
                if keep_key(k):
                    keys.add(k)
        out[f] = keys
    return out


def catalog() -> list[str]:
    keys = index_keys()
    for _, ks in ts_keys().items():
        keys |= ks
    keys.update(EXTRA_KEYS)
    keys.update(HELP_GUIDE_LINES)
    # Command names are interface copy shown in the status line and picker, so
    # collect them directly from the single FX record source. Their prose and
    # examples stay English like the manual, which is why stepfx.ts is skipped.
    stepfx = (ROOT / "src" / "stepfx.ts").read_text(encoding="utf-8")
    keys.update(re.findall(r"^\s{4}name: '([^']+)',$", stepfx, re.MULTILINE))
    return sorted(keys)


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--write", action="store_true")
    ap.add_argument("--parts", metavar="DIR")
    ap.add_argument("--count", type=int, default=2)
    args = ap.parse_args()
    keys = catalog()
    print(f"{len(keys)} keys, {sum(len(k) for k in keys)} chars")
    if args.write:
        OUT.parent.mkdir(parents=True, exist_ok=True)
        OUT.write_text(json.dumps(keys, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        print(f"wrote {OUT.relative_to(ROOT)}")
    if args.parts:
        d = Path(args.parts)
        d.mkdir(parents=True, exist_ok=True)
        # Split alphabetically into balanced chunks by character count.
        total = sum(len(k) for k in keys)
        target = total / args.count
        chunks: list[list[str]] = [[]]
        acc = 0
        for k in keys:
            if acc >= target * len(chunks) and len(chunks) < args.count and len(chunks[-1]) > 0:
                chunks.append([])
            chunks[-1].append(k)
            acc += len(k)
        for i, chunk in enumerate(chunks, 1):
            p = d / f"en-{i}.json"
            p.write_text(json.dumps(chunk, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
            print(f"part {i}: {len(chunk)} keys, {sum(len(k) for k in chunk)} chars -> {p}")


if __name__ == "__main__":
    main()
