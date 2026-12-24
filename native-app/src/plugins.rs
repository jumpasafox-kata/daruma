//! Plugin hosting for Daruma Native.
//!
//! The audio host (`edo-host`) hosts the plugins; this module is the app side:
//! the unified browser over the host's scan (AU, CLAP, VST3, VST2 and LADSPA), the
//! parameter sheet for a plugin's own knobs, and the bookkeeping that keeps
//! the host's instrument assignment and insert slots in step with the song.
//!
//! Request and reply messages travel over the same WebSocket the transport
//! uses. Replies are drained by the UI thread each frame; nothing here blocks.

use crate::app::HostLink;
use crate::i18n::tr;
use crate::model::Project;
use crate::theme::*;
use eframe::egui::{self, RichText};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// How many hosted effects one instrument's chain can hold, matching the
/// host engine.
pub(crate) const MAX_INSERT_PLUGINS: usize = 4;
/// The host keys insert editors and parameter lists above this base.
const INSERT_EDITOR_BASE: u64 = 1000;

pub(crate) fn next_req() -> u64 {
    static SEQ: AtomicU64 = AtomicU64::new(1);
    SEQ.fetch_add(1, Ordering::Relaxed)
}

/// The editor / parameter-list key the host uses for an instrument's plugin
/// or one of its insert slots.
pub(crate) fn editor_key(inst: usize, fx: Option<usize>) -> u64 {
    match fx {
        Some(slot) => INSERT_EDITOR_BASE + (inst * MAX_INSERT_PLUGINS + slot.min(MAX_INSERT_PLUGINS - 1)) as u64,
        None => inst as u64,
    }
}

/* -------------------------------------------------------------- scanned DTO */

/// One scanned plugin, as the host's `plugins` reply describes it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PluginInfo {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) format: String,
    pub(crate) vendor: String,
    pub(crate) effect: bool,
    pub(crate) editor_unsafe: bool,
}

impl PluginInfo {
    pub(crate) fn from_value(v: &Value) -> PluginInfo {
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        PluginInfo {
            id: s("id"),
            name: s("name"),
            format: s("format"),
            vendor: s("vendor"),
            effect: v.get("effect").and_then(|x| x.as_bool()).unwrap_or(false),
            editor_unsafe: v.get("editor_unsafe").and_then(|x| x.as_bool()).unwrap_or(false),
        }
    }

    /// The short format badge: AU, CLAP, VST3, VST2 or LADSPA.
    pub(crate) fn format_group(&self) -> &'static str {
        if self.format.starts_with("VST3") {
            "VST3"
        } else if self.format.starts_with("VST2") {
            "VST2"
        } else if self.format == "AU" {
            "AU"
        } else if self.format.eq_ignore_ascii_case("CLAP") {
            "CLAP"
        } else if self.format.eq_ignore_ascii_case("LADSPA") {
            "LADSPA"
        } else {
            "Other"
        }
    }
}

/* ------------------------------------------------------------ browser state */

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PickMode {
    Instrument,
    Effect,
}

/// State of the unified plugin browser window.
pub(crate) struct PluginBrowser {
    pub(crate) open: bool,
    pub(crate) mode: PickMode,
    pub(crate) target_inst: usize,
    pub(crate) filter: String,
    /// Empty for all formats, else AU, CLAP, VST3, VST2 or LADSPA.
    pub(crate) format: String,
    pub(crate) plugins: Vec<PluginInfo>,
    pub(crate) selected: Option<usize>,
    pub(crate) scanning: bool,
    pub(crate) scanned_once: bool,
    scan_deadline: Option<Instant>,
    offline_check: Option<Instant>,
    pub(crate) message: String,
}

impl Default for PluginBrowser {
    fn default() -> Self {
        PluginBrowser {
            open: false,
            mode: PickMode::Instrument,
            target_inst: 0,
            filter: String::new(),
            format: String::new(),
            plugins: Vec::new(),
            selected: None,
            scanning: false,
            scanned_once: false,
            scan_deadline: None,
            offline_check: None,
            message: "Open the browser to scan AU, CLAP, VST3, VST2 and LADSPA plugins.".into(),
        }
    }
}

pub(crate) struct BrowserPick {
    pub(crate) mode: PickMode,
    pub(crate) plugin: PluginInfo,
}

impl PluginBrowser {
    /// Open the browser for the selected instrument or for its effect chain and
    /// ask the host for its plugin list.
    pub(crate) fn open(&mut self, host: &HostLink, mode: PickMode, inst: usize) {
        self.open = true;
        self.mode = mode;
        self.target_inst = inst;
        self.filter.clear();
        self.format.clear();
        self.selected = None;
        // Show the last list at once when there is one; refresh it when the
        // host answers.
        self.start_scan(host);
    }

    pub(crate) fn start_scan(&mut self, host: &HostLink) {
        host.connect();
        host.send(vec![json!({"t": "scan"})]);
        self.scanning = true;
        self.scanned_once = true;
        self.scan_deadline = Some(Instant::now() + Duration::from_secs(30));
        self.offline_check = Some(Instant::now() + Duration::from_millis(1200));
        self.message = "Scanning AU, CLAP, VST3, VST2 and LADSPA plugins…".into();
    }

    /// Collect a finished scan or give up after the timeout.
    pub(crate) fn tick(&mut self, host_online: bool) {
        if !self.scanning {
            return;
        }
        let now = Instant::now();
        if !host_online && self.offline_check.is_some_and(|t| now >= t) {
            self.scanning = false;
            self.scan_deadline = None;
            self.offline_check = None;
            self.message =
                "The audio host is offline — start edo-host (bun run host), then press Rescan."
                    .into();
            return;
        }
        if self.scan_deadline.is_some_and(|d| now >= d) {
            self.scanning = false;
            self.scan_deadline = None;
            self.offline_check = None;
            self.message =
                "The plugin scan did not answer — is edo-host running? Press Rescan when it is."
                    .into();
        }
    }

    /// Fill the list from a `{"t":"plugins"}` reply.
    pub(crate) fn got_plugins(&mut self, list: Vec<PluginInfo>) {
        let count = list.len();
        self.plugins = list;
        self.scanning = false;
        self.scan_deadline = None;
        self.offline_check = None;
        self.scanned_once = true;
        if self.selected.is_some_and(|i| i >= self.plugins.len()) {
            self.selected = None;
        }
        if count == 0 {
            self.message = "The host found no plugins on this machine.".into();
            return;
        }
        let n = |f: &str| self.plugins.iter().filter(|p| p.format_group() == f).count();
        self.message = format!(
            "Found {count} plugins · {} AU · {} CLAP · {} VST3 · {} VST2 · {} LADSPA",
            n("AU"),
            n("CLAP"),
            n("VST3"),
            n("VST2"),
            n("LADSPA")
        );
    }

    /// The indices of the rows the current mode and filters allow, and the
    /// total the scan found that the mode can offer.
    fn visible(&self) -> (Vec<usize>, usize) {
        let needle = self.filter.trim().to_lowercase();
        let offerable = self.plugins.iter().filter(|p| self.offerable(p)).count();
        let rows = self
            .plugins
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                if !self.offerable(p) {
                    return false;
                }
                if !self.format.is_empty() && p.format_group() != self.format {
                    return false;
                }
                if needle.is_empty() {
                    return true;
                }
                format!("{} {} {}", p.name, p.vendor, p.format)
                    .to_lowercase()
                    .contains(&needle)
            })
            .map(|(i, _)| i)
            .collect();
        (rows, offerable)
    }

    fn offerable(&self, p: &PluginInfo) -> bool {
        if p.editor_unsafe || p.id.is_empty() {
            return false;
        }
        match self.mode {
            PickMode::Effect => p.effect,
            PickMode::Instrument => !p.effect,
        }
    }

    /// Draw the browser window. Returns a pick when the player confirms a row.
    pub(crate) fn show(
        &mut self,
        ctx: &egui::Context,
        host: &HostLink,
        host_online: bool,
        current: Option<&str>,
    ) -> Option<BrowserPick> {
        if !self.open {
            return None;
        }
        let mut open = true;
        let mut pick: Option<usize> = None;
        let mode = self.mode;
        let inst = self.target_inst;
        let title = match mode {
            PickMode::Instrument => tr("Plugins"),
            PickMode::Effect => tr("Plugins"),
        };
        egui::Window::new(title)
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(700.0)
            .default_height(560.0)
            .min_width(560.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_min_width(660.0);
                let target = match mode {
                    PickMode::Instrument => format!("{} · inst {:02X}", tr("For instrument"), inst),
                    PickMode::Effect => format!("{} · inst {:02X}", tr("For effect chain of"), inst),
                };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(target).size(12.0).strong().color(pal().accent));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(tr("Rescan")).clicked() {
                            self.start_scan(host);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    if self.scanning {
                        ui.spinner();
                    }
                    ui.label(RichText::new(&self.message).size(10.5).color(pal().dim));
                });
                if !host_online && !self.scanning {
                    ui.label(
                        RichText::new("Start edo-host (`bun run host`) to scan and host plugins.")
                            .size(10.5)
                            .color(pal().yellow),
                    );
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr("Filter")).size(11.0).color(pal().dim));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.filter)
                            .hint_text("name, maker or format")
                            .desired_width(240.0),
                    );
                    egui::ComboBox::from_id_salt("plugin_format")
                        .selected_text(if self.format.is_empty() {
                            "All formats"
                        } else {
                            self.format.as_str()
                        })
                        .width(120.0)
                        .show_ui(ui, |ui| {
                            for f in ["", "AU", "CLAP", "VST3", "VST2", "LADSPA"] {
                                let label = if f.is_empty() { "All formats" } else { f };
                                if ui.selectable_label(self.format == f, label).clicked() {
                                    self.format = f.to_string();
                                }
                            }
                        });
                    if !self.filter.is_empty() && ui.button("x").on_hover_text("Clear filter").clicked() {
                        self.filter.clear();
                    }
                });
                ui.add_space(4.0);

                let (rows, offerable) = self.visible();
                // Keep the selection on a visible row.
                if self.selected.is_some_and(|i| !rows.contains(&i)) {
                    self.selected = None;
                }
                if self.selected.is_none() {
                    self.selected = rows.first().copied();
                }

                let list_h = 250.0;
                egui::Frame::new()
                    .fill(pal().pat_bg)
                    .stroke(egui::Stroke::new(1.0_f32, pal().line))
                    .corner_radius(egui::CornerRadius::same(4))
                    .inner_margin(egui::Margin::same(3))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("plugin_browser_list")
                            .max_height(list_h)
                            .min_scrolled_height(list_h)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if rows.is_empty() {
                                    let msg = if self.scanning {
                                        "Scanning plugins…"
                                    } else if !host_online {
                                        "The audio host is not reachable — start it with `bun run host`, then press Rescan."
                                    } else if offerable == 0 {
                                        match mode {
                                            PickMode::Effect => "No effect plugins found on this machine.",
                                            PickMode::Instrument => "No instrument plugins found on this machine.",
                                        }
                                    } else {
                                        "No plugin matches that filter."
                                    };
                                    ui.add_space(10.0);
                                    ui.horizontal(|ui| {
                                        ui.add_space(8.0);
                                        ui.label(RichText::new(msg).size(11.5).color(pal().dim));
                                    });
                                    ui.add_space(10.0);
                                }
                                for &i in &rows {
                                    let p = &self.plugins[i];
                                    let chosen = self.selected == Some(i);
                                    let is_current = current.is_some_and(|c| c == p.id);
                                    let meta = [p.vendor.as_str(), p.format.as_str()]
                                        .into_iter()
                                        .filter(|s| !s.is_empty())
                                        .collect::<Vec<_>>()
                                        .join(" · ");
                                    let text = format!("{}    {}", p.name, meta);
                                    let resp = ui.selectable_label(chosen, RichText::new(text).size(12.0));
                                    if is_current {
                                        ui.painter().text(
                                            resp.rect.right_top() + egui::vec2(-8.0, 6.0),
                                            egui::Align2::RIGHT_TOP,
                                            "loaded",
                                            egui::FontId::proportional(9.5),
                                            pal().ok_text,
                                        );
                                    }
                                    if resp.clicked() {
                                        self.selected = Some(i);
                                    }
                                    if resp.double_clicked() {
                                        pick = Some(i);
                                    }
                                }
                            });
                    });

                ui.add_space(4.0);
                if let Some(p) = self.selected.and_then(|i| self.plugins.get(i)) {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&p.name).size(13.0).strong().color(pal().bright));
                        badge(ui, p.format_group(), pal().accent, pal().accent_bg);
                        badge(
                            ui,
                            if p.effect { "EFFECT" } else { "INSTRUMENT" },
                            if p.effect { pal().cyan } else { pal().ok_text },
                            if p.effect { pal().info_bg } else { pal().ok_bg },
                        );
                    });
                    if !p.vendor.is_empty() {
                        ui.label(RichText::new(format!("Maker: {}", p.vendor)).size(10.5).color(pal().dim));
                    }
                    ui.label(RichText::new(&p.id).monospace().size(10.0).color(pal().dim_2));
                    let how = match mode {
                        PickMode::Instrument => "The plugin renders this instrument. Its own window and parameter sheet stay reachable from the Sound tab.",
                        PickMode::Effect => "The effect runs on this instrument's audio, ahead of the built-in filters. Up to four hosted effects fit in one chain.",
                    };
                    ui.label(RichText::new(how).size(10.5).color(pal().dim));
                } else {
                    ui.label(RichText::new("Select a plugin to see its details.").size(11.0).color(pal().dim));
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let count = format!("{} of {} plugins", rows.len(), offerable);
                    let can = self.selected.is_some_and(|i| self.visible().0.contains(&i));
                    let label = match mode {
                        PickMode::Instrument => "Use for instrument",
                        PickMode::Effect => "Add to FX chain",
                    };
                    let primary = primary_btn(ui, label, false);
                    if primary.clicked() && can {
                        if let Some(i) = self.selected {
                            pick = Some(i);
                        }
                    }
                    if ui.input(|i| i.key_pressed(egui::Key::Enter)) && can {
                        if let Some(i) = self.selected {
                            pick = Some(i);
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(count).size(10.5).color(pal().dim));
                    });
                });
            });
        if !open {
            self.open = false;
        }
        match pick {
            Some(i) => self.plugins.get(i).cloned().map(|plugin| {
                self.open = false;
                BrowserPick { mode, plugin }
            }),
            None => None,
        }
    }
}

/* ------------------------------------------------------------ param sheet */

/// One parameter of a hosted plugin, as the host reports it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PluginParam {
    pub(crate) id: u32,
    pub(crate) name: String,
    pub(crate) min: f32,
    pub(crate) max: f32,
    pub(crate) value: f32,
    pub(crate) writable: bool,
    pub(crate) stepped: bool,
}

impl PluginParam {
    pub(crate) fn from_value(v: &Value) -> PluginParam {
        let f = |k: &str, d: f32| {
            v.get(k)
                .and_then(|x| x.as_f64())
                .filter(|x| x.is_finite())
                .map(|x| x as f32)
                .unwrap_or(d)
        };
        PluginParam {
            id: v.get("id").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
            name: v.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            min: f("min", 0.0),
            max: f("max", 1.0),
            value: f("value", 0.0),
            writable: v.get("writable").and_then(|x| x.as_bool()).unwrap_or(true),
            stepped: v.get("stepped").and_then(|x| x.as_bool()).unwrap_or(false),
        }
    }
}

/// How a plugin's values read in the sheet: whole numbers for stepped
/// controls, then more decimals as the range narrows.
pub(crate) fn param_value_text(v: f32, min: f32, max: f32, stepped: bool) -> String {
    if stepped {
        return format!("{:.0}", v);
    }
    let span = (max - min).abs();
    if span >= 100.0 {
        format!("{:.0}", v)
    } else if span >= 10.0 {
        format!("{:.2}", v)
    } else if span >= 1.0 {
        format!("{:.3}", v)
    } else {
        format!("{:.4}", v)
    }
}

struct PendingParam {
    value: f32,
    due: Instant,
}

/// State of the parameter sheet window.
pub(crate) struct ParamSheet {
    pub(crate) open: bool,
    pub(crate) inst: usize,
    pub(crate) fx: Option<usize>,
    pub(crate) key: u64,
    pub(crate) title: String,
    pub(crate) params: Vec<PluginParam>,
    pub(crate) search: String,
    pub(crate) loading: bool,
    pub(crate) message: String,
    pending: HashMap<u32, PendingParam>,
    refresh_at: Option<Instant>,
    asked_at: Instant,
}

impl ParamSheet {
    /// Open a sheet and ask the host for the plugin's parameter list.
    pub(crate) fn open(host: &HostLink, inst: usize, fx: Option<usize>, fallback: &str) -> ParamSheet {
        let sheet = ParamSheet {
            open: true,
            inst,
            fx,
            key: editor_key(inst, fx),
            title: fallback.to_string(),
            params: Vec::new(),
            search: String::new(),
            loading: true,
            message: "Reading plugin parameters…".into(),
            pending: HashMap::new(),
            refresh_at: None,
            asked_at: Instant::now(),
        };
        sheet.ask(host);
        sheet
    }

    fn ask(&self, host: &HostLink) {
        let mut msg = json!({"t": "params", "inst": self.inst});
        if let Some(slot) = self.fx {
            msg["fx"] = json!(slot);
        }
        host.send(vec![msg]);
    }

    /// Send parameter writes that have settled and any deferred refresh.
    pub(crate) fn flush(&mut self, host: &HostLink) {
        let now = Instant::now();
        let due: Vec<(u32, f32)> = self
            .pending
            .iter()
            .filter(|(_, p)| p.due <= now)
            .map(|(id, p)| (*id, p.value))
            .collect();
        if !due.is_empty() {
            for (id, value) in due {
                self.pending.remove(&id);
                let mut msg = json!({
                    "t": "param", "inst": self.inst, "id": id, "v": value as f64, "req": next_req()
                });
                if let Some(slot) = self.fx {
                    msg["fx"] = json!(slot);
                }
                host.send(vec![msg]);
            }
        }
        if self.loading && self.asked_at.elapsed() > Duration::from_secs(8) {
            self.loading = false;
            self.message = "The host did not answer the parameter request.".into();
        }
        if self.refresh_at.is_some_and(|at| at <= now) && self.pending.is_empty() {
            self.refresh_at = None;
            self.ask(host);
        }
    }

    /// Take a `{"t":"params"}` reply that belongs to this sheet.
    pub(crate) fn got_params(&mut self, msg: &Value) -> bool {
        let key = msg.get("key").and_then(|v| v.as_u64()).unwrap_or(u64::MAX);
        if key != self.key {
            return false;
        }
        self.loading = false;
        if !msg.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
            let err = msg.get("error").and_then(|v| v.as_str()).unwrap_or("the plugin listed none");
            if self.params.is_empty() {
                self.message = format!("No plugin parameters: {err}");
            }
            return true;
        }
        if let Some(name) = msg.get("name").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
            self.title = name.to_string();
        }
        let fresh: Vec<PluginParam> = msg
            .get("params")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().map(PluginParam::from_value).collect())
            .unwrap_or_default();
        if self.params.is_empty() {
            self.params = fresh;
        } else {
            // Keep a row the player is dragging; everything else follows the
            // plugin's own values (useful after a deferred write or from the
            // plugin's own window).
            let mut by_id: HashMap<u32, PluginParam> = fresh.into_iter().map(|p| (p.id, p)).collect();
            for p in &mut self.params {
                if let Some(waiting) = self.pending.get(&p.id) {
                    if let Some(mut f) = by_id.remove(&p.id) {
                        f.value = waiting.value;
                        *p = f;
                    }
                } else if let Some(f) = by_id.remove(&p.id) {
                    *p = f;
                }
            }
        }
        self.message = format!(
            "{} parameter{}",
            self.params.len(),
            if self.params.len() == 1 { "" } else { "s" }
        );
        true
    }

    /// Take a `{"t":"param"}` reply for a write from this sheet.
    pub(crate) fn got_param(&mut self, msg: &Value) {
        let key = msg.get("key").and_then(|v| v.as_u64()).unwrap_or(u64::MAX);
        if key != self.key {
            return;
        }
        let id = msg.get("id").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
        if !msg.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
            let err = msg.get("error").and_then(|v| v.as_str()).unwrap_or("refused");
            let name = self
                .params
                .iter()
                .find(|p| p.id == id)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| format!("#{id}"));
            self.message = format!("Parameter {name}: {err}");
            return;
        }
        if let Some(v) = msg.get("v").and_then(|v| v.as_f64()).filter(|v| v.is_finite()) {
            if !self.pending.contains_key(&id) {
                if let Some(p) = self.params.iter_mut().find(|p| p.id == id) {
                    p.value = v as f32;
                }
            }
        }
        if msg.get("deferred").and_then(|v| v.as_bool()).unwrap_or(false) {
            // CLAP applies a write in its next block and may quantise it:
            // read the real values back shortly after.
            self.refresh_at = Some(Instant::now() + Duration::from_millis(400));
        }
    }

    /// Draw the sheet. Sliders queue a write that goes out after a short
    /// settle time, so a drag is not one message per pixel.
    pub(crate) fn show(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        let mut open = true;
        let shown_params = self.params.clone();
        let total = self.params.len();
        let mut changed: Option<(u32, f32)> = None;
        let title = format!("{} · inst {:02X} · {} params", self.title, self.inst, total);
        egui::Window::new(title)
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(560.0)
            .default_height(520.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr("Parameters")).size(12.0).strong().color(pal().bright));
                    if self.loading {
                        ui.spinner();
                    }
                    ui.label(RichText::new(&self.message).size(10.5).color(pal().dim));
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr("Filter")).size(11.0).color(pal().dim));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.search)
                            .hint_text("parameter name")
                            .desired_width(260.0),
                    );
                });
                ui.separator();
                let needle = self.search.trim().to_lowercase();
                let matches: Vec<&PluginParam> = shown_params
                    .iter()
                    .filter(|p| needle.is_empty() || p.name.to_lowercase().contains(&needle))
                    .collect();
                let limit = 300;
                egui::ScrollArea::vertical()
                    .id_salt("param_sheet_scroll")
                    .max_height(400.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        if shown_params.is_empty() {
                            ui.label(
                                RichText::new(if needle.is_empty() {
                                    "This plugin publishes no host-side parameters."
                                } else {
                                    "No parameter matches that filter."
                                })
                                .size(11.0)
                                .color(pal().dim),
                            );
                            return;
                        }
                        for p in matches.iter().take(limit) {
                            let span = (p.max - p.min).abs();
                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    [200.0, 18.0],
                                    egui::Label::new(RichText::new(&p.name).size(11.0)).truncate(),
                                );
                                let mut v = p.value;
                                if span > 1e-9 {
                                    let mut slider = egui::Slider::new(&mut v, p.min..=p.max);
                                    if p.stepped {
                                        slider = slider.step_by(1.0);
                                    }
                                    let copy = *p;
                                    slider = slider.custom_formatter(move |n, _| {
                                        param_value_text(n as f32, copy.min, copy.max, copy.stepped)
                                    });
                                    if ui.add_enabled(p.writable, slider).changed() {
                                        changed = Some((p.id, v));
                                    }
                                } else {
                                    ui.label(
                                        RichText::new(param_value_text(p.value, p.min, p.max, p.stepped))
                                            .monospace()
                                            .size(11.0)
                                            .color(pal().dim),
                                    );
                                }
                            });
                        }
                    });
                ui.separator();
                if matches.len() > limit {
                    ui.label(
                        RichText::new(format!(
                            "showing {limit} of {} — narrow the filter to reach the rest",
                            matches.len()
                        ))
                        .size(10.5)
                        .color(pal().dim),
                    );
                }
            });
        if let Some((id, v)) = changed {
            if let Some(p) = self.params.iter_mut().find(|p| p.id == id) {
                p.value = v;
                self.pending.insert(
                    id,
                    PendingParam {
                        value: v,
                        due: Instant::now() + Duration::from_millis(70),
                    },
                );
            }
        }
        if !open {
            self.open = false;
        }
    }
}

/* --------------------------------------------------- host sync bookkeeping */

/// What the host holds for one instrument's source plugin.
#[derive(Clone, Default)]
pub(crate) struct AssignedSlot {
    pub(crate) id: String,
    /// The saved state string last sent for this plugin; empty until sent.
    pub(crate) state_key: String,
}

/// What the host holds in one insert slot of one instrument.
#[derive(Clone, Default)]
pub(crate) struct InsertSlot {
    /// Plugin id loaded in the slot (empty when the slot is clear).
    pub(crate) id: String,
    /// Identity of the device that asked for this load.
    pub(crate) uid: String,
    pub(crate) bypass: bool,
    /// `uid` whose saved patch has been applied, or "parked" once the patch
    /// of a deactivated device has been read.
    pub(crate) patch_uid: String,
    /// True once the host's `fxins` reply said the load succeeded.
    pub(crate) confirmed: bool,
    /// A `getstate` is in flight before this slot is cleared.
    pub(crate) park_pending: bool,
}

/// One instrument plugin or insert as the song describes it.
#[derive(Clone, Debug)]
pub(crate) struct PluginDevice {
    pub(crate) di: usize,
    pub(crate) slot: usize,
    pub(crate) id: String,
    pub(crate) uid: String,
    pub(crate) name: String,
    pub(crate) active: bool,
    pub(crate) on: bool,
    pub(crate) state: String,
}

/// The plugin inserts of one instrument's chain, in slot order. Only devices
/// with a plugin id count; the fourth and later ones are not hosted.
pub(crate) fn plugin_devices(project: &Project, inst: usize) -> Vec<PluginDevice> {
    let mut out = Vec::new();
    let Some(chain) = project.json["instruments"]
        .get(inst)
        .and_then(|i| i.get("fx"))
        .and_then(|v| v.as_array())
    else {
        return out;
    };
    for (di, dev) in chain.iter().enumerate() {
        if dev.get("kind").and_then(|v| v.as_str()) != Some("plugin") {
            continue;
        }
        let id = dev.get("pluginId").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if id.is_empty() {
            continue;
        }
        let slot = out.len();
        if slot >= MAX_INSERT_PLUGINS {
            continue;
        }
        let uid = dev
            .get("uid")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(String::from)
            .unwrap_or_else(|| id.clone());
        out.push(PluginDevice {
            di,
            slot,
            id: id.clone(),
            uid,
            name: dev
                .get("pluginName")
                .and_then(|v| v.as_str())
                .unwrap_or("Plugin")
                .to_string(),
            active: dev.get("active").and_then(|v| v.as_bool()).unwrap_or(true),
            on: dev.get("on").and_then(|v| v.as_bool()).unwrap_or(true),
            state: dev.get("pluginState").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        });
    }
    out
}

/// The plugin insert slot a chain position lands in, if that device is a
/// hosted effect.
pub(crate) fn plugin_slot_of(project: &Project, inst: usize, di: usize) -> Option<usize> {
    plugin_devices(project, inst).into_iter().find(|d| d.di == di).map(|d| d.slot)
}

pub(crate) struct FxInsAsk {
    pub(crate) inst: usize,
    pub(crate) slot: usize,
    pub(crate) uid: String,
    pub(crate) plugin_id: String,
}

pub(crate) struct ParkAsk {
    pub(crate) inst: usize,
    pub(crate) slot: usize,
    pub(crate) uid: String,
    pub(crate) plugin_id: String,
}

/// What the host worker and the UI share about plugin state.
#[derive(Default)]
pub(crate) struct PluginSync {
    pub(crate) assigned: HashMap<usize, AssignedSlot>,
    pub(crate) inserts: HashMap<(usize, usize), InsertSlot>,
    pub(crate) fxins_asks: HashMap<u64, FxInsAsk>,
    pub(crate) parks: HashMap<u64, ParkAsk>,
}

impl PluginSync {
    /// Forget everything the host held (called on disconnect and after a
    /// project swap), so the next sync loads the plugins again.
    pub(crate) fn clear(&mut self) {
        self.assigned.clear();
        self.inserts.clear();
        self.fxins_asks.clear();
        self.parks.clear();
    }
}

/// Append messages that clear the host's instrument plugin assignments and
/// hosted insert slots for `count` old song instrument slots (project swap).
pub(crate) fn clear_plugin_slots(count: usize, out: &mut Vec<Value>) {
    for inst in 0..count {
        out.push(json!({"t": "assign", "inst": inst, "plugin": ""}));
        for slot in 0..MAX_INSERT_PLUGINS {
            out.push(json!({
                "t": "fxins", "inst": inst, "slot": slot, "plugin": "",
                "req": next_req()
            }));
        }
    }
}

/// Append the messages that make the host's plugin state for `inst` match the
/// song. Only differences go out, so a knob move never reloads a plugin.
pub(crate) fn sync_plugin_messages(
    project: &Project,
    inst: usize,
    crashed: &HashSet<String>,
    sync: &mut PluginSync,
    out: &mut Vec<Value>,
) {
    if inst >= project.instrument_count() {
        return;
    }

    // --- the instrument's source plugin
    let desired = project.instrument_plugin(inst).unwrap_or_default();
    // A plugin that crashed the host's load probe stays out of the engine
    // until a restart; the host is told to use the internal synth instead.
    let desired = if !desired.is_empty() && crashed.contains(&desired) {
        String::new()
    } else {
        desired
    };
    let state = project.instrument_plugin_state(inst);
    let gain = project.instrument_gain(inst);
    let pan = project.instrument_pan(inst);
    let cur = sync.assigned.get(&inst).cloned().unwrap_or_default();
    if !sync.assigned.contains_key(&inst) || cur.id != desired {
        out.push(json!({
            "t": "assign", "inst": inst, "plugin": desired, "gain": gain, "pan": pan
        }));
        sync.assigned.insert(
            inst,
            AssignedSlot {
                id: desired.clone(),
                state_key: String::new(),
            },
        );
    }
    if !desired.is_empty() && !state.is_empty() {
        let sent = sync.assigned.get(&inst).map(|a| a.state_key.clone()).unwrap_or_default();
        if sent != state {
            out.push(json!({"t": "setstate", "inst": inst, "req": next_req(), "data": state.clone()}));
            if let Some(a) = sync.assigned.get_mut(&inst) {
                a.state_key = state;
            }
        }
    } else if desired.is_empty() {
        if let Some(a) = sync.assigned.get_mut(&inst) {
            a.state_key.clear();
        }
    }

    // --- the instrument's hosted effect inserts
    let devices = plugin_devices(project, inst);
    for slot in 0..MAX_INSERT_PLUGINS {
        let dev = devices.get(slot);
        let cur = sync.inserts.get(&(inst, slot)).cloned().unwrap_or_default();
        let loaded = !cur.id.is_empty();
        let want_clear = match dev {
            None => true,
            Some(d) => crashed.contains(&d.id) || !d.active || d.id.is_empty(),
        };
        if want_clear {
            if !loaded {
                sync.inserts.remove(&(inst, slot));
                continue;
            }
            let same_inactive = dev.is_some_and(|d| !d.active && d.id == cur.id && d.uid == cur.uid);
            if same_inactive && !cur.park_pending && cur.patch_uid != "parked" {
                // Read the patch before the slot is cleared, or the device
                // would come back on the plugin's defaults.
                let req = next_req();
                sync.parks.insert(
                    req,
                    ParkAsk {
                        inst,
                        slot,
                        uid: cur.uid.clone(),
                        plugin_id: cur.id.clone(),
                    },
                );
                out.push(json!({"t": "getstate", "inst": inst, "fx": slot, "req": req}));
                if let Some(e) = sync.inserts.get_mut(&(inst, slot)) {
                    e.park_pending = true;
                }
            } else if cur.park_pending {
                // The state reply will clear the slot.
            } else {
                out.push(json!({"t": "fxins", "inst": inst, "slot": slot, "plugin": "", "req": next_req()}));
                sync.inserts.remove(&(inst, slot));
            }
            continue;
        }
        let d = dev.expect("checked above");
        let want_bypass = !d.on;
        if cur.id != d.id || cur.uid != d.uid {
            let req = next_req();
            out.push(json!({"t": "fxins", "inst": inst, "slot": slot, "plugin": d.id, "req": req}));
            sync.fxins_asks.insert(
                req,
                FxInsAsk {
                    inst,
                    slot,
                    uid: d.uid.clone(),
                    plugin_id: d.id.clone(),
                },
            );
            sync.inserts.insert(
                (inst, slot),
                InsertSlot {
                    id: d.id.clone(),
                    uid: d.uid.clone(),
                    bypass: false,
                    patch_uid: String::new(),
                    confirmed: false,
                    park_pending: false,
                },
            );
            if want_bypass {
                out.push(json!({"t": "fxbypass", "inst": inst, "slot": slot, "on": true}));
                if let Some(e) = sync.inserts.get_mut(&(inst, slot)) {
                    e.bypass = true;
                }
            }
        } else {
            if cur.bypass != want_bypass {
                out.push(json!({"t": "fxbypass", "inst": inst, "slot": slot, "on": want_bypass}));
                if let Some(e) = sync.inserts.get_mut(&(inst, slot)) {
                    e.bypass = want_bypass;
                    e.park_pending = false;
                }
            }
            if cur.confirmed && !d.state.is_empty() && cur.patch_uid != d.uid {
                out.push(json!({
                    "t": "setstate", "inst": inst, "fx": slot, "req": next_req(), "data": d.state
                }));
                if let Some(e) = sync.inserts.get_mut(&(inst, slot)) {
                    e.patch_uid = d.uid.clone();
                }
            }
        }
    }
}

/// Fold an `fxins` reply into the shared bookkeeping. Returns follow-up
/// messages (a saved patch to apply after a successful load), a status line
/// for a failure, and a plugin id to quarantine when its load crashed the
/// probe.
pub(crate) fn fxins_reply_effects(
    project: &Project,
    sync: &mut PluginSync,
    msg: &Value,
) -> (Vec<Value>, Option<String>, Option<String>, Option<String>) {
    let req = msg.get("req").and_then(|v| v.as_u64()).unwrap_or(0);
    let Some(ask) = sync.fxins_asks.remove(&req) else {
        return (Vec::new(), None, None, None);
    };
    if !msg.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
        if let Some(e) = sync.inserts.get(&(ask.inst, ask.slot)) {
            if e.uid == ask.uid && e.id == ask.plugin_id && !e.confirmed {
                sync.inserts.remove(&(ask.inst, ask.slot));
            }
        }
        let err = msg.get("error").and_then(|v| v.as_str()).unwrap_or("could not load");
        let crashed = msg.get("crashed").and_then(|v| v.as_bool()).unwrap_or(false);
        return (
            Vec::new(),
            Some(format!("Insert {}: {err}", ask.slot + 1)),
            if crashed { Some(ask.plugin_id) } else { None },
            None,
        );
    }
    let mut out = Vec::new();
    let same = sync
        .inserts
        .get(&(ask.inst, ask.slot))
        .is_some_and(|e| e.uid == ask.uid && e.id == ask.plugin_id && !e.confirmed);
    if same {
        if let Some(e) = sync.inserts.get_mut(&(ask.inst, ask.slot)) {
            e.confirmed = true;
        }
        let devices = plugin_devices(project, ask.inst);
        if let Some(d) = devices.get(ask.slot) {
            if d.active && d.uid == ask.uid && d.id == ask.plugin_id && !d.state.is_empty() {
                out.push(json!({
                    "t": "setstate", "inst": ask.inst, "fx": ask.slot,
                    "req": next_req(), "data": d.state
                }));
                if let Some(e) = sync.inserts.get_mut(&(ask.inst, ask.slot)) {
                    e.patch_uid = ask.uid.clone();
                }
            }
        }
    }
    let done = if same {
        let name = plugin_devices(project, ask.inst)
            .get(ask.slot)
            .map(|d| d.name.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or(ask.plugin_id);
        Some(format!("{name} loaded on slot {}", ask.slot + 1))
    } else {
        None
    };
    (out, None, None, done)
}

/// A fresh identity for a new plugin insert.
pub(crate) fn new_plugin_uid() -> String {
    static N: AtomicU64 = AtomicU64::new(1);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!("fx-{t:x}-{n:x}")
}

/// The index in `plugins` of the plugin an id names, if it was scanned.
pub(crate) fn find_plugin<'a>(plugins: &'a [PluginInfo], id: &str) -> Option<&'a PluginInfo> {
    plugins.iter().find(|p| p.id == id)
}

/// Keep the set of plugin ids that crashed the host's load probe.
pub(crate) fn remember_crash(crashed: &mut HashSet<String>, id: String) {
    crashed.insert(id);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plugin_json() -> Value {
        json!({"instruments": [
            {"name": "one", "fx": [
                {"kind": "scopes"},
                {"kind": "plugin", "pluginId": "clap:a", "pluginName": "Alpha", "uid": "u1", "on": true, "active": true, "pluginState": "QUJD"},
                {"kind": "plugin", "pluginId": "au:b", "pluginName": "Beta", "uid": "u2", "on": false, "active": true},
                {"kind": "plugin", "pluginId": "vst3:c", "pluginName": "Gamma", "uid": "u3", "on": true, "active": false, "pluginState": "WFla"},
                {"kind": "plugin", "pluginId": "", "pluginName": "Empty"}
            ]},
            {"name": "two", "plugin": "au:b", "pluginState": "c3RhdGU=", "fx": []}
        ]})
    }

    #[test]
    fn browser_filters_by_mode_and_format() {
        let mut b = PluginBrowser {
            plugins: vec![
                PluginInfo { id: "au:i".into(), name: "AU Synth".into(), format: "AU".into(), vendor: "Apple".into(), effect: false, editor_unsafe: false },
                PluginInfo { id: "clap:e".into(), name: "CLAP Fx".into(), format: "CLAP".into(), vendor: "Maker".into(), effect: true, editor_unsafe: false },
                PluginInfo { id: "vst3:e".into(), name: "VST3 Fx".into(), format: "VST3".into(), vendor: "Maker".into(), effect: true, editor_unsafe: false },
                PluginInfo { id: "vst2:e".into(), name: "VST2 Fx".into(), format: "VST2".into(), vendor: "Maker".into(), effect: true, editor_unsafe: false },
                PluginInfo { id: "ladspa:e".into(), name: "LADSPA Fx".into(), format: "LADSPA".into(), vendor: "".into(), effect: true, editor_unsafe: false },
                PluginInfo { id: "bad".into(), name: "Unsafe".into(), format: "AU".into(), vendor: "".into(), effect: false, editor_unsafe: true },
            ],
            ..Default::default()
        };
        b.mode = PickMode::Instrument;
        let (rows, total) = b.visible();
        assert_eq!(total, 1);
        assert_eq!(rows, vec![0]);
        b.mode = PickMode::Effect;
        let (rows, total) = b.visible();
        assert_eq!(total, 4);
        assert_eq!(rows, vec![1, 2, 3, 4]);
        b.format = "VST3".into();
        assert_eq!(b.visible().0, vec![2]);
        b.format = "VST2".into();
        assert_eq!(b.visible().0, vec![3]);
        b.format.clear();
        b.filter = "ladspa".into();
        assert_eq!(b.visible().0, vec![4]);
        b.filter = "maker".into();
        assert_eq!(b.visible().0, vec![1, 2, 3]);
        assert_eq!(PluginInfo::default().format_group(), "Other");
        assert_eq!(PluginInfo { format: "VST3i".into(), ..Default::default() }.format_group(), "VST3");
        assert_eq!(PluginInfo { format: "VST2i".into(), ..Default::default() }.format_group(), "VST2");
    }

    #[test]
    fn plugin_devices_keep_slot_order_and_skip_empty_ids() {
        let p = Project { json: plugin_json() };
        let devs = plugin_devices(&p, 0);
        assert_eq!(devs.len(), 3);
        assert_eq!((devs[0].di, devs[0].slot), (1, 0));
        assert_eq!(devs[0].id, "clap:a");
        assert_eq!(devs[0].state, "QUJD");
        assert_eq!((devs[1].slot, devs[1].uid.as_str(), devs[1].on), (1, "u2", false));
        assert_eq!((devs[2].slot, devs[2].active), (2, false));
        assert_eq!(plugin_slot_of(&p, 0, 3), Some(2));
        assert_eq!(plugin_slot_of(&p, 0, 4), None);
        assert_eq!(plugin_slot_of(&p, 0, 0), None);
        assert_eq!(editor_key(2, None), 2);
        assert_eq!(editor_key(2, Some(3)), 1011);
    }

    #[test]
    fn sync_assigns_plugins_and_loads_inserts_once() {
        let p = Project { json: plugin_json() };
        let mut sync = PluginSync::default();
        let mut out = Vec::new();
        sync_plugin_messages(&p, 0, &HashSet::new(), &mut sync, &mut out);
        // Instrument 0 has no source plugin: its assign is still announced so
        // the host leaves whatever plugin was loaded before.
        assert!(out.iter().any(|m| m["t"] == "assign" && m["inst"] == 0 && m["plugin"] == ""));
        // Three inserts: slot 0 loads, slot 1 loads bypassed, slot 2 is
        // inactive and has never been loaded here, so nothing goes out.
        let fxins: Vec<&Value> = out.iter().filter(|m| m["t"] == "fxins").collect();
        assert_eq!(fxins.len(), 2);
        assert_eq!(fxins[0]["plugin"], "clap:a");
        assert_eq!(fxins[0]["slot"], 0);
        assert_eq!(fxins[1]["plugin"], "au:b");
        assert_eq!(fxins[1]["slot"], 1);
        assert!(out.iter().any(|m| m["t"] == "fxbypass" && m["slot"] == 1 && m["on"] == true));
        assert_eq!(sync.fxins_asks.len(), 2);

        // A second sync sends nothing new.
        let mut again = Vec::new();
        sync_plugin_messages(&p, 0, &HashSet::new(), &mut sync, &mut again);
        assert!(again.is_empty(), "second sync was {again:?}");

        // Successful load replies confirm the slots; a saved patch is applied
        // once the load lands.
        let keys: Vec<(u64, u64)> = sync.fxins_asks.iter().map(|(req, a)| (*req, a.slot as u64)).collect();
        for (req, slot) in keys {
            let (msgs, status, crash, done) = fxins_reply_effects(
                &p,
                &mut sync,
                &json!({"t": "fxins", "inst": 0, "slot": slot, "req": req, "ok": true, "name": "x"}),
            );
            assert!(status.is_none() && crash.is_none());
            assert!(done.is_some(), "a successful load reports its slot");
            if slot == 0 {
                assert_eq!(msgs.len(), 1);
                assert_eq!(msgs[0]["t"], "setstate");
                assert_eq!(msgs[0]["data"], "QUJD");
            } else {
                assert!(msgs.is_empty());
            }
        }
        let mut third = Vec::new();
        sync_plugin_messages(&p, 0, &HashSet::new(), &mut sync, &mut third);
        assert!(third.is_empty(), "after patching: {third:?}");

        // Bypass changes travel as one fxbypass message.
        let mut changed = plugin_json();
        changed["instruments"][0]["fx"][2]["on"] = json!(true);
        let pc = Project { json: changed };
        let mut out = Vec::new();
        sync_plugin_messages(&pc, 0, &HashSet::new(), &mut sync, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!((out[0]["t"].as_str(), out[0]["slot"].as_u64(), out[0]["on"].as_bool()), (Some("fxbypass"), Some(1), Some(false)));
    }

    #[test]
    fn crashed_plugins_stay_out_of_host_sync() {
        let p = Project { json: plugin_json() };
        // Instrument 1 wants au:b, but it crashed: the host is told to use the
        // internal synth, and no load or patch for au:b goes out.
        let mut crashed = HashSet::new();
        crashed.insert("au:b".to_string());
        let mut sync = PluginSync::default();
        let mut out = Vec::new();
        sync_plugin_messages(&p, 1, &crashed, &mut sync, &mut out);
        assert!(out.iter().any(|m| m["t"] == "assign" && m["inst"] == 1 && m["plugin"] == ""));
        assert!(!out.iter().any(|m| m["plugin"] == "au:b"));

        // Instrument 0: slot 0 holds crashed clap:a and is never sent as a
        // load; only the healthy insert au:b (slot 1) is loaded.
        let mut crashed = HashSet::new();
        crashed.insert("clap:a".to_string());
        let mut sync = PluginSync::default();
        let mut out = Vec::new();
        sync_plugin_messages(&p, 0, &crashed, &mut sync, &mut out);
        let loads: Vec<&Value> = out.iter().filter(|m| m["t"] == "fxins").collect();
        assert_eq!(loads.len(), 1);
        assert_eq!(loads[0]["plugin"], "au:b");
        assert_eq!(loads[0]["slot"], 1);
        assert!(!out.iter().any(|m| m["plugin"] == "clap:a"));
        // A second pass sends nothing new for the crashed slot.
        let mut again = Vec::new();
        sync_plugin_messages(&p, 0, &crashed, &mut sync, &mut again);
        assert!(again.is_empty(), "second sync was {again:?}");
    }

    #[test]
    fn deactivating_an_insert_reads_its_patch_then_clears_the_slot() {
        let p = Project { json: plugin_json() };
        let mut sync = PluginSync::default();
        let mut out = Vec::new();
        sync_plugin_messages(&p, 0, &HashSet::new(), &mut sync, &mut out);
        let reqs: Vec<u64> = sync.fxins_asks.keys().copied().collect();
        for req in reqs {
            fxins_reply_effects(&p, &mut sync, &json!({"ok": true, "req": req}));
        }
        // Deactivate slot 0 (clap:a).
        let mut parked = plugin_json();
        parked["instruments"][0]["fx"][1]["active"] = json!(false);
        parked["instruments"][0]["fx"][1]["pluginState"] = json!("");
        let pp = Project { json: parked };
        let mut out = Vec::new();
        sync_plugin_messages(&pp, 0, &HashSet::new(), &mut sync, &mut out);
        // First it asks for the patch and leaves the slot loaded.
        assert_eq!(out.len(), 1);
        assert_eq!(out[0]["t"], "getstate");
        assert_eq!(out[0]["fx"], 0);
        let park_req = out[0]["req"].as_u64().unwrap();
        assert!(sync.parks.contains_key(&park_req));
        assert!(sync.inserts.get(&(0, 0)).unwrap().park_pending);
        // Parking again while the reply is out does not ask twice.
        let mut out = Vec::new();
        sync_plugin_messages(&pp, 0, &HashSet::new(), &mut sync, &mut out);
        assert!(out.is_empty());
        // After the patch is stored and the entry marked parked, the slot clears.
        sync.parks.remove(&park_req);
        let e = sync.inserts.get_mut(&(0, 0)).unwrap();
        e.park_pending = false;
        e.patch_uid = "parked".into();
        let mut out = Vec::new();
        sync_plugin_messages(&pp, 0, &HashSet::new(), &mut sync, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!((out[0]["t"].as_str(), out[0]["plugin"].as_str()), (Some("fxins"), Some("")));
        assert!(!sync.inserts.contains_key(&(0, 0)));
    }

    #[test]
    fn instrument_plugin_assign_and_state_restore() {
        let p = Project { json: plugin_json() };
        let mut sync = PluginSync::default();
        let mut out = Vec::new();
        sync_plugin_messages(&p, 1, &HashSet::new(), &mut sync, &mut out);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0]["t"], "assign");
        assert_eq!(out[0]["plugin"], "au:b");
        assert_eq!(out[0]["gain"], 0.85);
        assert_eq!(out[1]["t"], "setstate");
        assert_eq!(out[1]["data"], "c3RhdGU=");
        let mut again = Vec::new();
        sync_plugin_messages(&p, 1, &HashSet::new(), &mut sync, &mut again);
        assert!(again.is_empty());
        // A new saved patch is sent; an unchanged one is not.
        let mut next = plugin_json();
        next["instruments"][1]["pluginState"] = json!("bmV3");
        let pn = Project { json: next };
        let mut out = Vec::new();
        sync_plugin_messages(&pn, 1, &HashSet::new(), &mut sync, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0]["data"], "bmV3");
        // A failed insert load is reported and removed so a later sync retries.
        let p0 = Project { json: plugin_json() };
        let mut sync = PluginSync::default();
        let mut out = Vec::new();
        sync_plugin_messages(&p0, 0, &HashSet::new(), &mut sync, &mut out);
        let req = *sync.fxins_asks.keys().next().unwrap();
        let (msgs, status, crash, done) = fxins_reply_effects(
            &p0,
            &mut sync,
            &json!({"ok": false, "req": req, "error": "bad plugin", "crashed": true}),
        );
        assert!(msgs.is_empty());
        assert!(status.unwrap().contains("bad plugin"));
        assert!(crash.is_some());
        assert!(done.is_none());
    }

    #[test]
    fn parameter_text_and_replies() {
        assert_eq!(param_value_text(0.5, 0.0, 1.0, false), "0.500");
        assert_eq!(param_value_text(12.0, 0.0, 24.0, true), "12");
        assert_eq!(param_value_text(1000.0, 0.0, 2000.0, false), "1000");
        assert_eq!(param_value_text(0.12345, 0.0, 0.1, false), "0.1235");
        let mut sheet = ParamSheet {
            open: true,
            inst: 1,
            fx: Some(0),
            key: editor_key(1, Some(0)),
            title: "Fx".into(),
            params: Vec::new(),
            search: String::new(),
            loading: true,
            message: String::new(),
            pending: HashMap::new(),
            refresh_at: None,
            asked_at: Instant::now(),
        };
        let reply = json!({
            "t": "params", "inst": 1, "key": editor_key(1, Some(0)), "ok": true, "name": "Alpha",
            "params": [
                {"id": 1, "name": "Gain", "min": 0.0, "max": 2.0, "default": 1.0, "value": 1.0, "writable": true, "stepped": false},
                {"id": 2, "name": "Mode", "min": 0.0, "max": 3.0, "default": 0.0, "value": 0.0, "writable": true, "stepped": true}
            ]
        });
        assert!(sheet.got_params(&reply));
        assert!(!sheet.loading);
        assert_eq!(sheet.title, "Alpha");
        assert_eq!(sheet.params.len(), 2);
        assert_eq!(sheet.params[1].name, "Mode");
        // Another plugin's list is ignored.
        assert!(!sheet.got_params(&json!({"key": editor_key(0, None), "ok": true, "params": []})));
        // A deferred reply schedules a refresh and takes the plugin's value.
        sheet.pending.insert(1, PendingParam { value: 0.5, due: Instant::now() });
        sheet.got_param(&json!({"ok": true, "key": editor_key(1, Some(0)), "id": 2, "v": 2.0, "deferred": true}));
        assert_eq!(sheet.params[1].value, 2.0);
        assert!(sheet.refresh_at.is_some());
        // While a write is pending, its row keeps the player's value.
        sheet.got_params(&reply);
        assert_eq!(sheet.params[0].value, 0.5);
        assert_eq!(sheet.params[1].value, 0.0);
        assert_eq!(param_value_text(0.5, 0.0, 2.0, false), "0.500");
    }
}
