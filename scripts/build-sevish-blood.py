#!/usr/bin/env python3
"""Embed the Sevish Tunings Pack into blood/sevish.blood.

The pack (sevish.com/musicmakingstuff/sevish-tunings-pack-v1.1.zip) has four
folders of Scala .scl files and a few .kbm keyboard maps.  This script reads
them and writes one Blood module with every scale and map as text, so Daruma B-type
has the whole pack built in and needs no files at run time.

    python3 scripts/build-sevish-blood.py [path-to-pack] [out.blood]
"""
from __future__ import annotations

import math
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_PACK = Path("/Users/rose/Documents/Default Project/daruma/third_party/Sevish Tunings Pack")
CATEGORIES = ["Eikosany", "No Octaves", "Regular Temperaments", "World Scales"]


def parse_interval(line: str) -> float:
    token = line.split("!", 1)[0].strip().split()[0]
    if "/" in token:
        a, b = (float(x) for x in token.split("/", 1))
        return 1200.0 * math.log2(a / b)
    if "\\" in token:
        a, b = (float(x) for x in token.split("\\", 1))
        return 1200.0 * a / b
    if re.fullmatch(r"[+-]?\d+", token):
        return 1200.0 * math.log2(float(token))
    return float(token)


def parse_scl_shape(text: str) -> tuple[int, float, list[float]]:
    """Return (divisions, period_cents, sorted steps) like tuning.parse_scl."""
    raw = text.replace("\r\n", "\n").replace("\r", "\n").split("\n")
    at = 0
    while at < len(raw) and raw[at].strip().startswith("!"):
        at += 1
    at += 1  # description
    while at < len(raw) and not raw[at].split("!", 1)[0].strip():
        at += 1
    count = int(raw[at].split("!", 1)[0].strip())
    at += 1
    values: list[float] = []
    for _ in range(count):
        while at < len(raw) and not raw[at].split("!", 1)[0].strip():
            at += 1
        values.append(parse_interval(raw[at]))
        at += 1
    if not values:
        return 1, 1200.0, [0.0]
    period = values[-1]
    # A step at or past the period has no width (the pack's Slendro repeats the
    # stretched period as its step before it); the Blood parser leaves it out.
    steps = sorted(c for c in [0.0] + values[:-1] if 0.0 <= c < period)
    # Collapse repeated steps (measured pitches are listed twice in the World
    # Scales pack) like tuning.parse_scl; keep the first spelling.
    unique: list[float] = []
    for c in steps:
        if not unique or c - unique[-1] > 1e-6:
            unique.append(c)
    return len(unique), period, unique


def blood_str(text: str) -> str:
    text = text.replace("\r\n", "\n").replace("\r", "\n")
    out = []
    for ch in text:
        if ch == "\\":
            out.append("\\\\")
        elif ch == '"':
            out.append('\\"')
        elif ch == "\n":
            out.append("\\n")
        elif ch == "\t":
            out.append("\\t")
        else:
            out.append(ch)
    return '"' + "".join(out) + '"'


def slug(text: str) -> str:
    s = re.sub(r"[^a-z0-9]+", "-", text.lower()).strip("-")
    return s or "untitled"


def main() -> int:
    pack = Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT_PACK
    out_path = Path(sys.argv[2]) if len(sys.argv) > 2 else ROOT / "blood" / "sevish.blood"
    if not pack.is_dir():
        print(f"build-sevish-blood: pack not found: {pack}", file=sys.stderr)
        return 1

    kbms: list[dict] = []
    for cat in CATEGORIES:
        for f in sorted((pack / cat / "scl").glob("*.kbm")):
            if f.name.startswith("._"):
                continue
            stem = f.stem
            kbms.append({
                "id": f"kbm/{slug(cat)}/{slug(stem)}",
                "category": cat,
                "name": stem,
                "file_name": f.name,
                "text": f.read_text(encoding="utf-8", errors="replace"),
            })

    kbm_by_stem: dict[tuple[str, str], dict] = {(k["category"], k["name"].lower()): k for k in kbms}

    entries: list[dict] = []
    for cat in CATEGORIES:
        for f in sorted((pack / cat / "scl").glob("*.scl")):
            if f.name.startswith("._"):
                continue
            text = f.read_text(encoding="utf-8", errors="replace")
            divisions, period, steps = parse_scl_shape(text)
            stem = f.stem
            kbm = kbm_by_stem.get((cat, stem.lower()))
            entries.append({
                "id": f"sevish/{slug(cat)}/{slug(stem)}",
                "category": cat,
                "name": stem,
                "file_name": f.name,
                "scl": text,
                "kbm": kbm["text"] if kbm else "",
                "kbm_id": kbm["id"] if kbm else "",
                "divisions": divisions,
                "period": period,
                "steps": steps,
            })

    # Guarantee unique ids even if two names slugify the same.
    seen: dict[str, int] = {}
    for e in entries:
        base = e["id"]
        n = seen.get(base, 0)
        seen[base] = n + 1
        if n:
            e["id"] = f"{base}-{n + 1}"

    lines: list[str] = []
    lines.append("/// The Sevish Tunings Pack v1.1, built into Daruma B-type.")
    lines.append("///")
    lines.append(f"/// {len(entries)} Scala .scl scales and {len(kbms)} Scala .kbm keyboard maps from")
    lines.append("/// Sevish's pack (https://sevish.com/musicmakingstuff/sevish-tunings-pack-v1.1.zip).")
    lines.append("/// Generated by `scripts/build-sevish-blood.py`; do not edit by hand.")
    lines.append("namespace darumaz.sevish")
    lines.append("")
    lines.append("/// One scale of the Sevish pack: its catalogue data and raw Scala text.")
    lines.append("pub struct Entry {")
    lines.append("    pub id: str")
    lines.append("    pub category: str")
    lines.append("    pub name: str")
    lines.append("    pub file_name: str")
    lines.append("    /// The complete `.scl` file text.")
    lines.append("    pub scl: str")
    lines.append("    /// A matching `.kbm` text when the pack has one for this scale, else \"\".")
    lines.append("    pub kbm: str")
    lines.append("    pub kbm_id: str")
    lines.append("    /// Notes per period (the count of `.scl` steps, root included).")
    lines.append("    pub notes: u64")
    lines.append("    pub period_cents: f64")
    lines.append("    /// Cents of each step in the period, sorted.")
    lines.append("    pub steps: Vec<f64>")
    lines.append("}")
    lines.append("")
    lines.append("/// One of the pack's Scala keyboard maps.")
    lines.append("pub struct KbmEntry {")
    lines.append("    pub id: str")
    lines.append("    pub category: str")
    lines.append("    pub name: str")
    lines.append("    pub file_name: str")
    lines.append("    pub text: str")
    lines.append("}")
    lines.append("")
    lines.append("fn entry(id: str, category: str, name: str, file_name: str, scl: str, kbm: str, kbm_id: str, notes: u64, period_cents: f64, steps: Vec<f64>) -> Entry {")
    lines.append("    let copy = steps.clone()")
    lines.append("    Entry { id: id.clone(), category: category.clone(), name: name.clone(), file_name: file_name.clone(), scl: scl.clone(), kbm: kbm.clone(), kbm_id: kbm_id.clone(), notes, period_cents, steps: copy }")
    lines.append("}")
    lines.append("")
    lines.append("fn kbm_entry(id: str, category: str, name: str, file_name: str, text: str) -> KbmEntry {")
    lines.append("    KbmEntry { id: id.clone(), category: category.clone(), name: name.clone(), file_name: file_name.clone(), text: text.clone() }")
    lines.append("}")
    lines.append("")
    lines.append("/// The four pack folders, in catalogue order.")
    lines.append("pub fn categories() -> Vec<str> {")
    lines.append("    let out = Vec.new<str>()")
    for cat in CATEGORIES:
        lines.append(f"    out.push({blood_str(cat)})")
    lines.append("    out")
    lines.append("}")
    lines.append("")
    lines.append("/// Every Sevish scale, in catalogue order.")
    lines.append("pub fn entries() -> Vec<Entry> {")
    lines.append("    let out = Vec.new<Entry>()")
    for e in entries:
        steps = ", ".join(f"{x:.6f}" for x in e["steps"])
        lines.append(
            "    out.push(entry("
            f"{blood_str(e['id'])}, {blood_str(e['category'])}, {blood_str(e['name'])}, {blood_str(e['file_name'])}, "
            f"{blood_str(e['scl'])}, {blood_str(e['kbm'])}, {blood_str(e['kbm_id'])}, {e['divisions']}, {e['period']:.6f}, "
            f"[{steps}]))"
        )
    lines.append("    out")
    lines.append("}")
    lines.append("")
    lines.append("/// Every Scala keyboard map in the pack.")
    lines.append("pub fn kbms() -> Vec<KbmEntry> {")
    lines.append("    let out = Vec.new<KbmEntry>()")
    for k in kbms:
        lines.append(
            "    out.push(kbm_entry("
            f"{blood_str(k['id'])}, {blood_str(k['category'])}, {blood_str(k['name'])}, {blood_str(k['file_name'])}, "
            f"{blood_str(k['text'])}))"
        )
    lines.append("    out")
    lines.append("}")
    lines.append("")
    lines += [
        "/// The Sevish scale with this id, or None.",
        "pub fn entry_by_id(id: str) -> Option<Entry> {",
        "    let all = entries()",
        "    let i: u64 = 0",
        "    while i < all.len() {",
        "        let e = all.get_cloned(i) ?? all[0].clone()",
        "        if e.id == id {",
        "            return .Some(e)",
        "        }",
        "        i += 1",
        "    }",
        "    .None",
        "}",
        "",
        "/// Scales whose id, name, file name or category contains `query` (case-insensitive).",
        "pub fn search(query: str) -> Vec<Entry> {",
        "    let all = entries()",
        "    let q = query.trim().lower()",
        "    let out = Vec.new<Entry>()",
        "    if q.is_empty() {",
        "        return all",
        "    }",
        "    let i: u64 = 0",
        "    while i < all.len() {",
        "        let e = all.get_cloned(i) ?? all[0].clone()",
        "        if e.name.lower().contains(q) || e.category.lower().contains(q) || e.id.contains(q) {",
        "            out.push(e)",
        "        }",
        "        i += 1",
        "    }",
        "    out",
        "}",
        "",
        "/// Scales in one of the four pack folders, in catalogue order.",
        "pub fn in_category(category: str) -> Vec<Entry> {",
        "    let all = entries()",
        "    let out = Vec.new<Entry>()",
        "    let i: u64 = 0",
        "    while i < all.len() {",
        "        let e = all.get_cloned(i) ?? all[0].clone()",
        "        if e.category == category {",
        "            out.push(e)",
        "        }",
        "        i += 1",
        "    }",
        "    out",
        "}",
        "",
        "/// The `.scl` text of one Sevish scale.",
        "pub fn scl_text(id: str) -> Option<str> {",
        "    if entry_by_id(id) is .Some(e) {",
        "        return .Some(e.scl.clone())",
        "    }",
        "    .None",
        "}",
        "",
        "/// The `.kbm` text of one Sevish keyboard map.",
        "pub fn kbm_text(id: str) -> Option<str> {",
        "    let all = kbms()",
        "    let i: u64 = 0",
        "    while i < all.len() {",
        "        let k = all.get_cloned(i) ?? all[0].clone()",
        "        if k.id == id {",
        "            return .Some(k.text.clone())",
        "        }",
        "        i += 1",
        "    }",
        "    .None",
        "}",
        "",
        "/// Build a Tuning from one Sevish entry. The scale keeps its catalogue name;",
        "/// a matching `.kbm` in the pack is attached and moves the root to its reference.",
        "pub fn tuning_of(e: Entry) -> Option<darumaz.tuning.Tuning> {",
        "    let parsed = darumaz.tuning.parse_scl(e.scl.clone(), e.file_name.clone())",
        "    if parsed is .Some(t) {",
        "        let out = t.clone()",
        "        out.name = e.name.clone()",
        "        if !e.kbm.is_empty() {",
        "            let km = darumaz.tuning.parse_kbm(e.kbm.clone(), e.name.clone())",
        "            if km is .Some(k) {",
        "                return .Some(darumaz.tuning.with_kbm(out, k))",
        "            }",
        "        }",
        "        return .Some(out)",
        "    }",
        "    .None",
        "}",
        "",
        "/// Build a Tuning from one Sevish catalogue index.",
        "pub fn tuning_at(i: u64) -> Option<darumaz.tuning.Tuning> {",
        "    let all = entries()",
        "    if i < all.len() {",
        "        return tuning_of(all.get_cloned(i) ?? all[0].clone())",
        "    }",
        "    .None",
        "}",
        "",
        "/// Build a Tuning by exact id, exact name (case-insensitive), or the first",
        "/// search match. None when nothing matches.",
        "pub fn tuning_for(query: str) -> Option<darumaz.tuning.Tuning> {",
        "    let q = query.trim()",
        "    if q.is_empty() {",
        "        return .None",
        "    }",
        "    let all = entries()",
        "    let ql = q.lower()",
        "    let i: u64 = 0",
        "    while i < all.len() {",
        "        let e = all.get_cloned(i) ?? all[0].clone()",
        "        if e.id == q || e.name.lower() == ql {",
        "            return tuning_of(e)",
        "        }",
        "        i += 1",
        "    }",
        "    let found = search(q)",
        "    if found.len() > 0 {",
        "        return tuning_of(found.get_cloned(0) ?? all[0].clone())",
        "    }",
        "    .None",
        "}",
        "",
        "/// Attach a Sevish keyboard map to a tuning by kbm id.",
        "pub fn tuning_with_kbm(t: darumaz.tuning.Tuning, kbm_id: str) -> Option<darumaz.tuning.Tuning> {",
        "    let km = kbm_text(kbm_id)",
        "    if km is .Some(text) {",
        "        let parsed = darumaz.tuning.parse_kbm(text.clone(), kbm_id.clone())",
        "        if parsed is .Some(k) {",
        "            return .Some(darumaz.tuning.with_kbm(t, k))",
        "        }",
        "    }",
        "    .None",
        "}",
        "",
    ]
    lines += [
        "",
        'test "the pack has all 90 scales and 9 keyboard maps" {',
        "    let all = entries()",
        "    assert all.len() == 90",
        "    let counts = [0u64, 0u64, 0u64, 0u64]",
        "    let cats = categories()",
        "    let i: u64 = 0",
        "    while i < all.len() {",
        "        let c = (all.get_cloned(i) ?? all[0].clone()).category",
        "        let k: u64 = 0",
        "        while k < cats.len() {",
        "            if (cats.get_cloned(k) ?? \"\") == c {",
        "                counts[k] += 1",
        "            }",
        "            k += 1",
        "        }",
        "        i += 1",
        "    }",
        "    assert counts[0] == 21",
        "    assert counts[1] == 22",
        "    assert counts[2] == 21",
        "    assert counts[3] == 26",
        "    assert kbms().len() == 9",
        "    assert categories().len() == 4",
        "}",
        "",
        'test "every sevish scale parses and round trips through scl" {',
        "    let all = entries()",
        "    let i: u64 = 0",
        "    while i < all.len() {",
        "        let e = all.get_cloned(i) ?? all[0].clone()",
        "        let tv = tuning_of(e.clone())",
        "        assert tv is .Some(_)",
        "        let t = tv ?? darumaz.tuning.edo(12)",
        "        assert t.divisions == e.notes",
        "        assert std.f64.abs(t.period_cents - e.period_cents) < 0.001",
        "        assert t.name == e.name",
        "        assert t.scale_steps.len() == e.notes",
        "        // The catalogue steps match the parsed scale.",
        "        let si: u64 = 0",
        "        while si < t.scale_steps.len() && si < e.steps.len() {",
        "            assert std.f64.abs((t.scale_steps.get_cloned(si) ?? 0.0) - (e.steps.get_cloned(si) ?? 0.0)) < 0.001",
        "            if si > 0 { assert (t.scale_steps.get_cloned(si) ?? 0.0) > (t.scale_steps.get_cloned(si - 1) ?? 0.0) }",
        "            si += 1",
        "        }",
        "        // A full .scl export parses back to the same shape.",
        "        let text = darumaz.tuning.scl_text(t.clone())",
        "        assert !text.is_empty()",
        "        let back = darumaz.tuning.parse_scl(text, e.file_name.clone())",
        "        assert back is .Some(_)",
        "        let b = back ?? darumaz.tuning.edo(12)",
        "        assert b.divisions == t.divisions",
        "        assert std.f64.abs(b.period_cents - t.period_cents) < 0.001",
        "        i += 1",
        "    }",
        "}",
        "",
        'test "sevish lookup, kbm attachment and known scales" {',
        "    let porc = tuning_for(\"22 TET Porcupine[7] 3 3 3 4 3 3 3\")",
        "    assert porc is .Some(_)",
        "    let p = porc ?? darumaz.tuning.edo(12)",
        "    assert p.divisions == 7",
        "    assert p.period_cents == 1200.0",
        "    let ed3 = tuning_for(\"10 ED3\")",
        "    assert ed3 is .Some(_)",
        "    let e3 = ed3 ?? darumaz.tuning.edo(12)",
        "    assert e3.divisions == 10",
        "    assert std.f64.abs(e3.period_cents - 1901.955) < 0.001",
        "    let edphi = tuning_for(\"10 EDphi\")",
        "    assert edphi is .Some(_)",
        "    let ephi = edphi ?? darumaz.tuning.edo(12)",
        "    assert ephi.divisions == 10",
        "    assert std.f64.abs(ephi.period_cents - 833.0903) < 0.001",
        "    assert search(\"porcupine\").len() >= 1",
        "    assert search(\"raga\").len() >= 5",
        "    assert in_category(\"World Scales\").len() == 26",
        "    assert in_category(\"Eikosany\").len() == 21",
        "    assert tuning_for(\"no such scale\") is .None",
        "    let slendro = tuning_for(\"Indonesian Slendro\") ?? darumaz.tuning.edo(12)",
        "    assert slendro.divisions == 5",
        "    assert std.f64.abs(slendro.period_cents - 1208.0) < 0.001",
        "    let mbira = tuning_for(\"Zimbabwe Mbira\") ?? darumaz.tuning.edo(12)",
        "    assert mbira.divisions == 21",
        "    let kafi = tuning_for(\"Indian Raga Kafi\") ?? darumaz.tuning.edo(12)",
        "    assert kafi.divisions == 7",
        "    // The Chopi Xylophone scale carries its matching .kbm from the pack.",
        "    let chopi = tuning_for(\"Chopi Xylophone\")",
        "    assert chopi is .Some(_)",
        "    let c = chopi ?? darumaz.tuning.edo(12)",
        "    assert c.kbm is .Some(_)",
        "    let kbm = kbms()",
        "    let ki: u64 = 0",
        "    while ki < kbm.len() {",
        "        let k = kbm.get_cloned(ki) ?? kbm[0].clone()",
        "        assert darumaz.tuning.parse_kbm(k.text.clone(), k.file_name.clone()) is .Some(_)",
        "        ki += 1",
        "    }",
        "}",
        "",
    ]
    out_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"build-sevish-blood: wrote {out_path} with {len(entries)} scales and {len(kbms)} keyboard maps")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
