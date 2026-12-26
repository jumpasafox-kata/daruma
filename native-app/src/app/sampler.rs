//! Sampler actions: zone selection, destructive waveform edits with their own
//! undo stack, WAV import and zone preview.

use super::*;
use crate::sampler::{self as audio, SampleAudio, SampleOp};
use std::sync::Arc;

/// UI actions the Sampler tab collects while it paints, applied after layout.
pub(crate) enum SamplerAct {
    SelectZone(usize),
    PickBank(usize),
    AddZoneFromBank,
    LoadWav,
    RemoveZone(usize),
    DuplicateZone(usize),
    SplitVelocity(usize),
    DistributeRanges,
    SpanOctave,
    FillRange,
    PreviewZone(usize),
    Edit(SampleOp),
    Undo,
    Slice,
}

impl NativeApp {
    /// Decoded audio for the selected zone's sample, cached until the next
    /// edit or zone change.
    pub(crate) fn sampler_audio(&mut self, sample_id: &str) -> Option<Arc<SampleAudio>> {
        if let Some((id, rev, cached)) = &self.sampler_audio_cache {
            if id == sample_id && *rev == self.sampler_rev {
                return Some(cached.clone());
            }
        }
        let raw = self.project.json.get("samples")?.get(sample_id)?;
        let decoded = audio::decode_sample(raw)?;
        let arc = Arc::new(decoded);
        self.sampler_audio_cache = Some((sample_id.to_string(), self.sampler_rev, arc.clone()));
        Some(arc)
    }

    /// Send one bank entry to the host, replacing any copy it holds.
    fn send_sample_now(&self, sample_id: &str) {
        if let Some(msg) = self.project.sample_message(sample_id) {
            self.host.send(vec![msg]);
        }
    }

    /// Write one edited zone back, with a coalesced undo entry.
    pub(crate) fn apply_sampler_zone_edit(&mut self, inst: usize, zi: usize, prev: Value, next: Value) {
        if inst >= self.project.instrument_count() {
            return;
        }
        let Some(slot) = self.project.json["instruments"][inst]["zones"].get_mut(zi) else {
            return;
        };
        if *slot == next {
            return;
        }
        *slot = next;
        self.dirty = true;
        let key = format!("zone:{inst}:{zi}");
        self.push_zone_undo(inst, zi, prev, Some(&key));
    }

    /// Apply every action the Sampler tab gathered this frame. `zi` is the
    /// zone the tab was showing, which the waveform tools act on.
    pub(crate) fn apply_sampler_actions(&mut self, inst: usize, zi: usize, acts: Vec<SamplerAct>) {
        for act in acts {
            match act {
                SamplerAct::SelectZone(i) => {
                    let zc = self.project.zone_count(inst);
                    self.sampler_zone = i.min(zc.saturating_sub(1));
                    self.sampler_sel_drag = None;
                    self.sampler_marker = None;
                }
                SamplerAct::PickBank(i) => {
                    self.zone_pick = i;
                }
                SamplerAct::AddZoneFromBank => {
                    let samples = self.project.sample_ids();
                    let Some(sid) = samples
                        .get(self.zone_pick.min(samples.len().saturating_sub(1)))
                        .cloned()
                    else {
                        self.status = "The sample bank is empty".into();
                        continue;
                    };
                    self.push_undo();
                    if self.project.add_zone(inst, &sid) {
                        self.sampler_zone = self.project.zone_count(inst).saturating_sub(1);
                        self.sampler_sel_key = (usize::MAX, usize::MAX, String::new(), 0);
                        self.sampler_sel_drag = None;
                        self.sampler_marker = None;
                        self.dirty = true;
                        self.status = format!("Added zone for {}", self.project.sample_name(&sid));
                    } else {
                        self.undo.pop();
                        self.status = "Could not add that sample as a zone".into();
                    }
                }
                SamplerAct::LoadWav => self.sampler_load_wav(inst),
                SamplerAct::RemoveZone(zi) => {
                    if self.project.zone_count(inst) <= 1 {
                        self.status = "A sampler needs at least one zone".into();
                        continue;
                    }
                    self.push_undo();
                    if let Some(arr) = self.project.json["instruments"][inst]["zones"].as_array_mut() {
                        if zi < arr.len() {
                            arr.remove(zi);
                        }
                    }
                    self.sampler_zone = self.sampler_zone.min(self.project.zone_count(inst).saturating_sub(1));
                    self.sampler_sel_key = (usize::MAX, usize::MAX, String::new(), 0);
                    self.dirty = true;
                    self.status = "Removed sample zone".into();
                }
                SamplerAct::DuplicateZone(zi) => {
                    let Some(z) = self.project.json["instruments"][inst]["zones"].get(zi).cloned() else {
                        continue;
                    };
                    self.push_undo();
                    if let Some(arr) = self.project.json["instruments"][inst]["zones"].as_array_mut() {
                        arr.push(z);
                    }
                    self.sampler_zone = self.project.zone_count(inst).saturating_sub(1);
                    self.sampler_sel_key = (usize::MAX, usize::MAX, String::new(), 0);
                    self.dirty = true;
                    self.status = format!("Duplicated zone {:02}", zi);
                }
                SamplerAct::SplitVelocity(zi) => {
                    let Some(z) = self.project.json["instruments"][inst]["zones"].get(zi).cloned() else {
                        continue;
                    };
                    self.push_undo();
                    if let Some(zones) = self.project.json["instruments"][inst]["zones"].as_array_mut() {
                        if let Some(soft) = zones.get_mut(zi) {
                            soft["velLo"] = json!(0);
                            soft["velHi"] = json!(63);
                        }
                        let mut hard = z;
                        hard["velLo"] = json!(64);
                        hard["velHi"] = json!(127);
                        zones.push(hard);
                    }
                    self.sampler_zone = self.project.zone_count(inst).saturating_sub(1);
                    self.sampler_sel_key = (usize::MAX, usize::MAX, String::new(), 0);
                    self.dirty = true;
                    self.status = "Split zone into soft (0–63) and hard (64–127) velocity layers".into();
                }
                SamplerAct::DistributeRanges => {
                    let zc = self.project.zone_count(inst);
                    if zc == 0 {
                        continue;
                    }
                    self.push_undo();
                    let max = (self.project.tuning_divisions() * 5.0).max(60.0).round() as i64;
                    if let Some(zones) = self.project.json["instruments"][inst]["zones"].as_array_mut() {
                        for (i, z) in zones.iter_mut().enumerate() {
                            let lo = (i as i64 * (max + 1)) / zc as i64;
                            let hi = (((i as i64 + 1) * (max + 1)) / zc as i64 - 1).max(lo);
                            z["lo"] = json!(lo);
                            z["hi"] = json!(hi);
                        }
                    }
                    self.dirty = true;
                    self.status = format!("Spread {zc} zones evenly across degrees 0–{max}");
                }
                SamplerAct::SpanOctave => {
                    let dpo = self.project.tuning_divisions().round().max(1.0) as i64;
                    let Some(prev) = self.project.json["instruments"][inst]["zones"].get(zi).cloned() else {
                        continue;
                    };
                    let mut next = prev.clone();
                    let root = next.get("root").and_then(|v| v.as_i64()).unwrap_or(0);
                    next["lo"] = json!(root);
                    next["hi"] = json!(root + dpo - 1);
                    self.apply_sampler_zone_edit(inst, zi, prev, next);
                    self.status = format!("Zone mapped from {root} through {} (one octave)", root + dpo - 1);
                }
                SamplerAct::FillRange => {
                    let hi = (self.project.tuning_divisions() * 5.0).max(60.0).round() as i64;
                    let Some(prev) = self.project.json["instruments"][inst]["zones"].get(zi).cloned() else {
                        continue;
                    };
                    let mut next = prev.clone();
                    next["lo"] = json!(0);
                    next["hi"] = json!(hi);
                    self.apply_sampler_zone_edit(inst, zi, prev, next);
                    self.status = format!("Zone mapped across degrees 0–{hi}");
                }
                SamplerAct::PreviewZone(zi) => self.preview_zone(inst, zi),
                SamplerAct::Edit(op) => self.apply_sample_op(inst, zi, op),
                SamplerAct::Undo => self.undo_sample_edit(inst, zi),
                SamplerAct::Slice => self.slice_sampler_zone(inst, zi),
            }
        }
    }

    /// Apply one destructive waveform tool to the selected zone's sample and
    /// store the old buffer (and any zone windows it moved) for Undo.
    pub(crate) fn apply_sample_op(&mut self, inst: usize, zi: usize, op: SampleOp) {
        let Some(zone) = self.project.json["instruments"]
            .get(inst)
            .and_then(|i| i.get("zones"))
            .and_then(|z| z.get(zi))
        else {
            return;
        };
        let sid = zone
            .get("sampleId")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if sid.is_empty() {
            return;
        }
        let Some(prev_sample) = self
            .project
            .json
            .get("samples")
            .and_then(|s| s.get(sid.as_str()))
            .cloned()
        else {
            self.status = "That zone has no sample to edit".into();
            return;
        };
        let Some(mut pcm) = audio::decode_sample(&prev_sample) else {
            self.status = "That sample is silent — nothing to edit".into();
            return;
        };
        let old_frames = pcm.frames();
        let a = self.sampler_sel.0.min(self.sampler_sel.1).min(old_frames);
        let b = self.sampler_sel.0.max(self.sampler_sel.1).min(old_frames);
        if matches!(op, SampleOp::Trim | SampleOp::FadeIn | SampleOp::FadeOut)
            && b.saturating_sub(a) < 2
        {
            self.status = format!("Select a range first to {}", op.label());
            return;
        }
        let mut zones_prev: Vec<(usize, usize, Value)> = Vec::new();
        let changed = match op {
            SampleOp::Trim => {
                if pcm.trim(a, b) {
                    zones_prev = self.project.trim_sample_zones(&sid, old_frames, a, b);
                    true
                } else {
                    false
                }
            }
            SampleOp::FadeIn => pcm.fade(a, b, false),
            SampleOp::FadeOut => pcm.fade(a, b, true),
            SampleOp::Normalize => pcm.normalize(),
            SampleOp::Reverse => pcm.reverse(),
            SampleOp::Mono => pcm.mono(),
            SampleOp::GainDown => pcm.gain_db(-3.0),
            SampleOp::GainUp => pcm.gain_db(3.0),
        };
        if !changed {
            self.status = match op {
                SampleOp::Normalize => "This sample is silent — nothing to normalize".into(),
                SampleOp::Mono => "This sample is already mono".into(),
                SampleOp::Reverse => "This sample is too short to reverse".into(),
                SampleOp::Trim => "Select at least two frames to trim".into(),
                _ => format!("Nothing changed ({})", op.label()),
            };
            return;
        }
        let next_sample = audio::store_sample(&prev_sample, &pcm);
        self.project.json["samples"][sid.as_str()] = next_sample;
        self.sampler_undo.push(SamplerUndo {
            sample_id: sid.clone(),
            sample: prev_sample,
            zones: zones_prev,
            label: op.label().to_string(),
        });
        if self.sampler_undo.len() > 16 {
            self.sampler_undo.remove(0);
        }
        // Song snapshots keep zone windows for the old sample length, so a
        // song Undo after a sample edit would point at stale frames. Sample
        // edits clear song history and undo from `sampler_undo` instead.
        self.undo.clear();
        self.redo.clear();
        self.ps_undo_coalesce = None;
        self.sampler_rev = self.sampler_rev.wrapping_add(1);
        let new_frames = pcm.frames();
        if op == SampleOp::Trim {
            self.sampler_sel = (0, new_frames);
        } else {
            self.sampler_sel = (
                self.sampler_sel.0.min(new_frames),
                self.sampler_sel.1.min(new_frames),
            );
        }
        self.sampler_sel_key = (inst, zi, sid.clone(), new_frames);
        self.dirty = true;
        self.send_sample_now(&sid);
        self.status = format!("Sampler · {} · {}", self.project.sample_name(&sid), op.label());
    }

    /// Restore the last destructive sample edit from the Sampler's own stack.
    pub(crate) fn undo_sample_edit(&mut self, inst: usize, _zi: usize) {
        let Some(u) = self.sampler_undo.pop() else {
            self.status = "No sample edit to undo".into();
            return;
        };
        if !self.project.json.get("samples").is_some_and(|s| s.is_object()) {
            self.project.json["samples"] = json!({});
        }
        self.project.json["samples"][u.sample_id.as_str()] = u.sample;
        for (inst, zi, win) in &u.zones {
            let Some(slot) = self.project.json["instruments"]
                .get_mut(*inst)
                .and_then(|i| i.get_mut("zones"))
                .and_then(|z| z.get_mut(*zi))
            else {
                continue;
            };
            if slot.get("sampleId").and_then(|v| v.as_str())
                != win.get("sampleId").and_then(|v| v.as_str())
            {
                continue;
            }
            slot["start"] = win.get("start").cloned().unwrap_or(json!(0));
            slot["end"] = win.get("end").cloned().unwrap_or(json!(0));
            if let Some(lp) = win.get("loop") {
                slot["loop"] = lp.clone();
            }
        }
        self.sampler_rev = self.sampler_rev.wrapping_add(1);
        self.sampler_sel_key = (usize::MAX, usize::MAX, String::new(), 0);
        self.sampler_sel_drag = None;
        self.sampler_marker = None;
        self.sampler_zone = self.sampler_zone.min(self.project.zone_count(inst).saturating_sub(1));
        self.dirty = true;
        self.send_sample_now(&u.sample_id);
        self.status = format!("Undid sample {}", u.label);
    }

    /// Slice this zone's sample over the selection (or the whole file) and
    /// make a new sampler instrument whose keys play the slices in order.
    pub(crate) fn slice_sampler_zone(&mut self, inst: usize, zi: usize) {
        let Some(zone) = self.project.json["instruments"]
            .get(inst)
            .and_then(|i| i.get("zones"))
            .and_then(|z| z.get(zi))
        else {
            return;
        };
        let sid = zone
            .get("sampleId")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let Some(sample_entry) = self
            .project
            .json
            .get("samples")
            .and_then(|s| s.get(sid.as_str()))
            .cloned()
        else {
            self.status = "That zone has no sample to slice".into();
            return;
        };
        let Some(pcm) = audio::decode_sample(&sample_entry) else {
            self.status = "That sample is silent — nothing to slice".into();
            return;
        };
        let frames = pcm.frames();
        let a = self.sampler_sel.0.min(self.sampler_sel.1).min(frames);
        let b = self.sampler_sel.0.max(self.sampler_sel.1).min(frames);
        let (start, end) = if b.saturating_sub(a) >= 2 {
            (a, b)
        } else {
            (0, frames)
        };
        let spans = audio::plan_slices(
            &pcm,
            start,
            end,
            self.sampler_slice_transient,
            self.sampler_slice_count,
            self.sampler_slice_sens,
        );
        if spans.len() < 2 {
            self.status = "No slices found — lower the sensitivity or use Equal slices".into();
            return;
        }
        let dpo = self.project.tuning_divisions().round().max(1.0) as i64;
        let first = (self.octave as i64 * dpo).max(0);
        let name = format!("{} slices", self.project.sample_name(&sid));
        self.push_undo();
        let (new_inst, new_track) = self.project.add_instrument(&name);
        let zones: Vec<Value> = spans
            .iter()
            .enumerate()
            .map(|(i, (a, b))| {
                let degree = first + i as i64;
                json!({
                    "sampleId": sid, "lo": degree, "hi": degree, "root": degree, "mute": false,
                    "gain": 0.0, "tune": 0.0, "velLo": 0, "velHi": 127,
                    "start": a, "end": b, "loop": {"on": false, "start": 0, "end": 0}
                })
            })
            .collect();
        let o = &mut self.project.json["instruments"][new_inst];
        o["name"] = json!(name);
        o["source"] = json!("sample");
        o["gain"] = json!(0.6);
        o["mono"] = json!(false);
        o["zones"] = json!(zones);
        if let Some(obj) = o.as_object_mut() {
            obj.remove("plugin");
            obj.remove("pluginState");
        }
        self.focus_new_instrument(new_inst, new_track);
        self.inst_tab = InstTab::Sampler;
        self.sampler_zone = 0;
        self.sampler_sel_key = (usize::MAX, usize::MAX, String::new(), 0);
        self.sampler_sel_drag = None;
        self.sampler_marker = None;
        self.dirty = true;
        self.status = format!(
            "Sliced into {} zones — play degrees {first}–{}",
            spans.len(),
            first + spans.len() as i64 - 1
        );
    }

    /// Import a WAV file into the bank and add it as a zone on this instrument.
    pub(crate) fn sampler_load_wav(&mut self, inst: usize) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("WAV audio", &["wav", "wave"])
            .pick_file()
        else {
            return;
        };
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Sample".into());
        let mut pcm = match std::fs::read(&path)
            .map_err(|e| format!("{e}"))
            .and_then(|bytes| audio::decode_wav(&bytes))
        {
            Ok(pcm) => pcm,
            Err(e) => {
                self.status = format!("WAV import failed: {e}");
                return;
            }
        };
        pcm.name = name.clone();
        self.push_undo();
        let id = self.project.add_sample(&name, &pcm);
        if !self.project.add_zone(inst, &id) {
            self.undo.pop();
            self.status = "Could not add the sample to this instrument".into();
            return;
        }
        self.sampler_zone = self.project.zone_count(inst).saturating_sub(1);
        self.sampler_sel_key = (usize::MAX, usize::MAX, String::new(), 0);
        self.sampler_sel_drag = None;
        self.sampler_marker = None;
        self.sampler_rev = self.sampler_rev.wrapping_add(1);
        self.dirty = true;
        self.send_sample_now(&id);
        self.status = format!(
            "Loaded {} · {} frames · {:.0} Hz",
            name,
            pcm.frames(),
            pcm.rate.round()
        );
    }

    /// Audition one chosen zone at its root, even when muted or covered by
    /// another zone.
    pub(crate) fn preview_zone(&mut self, inst: usize, zi: usize) {
        self.release_picker_holds();
        self.stop_roll_audition();
        self.stop_test_note();
        if !self.host_online {
            self.host.connect();
            self.status = "Audio host is offline — start edo-host to hear the preview".into();
            return;
        }
        let Some(on) = self.project.zone_audition_message(inst, zi, 0.85) else {
            self.status = "That zone has no sample to preview".into();
            return;
        };
        let mut msgs = Vec::new();
        self.append_samples(&mut msgs);
        msgs.push(chain_message(&self.project, inst));
        msgs.push(self.project.mod_message(inst));
        msgs.push(json!({
            "t": "mix", "inst": inst,
            "gain": self.project.instrument_gain(inst),
            "pan": self.project.instrument_pan(inst),
        }));
        msgs.push(on);
        self.host.send(msgs);
        self.test_note = Some((Instant::now(), inst, 1));
        let name = self.project.json["instruments"][inst]["zones"][zi]
            .get("sampleId")
            .and_then(|v| v.as_str())
            .map(|id| self.project.sample_name(id))
            .unwrap_or_else(|| "zone".into());
        self.status = format!("Heard {name}");
    }
}
