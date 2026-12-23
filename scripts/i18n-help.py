#!/usr/bin/env python3
"""Build the Help sheet block catalog for Daruma.

The Help sheet is long-form reference prose with inline markup (<kbd>, <code>,
<b>, <em>). Translating its DOM text nodes one by one would split sentences at
every shortcut key, so each block is translated as one unit of HTML instead:
`index.html` marks every static block inside `#help-modal` with `data-help="N"`,
`src/locales/help-en.json` holds the English inner HTML of each block in that
order, and `src/locales/help-<locale>.json` holds the same number of translated
blocks in the same order.

Usage:
  python3 scripts/i18n-help.py            # print coverage stats
  python3 scripts/i18n-help.py --write    # write src/locales/help-en.json
"""

from __future__ import annotations

import argparse
import json
import re
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
INDEX = ROOT / "index.html"
OUT = ROOT / "src" / "locales" / "help-en.json"


class HelpBlocks(HTMLParser):
    """Collect the inner HTML of every element with a `data-help` attribute."""

    def __init__(self) -> None:
        super().__init__(convert_charrefs=False)
        self.blocks: dict[int, list[str]] = {}
        self.stack: list[tuple[str, int | None]] = []

    def _open(self, tag: str, attrs: list[tuple[str, str | None]], self_closing: bool) -> None:
        d = dict(attrs)
        own = int(d["data-help"]) if d.get("data-help") is not None else None
        if own is not None:
            self.blocks[own] = []
        for _, block in self.stack:
            if block is not None:
                self.blocks[block].append(self.get_starttag_text() or "")
                break
        if not self_closing:
            self.stack.append((tag, own))

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        self._open(tag, attrs, False)

    def handle_startendtag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        self._open(tag, attrs, True)

    def handle_endtag(self, tag: str) -> None:
        # Pop to the matching opening tag; HTML here is well formed. A nested
        # closing tag stays in its block's inner HTML; the block's own closing
        # tag is left out, because only the inner HTML is stored.
        for i in range(len(self.stack) - 1, -1, -1):
            if self.stack[i][0] == tag:
                own = self.stack[i][1]
                if own is None:
                    self._append(None, f"</{tag}>")
                else:
                    for k in range(i + 1, len(self.stack)):
                        self._append(self.stack[k][1], f"</{self.stack[k][0]}>")
                del self.stack[i:]
                break

    def _append(self, block: int | None, text: str) -> None:
        if block is not None:
            self.blocks[block].append(text)
            return
        for _, enclosing in reversed(self.stack):
            if enclosing is not None:
                self.blocks[enclosing].append(text)
                return

    def handle_data(self, data: str) -> None:
        for _, block in self.stack:
            if block is not None:
                self.blocks[block].append(data)
                break

    def handle_entityref(self, name: str) -> None:
        for _, block in self.stack:
            if block is not None:
                self.blocks[block].append(f"&{name};")
                break

    def handle_charref(self, name: str) -> None:
        for _, block in self.stack:
            if block is not None:
                self.blocks[block].append(f"&#{name};")
                break


def normalize(html: str) -> str:
    return re.sub(r"\s+", " ", html).strip()


def blocks() -> list[str]:
    parser = HelpBlocks()
    parser.feed(INDEX.read_text(encoding="utf-8"))
    count = max(parser.blocks) + 1 if parser.blocks else 0
    missing = [n for n in range(count) if n not in parser.blocks]
    if missing:
        raise SystemExit(f"i18n-help: missing data-help blocks: {missing}")
    return [normalize("".join(parser.blocks[n])) for n in range(count)]


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--write", action="store_true")
    args = ap.parse_args()
    out = blocks()
    print(f"{len(out)} blocks, {sum(len(b) for b in out)} chars")
    if args.write:
        OUT.write_text(json.dumps(out, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        print(f"wrote {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
