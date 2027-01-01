#![allow(dead_code)]
//! Visual language for Daruma Rusty.
//!
//! The default palette follows the HTML app's Renoise-inspired charcoal and
//! warm orange look. Twelve Daruma palettes (eight dark, four light) are built
//! from nine seed colours with the same derivation rules as the HTML app, so
//! every panel, line and control keeps a readable role in every theme.

use crate::i18n::tr;
use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, Rect, Response, RichText, Sense,
    Stroke, StrokeKind, TextStyle, Ui, Vec2,
};
use std::sync::{OnceLock, RwLock, RwLockReadGuard};

#[derive(Clone, Copy)]
pub struct Palette {
    pub is_light: bool,
    pub bg: Color32,
    pub well: Color32,
    pub panel: Color32,
    pub panel_2: Color32,
    pub card: Color32,
    pub line: Color32,
    pub line_soft: Color32,
    pub text: Color32,
    pub text_2: Color32,
    pub dim: Color32,
    pub dim_2: Color32,
    pub dim_3: Color32,
    pub bright: Color32,
    pub accent: Color32,
    pub accent_bg: Color32,
    pub accent_line: Color32,
    pub accent_2: Color32,
    pub cyan: Color32,
    pub info_bg: Color32,
    pub info_line: Color32,
    pub yellow: Color32,
    pub green: Color32,
    pub purple: Color32,
    pub ok: Color32,
    pub ok_bg: Color32,
    pub ok_line: Color32,
    pub ok_text: Color32,
    pub mute_bg: Color32,
    pub mute_line: Color32,
    pub mute_text: Color32,
    pub solo_bg: Color32,
    pub solo_line: Color32,
    pub solo_text: Color32,
    pub btn: Color32,
    pub btn_hover: Color32,
    pub btn_line: Color32,
    pub btn_line_hover: Color32,
    pub input_bg: Color32,
    pub slider_track: Color32,
    pub sel_bg: Color32,
    pub sel_line: Color32,
    pub sel_text: Color32,
    pub pat_bg: Color32,
    pub pat_row4: Color32,
    pub pat_row16: Color32,
    pub pat_play_bg: Color32,
    pub pat_play_fg: Color32,
    pub pat_note: Color32,
    pub pat_off: Color32,
    pub pat_cut: Color32,
    pub pat_inst: Color32,
    pub pat_vol: Color32,
    pub pat_fx: Color32,
    pub pat_empty: Color32,
    pub pat_sel: Color32,
    pub pat_sel_line: Color32,
    pub pat_cursor: Color32,
    pub pat_cursor_bg: Color32,
    pub pat_grid: Color32,
    pub pat_sep: Color32,
    pub pat_num: Color32,
    pub pat_num4: Color32,
    pub roll_bg: Color32,
    pub roll_row4: Color32,
    pub roll_row16: Color32,
    pub roll_grid: Color32,
    pub list_row: Color32,
    pub card_hi: Color32,
}

pub struct ThemeChoice {
    pub id: &'static str,
    pub name: &'static str,
    pub light: bool,
}

/// Picker order: the original palette first, then the Daruma dark set and the
/// four washi-inspired light palettes.
pub const THEMES: &[ThemeChoice] = &[
    ThemeChoice { id: "default", name: "Default", light: false },
    ThemeChoice { id: "daruma-sumi", name: "Sumi", light: false },
    ThemeChoice { id: "daruma-koyo", name: "Koyo", light: false },
    ThemeChoice { id: "daruma-rin", name: "Rin", light: false },
    ThemeChoice { id: "daruma-matcha", name: "Matcha", light: false },
    ThemeChoice { id: "daruma-yoru", name: "Yoru", light: false },
    ThemeChoice { id: "daruma-ume", name: "Ume", light: false },
    ThemeChoice { id: "daruma-tide", name: "Tide", light: false },
    ThemeChoice { id: "daruma-carbon", name: "Carbon", light: false },
    ThemeChoice { id: "daruma-washi", name: "Washi", light: true },
    ThemeChoice { id: "daruma-sakura", name: "Sakura", light: true },
    ThemeChoice { id: "daruma-sora", name: "Sora", light: true },
    ThemeChoice { id: "daruma-kogane", name: "Kogane", light: true },
];

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8 };
    Color32::from_rgb(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()))
}

pub fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

fn luminance(c: Color32) -> f32 {
    let linear = |v: u8| -> f32 {
        let s = v as f32 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
}

fn ink_on(c: Color32) -> Color32 {
    let l = luminance(c);
    let black = (l + 0.05) / 0.05;
    let white = 1.05 / (l + 0.05);
    if black >= white {
        rgb(0x111111)
    } else {
        rgb(0xffffff)
    }
}

fn default_palette() -> Palette {
    let bg = rgb(0x161616);
    let well = rgb(0x1f1f1f);
    let panel = rgb(0x262626);
    let panel_2 = rgb(0x2f2f2f);
    let card = rgb(0x2c2c2c);
    let line = rgb(0x3a3a3a);
    let line_soft = rgb(0x303030);
    let text = rgb(0xd7d7d7);
    let text_2 = rgb(0xb8b8b8);
    let dim = rgb(0x999999);
    let dim_2 = rgb(0x6b6b6b);
    let bright = rgb(0xffffff);
    let accent = rgb(0xf16a32);
    let accent_bg = rgb(0x582f1e);
    let accent_line = rgb(0xc5592c);
    let cyan = rgb(0x42c1ea);
    let yellow = rgb(0xd4ce2a);
    let green = rgb(0x9ed68c);
    let purple = rgb(0xba68bb);
    let ok = rgb(0x2a905e);
    Palette {
        is_light: false,
        bg,
        well,
        panel,
        panel_2,
        card,
        line,
        line_soft,
        text,
        text_2,
        dim,
        dim_2,
        dim_3: rgb(0x505050),
        bright,
        accent,
        accent_bg,
        accent_line,
        accent_2: cyan,
        cyan,
        info_bg: rgb(0x234956),
        info_line: rgb(0x399fc0),
        yellow,
        green,
        purple,
        ok,
        ok_bg: rgb(0x1d412f),
        ok_line: rgb(0x277e53),
        ok_text: rgb(0x9fcdb7),
        mute_bg: rgb(0x4d2a1a),
        mute_line: rgb(0x9c4720),
        mute_text: rgb(0xddb09c),
        solo_bg: rgb(0x224651),
        solo_line: rgb(0x3ba7ca),
        solo_text: rgb(0xaae3f6),
        btn: rgb(0x343434),
        btn_hover: rgb(0x464646),
        btn_line: rgb(0x474747),
        btn_line_hover: rgb(0x666666),
        input_bg: mix(bg, panel, 0.45),
        slider_track: mix(panel, bg, 0.3),
        sel_bg: accent_bg,
        sel_line: accent_line,
        sel_text: bright,
        pat_bg: well,
        pat_row4: rgb(0x222222),
        pat_row16: rgb(0x2a2a2a),
        pat_play_bg: accent,
        pat_play_fg: rgb(0x20120c),
        pat_note: bright,
        pat_off: rgb(0xe05a4f),
        pat_cut: rgb(0xe05a4f),
        pat_inst: yellow,
        pat_vol: green,
        pat_fx: purple,
        pat_empty: rgb(0x4a4a4a),
        pat_sel: rgb(0x3a241a),
        pat_sel_line: accent_line,
        pat_cursor: accent,
        pat_cursor_bg: rgb(0x2c221e),
        pat_grid: rgb(0x2b2b2b),
        pat_sep: rgb(0x2b2b2b),
        pat_num: dim,
        pat_num4: text,
        roll_bg: rgb(0x161616),
        roll_row4: rgb(0x232323),
        roll_row16: rgb(0x2d2d2d),
        roll_grid: rgb(0x3a3a3a),
        list_row: rgb(0x222222),
        card_hi: mix(card, bright, 0.05),
    }
}

fn status_set(bg: Color32, color: Color32) -> (Color32, Color32, Color32) {
    let base = mix(bg, color, 0.24);
    let line = mix(color, bg, 0.38);
    let text = mix(ink_on(base), color, 0.3);
    (base, line, text)
}

fn daruma_palette(
    light: bool,
    bg: u32,
    panel: u32,
    well: u32,
    text: u32,
    dim: u32,
    accent: u32,
    accent2: u32,
    ok: u32,
    fx: u32,
) -> Palette {
    let dark = !light;
    let bg = rgb(bg);
    let panel = rgb(panel);
    let well = rgb(well);
    let text = rgb(text);
    let dimc = rgb(dim);
    let accent = rgb(accent);
    let accent2 = rgb(accent2);
    let ok = rgb(ok);
    let fx = rgb(fx);
    let black = rgb(0x000000);
    let white = rgb(0xffffff);

    let panel_2 = mix(panel, text, if dark { 0.06 } else { 0.04 });
    let line = mix(panel, text, if dark { 0.13 } else { 0.12 });
    let line_soft = mix(panel, text, if dark { 0.07 } else { 0.06 });
    let text_2 = mix(text, bg, 0.12);
    let dim_2 = mix(dimc, bg, if dark { 0.1 } else { 0.06 });
    let dim_3 = mix(dimc, bg, if dark { 0.38 } else { 0.2 });
    let bright = if dark { mix(text, white, 0.55) } else { mix(text, black, 0.35) };
    let accent_bg = mix(bg, accent, if dark { 0.1 } else { 0.08 });
    let accent_line = mix(accent, text, 0.18);
    let btn = mix(panel, text, if dark { 0.07 } else { 0.05 });
    let btn_hover = mix(panel, text, if dark { 0.14 } else { 0.1 });
    let btn_line = mix(panel, text, if dark { 0.12 } else { 0.1 });
    let btn_line_hover = mix(panel, text, if dark { 0.2 } else { 0.16 });
    let input_bg = mix(bg, panel, 0.45);
    let slider_track = mix(panel, bg, 0.3);
    let sel_bg = mix(bg, accent, if dark { 0.32 } else { 0.18 });
    let sel_line = mix(accent, bg, 0.2);
    let sel_text = ink_on(sel_bg);

    let status = |color: Color32, strength: f32| -> (Color32, Color32, Color32) {
        let base = mix(bg, color, strength);
        let line = mix(color, bg, 0.38);
        let text = mix(ink_on(base), color, 0.3);
        (base, line, text)
    };
    let ok_set = status(ok, if dark { 0.24 } else { 0.12 });
    let info_set = status(accent2, if dark { 0.22 } else { 0.1 });
    let mute_set = status(accent, if dark { 0.26 } else { 0.12 });
    let solo_set = status(accent2, if dark { 0.22 } else { 0.1 });

    let pat_bg = if dark { mix(bg, black, 0.16) } else { mix(bg, white, 0.3) };
    let pat = |color: Color32| -> Color32 {
        if dark {
            color
        } else {
            mix(color, text, 0.32)
        }
    };
    let pat_row4 = mix(pat_bg, text, if dark { 0.07 } else { 0.05 });
    let pat_row16 = mix(pat_bg, text, if dark { 0.12 } else { 0.09 });
    let pat_empty = mix(pat_bg, text, if dark { 0.16 } else { 0.22 });
    let pat_sel = mix(pat_bg, accent, if dark { 0.3 } else { 0.16 });
    let pat_sel_line = mix(accent, pat_bg, 0.2);
    let pat_cursor_bg = mix(pat_bg, accent, if dark { 0.2 } else { 0.12 });
    let pat_grid = mix(pat_bg, text, if dark { 0.12 } else { 0.14 });
    let pat_sep = mix(pat_bg, text, if dark { 0.07 } else { 0.05 });

    let card = mix(panel, panel_2, 0.65);
    Palette {
        is_light: light,
        bg,
        well,
        panel,
        panel_2,
        card,
        line,
        line_soft,
        text,
        text_2,
        dim: dimc,
        dim_2,
        dim_3,
        bright,
        accent,
        accent_bg,
        accent_line,
        accent_2: accent2,
        cyan: accent2,
        info_bg: info_set.0,
        info_line: info_set.1,
        yellow: accent2,
        green: ok,
        purple: fx,
        ok,
        ok_bg: ok_set.0,
        ok_line: ok_set.1,
        ok_text: ok_set.2,
        mute_bg: mute_set.0,
        mute_line: mute_set.1,
        mute_text: mute_set.2,
        solo_bg: solo_set.0,
        solo_line: solo_set.1,
        solo_text: solo_set.2,
        btn,
        btn_hover,
        btn_line,
        btn_line_hover,
        input_bg,
        slider_track,
        sel_bg,
        sel_line,
        sel_text,
        pat_bg,
        pat_row4,
        pat_row16,
        pat_play_bg: accent,
        pat_play_fg: ink_on(accent),
        pat_note: text,
        pat_off: dim_2,
        pat_cut: pat(accent),
        pat_inst: pat(accent2),
        pat_vol: pat(ok),
        pat_fx: pat(fx),
        pat_empty,
        pat_sel,
        pat_sel_line,
        pat_cursor: pat(accent),
        pat_cursor_bg,
        pat_grid,
        pat_sep,
        pat_num: dimc,
        pat_num4: bright,
        roll_bg: pat_bg,
        roll_row4: pat_row4,
        roll_row16: pat_row16,
        roll_grid: pat_grid,
        list_row: if dark { mix(panel, bg, 0.4) } else { mix(panel, bg, 0.45) },
        card_hi: mix(card, bright, 0.05),
    }
}

fn build_palette(id: &str) -> Palette {
    match id {
        "daruma-sumi" => daruma_palette(false, 0x131313, 0x1d1d1d, 0x181818, 0xe9e3d8, 0x9a9388, 0xe05a33, 0x5aa88a, 0x5aa88a, 0xb58ac9),
        "daruma-koyo" => daruma_palette(false, 0x1a130f, 0x241b15, 0x1f1712, 0xe9dcc9, 0x9b8a74, 0xd97a32, 0x97a95c, 0x7fa05c, 0xc76b83),
        "daruma-rin" => daruma_palette(false, 0x0e1320, 0x171d2c, 0x131a27, 0xdde4f2, 0x8793a8, 0x6f8fe8, 0xd9b25f, 0x5fa88b, 0xc77bb5),
        "daruma-matcha" => daruma_palette(false, 0x10140f, 0x1a2118, 0x151b13, 0xe0e8d5, 0x94a184, 0x8fbf6a, 0xc9a25e, 0x8fbf6a, 0x7fa6c9),
        "daruma-yoru" => daruma_palette(false, 0x080b14, 0x101728, 0x0c1220, 0xd8e4ff, 0x7f8ca6, 0x3fd0d4, 0xff6f9c, 0x4ed6a0, 0xb58aff),
        "daruma-ume" => daruma_palette(false, 0x1a1016, 0x261722, 0x20131c, 0xf0dce5, 0xa58a97, 0xe06a9a, 0xd9b25f, 0x8fbf9a, 0x8f9fe0),
        "daruma-tide" => daruma_palette(false, 0x081616, 0x0f2323, 0x0c1d1d, 0xd8ece8, 0x82a09b, 0x4fd1b5, 0xff8a5c, 0x4fd18a, 0xc79ae0),
        "daruma-carbon" => daruma_palette(false, 0x141414, 0x1f1f1f, 0x191919, 0xdedede, 0x8d8d8d, 0xff5d5d, 0x9aa7b8, 0x7fbf8f, 0xb58ac9),
        "daruma-washi" => daruma_palette(true, 0xf2ede3, 0xe7dfd1, 0xf7f3eb, 0x2a2621, 0x635b50, 0xa83a24, 0x315e7b, 0x3f7a5a, 0x7a4f8f),
        "daruma-sakura" => daruma_palette(true, 0xf7ecef, 0xefe0e5, 0xfbf4f6, 0x34252b, 0x6f555e, 0xa83f63, 0x426b7a, 0x4f8a6a, 0x7f5a9f),
        "daruma-sora" => daruma_palette(true, 0xeaf1f7, 0xdfe9f1, 0xf2f7fb, 0x1e2a33, 0x56656f, 0x286383, 0x954a1e, 0x3f7a5a, 0x7f5a9f),
        "daruma-kogane" => daruma_palette(true, 0xf6f0df, 0xece2c8, 0xfbf7ea, 0x332b1c, 0x6f6048, 0x855213, 0x41627b, 0x5f7a3f, 0x7f4f8a),
        _ => default_palette(),
    }
}

static CURRENT_ID: OnceLock<RwLock<String>> = OnceLock::new();
static PALETTE: OnceLock<RwLock<Palette>> = OnceLock::new();

fn id_slot() -> &'static RwLock<String> {
    CURRENT_ID.get_or_init(|| RwLock::new("default".into()))
}

fn palette_slot() -> &'static RwLock<Palette> {
    PALETTE.get_or_init(|| RwLock::new(default_palette()))
}

/// Read the active palette. Field access auto-derefs the short read guard, so
/// call sites write `pal().accent`.
pub fn pal() -> RwLockReadGuard<'static, Palette> {
    palette_slot().read().unwrap_or_else(|e| e.into_inner())
}

pub fn current_id() -> String {
    id_slot().read().map(|s| s.clone()).unwrap_or_else(|_| "default".into())
}

pub fn current_name() -> &'static str {
    let id = current_id();
    THEMES
        .iter()
        .find(|t| t.id == id)
        .map(|t| t.name)
        .unwrap_or("Default")
}

/// Palette data for a theme card in the picker, without changing the active
/// theme.
pub fn preview(id: &str) -> Palette {
    build_palette(id)
}

/// Switch the active palette. Unknown ids fall back to the default. The caller
/// rebuilds the egui style with [`install`] afterwards.
pub fn set_theme(id: &str) -> bool {
    let id = if THEMES.iter().any(|t| t.id == id) { id } else { "default" };
    if let Ok(mut slot) = id_slot().write() {
        *slot = id.to_string();
    }
    if let Ok(mut slot) = palette_slot().write() {
        *slot = build_palette(id);
    }
    id != "default"
}

const TRACK_COLORS: [Color32; 8] = [
    rgb(0xf16a32),
    rgb(0x42c1ea),
    rgb(0xd4ce2a),
    rgb(0x9ed68c),
    rgb(0xba68bb),
    rgb(0xe88b6a),
    rgb(0x5fd4b5),
    rgb(0xf0a84a),
];

pub fn track_color(track: usize) -> Color32 {
    let c = TRACK_COLORS[track % TRACK_COLORS.len()];
    let p = pal();
    if p.is_light {
        mix(c, p.text, 0.28)
    } else {
        c
    }
}

pub fn instrument_color(index: usize) -> Color32 {
    track_color((index * 3 + 1) % TRACK_COLORS.len())
}

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn prop(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn install(ctx: &egui::Context) {
    let c = *pal();
    let mut style = (*ctx.style()).clone();
    style.text_styles.insert(TextStyle::Heading, FontId::new(18.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Body, FontId::new(13.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Button, FontId::new(12.5, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Small, FontId::new(11.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Monospace, FontId::new(12.5, FontFamily::Monospace));
    style.spacing.item_spacing = egui::vec2(8.0, 5.0);
    style.spacing.button_padding = egui::vec2(9.0, 4.0);
    style.spacing.interact_size = egui::vec2(36.0, 24.0);
    style.spacing.slider_width = 120.0;
    style.spacing.combo_width = 130.0;
    style.spacing.indent = 14.0;
    // Thin scroll handles sleep as a narrow muted bar and widen on hover, so
    // overflowing panels and the pattern grid show where more content lives.
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.floating = true;
    style.spacing.scroll.floating_width = 4.0;
    style.spacing.scroll.floating_allocated_width = 4.0;
    style.spacing.scroll.handle_min_length = 24.0;
    style.spacing.scroll.dormant_background_opacity = 0.0;
    style.spacing.scroll.active_background_opacity = 0.20;
    style.spacing.scroll.interact_background_opacity = 0.45;
    style.spacing.scroll.dormant_handle_opacity = 0.30;
    style.spacing.scroll.active_handle_opacity = 0.62;
    style.spacing.scroll.interact_handle_opacity = 0.95;

    let mut visuals = if c.is_light { egui::Visuals::light() } else { egui::Visuals::dark() };
    let shadow_alpha = if c.is_light { 46 } else { 150 };
    visuals.override_text_color = Some(c.text);
    visuals.panel_fill = c.bg;
    visuals.window_fill = c.panel;
    visuals.window_stroke = Stroke::new(1.0_f32, c.line);
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.menu_corner_radius = CornerRadius::same(8);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, shadow_alpha),
    };
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, shadow_alpha.saturating_sub(10)),
    };
    visuals.extreme_bg_color = c.input_bg;
    visuals.faint_bg_color = c.panel;
    visuals.code_bg_color = c.well;
    visuals.hyperlink_color = c.cyan;
    visuals.warn_fg_color = c.accent;
    visuals.error_fg_color = if c.is_light { rgb(0xb3261e) } else { rgb(0xff7b6e) };
    visuals.selection.bg_fill = c.sel_bg;
    visuals.selection.stroke = Stroke::new(1.0_f32, c.sel_line);
    visuals.text_cursor.stroke = Stroke::new(2.0_f32, c.accent);

    let radius = CornerRadius::same(6);
    visuals.widgets.noninteractive.bg_fill = c.panel;
    visuals.widgets.noninteractive.weak_bg_fill = c.panel;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, c.line);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, c.text);
    visuals.widgets.noninteractive.corner_radius = radius;
    visuals.widgets.inactive.bg_fill = c.btn;
    visuals.widgets.inactive.weak_bg_fill = c.btn;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, c.btn_line);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, c.text);
    visuals.widgets.inactive.corner_radius = radius;
    visuals.widgets.hovered.bg_fill = c.btn_hover;
    visuals.widgets.hovered.weak_bg_fill = c.btn_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, c.btn_line_hover);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, c.bright);
    visuals.widgets.hovered.corner_radius = radius;
    visuals.widgets.active.bg_fill = c.accent_bg;
    visuals.widgets.active.weak_bg_fill = c.accent_bg;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, c.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, c.bright);
    visuals.widgets.active.corner_radius = radius;
    visuals.widgets.open.bg_fill = c.accent_bg;
    visuals.widgets.open.weak_bg_fill = c.accent_bg;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, c.accent_line);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, c.bright);
    visuals.widgets.open.corner_radius = radius;
    style.visuals = visuals;
    ctx.set_style(style);
}

pub fn card_frame() -> Frame {
    let c = pal();
    Frame::new()
        .fill(c.card)
        .stroke(Stroke::new(1.0_f32, c.line))
        .corner_radius(12)
        .inner_margin(Margin::same(10))
        .shadow(egui::epaint::Shadow {
            offset: [0, 2],
            blur: 10,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(0, 0, 0, if c.is_light { 14 } else { 64 }),
        })
}

pub fn well_frame() -> Frame {
    let c = pal();
    Frame::new()
        .fill(c.well)
        .stroke(Stroke::new(1.0_f32, c.line_soft))
        .corner_radius(8)
        .inner_margin(Margin::same(8))
}

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let width = ui.available_width();
    card_frame()
        .show(ui, |ui| {
            ui.set_width((width - 20.0).max(60.0));
            add(ui)
        })
        .inner
}

pub fn section(ui: &mut Ui, title: &str) {
    let title = tr(title);
    let accent = pal().accent;
    let dim = pal().dim;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(3.0, 12.0), Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::same(1), accent);
        ui.label(
            RichText::new(title.to_uppercase())
                .size(10.5)
                .strong()
                .color(dim)
                .extra_letter_spacing(0.8),
        );
    });
}

pub fn mini_label(ui: &mut Ui, text: &str) {
    let dim_2 = pal().dim_2;
    ui.label(RichText::new(tr(text)).size(10.5).color(dim_2));
}

fn styled_btn(ui: &mut Ui, label: &str, active: bool, enabled: bool) -> Response {
    let label = tr(label);
    let c = pal();
    let (fill, stroke, color) = if !enabled {
        (
            mix(c.btn, c.panel, 0.55),
            Stroke::new(1.0_f32, c.line_soft),
            c.dim_2,
        )
    } else if active {
        (c.accent_bg, Stroke::new(1.0_f32, c.accent), c.bright)
    } else {
        (c.btn, Stroke::new(1.0_f32, c.btn_line), c.text)
    };
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(label).size(12.0).color(color))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(6)
            .min_size(Vec2::new(26.0, 25.0)),
    )
}

pub fn btn(ui: &mut Ui, label: &str, active: bool) -> Response {
    styled_btn(ui, label, active, true)
}

/// A button that looks inactive and cannot be pressed when its action is not
/// available, so history, save and order controls show what they will do.
pub fn btn_enabled(ui: &mut Ui, label: &str, active: bool, enabled: bool) -> Response {
    styled_btn(ui, label, active, enabled)
}

/// The three picker windows have their own drawn marks, so each toolbar button
/// and menu entry can be recognised before its label is read. The shapes match
/// the 24-unit icons on the HTML pattern toolbar.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToolIcon {
    /// a 3:2 Lissajous figure: the chord wheel's own signature
    Chordomat,
    /// a spiral of keys with the outer key lit
    SnailKeys,
    /// a small piano: three white divisions and three filled black keys
    PianoKeys,
    /// a hexagon with six alternating filled and hollow pulse nodes
    PolyMetatron,
}

/// Sample points in the 24-unit icon box, shared by painting and the HTML
/// parity test so the toolbar marks cannot drift apart.
fn chordomat_curve() -> Vec<(f32, f32)> {
    (0..=60)
        .map(|i| {
            let t = i as f32 / 60.0 * std::f32::consts::TAU;
            (
                12.0 + (3.0 * t).sin() * 8.8,
                12.0 + (2.0 * t).sin() * 8.8,
            )
        })
        .collect()
}

fn snail_keys_curve() -> Vec<(f32, f32)> {
    (0..=60)
        .map(|i| {
            let u = i as f32 / 60.0;
            let r = 1.5 + 7.6 * u;
            let a = -std::f32::consts::FRAC_PI_2 + u * std::f32::consts::TAU * 2.2;
            (12.0 + a.cos() * r, 12.0 + a.sin() * r)
        })
        .collect()
}

fn poly_metatron_vertices() -> Vec<(f32, f32)> {
    (0..6)
        .map(|i| {
            let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::FRAC_PI_3;
            (12.0 + a.cos() * 8.0, 12.0 + a.sin() * 8.0)
        })
        .collect()
}

/// Paint a 24-unit icon at `center`, scaled to `size`.
pub fn paint_tool_icon(
    p: &egui::Painter,
    center: egui::Pos2,
    size: f32,
    icon: ToolIcon,
    color: Color32,
    bg: Color32,
) {
    let s = size / 24.0;
    let at = |(x, y): (f32, f32)| egui::pos2(center.x + (x - 12.0) * s, center.y + (y - 12.0) * s);
    let stroke = Stroke::new((1.5 * s).max(1.0), color);
    match icon {
        ToolIcon::Chordomat => {
            let pts: Vec<_> = chordomat_curve().into_iter().map(at).collect();
            p.add(egui::Shape::line(pts, stroke));
        }
        ToolIcon::SnailKeys => {
            let pts: Vec<_> = snail_keys_curve().into_iter().map(at).collect();
            if let (Some(first), Some(last)) = (pts.first(), pts.last()) {
                let first = *first;
                let last = *last;
                p.add(egui::Shape::line(pts, stroke));
                p.circle_filled(first, 1.1 * s, color);
                p.circle_filled(last, 1.9 * s, color);
            }
        }
        ToolIcon::PianoKeys => {
            let body = egui::Rect::from_min_max(at((3.0, 5.0)), at((21.0, 19.0)));
            p.rect_stroke(
                body,
                egui::CornerRadius::same((1.5 * s).round() as u8),
                stroke,
                egui::StrokeKind::Inside,
            );
            for x in [7.5, 12.0, 16.5] {
                p.line_segment([at((x, 5.0)), at((x, 19.0))], stroke);
            }
            for (x0, x1) in [(6.0, 9.0), (10.5, 13.5), (15.0, 18.0)] {
                let key = egui::Rect::from_min_max(at((x0, 5.0)), at((x1, 11.0)));
                p.rect_filled(key, egui::CornerRadius::ZERO, color);
            }
        }
        ToolIcon::PolyMetatron => {
            let pts: Vec<_> = poly_metatron_vertices().into_iter().map(at).collect();
            let mut edges = pts.clone();
            edges.push(pts[0]);
            p.add(egui::Shape::line(edges, stroke));
            for (i, pos) in pts.into_iter().enumerate() {
                if i % 2 == 0 {
                    p.circle_filled(pos, 2.0 * s, color);
                } else {
                    p.circle_filled(pos, 1.75 * s, bg);
                    p.circle_stroke(pos, 1.75 * s, stroke);
                }
            }
        }
    }
}

/// A toolbar button with a drawn icon and its label, styled like `btn`.
pub fn tool_icon_button(
    ui: &mut Ui,
    icon: ToolIcon,
    label: &str,
    active: bool,
    tooltip: &str,
) -> Response {
    let label = tr(label);
    tool_icon_button_impl(ui, icon, Some(&label), &label, active, tooltip)
}

/// A toolbar button with only its drawn icon. The name is the window title,
/// and the tooltip keeps the action text; picker window buttons use this.
pub fn tool_icon_only_button(
    ui: &mut Ui,
    icon: ToolIcon,
    name: &str,
    active: bool,
    tooltip: &str,
) -> Response {
    let name = tr(name);
    tool_icon_button_impl(ui, icon, None, &name, active, tooltip)
}

fn tool_icon_button_impl(
    ui: &mut Ui,
    icon: ToolIcon,
    label: Option<&str>,
    name: &str,
    active: bool,
    tooltip: &str,
) -> Response {
    let c = pal();
    let color = if active { c.bright } else { c.text };
    let galley = label.map(|text| {
        ui.painter()
            .layout_no_wrap(text.to_string(), FontId::proportional(12.0), color)
    });
    let pad = 6.0;
    let icon_size = 16.0;
    let gap = 5.0;
    let text_w = galley
        .as_ref()
        .map(|g| gap + g.size().x)
        .unwrap_or(0.0);
    let width = (pad * 2.0 + icon_size + text_w).max(28.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 25.0), Sense::click());
    let hovered = resp.hovered();
    let fill = if active {
        c.accent_bg
    } else if hovered {
        c.btn_hover
    } else {
        c.btn
    };
    let stroke = if active {
        Stroke::new(1.0_f32, c.accent)
    } else if hovered {
        Stroke::new(1.0_f32, c.btn_line_hover)
    } else {
        Stroke::new(1.0_f32, c.btn_line)
    };
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(6), fill);
    p.rect_stroke(rect, CornerRadius::same(6), stroke, StrokeKind::Inside);
    let icon_x = if galley.is_some() {
        rect.left() + pad + icon_size * 0.5
    } else {
        rect.center().x
    };
    paint_tool_icon(
        p,
        egui::pos2(icon_x, rect.center().y),
        icon_size,
        icon,
        if active { c.accent } else { color },
        fill,
    );
    if let Some(galley) = galley {
        p.galley(
            egui::pos2(rect.left() + pad + icon_size + gap, rect.center().y - galley.size().y * 0.5),
            galley,
            color,
        );
    }
    let resp = resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip);
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), name.to_string())
    });
    resp
}

pub fn primary_btn(ui: &mut Ui, label: &str, active: bool) -> Response {
    let label = tr(label);
    let c = pal();
    let (fill, stroke) = if active {
        (c.accent, Stroke::new(1.0_f32, mix(c.accent, c.bright, 0.25)))
    } else {
        (c.accent_bg, Stroke::new(1.0_f32, c.accent_line))
    };
    let color = if active { ink_on(c.accent) } else { c.accent };
    ui.add(
        egui::Button::new(RichText::new(label).size(12.5).strong().color(color))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(7)
            .min_size(Vec2::new(44.0, 28.0)),
    )
}

pub fn tab(ui: &mut Ui, label: &str, active: bool) -> Response {
    let label = tr(label);
    let c = pal();
    let fill = if active { c.panel_2 } else { Color32::TRANSPARENT };
    let color = if active { c.bright } else { c.dim };
    let resp = ui.add(
        egui::Button::new(RichText::new(label).size(12.5).strong().color(color))
            .fill(fill)
            .stroke(if active {
                Stroke::new(1.0_f32, c.line)
            } else {
                Stroke::NONE
            })
            .corner_radius(7)
            .min_size(Vec2::new(36.0, 28.0)),
    );
    if active {
        let rect = resp.rect;
        ui.painter().rect_filled(
            Rect::from_min_size(
                egui::pos2(rect.left() + 8.0, rect.bottom() - 2.0),
                Vec2::new((rect.width() - 16.0).max(4.0), 2.0),
            ),
            CornerRadius::same(1),
            c.accent,
        );
    }
    resp
}

/// Direction of the painted chevron on a fold control.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FoldDir {
    Down,
    Left,
    Right,
}

/// Paint a small chevron centered at `center`.
pub fn paint_fold_chevron(p: &egui::Painter, center: egui::Pos2, dir: FoldDir, color: Color32) {
    let r = 3.6;
    let stroke = Stroke::new(1.6_f32, color);
    let (a, tip, b) = match dir {
        FoldDir::Down => (
            egui::pos2(center.x - r, center.y - r * 0.5),
            egui::pos2(center.x, center.y + r * 0.5),
            egui::pos2(center.x + r, center.y - r * 0.5),
        ),
        FoldDir::Right => (
            egui::pos2(center.x - r * 0.5, center.y - r),
            egui::pos2(center.x + r * 0.5, center.y),
            egui::pos2(center.x - r * 0.5, center.y + r),
        ),
        FoldDir::Left => (
            egui::pos2(center.x + r * 0.5, center.y - r),
            egui::pos2(center.x - r * 0.5, center.y),
            egui::pos2(center.x + r * 0.5, center.y + r),
        ),
    };
    p.line_segment([a, tip], stroke);
    p.line_segment([tip, b], stroke);
}

/// A non-clickable chevron glyph that keeps its 18×18 space inside a row.
pub fn fold_icon(ui: &mut Ui, dir: FoldDir, color: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
    paint_fold_chevron(ui.painter(), rect.center(), dir, color);
    resp
}

/// A small square chevron button that folds or restores a panel.
pub fn fold_button(ui: &mut Ui, dir: FoldDir, tooltip: &str) -> Response {
    let c = pal();
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
    let active = resp.hovered() || resp.is_pointer_button_down_on();
    let p = ui.painter();
    if resp.is_pointer_button_down_on() {
        p.rect_filled(rect, CornerRadius::same(4), c.accent_bg);
    } else if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(4), c.panel_2);
    }
    paint_fold_chevron(
        p,
        rect.center(),
        dir,
        if active { c.bright } else { c.dim },
    );
    resp.on_hover_text(tooltip)
}

/// Draw a short label stacked one character per line for a folded side rail.
pub fn paint_stacked_label(
    p: &egui::Painter,
    x: f32,
    top: f32,
    text: &str,
    size: f32,
    color: Color32,
) -> f32 {
    let font = FontId::new(size, FontFamily::Proportional);
    let mut y = top;
    for ch in text.chars() {
        if ch == ' ' {
            y += size * 0.6;
            continue;
        }
        p.text(
            egui::pos2(x, y + size * 0.5),
            egui::Align2::CENTER_CENTER,
            ch.to_string(),
            font.clone(),
            color,
        );
        y += size * 1.15;
    }
    y
}

pub fn badge(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) -> Response {
    let text = tr(text);
    Frame::new()
        .fill(bg)
        .corner_radius(9)
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.0).strong().color(fg));
        })
        .response
}

pub fn pill_button(ui: &mut Ui, text: &str, active: bool, color: Color32) -> Response {
    let text = tr(text);
    let c = pal();
    let (fill, stroke, fg) = if active {
        (color.gamma_multiply(0.32), Stroke::new(1.0_f32, color), c.bright)
    } else {
        (
            Color32::from_rgba_unmultiplied(255, 255, 255, if c.is_light { 0 } else { 8 }),
            Stroke::new(1.0_f32, c.line),
            c.dim,
        )
    };
    ui.add(
        egui::Button::new(RichText::new(text).size(11.0).strong().color(fg))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(10)
            .min_size(Vec2::new(26.0, 22.0)),
    )
}

/// A small horizontal or vertical segmented level meter.
pub fn meter(ui: &mut Ui, width: f32, height: f32, level: f32, vertical: bool, color: Color32) {
    let c = pal();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(2), c.bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(2),
        Stroke::new(1.0_f32, c.line_soft),
        StrokeKind::Inside,
    );
    let level = level.clamp(0.0, 1.0);
    let segments = if vertical {
        // Scale with height so tall mixer strips keep the same segment size.
        ((height / 11.0).round() as usize).clamp(12, 48)
    } else {
        24
    };
    let gap = 1.5;
    let seg_len = if vertical {
        (height - 4.0 - gap * (segments as f32 - 1.0)) / segments as f32
    } else {
        (width - 4.0 - gap * (segments as f32 - 1.0)) / segments as f32
    };
    let lit = (level * segments as f32).round() as usize;
    for i in 0..segments {
        if i >= lit {
            break;
        }
        let t = i as f32 / (segments as f32 - 1.0).max(1.0);
        let seg_color = if t > 0.86 {
            c.accent
        } else if t > 0.68 {
            c.yellow
        } else {
            color
        };
        let r = if vertical {
            let y = rect.bottom() - 2.0 - seg_len - i as f32 * (seg_len + gap);
            Rect::from_min_size(
                egui::pos2(rect.left() + 2.0, y),
                Vec2::new((width - 4.0).max(2.0), seg_len),
            )
        } else {
            let x = rect.left() + 2.0 + i as f32 * (seg_len + gap);
            Rect::from_min_size(
                egui::pos2(x, rect.top() + 2.0),
                Vec2::new(seg_len, (height - 4.0).max(2.0)),
            )
        };
        p.rect_filled(r, CornerRadius::same(1), seg_color);
    }
}

pub fn divider(ui: &mut Ui) {
    let line_soft = pal().line_soft;
    ui.add_space(2.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, line_soft);
    ui.add_space(2.0);
}

pub fn empty_state(ui: &mut Ui, title: &str, body: &str) {
    let title = tr(title);
    let body = tr(body);
    let c = pal();
    ui.vertical_centered(|ui| {
        ui.add_space(18.0);
        ui.label(RichText::new(title).size(14.0).strong().color(c.text_2));
        ui.add_space(2.0);
        ui.label(RichText::new(body).size(11.5).color(c.dim));
        ui.add_space(18.0);
    });
}

/// Paint a vertical two-colour gradient into `rect`.
pub fn vertical_gradient(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_builds_a_complete_palette() {
        assert_eq!(THEMES.len(), 13);
        let mut ids = std::collections::HashSet::new();
        for t in THEMES {
            assert!(ids.insert(t.id), "duplicate theme id {}", t.id);
            let p = preview(t.id);
            assert_eq!(p.is_light, t.light, "{}: mode", t.id);
            assert_ne!(p.bg, p.panel, "{}: background and panel must differ", t.id);
            assert_ne!(p.text, p.bg, "{}: text must contrast with the background", t.id);
            assert_ne!(p.accent, p.accent_bg, "{}: accent and its tint must differ", t.id);
            assert_eq!(p.pat_play_bg, p.accent);
            assert_ne!(p.pat_play_fg, p.accent);
            assert_ne!(p.pat_bg, p.pat_row4, "{}: pattern row shades", t.id);
        }
        assert!(!preview("default").is_light);
        assert!(preview("daruma-washi").is_light);
        assert!(!preview("unknown-theme-id").is_light);
    }

    /// Path points from one toolbar button's inline SVG in the HTML app.
    fn html_icon_points(html: &str, id: &str) -> Vec<(f32, f32)> {
        let start = html.find(&format!("id=\"{id}\"")).expect("button id");
        let rest = &html[start..];
        let block = &rest[..rest.find("</button>").expect("button end")];
        let d = block.find("<path d=\"").expect("icon path") + 9;
        let d = &block[d..d + block[d..].find('"').expect("path end")];
        let mut pts = Vec::new();
        for part in d.split(['M', 'L', 'Z']) {
            let nums: Vec<f32> = part
                .split_whitespace()
                .filter_map(|n| n.parse().ok())
                .collect();
            if nums.len() == 2 {
                pts.push((nums[0], nums[1]));
            }
        }
        pts
    }

    #[test]
    fn tool_icons_match_the_html_toolbar_svg() {
        let html = include_str!("../../index.html");
        let check = |id: &str, expected: Vec<(f32, f32)>, tolerance: f32| {
            let got = html_icon_points(html, id);
            assert_eq!(got.len(), expected.len(), "{id}: point count");
            for (i, (a, b)) in got.iter().zip(expected.iter()).enumerate() {
                assert!(
                    (a.0 - b.0).abs() <= tolerance && (a.1 - b.1).abs() <= tolerance,
                    "{id} point {i}: HTML ({}, {}) vs native ({}, {})",
                    a.0, a.1, b.0, b.1
                );
            }
        };
        // The SVG paths round each coordinate to one decimal place.
        check("btn-chord", chordomat_curve(), 0.06);
        check("btn-spiral", snail_keys_curve(), 0.06);
        check("btn-generate", poly_metatron_vertices(), 0.02);
        // Picker window buttons carry only their icon; their names are on the
        // windows and in the aria labels.
        for (id, name) in [("btn-chord", "Chordomat"), ("btn-spiral", "Snail Keys"), ("btn-piano", "Piano Keys")] {
            let start = html.find(&format!("id=\"{id}\"")).expect("button id");
            let rest = &html[start..];
            let block = &rest[..rest.find("</button>").expect("button end")];
            assert!(!block.contains("tb-label"), "{id} still shows a text label");
            assert!(block.contains(&format!("aria-label=\"{name}\"")), "{id} lacks its name");
        }
    }
}
