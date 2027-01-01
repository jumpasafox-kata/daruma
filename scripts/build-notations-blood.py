#!/usr/bin/env python3
"""Port Daruma's notation tables and tuning systems into blood/notations.blood.

The source of truth is `src/tuning.ts`: this script runs its tables through
Node's TypeScript type stripping, then writes the 21 notations, the historic
tuning systems and the maqamat as a Blood module.  It also generates the
Glyphs, I Ching, Maqam, script-alphabet and named-pitch label logic.

    python3 scripts/build-notations-blood.py [out.blood]
"""
from __future__ import annotations

import json
import math
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_OUT = ROOT / "blood" / "notations.blood"

KEYS = [
    "NOTATIONS", "NOTE_NAMES", "TRIGRAMS",
    "CHINESE_LU", "JAPANESE_RITSU", "KOREAN_YUL", "CYRILLIC_NOTES",
    "FRENCH_NOTES", "SPANISH_NOTES", "ARABIC_NOTES", "FARSI_NOTES",
    "INUIT_NOTES", "SARGAM_NOTES", "JIANPU_NOTES", "MAQAM_DEGREES", "MAQAMAT",
    "RUNIC_ALPHABET", "OGHAM_ALPHABET", "GOTHIC_ALPHABET", "COPTIC_ALPHABET",
    "OLD_HUNGARIAN_ALPHABET",
    "TUNING_SYSTEMS", "EDO_PRESETS", "JUST_RATIOS",
    "WERCKMEISTER_III", "KIRNBERGER_III", "VALLOTTI",
]


def load_tables() -> dict:
    src = (ROOT / "src" / "tuning.ts").read_text(encoding="utf-8")
    src = src.replace(
        "import { t as translate } from './i18n';",
        "const translate = (s: string) => s;",
    )
    src = re.sub(r"import type .*?\n", "", src)
    src += "\nconsole.log(JSON.stringify({" + ", ".join(KEYS) + "}));\n"
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "tuning-tables.mts"
        path.write_text(src, encoding="utf-8")
        proc = subprocess.run(
            ["node", "--experimental-strip-types", str(path)],
            check=True,
            capture_output=True,
            text=True,
        )
    return json.loads(proc.stdout)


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


def num(x: float) -> str:
    text = f"{float(x):.6f}".rstrip("0").rstrip(".")
    return text if "." in text else text + ".0"


def emit_degree_table(fn: str, rows: list[dict], arabic: bool = False) -> list[str]:
    lines = [f"pub fn {fn}() -> Vec<{'MaqamDegree' if arabic else 'DegreeName'}> {{"]
    lines.append(f"    let out = Vec.new<{'MaqamDegree' if arabic else 'DegreeName'}>()")
    for row in rows:
        if arabic:
            lines.append(
                "    out.push(MaqamDegree { label: %s, arabic: %s, latin: %s, cents: %s })"
                % (blood_str(row["label"]), blood_str(row["arabic"]), blood_str(row["latin"]), num(row["cents"]))
            )
        else:
            lines.append(
                "    out.push(DegreeName { label: %s, latin: %s, cents: %s })"
                % (blood_str(row["label"]), blood_str(row["latin"]), num(row["cents"]))
            )
    lines.append("    out")
    lines.append("}")
    return lines


def emit_glyph_table(fn: str, rows: list[dict]) -> list[str]:
    lines = [f"pub fn {fn}() -> Vec<ScriptGlyph> {{"]
    lines.append("    let out = Vec.new<ScriptGlyph>()")
    for row in rows:
        lines.append(
            "    out.push(ScriptGlyph { glyph: %s, name: %s })"
            % (blood_str(row["glyph"]), blood_str(row["name"]))
        )
    lines.append("    out")
    lines.append("}")
    return lines


def emit_steps_fn(fn: str, steps: list[float]) -> list[str]:
    lines = [f"priv fn {fn}() -> Vec<f64> {{"]
    lines.append("    let out = Vec.new<f64>()")
    for s in steps:
        lines.append(f"    out.push({num(s)})")
    lines.append("    out")
    lines.append("}")
    return lines


def ratio_cents(n: float, d: float) -> float:
    return 1200.0 * math.log2(n / d)


def fifth_chain(fifth_cents: float) -> list[float]:
    semitones = [0, 100, 200, 300, 400, 500, 600, 700, 800, 900, 1000, 1100]
    out: list[float | None] = [None] * 12
    for k in range(-5, 7):
        c = ((k * fifth_cents) % 1200.0 + 1200.0) % 1200.0
        idx = int(math.floor(c / 100.0 + 0.5)) % 12
        out[idx] = c
    return [c if c is not None else semitones[i] for i, c in enumerate(out)]


def build(data: dict) -> str:
    L: list[str] = []
    a = L.append
    a("/// Daruma B-type notations and historic tuning systems, ported from `src/tuning.ts`.")
    a("///")
    a("/// 21 ways to write a degree: note names, Braille glyphs, hex, I Ching")
    a("/// hexagrams, maqam names, Arabic, Farsi, Cyrillic, Chinese lü, Japanese")
    a("/// ritsu, Korean yul, French, Spanish, Inuktitut, Runic, Ogham, Old")
    a("/// Hungarian, Coptic, Gothic, Sargam and Jianpu.  Also the seven historic")
    a("/// tuning systems and the eight maqamat as ready scales.")
    a("/// Generated by `scripts/build-notations-blood.py`; do not edit by hand.")
    a("namespace darumaz.notations")
    a("")
    a("pub struct Notation {")
    a("    pub id: str")
    a("    pub label: str")
    a("}")
    a("")
    a("/// One named step of a twelve-step naming system.")
    a("pub struct DegreeName {")
    a("    pub label: str")
    a("    pub latin: str")
    a("    pub cents: f64")
    a("}")
    a("")
    a("/// A maqam degree: named in Latin letters and in Arabic script.")
    a("pub struct MaqamDegree {")
    a("    pub label: str")
    a("    pub arabic: str")
    a("    pub latin: str")
    a("    pub cents: f64")
    a("}")
    a("")
    a("/// One glyph of a script alphabet, indexed by degree step.")
    a("pub struct ScriptGlyph {")
    a("    pub glyph: str")
    a("    pub name: str")
    a("}")
    a("")
    a("pub struct Maqam {")
    a("    pub id: str")
    a("    pub name: str")
    a("    /// Scale degrees in 24-EDO steps from the tonic, octave excluded.")
    a("    pub steps: Vec<u64>")
    a("}")
    a("")
    a("pub struct SystemInfo {")
    a("    pub id: str")
    a("    pub name: str")
    a("    pub title: str")
    a("}")
    a("")
    a("/// A named tuning from the historic systems or the maqamat.")
    a("pub struct NamedTuning {")
    a("    pub id: str")
    a("    pub tuning: darumaz.tuning.Tuning")
    a("}")
    a("")
    a("/// The 21 notation ids in the order the UI lists them.")
    a("pub fn notations() -> Vec<Notation> {")
    a("    let out = Vec.new<Notation>()")
    for row in data["NOTATIONS"]:
        a("    out.push(Notation { id: %s, label: %s })" % (blood_str(row["id"]), blood_str(row["label"])))
    a("    out")
    a("}")
    a("")

    for name, rows, arabic in [
        ("chinese_lu", data["CHINESE_LU"], False),
        ("japanese_ritsu", data["JAPANESE_RITSU"], False),
        ("korean_yul", data["KOREAN_YUL"], False),
        ("cyrillic_notes", data["CYRILLIC_NOTES"], False),
        ("french_notes", data["FRENCH_NOTES"], False),
        ("spanish_notes", data["SPANISH_NOTES"], False),
        ("arabic_notes", data["ARABIC_NOTES"], False),
        ("farsi_notes", data["FARSI_NOTES"], False),
        ("inuit_notes", data["INUIT_NOTES"], False),
        ("sargam_notes", data["SARGAM_NOTES"], False),
        ("jianpu_notes", data["JIANPU_NOTES"], False),
        ("maqam_degrees", data["MAQAM_DEGREES"], True),
    ]:
        L.extend(emit_degree_table(name, rows, arabic))
        a("")

    a("pub fn trigrams() -> Vec<str> {")
    a("    let out = Vec.new<str>()")
    for g in data["TRIGRAMS"]:
        a(f"    out.push({blood_str(g)})")
    a("    out")
    a("}")
    a("")

    for name, key in [
        ("runic_alphabet", "RUNIC_ALPHABET"),
        ("ogham_alphabet", "OGHAM_ALPHABET"),
        ("gothic_alphabet", "GOTHIC_ALPHABET"),
        ("coptic_alphabet", "COPTIC_ALPHABET"),
        ("old_hungarian_alphabet", "OLD_HUNGARIAN_ALPHABET"),
    ]:
        L.extend(emit_glyph_table(name, data[key]))
        a("")

    a("/// The named pitch table for a notation, or an empty list when it has none.")
    a("pub fn named_degrees(notation: str) -> Vec<DegreeName> {")
    for nid, fn in [
        ("cyrillic", "cyrillic_notes"),
        ("chinese", "chinese_lu"),
        ("japanese", "japanese_ritsu"),
        ("korean", "korean_yul"),
        ("french", "french_notes"),
        ("spanish", "spanish_notes"),
        ("arabic", "arabic_notes"),
        ("farsi", "farsi_notes"),
        ("inuit", "inuit_notes"),
        ("sargam", "sargam_notes"),
        ("jianpu", "jianpu_notes"),
    ]:
        a(f'    if notation == "{nid}" {{ return {fn}() }}')
    a("    Vec.new<DegreeName>()")
    a("}")
    a("")
    a("/// The script alphabet for a notation, or an empty list when it has none.")
    a("pub fn script_glyphs(notation: str) -> Vec<ScriptGlyph> {")
    for nid, fn in [
        ("runic", "runic_alphabet"),
        ("ogham", "ogham_alphabet"),
        ("oldhungarian", "old_hungarian_alphabet"),
        ("coptic", "coptic_alphabet"),
        ("gothic", "gothic_alphabet"),
    ]:
        a(f'    if notation == "{nid}" {{ return {fn}() }}')
    a("    Vec.new<ScriptGlyph>()")
    a("}")
    a("")
    a("pub fn maqams() -> Vec<Maqam> {")
    a("    let out = Vec.new<Maqam>()")
    for m in data["MAQAMAT"]:
        steps = ", ".join(str(s) for s in m["steps"][1:])
        a(
            "    out.push(Maqam { id: %s, name: %s, steps: [0u64, %s].to_vec() })"
            % (blood_str(m["id"]), blood_str(m["name"]), steps)
        )
    a("    out")
    a("}")
    a("")
    a("pub fn tuning_systems() -> Vec<SystemInfo> {")
    a("    let out = Vec.new<SystemInfo>()")
    for s in data["TUNING_SYSTEMS"]:
        a(
            "    out.push(SystemInfo { id: %s, name: %s, title: %s })"
            % (blood_str(s["id"]), blood_str(s["name"]), blood_str(s["title"]))
        )
    a("    out")
    a("}")
    a("")
    a("pub fn edo_presets() -> Vec<u64> {")
    a("    [" + str(data["EDO_PRESETS"][0]) + "u64, " + ", ".join(str(x) for x in data["EDO_PRESETS"][1:]) + "].to_vec()")
    a("}")
    a("")

    a("priv fn braille_chars() -> Vec<str> {")
    a("    let out = Vec.new<str>()")
    for i in range(256):
        a(f"    out.push({blood_str(chr(0x2801 + i))})")
    a("    out")
    a("}")
    a("")
    a("/// Braille cell for a step of the period: more dots, higher step.")
    a("pub fn braille_step(step: i64) -> str {")
    a("    if step < 0 || step > 255 {")
    a('        return ""')
    a("    }")
    a("    braille_chars().get_cloned(step.to_u64()) ?? \"\"")
    a("}")
    a("")

    just_steps = [ratio_cents(n, d) for n, d in data["JUST_RATIOS"]]
    pyth_steps = fifth_chain(ratio_cents(3, 2))
    meantone_steps = fifth_chain(1200.0 * math.log2(5) / 4.0)
    for fn, steps in [
        ("just_steps", just_steps),
        ("pythagorean_steps", pyth_steps),
        ("meantone_steps", meantone_steps),
        ("werckmeister_steps", data["WERCKMEISTER_III"]),
        ("kirnberger_steps", data["KIRNBERGER_III"]),
        ("vallotti_steps", data["VALLOTTI"]),
    ]:
        L.extend(emit_steps_fn(fn, steps))
        a("")

    a("/// A historic tuning system by id, as a scale or an equal division.")
    a("pub fn system_tuning(id: str) -> Option<darumaz.tuning.Tuning> {")
    a('    if id == "bp" {')
    a("        let t = darumaz.tuning.edo(13)")
    a('        t.name = "Bohlen–Pierce"')
    a("        t.period_cents = 1200.0 * std.f64.log2(3.0)")
    a("        return .Some(t)")
    a("    }")
    a('    if id == "just" {')
    a('        return .Some(darumaz.tuning.scale("Just (5-limit)", 1200.0, darumaz.tuning.C0_HZ, just_steps()))')
    a("    }")
    a('    if id == "pythagorean" {')
    a('        return .Some(darumaz.tuning.scale("Pythagorean", 1200.0, darumaz.tuning.C0_HZ, pythagorean_steps()))')
    a("    }")
    a('    if id == "meantone" {')
    a('        return .Some(darumaz.tuning.scale("Meantone (1/4 comma)", 1200.0, darumaz.tuning.C0_HZ, meantone_steps()))')
    a("    }")
    a('    if id == "werckmeister" {')
    a('        return .Some(darumaz.tuning.scale("Werckmeister III", 1200.0, darumaz.tuning.C0_HZ, werckmeister_steps()))')
    a("    }")
    a('    if id == "kirnberger" {')
    a('        return .Some(darumaz.tuning.scale("Kirnberger III", 1200.0, darumaz.tuning.C0_HZ, kirnberger_steps()))')
    a("    }")
    a('    if id == "vallotti" {')
    a('        return .Some(darumaz.tuning.scale("Vallotti", 1200.0, darumaz.tuning.C0_HZ, vallotti_steps()))')
    a("    }")
    a("    .None")
    a("}")
    a("")
    a("/// The seven historic tuning systems in picker order.")
    a("pub fn system_tunings() -> Vec<NamedTuning> {")
    a("    let out = Vec.new<NamedTuning>()")
    a('    let ids = ["bp", "just", "pythagorean", "meantone", "werckmeister", "kirnberger", "vallotti"].to_vec()')
    a("    let i: u64 = 0")
    a("    while i < ids.len() {")
    a('        let id = ids.get_cloned(i) ?? ""')
    a("        if system_tuning(id.clone()) is .Some(t) {")
    a("            out.push(NamedTuning { id: id.clone(), tuning: t })")
    a("        }")
    a("        i += 1")
    a("    }")
    a("    out")
    a("}")
    a("")
    a("/// The eight maqamat as seven-note scales (quarter-tone degrees).")
    a("pub fn maqam_tunings() -> Vec<NamedTuning> {")
    a("    let out = Vec.new<NamedTuning>()")
    a("    let ms = maqams()")
    a("    let i: u64 = 0")
    a("    while i < ms.len() {")
    a("        let m = ms.get_cloned(i) ?? ms[0].clone()")
    a("        let steps = Vec.new<f64>()")
    a("        let k: u64 = 0")
    a("        while k < m.steps.len() {")
    a("            steps.push((m.steps.get_cloned(k) ?? 0).to_f64() * 50.0)")
    a("            k += 1")
    a("        }")
    a('        let t = darumaz.tuning.scale("Maqam ${m.name}", 1200.0, darumaz.tuning.C0_HZ, steps)')
    a("        out.push(NamedTuning { id: m.id.clone(), tuning: t })")
    a("        i += 1")
    a("    }")
    a("    out")
    a("}")
    a("")

    a("priv fn floor_div(a: i64, b: i64) -> i64 {")
    a("    let q = a / b")
    a("    if a < 0 && a % b != 0 {")
    a("        q - 1")
    a("    } else {")
    a("        q")
    a("    }")
    a("}")
    a("")
    a("priv fn hex_fixed(value: u64, width: u64) -> str {")
    a('    let digits = "0 1 2 3 4 5 6 7 8 9 A B C D E F".split(" ")')
    a('    let out = ""')
    a("    let n = value")
    a("    let buf = Vec.new<str>()")
    a("    let count: u64 = 0")
    a("    while n > 0 || count < width {")
    a("        let d = n % 16")
    a('        buf.push(digits.get_cloned(d) ?? "0")')
    a("        n = n / 16")
    a("        count += 1")
    a("    }")
    a("    let i = buf.len()")
    a("    while i > 0 {")
    a("        i -= 1")
    a("        out.push(buf.get_cloned(i) ?? \"\")")
    a("    }")
    a("    out")
    a("}")
    a("")
    a("/// The named step a degree belongs to, or None when it sits between names.")
    a("/// The tolerance is a third of a step and never over 20 cents.")
    a("pub fn nearest_degree_name(t: darumaz.tuning.Tuning, step: i64, table: Vec<DegreeName>) -> Option<DegreeName> {")
    a("    if table.len() == 0 {")
    a("        return .None")
    a("    }")
    a("    let cents = darumaz.tuning.cents_of(t, step.to_f64())")
    a("    let period = if t.period_cents > 0.0 { t.period_cents } else { 1200.0 }")
    a("    let in_period = cents - std.f64.floor(cents / period) * period")
    a("    let third = darumaz.tuning.step_cents(t) / 3.0")
    a("    let tolerance = if third < 20.0 { third } else { 20.0 }")
    a("    let best: Option<DegreeName> = .None")
    a("    let best_gap: f64 = 1000000.0")
    a("    let i: u64 = 0")
    a("    while i < table.len() {")
    a("        let d = table.get_cloned(i) ?? table[0].clone()")
    a("        let gap = std.f64.abs(in_period - d.cents)")
    a("        if gap < best_gap {")
    a("            best_gap = gap")
    a("            best = .Some(d)")
    a("        }")
    a("        i += 1")
    a("    }")
    a("    if best_gap <= tolerance {")
    a("        best")
    a("    } else {")
    a("        .None")
    a("    }")
    a("}")
    a("")
    a("/// The maqam degree a step belongs to, or None between two of them.")
    a("pub fn maqam_degree(t: darumaz.tuning.Tuning, step: i64) -> Option<MaqamDegree> {")
    a("    let table = maqam_degrees()")
    a("    let su = if step < 0 { 0 } else { step.to_u64() }")
    a("    // A seven-note maqam scale names every degree by index.")
    a("    if !darumaz.tuning.is_edo(t) && t.divisions == 7 {")
    a("        if su < table.len() {")
    a("            return .Some(table.get_cloned(su) ?? table[0].clone())")
    a("        }")
    a("        return .None")
    a("    }")
    a("    let cents = darumaz.tuning.cents_of(t, step.to_f64())")
    a("    let period = if t.period_cents > 0.0 { t.period_cents } else { 1200.0 }")
    a("    let in_period = cents - std.f64.floor(cents / period) * period")
    a("    let third = darumaz.tuning.step_cents(t) / 3.0")
    a("    let tolerance = if third < 20.0 { third } else { 20.0 }")
    a("    let best: Option<MaqamDegree> = .None")
    a("    let best_gap: f64 = 1000000.0")
    a("    let i: u64 = 0")
    a("    while i < table.len() {")
    a("        let d = table.get_cloned(i) ?? table[0].clone()")
    a("        let gap = std.f64.abs(in_period - d.cents)")
    a("        if gap < best_gap {")
    a("            best_gap = gap")
    a("            best = .Some(d)")
    a("        }")
    a("        i += 1")
    a("    }")
    a("    if best_gap <= tolerance {")
    a("        best")
    a("    } else {")
    a("        .None")
    a("    }")
    a("}")
    a("")
    a("/// A degree in one of the 21 notations, falling back to hex when the")
    a("/// notation has no name for that step (like `noteLabel` in Daruma).")
    a("pub fn note_label(t: darumaz.tuning.Tuning, degree: i64, notation: str) -> str {")
    a('    if notation == "names" {')
    a("        return darumaz.tuning.note_name(t, degree)")
    a("    }")
    a('    if degree == -1 { return "OFF" }')
    a('    if degree == -2 { return "CUT" }')
    a("    let div = if t.divisions < 1 { 1 } else { t.divisions.to_i64() }")
    a("    let oct = floor_div(degree, div)")
    a("    let step = degree - oct * div")
    a('    if notation == "glyph" {')
    a("        let cell = braille_step(step)")
    a("        if !cell.is_empty() {")
    a('            return "${cell}${oct}"')
    a("        }")
    a("    }")
    a('    if notation == "trigram" && step < 64 {')
    a("        let tr = trigrams()")
    a("        let hi = tr.get_cloned((step / 8).to_u64()) ?? \"\"")
    a("        let lo = tr.get_cloned((step % 8).to_u64()) ?? \"\"")
    a('        return "${hi}${lo}${oct}"')
    a("    }")
    a('    if notation == "maqam" {')
    a("        if maqam_degree(t, step) is .Some(d) {")
    a('            return "${d.label}${oct}"')
    a("        }")
    a("    }")
    a("    let script = script_glyphs(notation)")
    a("    if script.len() > 0 && step.to_u64() < script.len() {")
    a("        let g = script.get_cloned(step.to_u64()) ?? script[0].clone()")
    a('        return "${g.glyph}${oct}"')
    a("    }")
    a('    if notation == "jianpu" {')
    a('        if nearest_degree_name(t, step, named_degrees("jianpu")) is .Some(d) {')
    a('            return "${d.label}/${oct}"')
    a("        }")
    a("    }")
    a('    if notation != "hex" && notation != "glyph" && notation != "trigram" && notation != "maqam" && notation != "jianpu" {')
    a("        let table = named_degrees(notation)")
    a("        if table.len() > 0 {")
    a("            if nearest_degree_name(t, step, table) is .Some(d) {")
    a('                return "${d.label}${oct}"')
    a("            }")
    a("        }")
    a("    }")
    a("    let div_f = t.divisions.to_f64()")
    a("    let l2 = if div_f > 1.0 { std.f64.log2(div_f) } else { 0.0 }")
    a("    let raw_w = std.f64.ceil(l2 / 4.0).to_u64()")
    a("    let width = if raw_w < 2 { 2 } else { raw_w }")
    a('    "${hex_fixed(step.to_u64(), width)}-${oct}"')
    a("}")
    a("")

    a('test "all 21 notations label degrees" {')
    a("    assert notations().len() == 21")
    a("    let t = darumaz.tuning.edo(12)")
    a("    let c4: i64 = 48")
    a('    assert note_label(t, c4, "names") == "C-4"')
    a('    assert note_label(t, c4, "glyph") == "\\u{2801}4"')
    a('    assert note_label(t, c4, "trigram") == "\\u{2630}\\u{2630}4"')
    a('    assert note_label(t, c4, "maqam") == "RST4"')
    a('    assert note_label(t, 50, "maqam") == "DUK4"')
    a('    assert note_label(t, 50, "arabic") == "\\u{0631}\\u{064a}4"')
    a('    assert note_label(t, c4, "cyrillic") == "\\u{0414}\\u{041e}4"')
    a('    assert note_label(t, c4, "french") == "Do4"')
    a('    assert note_label(t, c4, "spanish") == "Do4"')
    a('    assert note_label(t, c4, "jianpu") == "1/4"')
    a('    assert note_label(t, c4, "sargam") == "Sa4"')
    a('    assert note_label(t, 48 + 9, "chinese") == "\\u{9ec3}\\u{9418}4"')
    a('    assert note_label(t, 48 + 0, "runic") == "\\u{16a0}4"')
    a('    assert note_label(t, 48 + 0, "ogham") == "\\u{1681}4"')
    a('    assert note_label(t, 48 + 0, "gothic") == "\\u{10330}4"')
    a('    assert note_label(t, 48 + 0, "coptic") == "\\u{2c80}4"')
    a('    assert note_label(t, 48 + 0, "oldhungarian") == "\\u{10c80}4"')
    a('    assert note_label(t, -1, "glyph") == "OFF"')
    a('    assert note_label(t, -2, "glyph") == "CUT"')
    a("    // 31-EDO: a Braille cell and an I Ching hexagram need no rounding.")
    a("    let t31 = darumaz.tuning.edo(31)")
    a('    assert note_label(t31, 4 * 31 + 10, "glyph") == "\\u{280b}4"')
    a('    assert note_label(t31, 4 * 31 + 10, "trigram") == "\\u{2631}\\u{2632}4"')
    a('    assert note_label(t31, 4 * 31 + 10, "names") == "10.4"')
    a("    // A step past the script alphabet falls back to hex; width for 31")
    a("    // divisions is two digits.")
    a('    assert note_label(t31, 24, "runic") == "18-0"')
    a('    assert note_label(t31, 24, "hex") == "18-0"')
    a('    assert note_label(t, 6, "maqam") == "06-0"')
    a("    // A 12-tone named pitch with no match keeps its numeric label.")
    a('    assert note_label(t31, 1, "sargam") == "01-0"')
    a("}")
    a("")

    a('test "maqam names, maqam tunings and nearest pitch matching" {')
    a("    let ms = maqams()")
    a("    assert ms.len() == 8")
    a("    let rast = ms.get_cloned(0) ?? ms[0].clone()")
    a('    assert rast.name == "Rast"')
    a("    assert rast.steps.len() == 7")
    a("    assert (rast.steps.get_cloned(0) ?? 1) == 0")
    a("    assert (rast.steps.get_cloned(2) ?? 0) == 7")
    a("    let mt = maqam_tunings()")
    a("    assert mt.len() == 8")
    a("    let first = mt.get_cloned(0) ?? mt[0].clone()")
    a('    assert first.tuning.name == "Maqam Rast"')
    a("    assert first.tuning.divisions == 7")
    a("    assert std.f64.abs((first.tuning.scale_steps.get_cloned(2) ?? 0.0) - 350.0) < 0.001")
    a('    assert note_label(first.tuning.clone(), 2, "maqam") == "SIK0"')
    a('    assert note_label(first.tuning.clone(), 6, "maqam") == "AWJ0"')
    a("    // 24-EDO is not a seven-note maqam scale: names match by pitch only.")
    a("    let t24 = darumaz.tuning.edo(24)")
    a('    assert note_label(t24, 0, "maqam") == "RST0"')
    a('    assert note_label(t24, 7, "maqam") == "SIK0"')
    a('    assert note_label(t24, 1, "maqam") == "01-0"')
    a("    let d = maqam_degree(t24, 7)")
    a("    assert d is .Some(_)")
    a("    let named = nearest_degree_name(darumaz.tuning.edo(12), 9, chinese_lu())")
    a("    assert named is .Some(_)")
    a('    if named is .Some(d) { assert d.latin == "huangzhong" } else { assert false }')
    a("}")
    a("")

    a('test "historic tuning systems and EDO presets" {')
    a("    let sys = tuning_systems()")
    a("    assert sys.len() == 7")
    a("    let list = system_tunings()")
    a("    assert list.len() == 7")
    a("    let bp = system_tuning(\"bp\")")
    a("    assert bp is .Some(_)")
    a("    let b = bp ?? darumaz.tuning.edo(12)")
    a("    assert b.divisions == 13")
    a('    assert b.name == "Bohlen–Pierce"')
    a("    assert std.f64.abs(b.period_cents - 1901.955) < 0.01")
    a("    let just = system_tuning(\"just\") ?? darumaz.tuning.edo(12)")
    a("    assert just.divisions == 12")
    a("    assert !darumaz.tuning.is_edo(just)")
    a("    assert std.f64.abs((just.scale_steps.get_cloned(1) ?? 0.0) - 111.731285) < 0.01")
    a("    assert std.f64.abs((just.scale_steps.get_cloned(4) ?? 0.0) - 386.313714) < 0.01")
    a("    let pyth = system_tuning(\"pythagorean\") ?? darumaz.tuning.edo(12)")
    a("    assert pyth.scale_steps.len() == 12")
    a("    assert std.f64.abs((pyth.scale_steps.get_cloned(1) ?? 0.0) - 90.225) < 0.01")
    a("    let meantone = system_tuning(\"meantone\") ?? darumaz.tuning.edo(12)")
    a("    assert std.f64.abs((meantone.scale_steps.get_cloned(4) ?? 0.0) - 386.313714) < 0.05")
    a("    let w = system_tuning(\"werckmeister\") ?? darumaz.tuning.edo(12)")
    a('    assert w.name == "Werckmeister III"')
    a("    assert std.f64.abs((w.scale_steps.get_cloned(1) ?? 0.0) - 90.225) < 0.001")
    a("    assert system_tuning(\"nope\") is .None")
    a("    let presets = edo_presets()")
    a("    assert presets.len() == 22")
    a("    assert presets.get_cloned(0) == .Some(5u64)")
    a("    assert presets.contains(31)")
    a("}")
    return "\n".join(L) + "\n"


def main() -> int:
    out_path = Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT_OUT
    data = load_tables()
    out_path.write_text(build(data), encoding="utf-8")
    print(f"wrote {out_path} ({out_path.stat().st_size} bytes)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
