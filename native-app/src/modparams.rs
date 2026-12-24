//! Host-side plugin-parameter modulation.
//!
//! The voice modulation matrix lives in the audio host and runs per note. A
//! hosted plugin owns its parameters on the host's main thread, so the
//! plugin-parameter destination is driven from here instead: the app reads the
//! parameter lists, builds the same source values as the HTML app, and sends
//! `param` writes over the socket while the transport runs. On stop, route
//! removal or retargeting, the knobs return to the base value the route was
//! built from.

use crate::app::HostLink;
use crate::model::Project;
use crate::plugins::{self, PluginParam};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// The last destination in `MOD_DESTS`: one destination with a target
/// parameter on the route, matching `MOD_PLUGIN_PARAM` upstream.
pub(crate) const MOD_PLUGIN_PARAM: usize = 19;
/// One write per target every ~30 Hz, like the HTML app.
const MIN_SEND_GAP: Duration = Duration::from_millis(32);
/// A parameter-list read that gets no reply in this time is dropped so the
/// picker and the playback tick can ask again.
const LOAD_TIMEOUT: Duration = Duration::from_secs(8);

/// One parameter a matrix route can move. `fx` is the insert slot, or `None`
/// for the instrument's own plugin.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ModParamChoice {
    pub(crate) fx: Option<usize>,
    pub(crate) plugin_id: Option<String>,
    pub(crate) uid: Option<String>,
    pub(crate) param: PluginParam,
    pub(crate) label: String,
}

/// What a pending fresh parameter read should do when it lands.
#[derive(Clone, Debug)]
pub(crate) enum ModParamWaitKind {
    /// The player picked this parameter; take its fresh value as the base.
    Pick {
        route_index: usize,
        choice: ModParamChoice,
    },
    /// A route was just pointed at the plugin destination and has no
    /// parameter yet; pick the first published one.
    AutoFirst,
}

/// A route edit waiting for a fresh list before it applies the choice.
#[derive(Clone, Debug)]
pub(crate) struct ModParamWait {
    pub(crate) inst: usize,
    pub(crate) generation: u64,
    pub(crate) kind: ModParamWaitKind,
}

/// The key a route matches a choice by. An instance id is exact; older routes
/// fall back to the plugin type and then to the slot.
pub(crate) fn choice_key(choice: &ModParamChoice) -> String {
    let owner = choice
        .uid
        .clone()
        .filter(|s| !s.is_empty())
        .or_else(|| choice.fx.map(|slot| slot.to_string()))
        .unwrap_or_else(|| "i".to_string());
    format!("{owner}:{}", choice.param.id)
}

/// One plugin target whose parameters a load should read.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ModParamTarget {
    pub(crate) fx: Option<usize>,
    pub(crate) plugin_id: Option<String>,
    pub(crate) uid: Option<String>,
    pub(crate) name: String,
    pub(crate) label: Option<String>,
}

/// The instrument's plugin and every active plugin insert, in chain order.
/// Two active inserts of one plugin get their slot in the label; a single
/// insert keeps its plain name.
pub(crate) fn mod_param_targets(
    project: &Project,
    inst: usize,
    instrument_name: &str,
) -> Vec<ModParamTarget> {
    if inst >= project.instrument_count() {
        return Vec::new();
    }
    let mut out = Vec::new();
    if let Some(pid) = project.instrument_plugin(inst) {
        out.push(ModParamTarget {
            fx: None,
            plugin_id: Some(pid),
            uid: None,
            name: instrument_name.to_string(),
            label: None,
        });
    }
    let devices = plugins::plugin_devices(project, inst);
    let mut copies: HashMap<String, usize> = HashMap::new();
    for d in &devices {
        if !d.active || d.id.is_empty() {
            continue;
        }
        *copies.entry(d.id.clone()).or_insert(0) += 1;
    }
    for d in devices {
        if !d.active || d.id.is_empty() {
            continue;
        }
        let name = if d.name.is_empty() {
            "Insert".to_string()
        } else {
            d.name.clone()
        };
        let label = if copies.get(&d.id).copied().unwrap_or(0) > 1 {
            Some(format!("{name} · insert {}", d.slot + 1))
        } else {
            None
        };
        out.push(ModParamTarget {
            fx: Some(d.slot),
            plugin_id: Some(d.id.clone()),
            uid: Some(d.uid.clone()),
            name,
            label,
        });
    }
    out
}

pub(crate) fn route_param(route: &Value) -> Option<u32> {
    route
        .get("param")
        .and_then(|v| v.as_u64())
        .filter(|v| *v <= u32::MAX as u64)
        .map(|v| v as u32)
}

fn route_fx(route: &Value) -> Option<usize> {
    route
        .get("fx")
        .and_then(|v| v.as_u64())
        .map(|v| v as usize)
}

fn route_uid(route: &Value) -> Option<&str> {
    route
        .get("fxUid")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
}

fn route_plugin(route: &Value) -> Option<&str> {
    route
        .get("fxPlugin")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
}

pub(crate) fn is_plugin_route(route: &Value) -> bool {
    route.get("dest").and_then(|v| v.as_u64()) == Some(MOD_PLUGIN_PARAM as u64)
        && route_param(route).is_some()
}

/// The live parameter a routed target refers to. A project can name a
/// parameter while the plugin is absent, so this can return `None`.
pub(crate) fn find_choice<'a>(
    choices: &'a [ModParamChoice],
    route: &Value,
) -> Option<&'a ModParamChoice> {
    let param = route_param(route)?;
    let fx = route_fx(route);
    if let Some(uid) = route_uid(route) {
        return choices
            .iter()
            .find(|c| c.uid.as_deref() == Some(uid) && c.param.id == param);
    }
    if let Some(pid) = route_plugin(route) {
        if let Some(at_slot) = choices.iter().find(|c| {
            c.fx == fx
                && c.plugin_id.as_deref() == Some(pid)
                && c.param.id == param
        }) {
            return Some(at_slot);
        }
        return choices
            .iter()
            .find(|c| c.plugin_id.as_deref() == Some(pid) && c.param.id == param);
    }
    choices.iter().find(|c| c.fx == fx && c.param.id == param)
}

/// Put the chosen parameter on a route, with the current range and value as
/// the base a stop has to restore.
pub(crate) fn apply_choice_to_route(route: &mut Value, choice: &ModParamChoice) {
    let Some(obj) = route.as_object_mut() else {
        return;
    };
    match choice.fx {
        Some(slot) => {
            obj.insert("fx".to_string(), json!(slot));
        }
        None => {
            obj.remove("fx");
        }
    }
    match choice.plugin_id.as_deref().filter(|s| !s.is_empty()) {
        Some(pid) => {
            obj.insert("fxPlugin".to_string(), json!(pid));
        }
        None => {
            obj.remove("fxPlugin");
        }
    }
    match choice.uid.as_deref().filter(|s| !s.is_empty()) {
        Some(uid) => {
            obj.insert("fxUid".to_string(), json!(uid));
        }
        None => {
            obj.remove("fxUid");
        }
    }
    obj.insert("param".to_string(), json!(choice.param.id));
    obj.insert("paramName".to_string(), json!(choice.label));
    obj.insert("paramMin".to_string(), json!(choice.param.min as f64));
    obj.insert("paramMax".to_string(), json!(choice.param.max as f64));
    obj.insert("paramBase".to_string(), json!(choice.param.value as f64));
}

/// Do two routes move the same plugin parameter? Deliberately ignores source,
/// depth and the routes' identity; a removal restores the base only when no
/// other route still drives the knob.
pub(crate) fn same_plugin_target(a: &Value, b: &Value) -> bool {
    if a.get("dest").and_then(|v| v.as_u64()) != Some(MOD_PLUGIN_PARAM as u64)
        || b.get("dest").and_then(|v| v.as_u64()) != Some(MOD_PLUGIN_PARAM as u64)
    {
        return false;
    }
    let (Some(pa), Some(pb)) = (route_param(a), route_param(b)) else {
        return false;
    };
    if pa != pb {
        return false;
    }
    let (ua, ub) = (route_uid(a), route_uid(b));
    if ua.is_some() || ub.is_some() {
        return ua == ub;
    }
    let (pa, pb) = (route_plugin(a), route_plugin(b));
    if pa.is_some() || pb.is_some() {
        return pa == pb;
    }
    route_fx(a) == route_fx(b)
}

/// The value to put a parameter back to when a route stops moving it.
fn route_base(route: &Value, choice: &ModParamChoice) -> f64 {
    route
        .get("paramBase")
        .and_then(|v| v.as_f64())
        .filter(|v| v.is_finite())
        .unwrap_or(choice.param.value as f64)
}

/// Fill in a missing instance id on an older route once the parameter list is
/// known, so a later chain reorder keeps the route on the same insert.
pub(crate) fn adopt_route_uids(project: &mut Project, inst: usize, choices: &[ModParamChoice]) {
    if inst >= project.instrument_count() {
        return;
    }
    let mut mv = project.mod_json(inst);
    let mut changed = false;
    if let Some(routes) = mv.get_mut("routes").and_then(|v| v.as_array_mut()) {
        for route in routes {
            if route.get("dest").and_then(|v| v.as_u64()) != Some(MOD_PLUGIN_PARAM as u64) {
                continue;
            }
            let Some(param) = route_param(route) else {
                continue;
            };
            if route_uid(route).is_some() {
                continue;
            }
            let Some(plugin_id) = route_plugin(route).map(String::from) else {
                continue;
            };
            let fx = route_fx(route);
            let choice = choices
                .iter()
                .find(|c| {
                    c.uid.as_deref().is_some_and(|u| !u.is_empty())
                        && c.fx == fx
                        && c.plugin_id.as_deref() == Some(plugin_id.as_str())
                        && c.param.id == param
                })
                .or_else(|| {
                    choices.iter().find(|c| {
                        c.uid.as_deref().is_some_and(|u| !u.is_empty())
                            && c.plugin_id.as_deref() == Some(plugin_id.as_str())
                            && c.param.id == param
                    })
                });
            let Some(choice) = choice else {
                continue;
            };
            let Some(uid) = choice.uid.as_deref().filter(|s| !s.is_empty()) else {
                continue;
            };
            if let Some(obj) = route.as_object_mut() {
                obj.insert("fxUid".to_string(), json!(uid));
                match choice.fx {
                    Some(slot) => {
                        obj.insert("fx".to_string(), json!(slot));
                    }
                    None => {
                        obj.remove("fx");
                    }
                }
                changed = true;
            }
        }
    }
    if changed {
        project.set_mod_json(inst, &mv);
    }
}

fn jf(v: &Value, key: &str, default: f64) -> f64 {
    v.get(key)
        .and_then(|x| x.as_f64())
        .filter(|x| x.is_finite())
        .unwrap_or(default)
}

fn jb(v: &Value, key: &str, default: bool) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(default)
}

/// One LFO shape at phase `p`, -1..1, matching `waveAt` in `src/graphs.ts`.
pub(crate) fn wave_at(shape: u64, p: f64) -> f64 {
    let ph = p - p.floor();
    match shape.min(8) {
        1 => 1.0 - 4.0 * (ph - 0.5).abs(),
        2 => ph * 2.0 - 1.0,
        3 => 1.0 - ph * 2.0,
        4 => {
            if ph < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        5 => {
            let n = p.floor();
            let h = ((n * 127.1) + 311.7).sin() * 43758.5453;
            (h - h.floor()) * 2.0 - 1.0
        }
        6 => {
            let n = (ph * 16.0).floor();
            let h = (n * 37.719 + 19.19).sin() * 17351.31;
            (h - h.floor()) * 2.0 - 1.0
        }
        7 => ((ph * 8.0).floor() / 7.0) * 2.0 - 1.0,
        8 => {
            if ph < 0.12 {
                1.0
            } else {
                -1.0
            }
        }
        _ => (ph * std::f64::consts::TAU).sin(),
    }
}

fn plugin_random(seed: f64, step: f64) -> f64 {
    let x = ((step + 1.0) * 127.1 + seed * 311.7).sin() * 43758.5453;
    x - x.floor()
}

/// One modulation source at transport time `at`, matching the HTML app.
/// Velocity is the last live note velocity; the host's sequencer does not
/// report every note's velocity back over the socket.
pub(crate) fn source_value(src: &Value, at: f64, seed: f64, velocity: f64) -> f64 {
    let kind = src.get("kind").and_then(|v| v.as_u64()).unwrap_or(0);
    let wave = src.get("wave").and_then(|v| v.as_u64()).unwrap_or(0);
    let rate = jf(src, "rate", 1.0);
    let bipolar = jb(src, "bipolar", true);
    match kind {
        0 | 1 => {
            let wave = wave_at(wave, at * rate);
            if bipolar {
                wave
            } else {
                (wave + 1.0) / 2.0
            }
        }
        2 => {
            let a = jf(src, "a", 0.01).max(0.0);
            let d = jf(src, "d", 0.3).max(0.0);
            let s = jf(src, "s", 0.4).clamp(0.0, 1.0);
            let r = jf(src, "r", 0.4).max(0.0);
            let total = (a + d + 0.22 + r).max(0.02);
            let t = at % total;
            let value = if t < a {
                t / a.max(0.0001)
            } else if t < a + d {
                1.0 - (1.0 - s) * ((t - a) / d.max(0.0001))
            } else if t < a + d + 0.22 {
                s
            } else {
                s * (1.0 - (t - a - d - 0.22) / r.max(0.0001))
            };
            if bipolar {
                value * 2.0 - 1.0
            } else {
                value.clamp(0.0, 1.0)
            }
        }
        3 => {
            let raw = at * rate;
            let step = raw.floor();
            let frac = raw - step;
            let smooth = jf(src, "smooth", 0.3) * (frac * frac * (3.0 - 2.0 * frac));
            let value = plugin_random(seed, step) * (1.0 - smooth)
                + plugin_random(seed, step + 1.0) * smooth;
            if bipolar {
                value * 2.0 - 1.0
            } else {
                value
            }
        }
        _ => {
            if bipolar {
                velocity * 2.0 - 1.0
            } else {
                velocity
            }
        }
    }
}

/// The final value of every target one instrument's plugin routes move at
/// transport time `elapsed`. Several routes on one knob add their movement
/// before the result is clamped to the parameter's range.
pub(crate) fn modulation_targets(
    project: &Project,
    inst: usize,
    choices: &[ModParamChoice],
    elapsed: f64,
    velocity: f64,
) -> Vec<(ModParamChoice, f64)> {
    if inst >= project.instrument_count() {
        return Vec::new();
    }
    let matrix = project.mod_json(inst);
    let Some(routes) = matrix.get("routes").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let Some(sources) = matrix.get("sources").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    struct Target {
        key: String,
        choice: ModParamChoice,
        base: f64,
        delta: f64,
    }
    let mut targets: Vec<Target> = Vec::new();
    for route in routes {
        if !is_plugin_route(route) {
            continue;
        }
        let Some(choice) = find_choice(choices, route) else {
            continue;
        };
        let src_i = route.get("src").and_then(|v| v.as_i64()).unwrap_or(-1);
        if src_i < 0 {
            continue;
        }
        let Some(src) = sources.get(src_i as usize) else {
            continue;
        };
        let mut depth = jf(route, "amount", 0.0);
        let by_i = route.get("by").and_then(|v| v.as_i64()).unwrap_or(-1);
        if by_i >= 0 {
            if let Some(by) = sources.get(by_i as usize) {
                depth *= source_value(by, elapsed, (inst * 31) as f64 + by_i as f64, velocity);
            }
        }
        let span = (jf(route, "paramMax", choice.param.max as f64)
            - jf(route, "paramMin", choice.param.min as f64))
        .abs();
        let key = choice_key(choice);
        let delta = source_value(
            src,
            elapsed,
            (inst * 31) as f64 + src_i as f64,
            velocity,
        ) * depth
            * span;
        if let Some(t) = targets.iter_mut().find(|t| t.key == key) {
            t.delta += delta;
        } else {
            targets.push(Target {
                key,
                base: route_base(route, choice),
                choice: choice.clone(),
                delta,
            });
        }
    }
    targets
        .into_iter()
        .map(|t| {
            let min = t.choice.param.min as f64;
            let max = t.choice.param.max as f64;
            let value = (t.base + t.delta).clamp(min, max);
            (t.choice, value)
        })
        .collect()
}

/// One in-flight parameter list read.
struct ModParamLoad {
    generation: u64,
    started: Instant,
    pending: usize,
    choices: Vec<ModParamChoice>,
}

struct ModParamAsk {
    inst: usize,
    generation: u64,
    target: ModParamTarget,
}

/// State for plugin-parameter destinations and their host-side modulation.
pub(crate) struct ModParams {
    cache: HashMap<usize, Vec<ModParamChoice>>,
    cache_generation: HashMap<usize, u64>,
    loads: HashMap<usize, ModParamLoad>,
    asks: HashMap<u64, ModParamAsk>,
    generation: HashMap<usize, u64>,
    last_sent: HashMap<(usize, String), Instant>,
    /// Outstanding writes: host request id -> (instrument, choice key).
    pending_writes: HashMap<u64, (usize, String)>,
    pending_keys: HashSet<(usize, String)>,
    /// Routes queued to be put back when their plugin list was not cached yet.
    restore_queue: Vec<(usize, Value)>,
    /// Instruments whose paths still need their bases restored after a stop.
    stop_restore_insts: HashSet<usize>,
    /// Insert slots whose bases wait for the host to load their plugin.
    pending_insert_restore: HashSet<(usize, usize)>,
    velocity: f64,
}

impl Default for ModParams {
    fn default() -> Self {
        ModParams {
            cache: HashMap::new(),
            cache_generation: HashMap::new(),
            loads: HashMap::new(),
            asks: HashMap::new(),
            generation: HashMap::new(),
            last_sent: HashMap::new(),
            pending_writes: HashMap::new(),
            pending_keys: HashSet::new(),
            restore_queue: Vec::new(),
            stop_restore_insts: HashSet::new(),
            pending_insert_restore: HashSet::new(),
            velocity: 0.8,
        }
    }
}

impl ModParams {
    pub(crate) fn set_velocity(&mut self, velocity: f64) {
        if velocity.is_finite() {
            self.velocity = velocity.clamp(0.05, 1.0);
        }
    }

    pub(crate) fn choices(&self, inst: usize) -> Option<&[ModParamChoice]> {
        self.cache.get(&inst).map(|v| v.as_slice())
    }

    pub(crate) fn has_choices(&self, inst: usize) -> bool {
        self.cache.contains_key(&inst)
    }

    pub(crate) fn is_loading(&self, inst: usize) -> bool {
        self.loads.contains_key(&inst)
    }

    pub(crate) fn loaded_generation(&self, inst: usize) -> Option<u64> {
        self.cache_generation.get(&inst).copied()
    }

    pub(crate) fn generation(&self, inst: usize) -> u64 {
        self.generation.get(&inst).copied().unwrap_or(0)
    }

    pub(crate) fn busy(&self) -> bool {
        !self.stop_restore_insts.is_empty()
            || !self.restore_queue.is_empty()
            || !self.loads.is_empty()
    }

    /// Drop cached lists and in-flight reads. Called when a plugin or chain
    /// changes, or when the song is replaced by open, new, demo or undo.
    pub(crate) fn invalidate(&mut self, inst: Option<usize>) {
        let targets: Vec<usize> = match inst {
            Some(i) => vec![i],
            None => {
                let mut all: HashSet<usize> = self.cache.keys().copied().collect();
                all.extend(self.loads.keys().copied());
                all.extend(self.generation.keys().copied());
                all.into_iter().collect()
            }
        };
        if inst.is_none() {
            self.pending_insert_restore.clear();
        }
        for i in targets {
            self.pending_insert_restore.retain(|(ii, _)| *ii != i);
            let g = self.generation.get(&i).copied().unwrap_or(0) + 1;
            self.generation.insert(i, g);
            self.cache.remove(&i);
            self.cache_generation.remove(&i);
            self.loads.remove(&i);
            self.asks.retain(|_, a| a.inst != i);
            self.last_sent.retain(|(ii, _), _| *ii != i);
            self.pending_keys.retain(|(ii, _)| *ii != i);
            self.pending_writes.retain(|_, (ii, _)| *ii != i);
            self.stop_restore_insts.remove(&i);
            self.restore_queue.retain(|(ii, _)| *ii != i);
        }
    }

    /// Read the parameters of one instrument's plugin and active inserts.
    /// `force` starts a fresh read even when a list is cached; the old list
    /// stays visible until the new one arrives. Returns the read generation,
    /// or 0 when the host is offline or the instrument is out of range.
    pub(crate) fn request(
        &mut self,
        host: &HostLink,
        project: &Project,
        inst: usize,
        instrument_name: &str,
        force: bool,
        online: bool,
    ) -> u64 {
        if inst >= project.instrument_count() {
            return 0;
        }
        if !force {
            if self.cache.contains_key(&inst) {
                return self.loaded_generation(inst).unwrap_or(self.generation(inst));
            }
            if self.loads.contains_key(&inst) {
                return self.generation(inst);
            }
        }
        if !online {
            return self.generation(inst);
        }
        let g = self.generation.get(&inst).copied().unwrap_or(0) + 1;
        self.generation.insert(inst, g);
        self.asks.retain(|_, a| a.inst != inst);
        self.loads.remove(&inst);

        let targets = mod_param_targets(project, inst, instrument_name);
        if targets.is_empty() {
            self.cache.insert(inst, Vec::new());
            self.cache_generation.insert(inst, g);
            return g;
        }
        let mut msgs = Vec::new();
        for target in targets {
            let key = match target.fx {
                Some(slot) => plugins::editor_key(inst, Some(slot)),
                None => plugins::editor_key(inst, None),
            };
            let mut msg = json!({"t": "params", "inst": inst});
            if let Some(slot) = target.fx {
                msg["fx"] = json!(slot);
            }
            msgs.push(msg);
            self.asks.insert(
                key,
                ModParamAsk {
                    inst,
                    generation: g,
                    target,
                },
            );
        }
        let pending = self
            .asks
            .values()
            .filter(|a| a.inst == inst && a.generation == g)
            .count();
        self.loads.insert(
            inst,
            ModParamLoad {
                generation: g,
                started: Instant::now(),
                pending,
                choices: Vec::new(),
            },
        );
        host.send(msgs);
        g
    }

    /// Take one `params` reply that belongs to a matrix read. Returns true when
    /// the reply was consumed. The same reply can also feed an open parameter
    /// sheet, so callers deliver it to both.
    /// Drop reads whose replies never arrived and move to a new generation,
    /// so waiting route edits are discarded and the next frame asks again.
    fn expire_loads(&mut self, now: Instant) {
        let expired: Vec<usize> = self
            .loads
            .iter()
            .filter(|(_, load)| now.saturating_duration_since(load.started) >= LOAD_TIMEOUT)
            .map(|(inst, _)| *inst)
            .collect();
        for inst in expired {
            self.loads.remove(&inst);
            self.asks.retain(|_, ask| ask.inst != inst);
            let g = self.generation.get(&inst).copied().unwrap_or(0) + 1;
            self.generation.insert(inst, g);
        }
    }

    pub(crate) fn got_params(&mut self, msg: &Value, project: &mut Project) -> bool {
        let Some(key) = msg.get("key").and_then(|v| v.as_u64()) else {
            return false;
        };
        let Some(ask) = self.asks.remove(&key) else {
            return false;
        };
        let current = self.generation.get(&ask.inst).copied().unwrap_or(0);
        if current != ask.generation {
            return true;
        }
        let ok = msg.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
        let reply_name = msg
            .get("name")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(String::from);
        let prefix = ask
            .target
            .label
            .clone()
            .or(reply_name)
            .unwrap_or_else(|| ask.target.name.clone());
        let mut fresh: Vec<ModParamChoice> = Vec::new();
        if ok {
            let params: Vec<PluginParam> = msg
                .get("params")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().map(PluginParam::from_value).collect())
                .unwrap_or_default();
            let mut seen: HashSet<String> = HashSet::new();
            for param in params {
                if !param.writable {
                    continue;
                }
                let choice = ModParamChoice {
                    fx: ask.target.fx,
                    plugin_id: ask.target.plugin_id.clone(),
                    uid: ask.target.uid.clone(),
                    param,
                    label: String::new(),
                };
                let key = choice_key(&choice);
                if !seen.insert(key) {
                    continue;
                }
                let label = if prefix.is_empty() {
                    choice.param.name.clone()
                } else {
                    format!("{prefix} · {}", choice.param.name)
                };
                fresh.push(ModParamChoice { label, ..choice });
            }
        }
        let inst = ask.inst;
        let generation = ask.generation;
        let mut complete: Option<Vec<ModParamChoice>> = None;
        if let Some(load) = self.loads.get_mut(&inst) {
            if load.generation != generation {
                return true;
            }
            load.choices.extend(fresh);
            load.pending = load.pending.saturating_sub(1);
            if load.pending == 0 {
                let mut choices = std::mem::take(&mut load.choices);
                choices.sort_by(|a, b| {
                    a.label
                        .to_lowercase()
                        .cmp(&b.label.to_lowercase())
                        .then_with(|| a.label.cmp(&b.label))
                });
                complete = Some(choices);
            }
        }
        if let Some(choices) = complete {
            self.loads.remove(&inst);
            self.cache.insert(inst, choices.clone());
            self.cache_generation.insert(inst, generation);
            adopt_route_uids(project, inst, &choices);
        }
        true
    }

    /// Clear the outstanding-write mark for a `param` reply. Returns true when
    /// the request id belonged to a matrix write.
    pub(crate) fn got_param(&mut self, msg: &Value) -> bool {
        let Some(req) = msg.get("req").and_then(|v| v.as_u64()) else {
            return false;
        };
        let Some((inst, key)) = self.pending_writes.remove(&req) else {
            return false;
        };
        self.pending_keys.remove(&(inst, key));
        true
    }

    fn send_base(&self, host: &HostLink, inst: usize, route: &Value, choice: &ModParamChoice) {
        let base = route_base(route, choice);
        if !base.is_finite() {
            return;
        }
        let req = plugins::next_req();
        let mut msg = json!({
            "t": "param", "inst": inst, "id": choice.param.id, "v": base, "req": req
        });
        if let Some(slot) = choice.fx {
            msg["fx"] = json!(slot);
        }
        host.send(vec![msg]);
    }

    /// Write a route's stored base without a cached parameter list. The route
    /// already carries the host id, insert slot and base value.
    fn send_base_direct(&self, host: &HostLink, inst: usize, route: &Value) -> bool {
        let Some(id) = route_param(route) else {
            return false;
        };
        let Some(base) = route
            .get("paramBase")
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite())
        else {
            return false;
        };
        let req = plugins::next_req();
        let mut msg = json!({"t": "param", "inst": inst, "id": id, "v": base, "req": req});
        if let Some(slot) = route_fx(route) {
            msg["fx"] = json!(slot);
        }
        host.send(vec![msg]);
        true
    }

    fn route_target_key(route: &Value) -> Option<String> {
        let param = route_param(route)?;
        let owner = route_uid(route)
            .map(String::from)
            .or_else(|| route_fx(route).map(|slot| slot.to_string()))
            .unwrap_or_else(|| "i".to_string());
        Some(format!("{owner}:{param}"))
    }

    fn still_routed(project: &Project, inst: usize, route: &Value) -> bool {
        let mv = project.mod_json(inst);
        mv.get("routes")
            .and_then(|v| v.as_array())
            .is_some_and(|routes| routes.iter().any(|other| same_plugin_target(other, route)))
    }

    /// Put one routed parameter back on its base value when the route is
    /// removed or retargeted, unless another route still drives the knob.
    pub(crate) fn restore_route(
        &mut self,
        host: &HostLink,
        project: &Project,
        inst: usize,
        route: &Value,
        online: bool,
    ) {
        if !online
            || route.get("dest").and_then(|v| v.as_u64()) != Some(MOD_PLUGIN_PARAM as u64)
            || route_param(route).is_none()
        {
            return;
        }
        if Self::still_routed(project, inst, route) {
            return;
        }
        if let Some(choices) = self.cache.get(&inst).cloned() {
            if let Some(choice) = find_choice(&choices, route) {
                self.send_base(host, inst, route, choice);
            }
        } else if !self.send_base_direct(host, inst, route) {
            self.restore_queue.push((inst, route.clone()));
        }
    }

    /// Queue the base restores for a song that has just been sent to the
    /// host with the transport stopped. Instrument-plugin routes can go out
    /// at once after the assign/state messages; insert routes wait until the
    /// host reports the insert loaded so its saved patch cannot overwrite them.
    pub(crate) fn schedule_open_restore(
        &mut self,
        host: &HostLink,
        project: &Project,
        online: bool,
    ) {
        if !online {
            return;
        }
        for inst in 0..project.instrument_count() {
            let mv = project.mod_json(inst);
            let Some(routes) = mv.get("routes").and_then(|v| v.as_array()) else {
                continue;
            };
            let mut slots: HashSet<usize> = HashSet::new();
            let mut no_base: Vec<Value> = Vec::new();
            for route in routes {
                if !is_plugin_route(route) {
                    continue;
                }
                match route_fx(route) {
                    Some(slot) => {
                        slots.insert(slot);
                    }
                    None => {
                        if !self.send_base_direct(host, inst, route) {
                            no_base.push(route.clone());
                        }
                    }
                }
            }
            for slot in slots {
                self.pending_insert_restore.insert((inst, slot));
            }
            if !no_base.is_empty() {
                self.restore_queue
                    .extend(no_base.into_iter().map(|route| (inst, route)));
                if !self.loads.contains_key(&inst) {
                    self.request(
                        host,
                        project,
                        inst,
                        &project.instrument_name(inst),
                        true,
                        online,
                    );
                }
            }
        }
    }

    pub(crate) fn clear_open_restore(&mut self) {
        self.pending_insert_restore.clear();
        self.restore_queue.clear();
        self.stop_restore_insts.clear();
    }

    /// An `fxins` reply arrived: if a stopped project load was waiting for
    /// this insert, put its routed knobs back after its saved patch was queued.
    pub(crate) fn got_fxins(
        &mut self,
        host: &HostLink,
        project: &Project,
        inst: usize,
        slot: usize,
        ok: bool,
        online: bool,
    ) {
        if !self.pending_insert_restore.remove(&(inst, slot)) {
            return;
        }
        if !ok || !online || inst >= project.instrument_count() {
            return;
        }
        self.restore_insert_bases(host, project, inst, slot, online);
        let mv = project.mod_json(inst);
        let Some(routes) = mv.get("routes").and_then(|v| v.as_array()) else {
            return;
        };
        let choices = self.cache.get(&inst).cloned();
        let mut missing: Vec<Value> = Vec::new();
        for route in routes {
            if !is_plugin_route(route) || route_fx(route) != Some(slot) {
                continue;
            }
            let has = match &choices {
                Some(choices) => find_choice(choices, route).is_some(),
                None => route
                    .get("paramBase")
                    .and_then(|v| v.as_f64())
                    .is_some_and(|v| v.is_finite()),
            };
            if !has {
                missing.push(route.clone());
            }
        }
        if !missing.is_empty() {
            self.restore_queue
                .extend(missing.into_iter().map(|route| (inst, route)));
            if !self.loads.contains_key(&inst) {
                self.request(
                    host,
                    project,
                    inst,
                    &project.instrument_name(inst),
                    true,
                    online,
                );
            }
        }
    }

    /// Put every routed parameter in this song back on its base value. Used
    /// before an undo or project replacement while the transport is running.
    pub(crate) fn restore_all_bases(&mut self, host: &HostLink, project: &Project, online: bool) {
        if !online {
            return;
        }
        for inst in 0..project.instrument_count() {
            let choices = self.cache.get(&inst).cloned();
            let mv = project.mod_json(inst);
            let Some(routes) = mv.get("routes").and_then(|v| v.as_array()) else {
                continue;
            };
            let mut done: HashSet<String> = HashSet::new();
            for route in routes {
                if !is_plugin_route(route) {
                    continue;
                }
                if let Some(choices) = &choices {
                    let Some(choice) = find_choice(choices, route) else {
                        continue;
                    };
                    if !done.insert(choice_key(choice)) {
                        continue;
                    }
                    self.send_base(host, inst, route, choice);
                } else if let Some(key) = Self::route_target_key(route) {
                    if !done.insert(key) {
                        continue;
                    }
                    self.send_base_direct(host, inst, route);
                }
            }
        }
    }

    /// Put the routed parameters of one insert slot back on their bases.
    /// Used before the insert is deactivated and parked on the host.
    pub(crate) fn restore_insert_bases(
        &mut self,
        host: &HostLink,
        project: &Project,
        inst: usize,
        slot: usize,
        online: bool,
    ) {
        if !online || inst >= project.instrument_count() {
            return;
        }
        let choices = self.cache.get(&inst).cloned();
        let mv = project.mod_json(inst);
        let Some(routes) = mv.get("routes").and_then(|v| v.as_array()) else {
            return;
        };
        let mut done: HashSet<String> = HashSet::new();
        for route in routes {
            if !is_plugin_route(route) {
                continue;
            }
            if let Some(choices) = &choices {
                let Some(choice) = find_choice(choices, route) else {
                    continue;
                };
                if choice.fx != Some(slot) {
                    continue;
                }
                if !done.insert(choice_key(choice)) {
                    continue;
                }
                self.send_base(host, inst, route, choice);
            } else {
                if route_fx(route) != Some(slot) {
                    continue;
                }
                let Some(key) = Self::route_target_key(route) else {
                    continue;
                };
                if !done.insert(key) {
                    continue;
                }
                self.send_base_direct(host, inst, route);
            }
        }
    }

    /// Stop driving plugin parameters and queue their return to base values.
    pub(crate) fn stop(&mut self, _host: &HostLink, project: &Project, online: bool) {
        self.pending_writes.clear();
        self.pending_keys.clear();
        self.last_sent.clear();
        self.stop_restore_insts.clear();
        self.restore_queue.clear();
        if !online {
            return;
        }
        for inst in 0..project.instrument_count() {
            let mv = project.mod_json(inst);
            if mv
                .get("routes")
                .and_then(|v| v.as_array())
                .is_some_and(|routes| routes.iter().any(is_plugin_route))
            {
                self.stop_restore_insts.insert(inst);
            }
        }
    }

    pub(crate) fn begin_play(&mut self) {
        self.stop_restore_insts.clear();
        self.last_sent.clear();
        self.pending_writes.clear();
        self.pending_keys.clear();
    }

    /// The host went away: nothing can be written now, and in-flight writes
    /// must not block the next run.
    pub(crate) fn host_lost(&mut self) {
        self.pending_writes.clear();
        self.pending_keys.clear();
        self.stop_restore_insts.clear();
        self.restore_queue.clear();
        self.pending_insert_restore.clear();
        self.asks.clear();
        self.loads.clear();
    }

    fn flush_restore_queue(&mut self, host: &HostLink, project: &Project, online: bool) {
        if self.restore_queue.is_empty() {
            return;
        }
        if !online {
            self.restore_queue.clear();
            return;
        }
        let queue = std::mem::take(&mut self.restore_queue);
        let mut keep = Vec::new();
        for (inst, route) in queue {
            if Self::still_routed(project, inst, &route) {
                continue;
            }
            if let Some(choices) = self.cache.get(&inst).cloned() {
                if let Some(choice) = find_choice(&choices, &route) {
                    self.send_base(host, inst, &route, choice);
                }
            } else if !self.send_base_direct(host, inst, &route) {
                // Read the list again, but only if a load is not already in
                // flight; the next frame will pick this entry up.
                if !self.loads.contains_key(&inst) && inst < project.instrument_count() {
                    self.request(
                        host,
                        project,
                        inst,
                        &project.instrument_name(inst),
                        false,
                        online,
                    );
                }
                keep.push((inst, route));
            }
        }
        self.restore_queue = keep;
    }

    fn flush_stop_restore(&mut self, host: &HostLink, project: &Project, online: bool) {
        if self.stop_restore_insts.is_empty() {
            return;
        }
        if !online {
            self.stop_restore_insts.clear();
            return;
        }
        let insts: Vec<usize> = self.stop_restore_insts.iter().copied().collect();
        for inst in insts {
            if inst >= project.instrument_count() {
                self.stop_restore_insts.remove(&inst);
                continue;
            }
            let mv = project.mod_json(inst);
            let Some(routes) = mv.get("routes").and_then(|v| v.as_array()) else {
                self.stop_restore_insts.remove(&inst);
                continue;
            };
            let plugin_routes: Vec<&Value> = routes.iter().filter(|r| is_plugin_route(r)).collect();
            if plugin_routes.is_empty() {
                self.stop_restore_insts.remove(&inst);
                continue;
            }
            let Some(choices) = self.cache.get(&inst).cloned() else {
                // Routes with a stored base need no parameter list. Ask for
                // the list only if a route lacks one.
                let mut all_done = true;
                let mut done: HashSet<String> = HashSet::new();
                for route in plugin_routes {
                    if let Some(key) = Self::route_target_key(route) {
                        if !done.insert(key) {
                            continue;
                        }
                    }
                    if !self.send_base_direct(host, inst, route) {
                        all_done = false;
                    }
                }
                if all_done {
                    self.stop_restore_insts.remove(&inst);
                } else if !self.loads.contains_key(&inst) {
                    self.request(
                        host,
                        project,
                        inst,
                        &project.instrument_name(inst),
                        false,
                        online,
                    );
                }
                continue;
            };
            let mut done: HashSet<String> = HashSet::new();
            for route in plugin_routes {
                let Some(choice) = find_choice(&choices, route) else {
                    continue;
                };
                let key = choice_key(choice);
                if !done.insert(key) {
                    continue;
                }
                self.send_base(host, inst, route, choice);
            }
            self.stop_restore_insts.remove(&inst);
        }
    }

    /// Run one frame: apply routes while playing, or return knobs to base
    /// while stopped. `elapsed` is the transport time in seconds.
    pub(crate) fn tick(
        &mut self,
        host: &HostLink,
        project: &Project,
        playing: bool,
        online: bool,
        elapsed: f64,
        now: Instant,
    ) {
        self.expire_loads(now);
        if !online {
            self.pending_writes.clear();
            self.pending_keys.clear();
            self.stop_restore_insts.clear();
            self.restore_queue.clear();
            return;
        }
        self.flush_restore_queue(host, project, online);
        if !playing {
            self.flush_stop_restore(host, project, online);
            return;
        }
        self.stop_restore_insts.clear();
        let mut msgs = Vec::new();
        for inst in 0..project.instrument_count() {
            let mv = project.mod_json(inst);
            let has_routes = mv
                .get("routes")
                .and_then(|v| v.as_array())
                .is_some_and(|routes| routes.iter().any(is_plugin_route));
            if !has_routes {
                continue;
            }
            let Some(choices) = self.cache.get(&inst).cloned() else {
                if !self.loads.contains_key(&inst) {
                    self.request(
                        host,
                        project,
                        inst,
                        &project.instrument_name(inst),
                        false,
                        online,
                    );
                }
                continue;
            };
            for (choice, value) in
                modulation_targets(project, inst, &choices, elapsed, self.velocity)
            {
                if !value.is_finite() {
                    continue;
                }
                let key = choice_key(&choice);
                let pk = (inst, key);
                if self.pending_keys.contains(&pk) {
                    continue;
                }
                if let Some(last) = self.last_sent.get(&pk) {
                    if now.duration_since(*last) < MIN_SEND_GAP {
                        continue;
                    }
                }
                let req = plugins::next_req();
                let mut msg = json!({
                    "t": "param", "inst": inst, "id": choice.param.id, "v": value, "req": req
                });
                if let Some(slot) = choice.fx {
                    msg["fx"] = json!(slot);
                }
                self.last_sent.insert(pk.clone(), now);
                self.pending_writes.insert(req, pk.clone());
                self.pending_keys.insert(pk);
                msgs.push(msg);
            }
        }
        if !msgs.is_empty() {
            host.send(msgs);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn param(id: u32, name: &str, min: f32, max: f32, value: f32, writable: bool) -> PluginParam {
        PluginParam {
            id,
            name: name.to_string(),
            min,
            max,
            value,
            writable,
            stepped: false,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn choice(
        fx: Option<usize>,
        uid: Option<&str>,
        plugin: &str,
        id: u32,
        name: &str,
        min: f32,
        max: f32,
        value: f32,
    ) -> ModParamChoice {
        ModParamChoice {
            fx,
            plugin_id: Some(plugin.to_string()),
            uid: uid.map(String::from),
            param: param(id, name, min, max, value, true),
            label: name.to_string(),
        }
    }

    fn mod_project(inst_plugin: &str, fx: Value, route: Value) -> Project {
        Project {
            json: json!({
                "instruments": [{
                    "name": "Bass",
                    "plugin": inst_plugin,
                    "fx": fx,
                    "mod": { "sources": [], "routes": [route] }
                }]
            }),
        }
    }

    #[test]
    fn expired_loads_drop_their_asks_and_bump_the_generation() {
        let mut mp = ModParams::default();
        mp.generation.insert(0, 4);
        mp.asks.insert(
            0,
            ModParamAsk {
                inst: 0,
                generation: 4,
                target: ModParamTarget {
                    fx: None,
                    plugin_id: Some("au:a".into()),
                    uid: None,
                    name: "A".into(),
                    label: None,
                },
            },
        );
        mp.loads.insert(
            0,
            ModParamLoad {
                generation: 4,
                started: Instant::now() - LOAD_TIMEOUT - Duration::from_secs(1),
                pending: 1,
                choices: Vec::new(),
            },
        );
        mp.expire_loads(Instant::now());
        assert!(!mp.is_loading(0));
        assert!(mp.asks.is_empty());
        assert_eq!(mp.generation(0), 5);

        let mut fresh = ModParams::default();
        fresh.loads.insert(
            1,
            ModParamLoad {
                generation: 1,
                started: Instant::now(),
                pending: 1,
                choices: Vec::new(),
            },
        );
        fresh.expire_loads(Instant::now());
        assert!(fresh.is_loading(1));
    }

    #[test]
    fn targets_cover_plugin_inserts_and_label_duplicates() {
        let p = mod_project(
            "au:inst",
            json!([
                {"kind": "plugin", "pluginId": "clap:fx", "pluginName": "Glue", "uid": "u1", "active": true, "on": true},
                {"kind": "scopes", "active": true},
                {"kind": "plugin", "pluginId": "clap:off", "pluginName": "Old", "uid": "u2", "active": false, "on": true},
                {"kind": "plugin", "pluginId": "clap:fx", "pluginName": "Glue", "uid": "u3", "active": true, "on": true}
            ]),
            json!({"src": 0, "dest": 0, "amount": 0.5, "by": -1}),
        );
        let targets = mod_param_targets(&p, 0, "Alpha");
        assert_eq!(targets.len(), 3);
        assert_eq!(targets[0].fx, None);
        assert_eq!(targets[0].plugin_id.as_deref(), Some("au:inst"));
        assert_eq!(targets[0].label, None);
        assert_eq!(targets[1].fx, Some(0));
        assert_eq!(targets[1].uid.as_deref(), Some("u1"));
        assert_eq!(targets[1].label.as_deref(), Some("Glue · insert 1"));
        assert_eq!(targets[2].fx, Some(2));
        assert_eq!(targets[2].label.as_deref(), Some("Glue · insert 3"));
        assert!(targets.iter().all(|t| t.plugin_id.as_deref() != Some("clap:off")));
    }

    #[test]
    fn unique_insert_keeps_its_plain_name() {
        let p = mod_project(
            "",
            json!([
                {"kind": "plugin", "pluginId": "clap:fx", "pluginName": "Glue", "uid": "u1", "active": true, "on": true}
            ]),
            json!({"src": 0, "dest": 0, "amount": 0.5, "by": -1}),
        );
        let targets = mod_param_targets(&p, 0, "Bass");
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].label, None);
        assert_eq!(targets[0].fx, Some(0));
    }

    #[test]
    fn params_replies_filter_writable_sort_and_adopt_the_insert_uid() {
        let mut mp = ModParams::default();
        let mut project = mod_project(
            "au:inst",
            json!([
                {"kind": "plugin", "pluginId": "clap:fx", "pluginName": "Glue", "uid": "u1", "active": true, "on": true}
            ]),
            json!({"src": 0, "dest": MOD_PLUGIN_PARAM, "amount": 0.5, "by": -1, "fx": 0, "fxPlugin": "clap:fx", "param": 2, "paramBase": 0.25}),
        );
        mp.generation.insert(0, 1);
        mp.loads.insert(
            0,
            ModParamLoad { generation: 1, started: Instant::now(), pending: 2, choices: Vec::new() },
        );
        let targets = mod_param_targets(&project, 0, "Alpha");
        for t in targets {
            let key = match t.fx {
                Some(slot) => plugins::editor_key(0, Some(slot)),
                None => plugins::editor_key(0, None),
            };
            mp.asks.insert(key, ModParamAsk { inst: 0, generation: 1, target: t });
        }
        // An insert reply: non-writable and duplicate entries drop out.
        let insert_key = plugins::editor_key(0, Some(0));
        assert!(mp.got_params(
            &json!({
                "t": "params", "key": insert_key, "ok": true, "name": "Glue",
                "params": [
                    {"id": 2, "name": "Mix", "min": 0.0, "max": 1.0, "value": 0.5, "writable": true},
                    {"id": 9, "name": "Meter", "min": 0.0, "max": 1.0, "value": 0.0, "writable": false},
                    {"id": 2, "name": "Mix again", "min": 0.0, "max": 1.0, "value": 0.5, "writable": true},
                    {"id": 1, "name": "Gain", "min": 0.0, "max": 2.0, "value": 1.0, "writable": true}
                ]
            }),
            &mut project
        ));
        assert!(mp.choices(0).is_none());
        // The instrument plugin has no plugin here; an empty reply completes the read.
        assert!(mp.got_params(
            &json!({"t": "params", "key": 0, "ok": false, "error": "no plugin loaded here"}),
            &mut project
        ));
        let choices = mp.choices(0).expect("choices cached");
        assert_eq!(choices.len(), 2);
        assert_eq!(choices[0].label, "Glue · Gain");
        assert_eq!(choices[1].label, "Glue · Mix");
        assert_eq!(choices[1].fx, Some(0));
        assert_eq!(choices[1].uid.as_deref(), Some("u1"));
        let route = &project.mod_json(0)["routes"][0];
        assert_eq!(route["fxUid"], "u1");
        assert_eq!(route["fx"], 0);
    }

    #[test]
    fn find_choice_and_apply_choice_keep_the_route_identity() {
        let a = choice(None, None, "au:inst", 3, "Cutoff", 0.0, 1.0, 0.4);
        let b = choice(Some(0), Some("u1"), "clap:fx", 3, "Cutoff", 0.0, 1.0, 0.6);
        let choices = vec![
            ModParamChoice { label: "Alpha · Cutoff".into(), ..a },
            ModParamChoice { label: "Glue · Cutoff".into(), ..b },
        ];
        let mut old = json!({"src": 0, "dest": MOD_PLUGIN_PARAM, "amount": 0.5, "by": -1, "fx": 0, "fxPlugin": "clap:fx", "param": 3});
        assert_eq!(find_choice(&choices, &old).unwrap().uid.as_deref(), Some("u1"));
        apply_choice_to_route(&mut old, &choices[1]);
        let prev = old.clone();
        apply_choice_to_route(&mut old, &choices[1]);
        assert!(same_plugin_target(&prev, &old));
        assert_eq!(old["paramName"], "Glue · Cutoff");
        assert!((old["paramBase"].as_f64().unwrap() - 0.6).abs() < 1e-6);
        assert_eq!(old["paramMin"], 0.0);
        assert_eq!(old["paramMax"], 1.0);
        assert_eq!(choice_key(&choices[1]), "u1:3");
        assert_eq!(choice_key(&choices[0]), "i:3");
        // A route with an instance id only matches that instance, not the slot.
        let mut c = old.clone();
        apply_choice_to_route(&mut c, &choices[0]);
        assert!(!same_plugin_target(&prev, &c));
        assert_eq!(find_choice(&choices[..1], &prev), None);
    }

    #[test]
    fn plugin_sources_match_the_html_shapes_and_cycles() {
        assert!((wave_at(0, 0.25) - 1.0).abs() < 1e-9);
        assert!((wave_at(1, 0.0) + 1.0).abs() < 1e-9);
        assert!((wave_at(1, 0.5) - 1.0).abs() < 1e-9);
        assert!((wave_at(2, 0.5)).abs() < 1e-9);
        assert_eq!(wave_at(4, 0.0), 1.0);
        assert_eq!(wave_at(4, 0.6), -1.0);
        assert_eq!(wave_at(8, 0.1), 1.0);
        assert_eq!(wave_at(8, 0.12), -1.0);
        let lfo = json!({"kind": 0, "wave": 4, "rate": 1.0, "bipolar": true});
        assert_eq!(source_value(&lfo, 0.0, 0.0, 0.8), 1.0);
        let unipolar = json!({"kind": 1, "wave": 4, "rate": 1.0, "bipolar": false});
        assert_eq!(source_value(&unipolar, 0.0, 0.0, 0.8), 1.0);
        let env = json!({"kind": 2, "a": 1.0, "d": 1.0, "s": 0.5, "r": 1.0, "bipolar": true});
        assert_eq!(source_value(&env, 0.5, 0.0, 0.8), 0.0);
        assert!((source_value(&env, 2.2, 0.0, 0.8) - 0.0).abs() < 1e-9);
        let vel = json!({"kind": 4, "bipolar": false});
        assert_eq!(source_value(&vel, 0.0, 0.0, 0.6), 0.6);
    }

    #[test]
    fn modulation_targets_add_routes_scale_by_and_clamp() {
        let p = Project {
            json: json!({
                "instruments": [{
                    "name": "Bass",
                    "plugin": "au:inst",
                    "mod": {
                        "sources": [
                            {"kind": 0, "wave": 4, "rate": 1.0, "bipolar": true},
                            {"kind": 4, "bipolar": false}
                        ],
                        "routes": [
                            {"src": 0, "dest": MOD_PLUGIN_PARAM, "amount": 0.5, "by": -1,
                             "param": 1, "paramMin": 0.0, "paramMax": 10.0, "paramBase": 2.0},
                            {"src": 0, "dest": MOD_PLUGIN_PARAM, "amount": -0.25, "by": -1,
                             "param": 1, "paramMin": 0.0, "paramMax": 10.0}
                        ]
                    }
                }]
            }),
        };
        let c = choice(None, None, "au:inst", 1, "Cutoff", 0.0, 10.0, 4.0);
        let targets = modulation_targets(&p, 0, std::slice::from_ref(&c), 0.0, 0.8);
        assert_eq!(targets.len(), 1);
        // Square LFO at phase 0 is +1: +5 and -2.5 from a base of 2.0.
        assert!((targets[0].1 - 4.5).abs() < 1e-6);
        // A clamped result stays inside the parameter's range.
        let high = choice(None, None, "au:inst", 2, "Gain", 0.0, 10.0, 10.0);
        let p2 = Project {
            json: json!({
                "instruments": [{
                    "name": "Bass",
                    "mod": {
                        "sources": [{"kind": 0, "wave": 4, "rate": 1.0, "bipolar": true}],
                        "routes": [
                            {"src": 0, "dest": MOD_PLUGIN_PARAM, "amount": 1.0, "by": -1,
                             "param": 2, "paramMin": 0.0, "paramMax": 10.0, "paramBase": 10.0}
                        ]
                    }
                }]
            }),
        };
        let targets = modulation_targets(&p2, 0, std::slice::from_ref(&high), 0.0, 0.8);
        assert!((targets[0].1 - 10.0).abs() < 1e-6);
        // A velocity route scales another route's depth through `by`.
        let p3 = Project {
            json: json!({
                "instruments": [{
                    "name": "Bass",
                    "mod": {
                        "sources": [
                            {"kind": 0, "wave": 4, "rate": 1.0, "bipolar": true},
                            {"kind": 4, "bipolar": false}
                        ],
                        "routes": [
                            {"src": 0, "dest": MOD_PLUGIN_PARAM, "amount": 1.0, "by": 1,
                             "param": 2, "paramMin": 0.0, "paramMax": 10.0, "paramBase": 0.0}
                        ]
                    }
                }]
            }),
        };
        let targets = modulation_targets(&p3, 0, std::slice::from_ref(&high), 0.0, 0.5);
        assert!((targets[0].1 - 5.0).abs() < 1e-6);
    }

    #[test]
    fn route_base_prefers_the_stored_base() {
        let c = choice(None, None, "au:inst", 1, "Cutoff", 0.0, 10.0, 4.0);
        assert_eq!(route_base(&json!({"paramBase": 2.5}), &c), 2.5);
        assert_eq!(route_base(&json!({}), &c), 4.0);
    }
}
