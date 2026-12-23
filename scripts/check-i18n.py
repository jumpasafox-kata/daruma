#!/usr/bin/env python3
"""Check the interface translation catalogs in src/locales/.

en.json is the source of truth: one English string per entry, in a fixed
order, and it must match what scripts/i18n-catalog.py extracts from the app.
Each <locale>.json must be a JSON array of the same length, where entry i is
the translation of entry i in en.json. Placeholders like {0} must match the
English source: every required placeholder is present and there are no extra
ones. A placeholder that is only the English plural suffix (`step{1}`) may be
dropped when the target language does not add an "s".

Run with `python3 scripts/check-i18n.py` (or `bun run check:i18n`).
"""

from __future__ import annotations

import importlib.util
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LOCALES_DIR = ROOT / "src" / "locales"
LOCALES = ["ru", "zh", "es", "fr", "ar"]
PLACEHOLDER = re.compile(r"\{(\d+)\}")
LATIN_WORDS = re.compile(r"[A-Za-z]{2,}")

# A rough floor that catches an English file copied under another name. It is
# deliberately low: many entries are symbols, product names or short tokens.
# Spanish and French use the same script as English, so they are checked by
# how many English strings actually changed instead (see below).
SCRIPT_HINTS = {
    "ru": (re.compile(r"[\u0400-\u04ff]"), 0.35),
    "zh": (re.compile(r"[\u4e00-\u9fff]"), 0.35),
    "ar": (re.compile(r"[\u0600-\u06ff]"), 0.30),
}
WORD_LOCALES = {"es", "fr"}
MIN_WORD_TRANSLATED = 0.50
MIN_CHANGED = 0.35

# The English UI builds plurals as `step${n === 1 ? '' : 's'}`. The catalog
# records that as `step{1}`, so the placeholder only ever carries an English
# "s". Other languages may drop it and write the noun in their own way; these
# letter-adjacent placeholders are not plurals and must stay.
PLURAL_SUFFIX_EXCEPTIONS = {
    "Exported MIDI{0}: {1} tracks, {2} as pitch bends (±2 semitones)": {"0"},
    "{0} instrument(s) on plugins{1}": {"1"},
    "{0} of {1} shapes cannot be spelled in {2} at this root — dashed ones write the nearest degree{3} — a drag still places one on any row": {"3"},
}


def optional_suffix_placeholders(src: str) -> set[str]:
    """Placeholders that only hold an English plural suffix and may be dropped."""
    skip = PLURAL_SUFFIX_EXCEPTIONS.get(src, set())
    return {m.group(1) for m in re.finditer(r"[A-Za-z]\{(\d+)\}", src) if m.group(1) not in skip}


def fail(message: str, errors: list[str]) -> None:
    errors.append(message)


def check_source(en: list[object], errors: list[str]) -> None:
    seen: set[str] = set()
    for i, raw in enumerate(en):
        if not isinstance(raw, str) or not raw:
            fail(f"en[{i}]: not a non-empty string: {raw!r}", errors)
            continue
        if raw != raw.strip():
            fail(f"en[{i}]: leading or trailing whitespace: {raw!r}", errors)
        if "\n" in raw or "\t" in raw:
            fail(f"en[{i}]: contains a newline or tab: {raw!r}", errors)
        if raw in seen:
            fail(f"en[{i}]: duplicate key: {raw!r}", errors)
        seen.add(raw)
        nums = [int(n) for n in PLACEHOLDER.findall(raw)]
        if sorted(nums) != list(range(len(nums))):
            fail(f"en[{i}]: placeholders are not {0}..{len(nums) - 1}: {raw!r}", errors)


TAG = re.compile(r"</?[a-zA-Z][^>]*>")
KBD = re.compile(r"<kbd>(.*?)</kbd>", re.S)
CODE = re.compile(r"<code>(.*?)</code>", re.S)


def check_help(errors: list[str]) -> None:
    """Check the Help sheet block catalog and its translations."""
    help_en_path = LOCALES_DIR / "help-en.json"
    try:
        help_en = json.loads(help_en_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        fail(f"help-en.json: cannot read: {exc}", errors)
        return
    if not isinstance(help_en, list) or not help_en:
        fail("help-en.json: must be a non-empty JSON array", errors)
        return
    helper_path = ROOT / "scripts" / "i18n-help.py"
    try:
        spec = importlib.util.spec_from_file_location("i18n_help", helper_path)
        assert spec is not None and spec.loader is not None
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        if module.blocks() != help_en:
            fail(
                "src/locales/help-en.json is out of date with index.html; "
                "run python3 scripts/i18n-help.py --write",
                errors,
            )
    except Exception as exc:  # noqa: BLE001 - report any generator failure
        fail(f"could not check the Help sheet extractor: {exc}", errors)
    for locale in LOCALES:
        path = LOCALES_DIR / f"help-{locale}.json"
        rel = path.relative_to(ROOT)
        if not path.exists():
            fail(f"{rel}: missing", errors)
            continue
        try:
            values = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as exc:
            fail(f"{rel}: invalid JSON: {exc}", errors)
            continue
        if not isinstance(values, list) or len(values) != len(help_en):
            n = len(values) if isinstance(values, list) else "not a list"
            fail(f"{rel}: has {n} blocks, help-en.json has {len(help_en)}", errors)
            continue
        for i, (src, dst) in enumerate(zip(help_en, values)):
            where = f"{rel}[{i}]"
            if not isinstance(dst, str) or not dst.strip():
                fail(f"{where}: empty translation", errors)
                continue
            if "\n" in dst or "\t" in dst:
                fail(f"{where}: contains a newline or tab", errors)
            if re.search(r"[\u200e\u200f\u202a-\u202e\u2066-\u2069]", dst):
                fail(f"{where}: contains bidi control characters", errors)
            if TAG.findall(src) != TAG.findall(dst):
                fail(f"{where}: HTML tags or attributes differ from English", errors)
            if KBD.findall(src) != KBD.findall(dst):
                fail(f"{where}: <kbd> contents differ from English", errors)
            if CODE.findall(src) != CODE.findall(dst):
                fail(f"{where}: <code> contents differ from English", errors)
        print(f"{locale}: Help sheet {len(values)} blocks — ok")


def main() -> int:
    errors: list[str] = []
    en_path = LOCALES_DIR / "en.json"
    try:
        en = json.loads(en_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        print(f"check-i18n: cannot read {en_path.relative_to(ROOT)}: {exc}", file=sys.stderr)
        return 1
    if not isinstance(en, list):
        print("check-i18n: src/locales/en.json must be a JSON array", file=sys.stderr)
        return 1
    check_source(en, errors)

    # The catalog is generated from index.html and src/*.ts; a hand-edited or
    # stale en.json would shift every translation, so compare them here.
    catalog_path = ROOT / "scripts" / "i18n-catalog.py"
    try:
        spec = importlib.util.spec_from_file_location("i18n_catalog", catalog_path)
        assert spec is not None and spec.loader is not None
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        if module.catalog() != en:
            fail(
                "src/locales/en.json is out of date with the app; "
                "run python3 scripts/i18n-catalog.py --write",
                errors,
            )
    except Exception as exc:  # noqa: BLE001 - report any generator failure
        fail(f"could not check the catalog generator: {exc}", errors)

    for locale in LOCALES:
        path = LOCALES_DIR / f"{locale}.json"
        rel = path.relative_to(ROOT)
        if not path.exists():
            fail(f"{rel}: missing", errors)
            continue
        try:
            values = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as exc:
            fail(f"{rel}: invalid JSON: {exc}", errors)
            continue
        if not isinstance(values, list):
            fail(f"{rel}: must be a JSON array", errors)
            continue
        if len(values) != len(en):
            fail(f"{rel}: has {len(values)} strings, en.json has {len(en)}", errors)
            continue
        pattern, floor = SCRIPT_HINTS.get(locale, (None, 0.0))
        hits = 0
        changed = 0
        before = len(errors)
        for i, (src, dst) in enumerate(zip(en, values)):
            where = f"{rel}[{i}]"
            if not isinstance(dst, str):
                fail(f"{where}: not a string: {dst!r}", errors)
                continue
            if not dst.strip():
                fail(f"{where}: empty translation for {src!r}", errors)
                continue
            if dst != dst.strip():
                fail(f"{where}: leading or trailing whitespace: {dst!r}", errors)
            if "\n" in dst or "\t" in dst:
                fail(f"{where}: contains a newline or tab: {dst!r}", errors)
            if re.search(r"[\u200e\u200f\u202a-\u202e\u2066-\u2069]", dst):
                fail(f"{where}: contains bidi control characters: {dst!r}", errors)
            if dst != src:
                changed += 1
            if isinstance(src, str):
                src_ph = set(PLACEHOLDER.findall(src))
                dst_ph = set(PLACEHOLDER.findall(dst))
                required = src_ph - optional_suffix_placeholders(src)
                missing = sorted(required - dst_ph)
                extra = sorted(dst_ph - src_ph)
                if missing or extra:
                    fail(
                        f"{where}: placeholders differ: missing {missing}, extra {extra}: "
                        f"{src!r} -> {dst!r}",
                        errors,
                    )
            if pattern is not None and pattern.search(dst):
                hits += 1
        local_errors = len(errors) - before
        status = "ok" if local_errors == 0 else f"{local_errors} error(s)"
        changed_ratio = changed / len(en) if en else 0.0
        if pattern is not None:
            ratio = hits / len(en) if en else 0.0
            detail = f"{ratio:.0%} in target script"
            if ratio < floor:
                fail(
                    f"{rel}: only {ratio:.0%} of strings match the expected language "
                    f"(minimum {floor:.0%}); is this the right language?",
                    errors,
                )
        else:
            word_idx = [
                i
                for i, src in enumerate(en)
                if isinstance(src, str) and isinstance(values[i], str) and LATIN_WORDS.search(src)
            ]
            word_changed = sum(1 for i in word_idx if values[i] != en[i])
            ratio = word_changed / len(word_idx) if word_idx else 0.0
            detail = f"{ratio:.0%} of word strings translated"
            if ratio < MIN_WORD_TRANSLATED:
                fail(
                    f"{rel}: only {ratio:.0%} of English strings with words were translated "
                    f"(minimum {MIN_WORD_TRANSLATED:.0%}); is this the right language?",
                    errors,
                )
        print(
            f"{locale}: {len(values)} strings, {changed} different from English, "
            f"{detail} — {status}"
        )
        if changed_ratio < MIN_CHANGED:
            fail(
                f"{rel}: only {changed_ratio:.0%} of strings differ from English "
                f"(minimum {MIN_CHANGED:.0%}); is this a real translation?",
                errors,
            )

    check_help(errors)

    if errors:
        print(f"\ncheck-i18n: {len(errors)} error(s)", file=sys.stderr)
        for line in errors[:80]:
            print(f"  {line}", file=sys.stderr)
        if len(errors) > 80:
            print(f"  … and {len(errors) - 80} more", file=sys.stderr)
        return 1
    print(f"check-i18n: {len(en)} keys in {len(LOCALES) + 1} languages — all good")
    return 0


if __name__ == "__main__":
    sys.exit(main())
