//! Visual keyboard maps for the Guide window.
//!
//! The HTML app ships generated SVG maps; Daruma Native draws its own map with
//! egui so labels stay crisp at any window size, follow the active theme and
//! list the keys the native app actually handles. Base note keys match
//! `key_semitone`, and a test locks the two tables together.

use crate::theme::{btn, mix, pal, prop, with_alpha, Palette};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Label, Layout, Margin, Painter, Pos2, Rect,
    RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
};

/// Keyboard layout shown in the Guide map.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Platform {
    Mac,
    Pc,
}

impl Platform {
    /// The layout that matches the host operating system.
    pub(crate) fn for_host() -> Self {
        if cfg!(target_os = "macos") {
            Self::Mac
        } else {
            Self::Pc
        }
    }

    fn note(self) -> &'static str {
        match self {
            Platform::Mac => {
                "Apple layout: Fn+← / Fn+→ send Home / End · Fn+↑ / Fn+↓ send Page Up / Page Down · ⌥↩ inserts a row (there is no Insert key)."
            }
            Platform::Pc => {
                "Windows / Linux layout: Home, End, Page Up, Page Down and the arrows have their own keys."
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tone {
    Neutral,
    Note,
    Nav,
    Edit,
    Track,
    Global,
    Cmd,
    Alt,
    Shift,
}

#[derive(Clone, Copy)]
struct ToneColors {
    bg: Color32,
    line: Color32,
    label: Color32,
    sub: Color32,
}

/// The ten `daruma_palette` themes set both `yellow` and `cyan` to `accent2`.
/// Blend the command accent with the effect purple there so Edit stays
/// distinct from Navigate / Alt and from the orange-tinted Command keys.
fn edit_hue(p: &Palette) -> Color32 {
    if p.yellow != p.cyan {
        p.yellow
    } else {
        mix(p.accent, p.purple, 0.5)
    }
}

fn tone_colors(tone: Tone, p: &Palette) -> ToneColors {
    let dark = !p.is_light;
    let hue = match tone {
        Tone::Neutral => {
            return ToneColors {
                bg: mix(p.panel_2, p.bg, if dark { 0.18 } else { 0.20 }),
                line: p.line,
                label: p.text,
                sub: p.dim,
            };
        }
        Tone::Note => p.green,
        Tone::Nav | Tone::Alt => p.cyan,
        Tone::Edit => edit_hue(p),
        Tone::Track | Tone::Shift => p.purple,
        Tone::Global | Tone::Cmd => p.accent,
    };
    ToneColors {
        bg: mix(p.bg, hue, if dark { 0.20 } else { 0.12 }),
        line: mix(p.line, hue, 0.58),
        label: mix(hue, p.bright, if dark { 0.32 } else { 0.18 }),
        sub: mix(hue, p.text_2, 0.32),
    }
}

// Keyboard canvas metrics. The full PC block with its navigation cluster is
// 15.5 + 3 units wide; one unit is 54 points so the default Guide window shows
// the whole map without scrolling.
const MAP_W: f32 = 996.0;
const MAP_H: f32 = 288.0;
const X0: f32 = 10.0;
const U: f32 = 54.0;
const GAP: f32 = 5.0;
const KH: f32 = 42.0;
const FH: f32 = 26.0;
const Y0: f32 = 8.0;
const ROW1_Y: f32 = Y0 + FH + 6.0;
const ROW_STEP: f32 = KH + 6.0;

fn row_y(row: usize) -> f32 {
    if row == 0 {
        Y0
    } else {
        ROW1_Y + (row - 1) as f32 * ROW_STEP
    }
}

const F_KEYS: [&str; 13] = [
    "", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
];

const NOTE_SUBS: [&str; 24] = [
    "note 0", "note 1", "note 2", "note 3", "note 4", "note 5", "note 6", "note 7", "note 8",
    "note 9", "note 10", "note 11", "note 12", "note 13", "note 14", "note 15", "note 16",
    "note 17", "note 18", "note 19", "note 20", "note 21", "note 22", "note 23",
];

#[derive(Clone, Copy)]
struct KeySpec {
    label: &'static str,
    sub: &'static str,
    units: f32,
    tone: Tone,
    blank: bool,
    arrow: &'static str,
}

impl KeySpec {
    fn plain(label: &'static str) -> Self {
        Self {
            label,
            sub: "",
            units: 1.0,
            tone: Tone::Neutral,
            blank: false,
            arrow: "",
        }
    }

    fn labeled(label: &'static str, sub: &'static str, tone: Tone) -> Self {
        Self {
            sub,
            tone,
            ..Self::plain(label)
        }
    }

    fn wide(label: &'static str, sub: &'static str, tone: Tone, units: f32) -> Self {
        Self {
            units,
            ..Self::labeled(label, sub, tone)
        }
    }

    fn sized(label: &'static str, units: f32) -> Self {
        Self {
            units,
            ..Self::plain(label)
        }
    }

    fn spacer(units: f32) -> Self {
        Self {
            units,
            blank: true,
            ..Self::plain("")
        }
    }

    fn arrow_key(arrow: &'static str) -> Self {
        Self {
            arrow,
            tone: Tone::Nav,
            ..Self::plain("")
        }
    }
}

fn note_degree(label: &str) -> Option<usize> {
    Some(match label {
        "Z" => 0,
        "S" => 1,
        "X" => 2,
        "D" => 3,
        "C" => 4,
        "V" => 5,
        "G" => 6,
        "B" => 7,
        "H" => 8,
        "N" => 9,
        "J" => 10,
        "M" => 11,
        "Q" => 12,
        "2" => 13,
        "W" => 14,
        "3" => 15,
        "E" => 16,
        "R" => 17,
        "5" => 18,
        "T" => 19,
        "6" => 20,
        "Y" => 21,
        "7" => 22,
        "U" => 23,
        _ => return None,
    })
}

fn note_key(label: &'static str) -> KeySpec {
    match label {
        "0" => KeySpec::labeled("0", "cut", Tone::Note),
        "1" => KeySpec::labeled("1", "off", Tone::Note),
        _ => match note_degree(label) {
            Some(degree) => KeySpec::labeled(label, NOTE_SUBS[degree], Tone::Note),
            None => KeySpec::plain(label),
        },
    }
}

fn function_row(platform: Platform) -> Vec<KeySpec> {
    let mut keys = Vec::new();
    match platform {
        Platform::Mac => {
            keys.push(KeySpec::wide("esc", "stop", Tone::Global, 1.25));
            keys.push(KeySpec::labeled("F1", "guide", Tone::Global));
            for name in F_KEYS.iter().skip(2) {
                keys.push(KeySpec::plain(name));
            }
            keys.push(KeySpec::spacer(1.25));
        }
        Platform::Pc => {
            keys.push(KeySpec::labeled("esc", "stop", Tone::Global));
            for (i, name) in F_KEYS.iter().enumerate().skip(1) {
                if i == 1 {
                    keys.push(KeySpec::labeled("F1", "guide", Tone::Global));
                } else {
                    keys.push(KeySpec::plain(name));
                }
                if i == 4 || i == 8 {
                    keys.push(KeySpec::spacer(0.25));
                }
            }
        }
    }
    keys
}

fn number_row(platform: Platform) -> Vec<KeySpec> {
    let mut keys = vec![KeySpec::plain(match platform {
        Platform::Mac => "`",
        Platform::Pc => "~",
    })];
    for label in ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"] {
        keys.push(note_key(label));
    }
    keys.push(KeySpec::labeled("-", "octave −", Tone::Global));
    keys.push(KeySpec::labeled("=", "octave +", Tone::Global));
    keys.push(match platform {
        Platform::Mac => KeySpec::wide("delete", "clear field", Tone::Edit, 1.5),
        Platform::Pc => KeySpec::wide("backspace", "clear field", Tone::Edit, 2.0),
    });
    keys
}

fn q_row(platform: Platform) -> Vec<KeySpec> {
    let mut keys = vec![KeySpec::wide("tab", "next track", Tone::Nav, 1.5)];
    for label in ["Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P"] {
        keys.push(note_key(label));
    }
    keys.push(KeySpec::plain("["));
    keys.push(KeySpec::plain("]"));
    keys.push(match platform {
        Platform::Mac => KeySpec::plain("\\"),
        Platform::Pc => KeySpec::sized("\\", 1.5),
    });
    keys
}

fn home_row(platform: Platform) -> Vec<KeySpec> {
    let mut keys = vec![KeySpec::sized("caps", 1.75)];
    for label in ["A", "S", "D", "F", "G", "H", "J", "K", "L", ";", "'"] {
        keys.push(note_key(label));
    }
    keys.push(match platform {
        Platform::Mac => KeySpec::wide("return", "next row", Tone::Nav, 1.75),
        Platform::Pc => KeySpec::wide("enter", "next row", Tone::Nav, 2.25),
    });
    keys
}

fn letter_row(platform: Platform) -> Vec<KeySpec> {
    let mut keys = vec![KeySpec::wide("shift", "selection", Tone::Shift, 2.25)];
    for label in ["Z", "X", "C", "V", "B", "N", "M"] {
        keys.push(note_key(label));
    }
    keys.push(KeySpec::plain(","));
    keys.push(KeySpec::plain("."));
    keys.push(KeySpec::plain("/"));
    keys.push(KeySpec::wide(
        "shift",
        "selection",
        Tone::Shift,
        if platform == Platform::Mac {
            2.25
        } else {
            2.75
        },
    ));
    keys
}

fn mods_row(platform: Platform) -> Vec<KeySpec> {
    match platform {
        Platform::Mac => vec![
            KeySpec::labeled("fn", "laptop", Tone::Neutral),
            KeySpec::labeled("ctrl", "control", Tone::Neutral),
            KeySpec::labeled("⌥", "option", Tone::Alt),
            KeySpec::wide("⌘", "command", Tone::Cmd, 1.25),
            KeySpec::wide("space", "play / stop", Tone::Global, 5.0),
            KeySpec::wide("⌘", "command", Tone::Cmd, 1.25),
            KeySpec::labeled("⌥", "option", Tone::Alt),
        ],
        Platform::Pc => vec![
            KeySpec::wide("Ctrl", "edit", Tone::Cmd, 1.25),
            KeySpec::wide("Win", "os", Tone::Neutral, 1.25),
            KeySpec::wide("Alt", "blocks", Tone::Alt, 1.25),
            KeySpec::wide("space", "play / stop", Tone::Global, 6.25),
            KeySpec::wide("Alt", "blocks", Tone::Alt, 1.25),
            KeySpec::wide("Fn", "laptop", Tone::Neutral, 1.25),
            KeySpec::wide("Menu", "os", Tone::Neutral, 1.25),
            KeySpec::wide("Ctrl", "edit", Tone::Cmd, 1.25),
        ],
    }
}

fn draw_key(
    painter: &Painter,
    origin: Pos2,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    spec: KeySpec,
    p: &Palette,
) {
    if spec.blank {
        return;
    }
    let t = tone_colors(spec.tone, p);
    let rect = Rect::from_min_size(origin + egui::vec2(x, y), egui::vec2(w, h));
    let foot = rect.translate(egui::vec2(0.0, 2.0));
    let radius = CornerRadius::same(5);
    painter.rect_filled(
        foot,
        radius,
        with_alpha(Color32::BLACK, if p.is_light { 24 } else { 90 }),
    );
    painter.rect_filled(rect, radius, t.bg);
    painter.rect_stroke(rect, radius, Stroke::new(1.0, t.line), StrokeKind::Inside);

    if !spec.arrow.is_empty() {
        let size = if h <= 22.0 { 13.0 } else { 16.0 };
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            spec.arrow,
            prop(size),
            t.label,
        );
        return;
    }

    let pad = if w >= 78.0 {
        7.0
    } else if w >= 60.0 {
        6.0
    } else {
        5.0
    };
    let chars = spec.label.chars().count();
    let long = chars > 1;
    let func_row = h <= FH + 0.5;
    let (label_size, label_y, anchor) = if func_row {
        let size = if chars > 3 { 8.5 } else { 9.5 };
        if spec.sub.is_empty() {
            (size, y + h / 2.0, Align2::LEFT_CENTER)
        } else {
            (size, y + 3.0, Align2::LEFT_TOP)
        }
    } else if !long {
        if spec.sub.is_empty() {
            (16.0, y + h / 2.0, Align2::LEFT_CENTER)
        } else {
            (15.5, y + 4.0, Align2::LEFT_TOP)
        }
    } else {
        let size = match chars {
            2 | 3 => 11.0,
            4 | 5 => 10.5,
            6 | 7 => 9.8,
            _ => 9.2,
        };
        if spec.sub.is_empty() {
            (size, y + h / 2.0, Align2::LEFT_CENTER)
        } else {
            (size, y + 4.0, Align2::LEFT_TOP)
        }
    };
    painter.text(
        origin + egui::vec2(x + pad, label_y),
        anchor,
        spec.label,
        prop(label_size),
        t.label,
    );

    if !spec.sub.is_empty() {
        let sub_chars = spec.sub.chars().count();
        let sub_size = if func_row {
            7.4
        } else if sub_chars > 10 {
            7.2
        } else if sub_chars > 7 {
            8.0
        } else {
            8.5
        };
        let bottom_pad = if func_row { 2.5 } else { 4.0 };
        painter.text(
            origin + egui::vec2(x + pad, y + h - bottom_pad),
            Align2::LEFT_BOTTOM,
            spec.sub,
            prop(sub_size),
            t.sub,
        );
    }
}

fn draw_row(painter: &Painter, origin: Pos2, row: usize, items: &[KeySpec], p: &Palette) -> f32 {
    let mut x = X0;
    let y = row_y(row);
    let h = if row == 0 { FH } else { KH };
    for item in items {
        let w = item.units * U - GAP;
        draw_key(painter, origin, x, y, w, h, *item, p);
        x += item.units * U;
    }
    x
}

fn draw_arrows_mac(painter: &Painter, origin: Pos2, x: f32, y: f32, p: &Palette) {
    let w = U - GAP;
    let h = 19.0;
    draw_key(painter, origin, x + U, y, w, h, KeySpec::arrow_key("↑"), p);
    draw_key(
        painter,
        origin,
        x,
        y + 23.0,
        w,
        h,
        KeySpec::arrow_key("←"),
        p,
    );
    draw_key(
        painter,
        origin,
        x + U,
        y + 23.0,
        w,
        h,
        KeySpec::arrow_key("↓"),
        p,
    );
    draw_key(
        painter,
        origin,
        x + 2.0 * U,
        y + 23.0,
        w,
        h,
        KeySpec::arrow_key("→"),
        p,
    );
}

fn draw_pc_nav(painter: &Painter, origin: Pos2, nav_x: f32, p: &Palette) {
    let w = U - GAP;
    let r1 = row_y(1);
    let r2 = row_y(2);
    let nav = [
        (0, r1, KeySpec::plain("insert")),
        (1, r1, KeySpec::labeled("home", "first row", Tone::Nav)),
        (2, r1, KeySpec::labeled("pgup", "-16 rows", Tone::Nav)),
        (0, r2, KeySpec::labeled("delete", "clear", Tone::Edit)),
        (1, r2, KeySpec::labeled("end", "last row", Tone::Nav)),
        (2, r2, KeySpec::labeled("pgdn", "+16 rows", Tone::Nav)),
    ];
    for (col, y, spec) in nav {
        draw_key(painter, origin, nav_x + col as f32 * U, y, w, KH, spec, p);
    }
    let r4 = row_y(4);
    let r5 = row_y(5);
    let arrows = [(1, r4, "↑"), (0, r5, "←"), (1, r5, "↓"), (2, r5, "→")];
    for (col, y, glyph) in arrows {
        draw_key(
            painter,
            origin,
            nav_x + col as f32 * U,
            y,
            w,
            KH,
            KeySpec::arrow_key(glyph),
            p,
        );
    }
}

/// The space to the right of the narrower Apple block holds the laptop-key
/// note that the web map puts in its side panel.
fn draw_mac_notes(painter: &Painter, origin: Pos2, p: &Palette) {
    let x = X0 + 15.0 * U + 8.0;
    let y = ROW1_Y;
    let w = MAP_W - x - 8.0;
    let h = 3.0 * KH + 2.0 * 6.0;
    let rect = Rect::from_min_size(origin + egui::vec2(x, y), egui::vec2(w, h));
    painter.rect_filled(rect, CornerRadius::same(7), mix(p.well, p.card, 0.22));
    painter.rect_stroke(
        rect,
        CornerRadius::same(7),
        Stroke::new(1.0, p.line_soft),
        StrokeKind::Inside,
    );
    painter.text(
        origin + egui::vec2(x + 9.0, y + 10.0),
        Align2::LEFT_TOP,
        "ON A MAC",
        prop(8.4),
        p.dim,
    );
    let lines = [
        "Fn+← / →  Home / End",
        "Fn+↑ / ↓  PgUp / PgDn",
        "Fn+Delete  forward Delete",
        "⌥↩  insert a row",
        "No Insert key.",
    ];
    for (i, line) in lines.iter().enumerate() {
        painter.text(
            origin + egui::vec2(x + 9.0, y + 27.0 + i as f32 * 16.0),
            Align2::LEFT_TOP,
            *line,
            prop(9.0),
            p.text_2,
        );
    }
}

fn paint_keyboard(painter: &Painter, origin: Pos2, platform: Platform, p: &Palette) {
    draw_row(painter, origin, 0, &function_row(platform), p);
    draw_row(painter, origin, 1, &number_row(platform), p);
    draw_row(painter, origin, 2, &q_row(platform), p);
    draw_row(painter, origin, 3, &home_row(platform), p);
    draw_row(painter, origin, 4, &letter_row(platform), p);
    let after_mods = draw_row(painter, origin, 5, &mods_row(platform), p);
    match platform {
        Platform::Mac => {
            draw_arrows_mac(painter, origin, after_mods, row_y(5), p);
            draw_mac_notes(painter, origin, p);
        }
        Platform::Pc => {
            let nav_x = X0 + 15.0 * U + 8.0;
            draw_pc_nav(painter, origin, nav_x, p);
        }
    }
}

struct Notation {
    mac: bool,
    cmd: &'static str,
    alt: &'static str,
    shift: &'static str,
    enter: &'static str,
    back: &'static str,
    pgup: &'static str,
    pgdn: &'static str,
    home: &'static str,
    end: &'static str,
}

impl Notation {
    fn new(platform: Platform) -> Self {
        match platform {
            Platform::Mac => Self {
                mac: true,
                cmd: "⌘",
                alt: "⌥",
                shift: "⇧",
                enter: "↩",
                // Backspace and Delete are words: the bundled egui fonts have
                // no glyph for the keyboard erase symbol.
                back: "Backspace",
                pgup: "Fn+↑",
                pgdn: "Fn+↓",
                home: "Fn+←",
                end: "Fn+→",
            },
            Platform::Pc => Self {
                mac: false,
                cmd: "Ctrl",
                alt: "Alt",
                shift: "Shift",
                enter: "Enter",
                back: "Backspace",
                pgup: "PgUp",
                pgdn: "PgDn",
                home: "Home",
                end: "End",
            },
        }
    }

    fn chord(&self, mods: &[&str], key: &str) -> String {
        if self.mac {
            let mut out = mods.join("");
            out.push_str(key);
            out
        } else {
            let mut parts = mods.to_vec();
            parts.push(key);
            parts.join("+")
        }
    }

    fn with_cmd(&self, key: &str) -> String {
        self.chord(&[self.cmd], key)
    }

    fn with_alt(&self, key: &str) -> String {
        self.chord(&[self.alt], key)
    }

    fn with_shift(&self, key: &str) -> String {
        self.chord(&[self.shift], key)
    }

    fn with_alt_shift(&self, key: &str) -> String {
        self.chord(&[self.alt, self.shift], key)
    }

    fn with_shift_cmd(&self, key: &str) -> String {
        if self.mac {
            self.chord(&[self.shift, self.cmd], key)
        } else {
            self.chord(&[self.cmd, self.shift], key)
        }
    }
}

struct MapRow {
    keys: String,
    action: String,
}

impl MapRow {
    fn new(keys: impl Into<String>, action: impl Into<String>) -> Self {
        Self {
            keys: keys.into(),
            action: action.into(),
        }
    }
}

struct MapCard {
    title: &'static str,
    tone: Tone,
    rows: Vec<MapRow>,
}

fn cards_for(platform: Platform) -> Vec<MapCard> {
    let n = Notation::new(platform);
    vec![
        MapCard {
            title: "EDIT & CLIPBOARD",
            tone: Tone::Edit,
            rows: vec![
                MapRow::new(
                    format!(
                        "{} / {} / {}",
                        n.with_cmd("C"),
                        n.with_cmd("X"),
                        n.with_cmd("V")
                    ),
                    "Copy / cut / paste the selected block",
                ),
                MapRow::new(
                    n.with_cmd("D"),
                    "Duplicate the cursor cell or the block directly below",
                ),
                MapRow::new(n.with_cmd("A"), "Select the whole pattern"),
                MapRow::new(
                    format!(
                        "{} / {} / {}",
                        n.with_alt_shift("T"),
                        n.with_alt_shift("L"),
                        n.with_alt_shift("A")
                    ),
                    "Select the cursor track / row; collapse the selection",
                ),
                MapRow::new(
                    format!("{} / {}", n.with_alt_shift("→"), n.with_alt_shift("←")),
                    "Add / remove a note column (voice) on the cursor track",
                ),
                MapRow::new(
                    format!("{} / {}", n.with_alt_shift("M"), n.with_alt_shift("S")),
                    "Mute / solo the cursor track",
                ),
            ],
        },
        MapCard {
            title: "STEP & WRITE",
            tone: Tone::Note,
            rows: vec![
                MapRow::new(
                    "Z S X D C V G B H N J M",
                    "Write notes 0–11 in the Note field",
                ),
                MapRow::new(
                    "Q 2 W 3 E R 5 T 6 Y 7 U",
                    "Write notes 12–23 in the Note field",
                ),
                MapRow::new("0 / 1", "Note cut / note off in the Note field"),
                MapRow::new("Hex digits", "Edit instrument and volume (two nibbles)"),
                MapRow::new(
                    "FX field",
                    "Type a command key (0–9, A–F, G–V), then two hex digits",
                ),
                MapRow::new("- / =", "Octave down / up"),
            ],
        },
        MapCard {
            title: "ROWS & BLOCKS",
            tone: Tone::Alt,
            rows: vec![
                MapRow::new(
                    format!("{} / {}", n.with_alt(n.enter), n.with_alt_shift(n.enter)),
                    "Insert a row on the cursor track / all tracks",
                ),
                MapRow::new(
                    format!("{} / {}", n.with_alt(n.back), n.with_alt_shift(n.back)),
                    "Delete the cursor row on the cursor track / all tracks",
                ),
                MapRow::new(
                    "Shift+arrows",
                    "Extend selection by rows (↑ ↓); ← → step fields and cross tracks",
                ),
                MapRow::new(
                    format!("{} / {}", n.with_shift("Home"), n.with_shift("End")),
                    "Extend the selection to the first / last row",
                ),
                MapRow::new(
                    format!("{} / {}", n.with_alt("."), n.with_alt(",")),
                    "Increase / decrease the edit step (0–16)",
                ),
                MapRow::new(
                    "Backspace / Delete",
                    "Clear the cursor field or the selected block",
                ),
            ],
        },
        MapCard {
            title: "BLOCK TRANSFORMS",
            tone: Tone::Edit,
            rows: vec![
                MapRow::new(
                    format!("{} / {}", n.with_alt("↑"), n.with_alt("↓")),
                    "Pattern block: transpose up / down one degree (notes clamp to the tuning range)",
                ),
                MapRow::new(
                    format!("{} / {}", n.with_alt_shift("↑"), "↓"),
                    "Pattern block: transpose up / down one tuning period",
                ),
                MapRow::new(
                    n.with_alt("I"),
                    "Interpolate volume or FX between the block's first and last rows (cursor in that column, 3+ rows)",
                ),
                MapRow::new(
                    format!("{} / {}", n.with_alt("["), n.with_alt("]")),
                    "Shrink / expand the block rows; the pattern keeps its length",
                ),
                MapRow::new(
                    format!("{} / {}", n.with_alt_shift("R"), n.with_alt_shift("I")),
                    "Reverse the block rows / invert its notes around the block pitch axis",
                ),
                MapRow::new(
                    format!("{} / {}", n.with_alt_shift("G"), n.with_alt_shift("H")),
                    "Glissando fills gaps between notes; humanize varies note velocities",
                ),
            ],
        },
        MapCard {
            title: "CURSOR & TRANSPORT",
            tone: Tone::Global,
            rows: vec![
                MapRow::new("↑ ↓ / ← →", "Move row, edit field and track"),
                MapRow::new(format!("{} / {}", n.pgup, n.pgdn), "Move 16 rows"),
                MapRow::new(
                    format!("{} / {}", n.home, n.end),
                    "Pattern tab: first / last row",
                ),
                MapRow::new(
                    format!("Tab / {}", n.with_shift("Tab")),
                    "Next / previous track",
                ),
                MapRow::new(n.enter, "Advance by edit step"),
                MapRow::new("Space", "Play / stop"),
                MapRow::new("Esc", "Stop playback or close a sheet"),
                MapRow::new("F1", "Open this guide"),
            ],
        },
        MapCard {
            title: "VIEWS & FILES",
            tone: Tone::Nav,
            rows: vec![
                MapRow::new(
                    format!("{} … {}", n.with_cmd("1"), n.with_cmd("5")),
                    "Pattern, Piano Scroll, Arranger, Mixer, Studio",
                ),
                MapRow::new(n.with_cmd("K"), "Open or close Chordomat"),
                MapRow::new(n.with_cmd("J"), "Open or close Snail Keys"),
                MapRow::new(n.with_cmd("I"), "Open or close Piano Keys"),
                MapRow::new(
                    format!("{} / {}", n.with_cmd("E"), n.with_cmd("G")),
                    "Euclidean / PolyMetatron generator",
                ),
                MapRow::new(
                    "← / →",
                    "Rhythm window open: switch Euclid / PolyMetatron tabs",
                ),
                MapRow::new(
                    format!("{} / {}", n.with_cmd("S"), n.with_shift_cmd("S")),
                    "Save / Save As",
                ),
                MapRow::new(n.with_cmd("O"), "Open a project"),
                MapRow::new(
                    format!("{} / {}", n.with_cmd("Z"), n.with_shift_cmd("Z")),
                    format!("Undo / redo ({} also redoes)", n.with_cmd("Y")),
                ),
            ],
        },
        MapCard {
            title: "PATTERNS & ORDER",
            tone: Tone::Track,
            rows: vec![
                MapRow::new(
                    format!("{} / {}", n.with_alt_shift("N"), n.with_alt_shift("D")),
                    "New pattern / duplicate the current pattern",
                ),
                MapRow::new(
                    format!("{} / {}", n.with_alt_shift("O"), n.with_alt_shift("X")),
                    "Add the current pattern to the order / remove the selected order slot",
                ),
                MapRow::new(
                    format!("{} / {}", n.with_alt(n.pgup), n.with_alt(n.pgdn)),
                    "Previous / next order slot (wraps at both ends)",
                ),
            ],
        },
        MapCard {
            title: "PIANO SCROLL",
            tone: Tone::Note,
            rows: vec![
                MapRow::new(
                    format!("{} / {}", n.with_alt("↑"), n.with_alt("↓")),
                    format!(
                        "Transpose selected notes one degree (add {} for one period)",
                        n.shift
                    ),
                ),
                MapRow::new("Backspace / Delete", "Erase the selected notes"),
                MapRow::new(
                    format!("{} / {}", n.with_alt_shift("→"), n.with_alt_shift("←")),
                    "Add / remove a note column (voice)",
                ),
                MapRow::new(
                    format!("{} / {}", n.with_alt_shift("M"), n.with_alt_shift("S")),
                    "Mute / solo the cursor track",
                ),
                MapRow::new(
                    format!("{} / {}", n.with_alt("."), n.with_alt(",")),
                    "Increase / decrease the edit step",
                ),
            ],
        },
        MapCard {
            title: "CHORDOMAT, SNAIL KEYS & PIANO KEYS",
            tone: Tone::Track,
            rows: vec![
                MapRow::new("↑ ↓ / ← →", "Chordomat open: walk the chord shapes"),
                MapRow::new(n.enter, "Chordomat open: write the focused shape"),
                MapRow::new("[ / ]", "Snail Keys open: walk one key"),
                MapRow::new("{ / }", "Snail Keys open: jump one octave"),
                MapRow::new(
                    n.with_shift(n.enter),
                    "Snail Keys open: write the hovered key; with HOLD on, toggle it",
                ),
                MapRow::new(
                    n.enter,
                    "Snail Keys open with HOLD on: commit the held chord",
                ),
                MapRow::new(
                    "Z-M / Q-U",
                    "Piano Keys open in Computer Keys mode: play notes; with Hold on, press a key again to release it",
                ),
                MapRow::new("- / =", "Piano Keys open in Computer Keys mode: octave down / up"),
                MapRow::new(
                    "Repeat / Hold / Sustain",
                    "Piano Keys: retrigger held keys once per row / latch keys / keep released keys ringing until Sustain is off",
                ),
                MapRow::new(
                    "Velocity / Velocity Variation",
                    "Piano Keys: set loudness (1–127) and the random spread on each press (None, Subtle, Wide); REC writes held keys at the playhead with velocity in the volume column",
                ),
            ],
        },
    ]
}

fn card(ui: &mut Ui, card: &MapCard, p: &Palette) {
    let width = ui.available_width();
    let t = tone_colors(card.tone, p);
    egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.line))
        .corner_radius(9)
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_width((width - 20.0).max(100.0));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (dot, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 3.5, t.label);
                ui.label(
                    RichText::new(card.title)
                        .size(10.0)
                        .strong()
                        .color(t.label)
                        .extra_letter_spacing(0.9),
                );
            });
            ui.add_space(3.0);
            let (line, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
            ui.painter()
                .rect_filled(line, CornerRadius::ZERO, p.line_soft);
            ui.add_space(4.0);
            let key_col = (ui.available_width() * 0.36).clamp(118.0, 176.0);
            for (i, row) in card.rows.iter().enumerate() {
                if i > 0 {
                    ui.add_space(4.0);
                }
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.vertical(|ui| {
                        ui.set_min_width(key_col);
                        ui.set_max_width(key_col);
                        ui.add(
                            Label::new(
                                RichText::new(&row.keys)
                                    .monospace()
                                    .size(9.5)
                                    .color(t.label),
                            )
                            .wrap(),
                        );
                    });
                    ui.add(
                        Label::new(RichText::new(&row.action).size(10.6).color(p.text_2)).wrap(),
                    );
                });
            }
        });
}

/// Card order in the two-column layout: both columns carry 27 rows, so they
/// end at the same height.
const CARD_COLUMNS: [&[usize]; 2] = [&[0, 1, 2, 3, 6], &[4, 5, 7, 8]];

/// The Keyboard map page of the Guide window.
pub(crate) fn show(ui: &mut Ui, platform: &mut Platform) {
    let p = *pal();
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Pattern editor and global keys")
                .size(13.0)
                .strong()
                .color(p.text),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if btn(ui, "PC", *platform == Platform::Pc).clicked() {
                *platform = Platform::Pc;
            }
            if btn(ui, "Mac", *platform == Platform::Mac).clicked() {
                *platform = Platform::Mac;
            }
            ui.label(RichText::new("Layout").size(10.5).color(p.dim));
        });
    });
    ui.add(
        Label::new(
            RichText::new(
                "Base actions sit on the keys; modifier combinations sit in the cards below. Note, hex and FX keys write while Edit mode is armed.",
            )
            .size(10.0)
            .color(p.dim),
        )
        .wrap(),
    );

    ui.add_space(8.0);
    let width = ui.available_width();
    egui::Frame::new()
        .fill(p.well)
        .stroke(Stroke::new(1.0, p.line))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width((width - 20.0).max(120.0));
            egui::ScrollArea::horizontal()
                .id_salt("guide_keyboard_map_scroll")
                .show(ui, |ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(MAP_W, MAP_H), Sense::hover());
                    paint_keyboard(ui.painter(), rect.min, *platform, &p);
                });
        });

    ui.add_space(6.0);
    ui.add(Label::new(RichText::new(platform.note()).size(10.0).color(p.dim)).wrap());

    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (label, tone) in [
            ("Write note", Tone::Note),
            ("Navigate", Tone::Nav),
            ("Edit / clear", Tone::Edit),
            ("Track / mix", Tone::Track),
            ("Global / transport", Tone::Global),
        ] {
            let t = tone_colors(tone, &p);
            let (chip, _) = ui.allocate_exact_size(Vec2::new(11.0, 11.0), Sense::hover());
            ui.painter().rect_filled(chip, CornerRadius::same(3), t.bg);
            ui.painter().rect_stroke(
                chip,
                CornerRadius::same(3),
                Stroke::new(1.0, t.line),
                StrokeKind::Inside,
            );
            ui.label(RichText::new(label).size(10.5).color(p.text_2));
            ui.add_space(9.0);
        }
    });
    ui.add_space(2.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(RichText::new("Modifier keys:").size(10.0).color(p.dim));
        for (label, tone) in [
            ("Command / Ctrl — edit, files, views", Tone::Cmd),
            ("Option / Alt — rows, blocks, tracks", Tone::Alt),
            ("Shift — extend the selection", Tone::Shift),
        ] {
            let t = tone_colors(tone, &p);
            ui.label(RichText::new(label).size(10.0).color(t.label));
        }
    });

    ui.add_space(10.0);
    let cards = cards_for(*platform);
    if ui.available_width() >= 820.0 {
        let gap = 10.0;
        let col_w = ((ui.available_width() - gap) / 2.0).max(180.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for indices in CARD_COLUMNS {
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    for (i, idx) in indices.iter().enumerate() {
                        if i > 0 {
                            ui.add_space(8.0);
                        }
                        card(ui, &cards[*idx], &p);
                    }
                });
            }
        });
    } else {
        for (i, card_data) in cards.iter().enumerate() {
            if i > 0 {
                ui.add_space(8.0);
            }
            card(ui, card_data, &p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::key_semitone;
    use eframe::egui::Key;

    fn all_keys(platform: Platform) -> Vec<KeySpec> {
        let mut keys = Vec::new();
        keys.extend(function_row(platform));
        keys.extend(number_row(platform));
        keys.extend(q_row(platform));
        keys.extend(home_row(platform));
        keys.extend(letter_row(platform));
        keys.extend(mods_row(platform));
        keys
    }

    #[test]
    fn note_keys_match_the_pattern_key_table() {
        let table = [
            ("Z", Key::Z, 0),
            ("S", Key::S, 1),
            ("X", Key::X, 2),
            ("D", Key::D, 3),
            ("C", Key::C, 4),
            ("V", Key::V, 5),
            ("G", Key::G, 6),
            ("B", Key::B, 7),
            ("H", Key::H, 8),
            ("N", Key::N, 9),
            ("J", Key::J, 10),
            ("M", Key::M, 11),
            ("Q", Key::Q, 12),
            ("2", Key::Num2, 13),
            ("W", Key::W, 14),
            ("3", Key::Num3, 15),
            ("E", Key::E, 16),
            ("R", Key::R, 17),
            ("5", Key::Num5, 18),
            ("T", Key::T, 19),
            ("6", Key::Num6, 20),
            ("Y", Key::Y, 21),
            ("7", Key::Num7, 22),
            ("U", Key::U, 23),
        ];
        for (label, key, degree) in table {
            assert_eq!(key_semitone(key), Some(degree), "{label}");
            assert_eq!(note_degree(label), Some(degree as usize), "{label}");
        }
        assert_eq!(note_degree("A"), None);
    }

    #[test]
    fn both_maps_draw_all_note_keys_with_degrees() {
        for platform in [Platform::Mac, Platform::Pc] {
            let keys = all_keys(platform);
            let mut notes: Vec<usize> = Vec::new();
            for key in &keys {
                if key.sub.starts_with("note ") {
                    assert_eq!(key.tone, Tone::Note, "{}", key.label);
                    notes.push(
                        key.sub
                            .trim_start_matches("note ")
                            .parse()
                            .expect("note sub-label carries the degree"),
                    );
                }
            }
            notes.sort_unstable();
            assert_eq!(notes, (0..24).collect::<Vec<_>>(), "{platform:?}");
            let cut = keys
                .iter()
                .filter(|k| k.label == "0" && k.sub == "cut")
                .count();
            let off = keys
                .iter()
                .filter(|k| k.label == "1" && k.sub == "off")
                .count();
            assert_eq!((cut, off), (1, 1), "{platform:?}");
        }
    }

    #[test]
    fn cards_name_the_native_shortcuts_per_platform() {
        for platform in [Platform::Mac, Platform::Pc] {
            let cards = cards_for(platform);
            let text = cards
                .iter()
                .flat_map(|card| card.rows.iter())
                .map(|row| format!("{} {}", row.keys, row.action))
                .collect::<Vec<_>>()
                .join("\n");
            for needle in [
                "Copy / cut / paste the selected block",
                "Duplicate the cursor cell or the block directly below",
                "Select the whole pattern",
                "Insert a row on the cursor track / all tracks",
                "Delete the cursor row on the cursor track / all tracks",
                "Note cut / note off",
                "Increase / decrease the edit step",
                "Play / stop",
                "Undo / redo",
                "Transpose selected notes",
                "Pattern block: transpose up / down one degree",
                "Pattern block: transpose up / down one tuning period",
                "Interpolate volume or FX between the block's first and last rows",
                "Shrink / expand the block rows",
                "Reverse the block rows / invert its notes",
                "Glissando fills gaps between notes; humanize varies note velocities",
                "Previous / next order slot",
                "Pattern tab: first / last row",
                "Extend selection by rows",
                "Chordomat open: walk the chord shapes",
                "Snail Keys open: walk one key",
                "Rhythm window open: switch Euclid / PolyMetatron tabs",
            ] {
                assert!(
                    text.contains(needle),
                    "{platform:?} map is missing {needle:?}"
                );
            }
            match platform {
                Platform::Mac => {
                    assert!(text.contains("⌘C / ⌘X / ⌘V"));
                    assert!(text.contains("⌥⇧T / ⌥⇧L / ⌥⇧A"));
                    assert!(text.contains("⌥↑ / ⌥↓"));
                    assert!(text.contains("⌥⇧↑ / ↓"));
                    assert!(text.contains("⌥I"));
                    assert!(text.contains("⌥[ / ⌥]"));
                    assert!(text.contains("⌥⇧R / ⌥⇧I"));
                    assert!(text.contains("⌥⇧G / ⌥⇧H"));
                    assert!(!text.contains("Ctrl+"));
                    assert!(!text.contains("Alt+"));
                    assert!(text.contains("⌥⇧Backspace"));
                    assert!(text.contains("⌥Fn+↑ / ⌥Fn+↓"));
                }
                Platform::Pc => {
                    assert!(text.contains("Ctrl+C / Ctrl+X / Ctrl+V"));
                    assert!(text.contains("Alt+Shift+T / Alt+Shift+L / Alt+Shift+A"));
                    assert!(text.contains("Alt+↑ / Alt+↓"));
                    assert!(text.contains("Alt+Shift+↑ / ↓"));
                    assert!(text.contains("Alt+I"));
                    assert!(text.contains("Alt+[ / Alt+]"));
                    assert!(text.contains("Alt+Shift+R / Alt+Shift+I"));
                    assert!(text.contains("Alt+Shift+G / Alt+Shift+H"));
                    assert!(text.contains("Alt+PgUp / Alt+PgDn"));
                    assert!(!text.contains('⌘'));
                }
            }
        }
    }

    #[test]
    fn two_column_cards_cover_every_card_once() {
        let mut seen: Vec<usize> = CARD_COLUMNS
            .iter()
            .flat_map(|col| col.iter().copied())
            .collect();
        seen.sort_unstable();
        assert_eq!(seen, (0..cards_for(Platform::Pc).len()).collect::<Vec<_>>());
        assert!(cards_for(Platform::Pc)
            .iter()
            .any(|card| card.title == "BLOCK TRANSFORMS"));
    }

    #[test]
    fn keyboard_map_avoids_glyphs_the_bundled_fonts_lack() {
        for platform in [Platform::Mac, Platform::Pc] {
            let keys = all_keys(platform);
            let text = keys
                .iter()
                .map(|k| format!("{} {} {}", k.label, k.sub, k.arrow))
                .chain(cards_for(platform).iter().flat_map(|card| {
                    card.rows
                        .iter()
                        .map(|row| format!("{} {}", row.keys, row.action))
                }))
                .collect::<Vec<_>>()
                .join("\n");
            for missing in ['⌃', '⌫'] {
                assert!(
                    !text.contains(missing),
                    "{platform:?} map uses {missing:?}, which the bundled fonts do not draw"
                );
            }
        }
    }

    fn relative_luminance(c: Color32) -> f32 {
        let channel = |v: u8| -> f32 {
            let s = v as f32 / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (la, lb) = (relative_luminance(a), relative_luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn tone_colors_stay_readable_in_every_theme() {
        let tones = [
            Tone::Neutral,
            Tone::Note,
            Tone::Nav,
            Tone::Edit,
            Tone::Track,
            Tone::Global,
            Tone::Cmd,
            Tone::Alt,
            Tone::Shift,
        ];
        for choice in crate::theme::THEMES {
            let p = crate::theme::preview(choice.id);
            for tone in tones {
                let t = tone_colors(tone, &p);
                assert!(
                    contrast(t.label, t.bg) >= 4.0,
                    "{} {tone:?}: label contrast {:.2}",
                    choice.id,
                    contrast(t.label, t.bg)
                );
                assert!(
                    contrast(t.sub, t.bg) >= 2.8,
                    "{} {tone:?}: sub-label contrast {:.2}",
                    choice.id,
                    contrast(t.sub, t.bg)
                );
                assert!(
                    contrast(t.label, p.card) >= 3.0,
                    "{} {tone:?}: card title contrast {:.2}",
                    choice.id,
                    contrast(t.label, p.card)
                );
            }
            let edit = tone_colors(Tone::Edit, &p).line;
            assert_ne!(
                edit,
                tone_colors(Tone::Nav, &p).line,
                "{} edit/nav",
                choice.id
            );
            assert_ne!(
                edit,
                tone_colors(Tone::Global, &p).line,
                "{} edit/global",
                choice.id
            );
        }
    }

    #[test]
    fn keyboard_map_renders_in_both_layouts() {
        let ctx = egui::Context::default();
        for platform in [Platform::Mac, Platform::Pc] {
            for width in [1300.0, 680.0] {
                let mut chosen = platform;
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 1000.0))),
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| show(ui, &mut chosen));
                    });
                });
                assert_eq!(chosen, platform);
            }
        }
    }
}
