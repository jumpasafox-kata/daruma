//! MIDI controller input, live audition and recorded takes for Daruma Native.
//!
//! `edo-host` streams `{"t":"midi"}` events from the machine's input ports.
//! Note-ons sound on the current instrument's audition voice tracks and, when
//! EDIT is armed, write at the cursor like a typed note. With `MIDI REC` armed
//! while the song plays, notes land in a take instead of the cursor; stopping
//! opens the take window to quantize, thin or apply them.

use super::*;
use crate::i18n::tr;
use crate::midi::{
    self, MidiEventKind, MidiLearnBinding, MidiTakeNote, MidiTakeView, TakeTools, TAKE_MAX,
};
use crate::model::{row_seconds, MidiControlEffect, AUDITION_VOICES};

impl NativeApp {
    /// Arm or disarm MIDI recording, mirroring the HTML app's `● MIDI rec`.
    pub(crate) fn set_midi_rec(&mut self, on: bool) {
        self.midi_rec = on;
        if on {
            self.status =
                "MIDI record armed — start playback and play notes; stop to review the take"
                    .into();
        } else if !self.midi_take.is_empty() {
            self.finish_midi_take();
        } else {
            self.status = "MIDI record off".into();
        }
    }

    /// Open the post-record take window when the take has notes; disarm either
    /// way. Without notes the status line is left to the caller.
    pub(super) fn finish_midi_take(&mut self) {
        self.midi_rec = false;
        if self.midi_take.is_empty() {
            return;
        }
        let notes = std::mem::take(&mut self.midi_take);
        let n = notes.len();
        self.status = format!(
            "Recorded {n} MIDI note{} — review the take",
            if n == 1 { "" } else { "s" }
        );
        self.midi_take_view = Some(MidiTakeView {
            notes,
            tools: TakeTools::default(),
            lines: Vec::new(),
            to_write: 0,
            cached: None,
        });
    }

    /// Release every held MIDI key on its audition voice. Called when the
    /// Prefs device choice changes so a note held on the old port cannot stick.
    pub(crate) fn release_midi_voices(&mut self) {
        if self.midi_voices.is_empty() {
            return;
        }
        let voices = std::mem::take(&mut self.midi_voices);
        let msgs: Vec<Value> = voices
            .iter()
            .map(|v| self.project.live_note_off_message(v.inst, v.voice))
            .collect();
        self.host.send(msgs);
    }

    pub(crate) fn discard_midi_take(&mut self) {
        if self.midi_take_view.take().is_some() {
            self.status = "MIDI take discarded".into();
        }
    }

    /// Handle one `{"t":"midi"}` message from the host. Ports other than the
    /// one chosen in Preferences are ignored, so the picker can single out a
    /// controller while the host keeps all its inputs open.
    pub(super) fn handle_host_midi(&mut self, msg: &Value) {
        let Some(ev) = midi::parse_host_midi(msg) else {
            return;
        };
        if !midi::accepts_device(&self.midi_input, &ev.dev) {
            return;
        }
        // Modal screens stop note entry behind them, but a release must still
        // reach its voice so held keys never stick.
        let blocked = self.show_welcome
            || self.browser.open
            || self.param_sheet.is_some()
            || self.tuning_editor.is_some()
            || self.midi_take_view.is_some();
        match ev.kind {
            MidiEventKind::On if !blocked => self.midi_note_on(ev.note, ev.vel),
            MidiEventKind::On => {}
            MidiEventKind::Off => self.midi_note_off(ev.note),
            MidiEventKind::Cc(cc) => {
                self.apply_midi_cc(cc, ev.vel, ev.channel);
            }
        }
    }

    /// The continuous controls MIDI learn can target, with the live labels the
    /// Studio page shows.
    pub(crate) fn midi_controls(&self) -> Vec<(String, String)> {
        midi::learn_controls(&self.project)
    }

    /// True when an overlay or another page hides the Studio Learn card, so a
    /// pending arm must not swallow a controller move behind it.
    pub(super) fn midi_learn_blocked(&self) -> bool {
        self.tab != Tab::Studio
            || self.show_welcome
            || self.browser.open
            || self.param_sheet.is_some()
            || self.tuning_editor.is_some()
            || self.midi_take_view.is_some()
            || self.show_prefs
            || self.show_guide
            || self.chord_wheel.open
            || self.chord_library.open
            || self.rhythm.open
            || self.scale_explorer.open
            || self.spiral.open
    }

    /// One CC from the host. While a Learn button is armed the next CC becomes
    /// the assignment for that control; otherwise the song's map moves every
    /// matching control, as in the HTML app's Studio.
    fn apply_midi_cc(&mut self, cc: u8, value: f32, channel: u8) -> bool {
        let channel = channel.min(15) as i8;
        if self.midi_learn_blocked() {
            self.midi_learn_armed = None;
        }
        if let Some(target) = self.midi_learn_armed.clone() {
            let controls = self.midi_controls();
            if let Some((_, label)) = controls.iter().find(|(id, _)| *id == target) {
                self.push_undo();
                let ok = self.project.set_midi_learn_binding(MidiLearnBinding {
                    cc,
                    channel,
                    target: target.clone(),
                    label: label.clone(),
                });
                if ok {
                    self.dirty = true;
                    self.midi_learn_armed = None;
                    self.status = format!("CC {cc} → {label}");
                    return true;
                }
            }
            self.midi_learn_armed = None;
            self.status = "MIDI learn cancelled — that control is gone".into();
            return false;
        }
        let controls = self.midi_controls();
        let bindings = self.project.midi_learn();
        let mut hits: Vec<String> = Vec::new();
        for binding in bindings {
            if !midi::binding_matches(&binding, cc, channel as u8) {
                continue;
            }
            let Some((_, label)) = controls.iter().find(|(id, _)| *id == binding.target) else {
                continue;
            };
            if self.apply_midi_control(&binding.target, value as f64) {
                hits.push(label.clone());
            }
        }
        if hits.is_empty() {
            return false;
        }
        self.dirty = true;
        self.status = format!("CC {cc} → {}", hits.join(", "));
        true
    }

    /// Apply one learned control and send the host message that makes the move
    /// audible on held voices. Filter moves resend the instrument chain.
    fn apply_midi_control(&mut self, target: &str, value: f64) -> bool {
        let Some(effect) = self.project.apply_midi_control(target, value) else {
            return false;
        };
        let (msgs, chain) = midi_effect_messages(&self.project, effect);
        if let Some(inst) = chain {
            self.send_chain(inst);
        }
        if !msgs.is_empty() {
            self.host.send(msgs);
        }
        true
    }

    fn midi_note_on(&mut self, note: u8, vel: f32) {
        let vel = (vel as f64).clamp(0.05, 1.0);
        self.mod_params.set_velocity(vel);
        let inst = self.instrument;
        if inst >= self.project.instrument_count() {
            return;
        }
        let Some(degree) = self.project.midi_note_to_degree_opt(note as i32) else {
            return;
        };
        if degree < 0.0 {
            return;
        }
        self.start_midi_voice(note, inst, degree, vel);

        // Armed and rolling: hold the note in the take and leave the cursor
        // alone. If the playhead is off any pattern, fall through to entry.
        if self.midi_rec && self.playing {
            if let Some((pattern, row, frac)) = self.midi_capture_position() {
                let tracks = self.project.track_count(pattern);
                if pattern < self.project.pattern_count()
                    && tracks > 0
                    && self.midi_take.len() < TAKE_MAX
                {
                    let track = self.cursor_track.min(tracks - 1);
                    self.midi_take.push(MidiTakeNote {
                        pattern,
                        row,
                        frac,
                        track,
                        degree,
                        vel,
                        inst,
                    });
                    let n = self.midi_take.len();
                    self.status = format!(
                        "MIDI recording: {n} note{} — stop to review the take",
                        if n == 1 { "" } else { "s" }
                    );
                    return;
                }
            }
        }

        // Outside a recorded take the key edits the cursor like a typed note,
        // while EDIT is armed and no floating window is in front.
        if self.edit_mode
            && !self.show_prefs
            && !self.show_guide
            && !self.chord_wheel.open
            && !self.chord_library.open
            && !self.rhythm.open
            && !self.scale_explorer.open
            && self.project.pattern_count() > 0
        {
            self.write_degree(degree);
        }
        let label = degree_name(&self.project, degree.round() as i64);
        let hz = self.project.degree_to_hz(degree);
        self.status = format!("MIDI key {note} → {label} · {hz:.2} Hz");
    }

    fn midi_note_off(&mut self, note: u8) {
        let Some(pos) = self.midi_voices.iter().position(|v| v.note == note) else {
            return;
        };
        let held = self.midi_voices.remove(pos);
        let off = self.project.live_note_off_message(held.inst, held.voice);
        self.host.send(vec![off]);
    }

    /// Start a live note on a free audition voice track. Each held key gets its
    /// own track so its release does not silence the other held keys.
    fn start_midi_voice(&mut self, note: u8, inst: usize, degree: f64, vel: f64) {
        // Live MIDI notes share the audition tracks with Test Note.
        self.stop_test_note();
        // Retrigger: release a voice already holding this key first.
        if let Some(pos) = self.midi_voices.iter().position(|v| v.note == note) {
            let old = self.midi_voices.remove(pos);
            self.host
                .send(vec![self.project.live_note_off_message(old.inst, old.voice)]);
        }
        let voice = match (0..AUDITION_VOICES)
            .find(|slot| !self.midi_voices.iter().any(|v| v.voice == *slot))
        {
            Some(v) => v,
            None => {
                // All four audition voices are held: steal the oldest key.
                let Some(old) = (!self.midi_voices.is_empty()).then(|| self.midi_voices.remove(0))
                else {
                    return;
                };
                self.host
                    .send(vec![self.project.live_note_off_message(old.inst, old.voice)]);
                old.voice
            }
        };
        let Some(on) = self.project.live_note_message(inst, voice, degree, vel) else {
            return;
        };
        let mut msgs = self.live_prelude(inst);
        msgs.push(on);
        self.host.send(msgs);
        self.midi_voices.push(midi::MidiVoice { note, inst, voice });
    }

    /// Messages that bring the host's samples, voice and chain in step with the
    /// open song before a live note plays; the host may not have seen it yet.
    pub(crate) fn live_prelude(&mut self, inst: usize) -> Vec<Value> {
        let mut msgs = Vec::new();
        self.append_samples(&mut msgs);
        msgs.push(chain_message(&self.project, inst));
        msgs.push(self.project.mod_message(inst));
        msgs.push(json!({
            "t": "mix", "inst": inst,
            "gain": self.project.instrument_gain(inst),
            "pan": self.project.instrument_pan(inst),
        }));
        self.host
            .sync_plugins(&self.project, Some(inst), &self.crashed_plugins, &mut msgs);
        msgs
    }

    /// The pattern and row under the playhead, plus the fraction of that row
    /// that has elapsed (0..1), for placing a recorded MIDI note. Uses the
    /// host's own transport frame (interpolated from the last `pos` message)
    /// so a note lands where it was heard; if no fresh host frame is available
    /// it falls back to the wall clock with the host's 50 ms preroll offset.
    fn midi_capture_position(&self) -> Option<(usize, usize, f64)> {
        if self.marks.is_empty() {
            return None;
        }
        let started = self.play_started?;
        let meters = self.host.meters();
        let now = Instant::now();
        // Ignore a pos report that predates this run's Start, so a loop restart
        // cannot briefly read the previous run's frame.
        let frame = if meters.frame_at.is_some_and(|at| at >= started) {
            meters.frame_now(now)
        } else {
            None
        }
        .unwrap_or_else(|| started.elapsed().as_secs_f64() * 48_000.0 - PREROLL_FRAMES);
        let row_frames = row_seconds(self.project.bpm(), self.project.speed()) * 48_000.0;
        let (order, row, frac) = midi::row_at_frame(&self.marks, frame, row_frames)?;
        let pattern = *self.project.order().get(order)?;
        Some((pattern, row, frac))
    }

    /// Write the settled take into the patterns as one undo step.
    fn apply_midi_take(&mut self) {
        let Some(view) = self.midi_take_view.take() else {
            return;
        };
        let settled = midi::settle_take(
            &view.notes,
            |p| self.project.pattern_rows(p),
            view.tools,
        );
        let instruments = self.project.instrument_count();
        let mut writes: Vec<(usize, usize, usize, f64, u64, u64)> = Vec::new();
        for n in &settled {
            let rows = self.project.pattern_rows(n.pattern);
            let tracks = self.project.track_count(n.pattern);
            if n.pattern >= self.project.pattern_count()
                || rows == 0
                || n.track >= tracks
                || instruments == 0
            {
                continue;
            }
            let inst = n.inst.min(instruments - 1) as u64;
            let vol = (n.vel * 64.0).round().clamp(0.0, 64.0) as u64;
            writes.push((
                n.pattern,
                n.row.min(rows - 1),
                n.track,
                n.degree.round().max(0.0),
                vol,
                inst,
            ));
        }
        if writes.is_empty() {
            self.status = "The take had no row to write to".into();
            return;
        }
        self.push_undo();
        let mut written = 0;
        for (pattern, row, track, degree, vol, inst) in writes {
            if self.project.set_note(pattern, row, track, degree, inst) {
                self.project.set_cell_vol(pattern, row, track, Some(vol));
                written += 1;
            }
        }
        if written == 0 {
            self.undo.pop();
            self.status = "The take had no row to write to".into();
            return;
        }
        self.dirty = true;
        self.status = format!(
            "Wrote {written} recorded note{} to the pattern",
            if written == 1 { "" } else { "s" }
        );
    }

    /// Draw the post-record take window: note list, quantize and monophonic
    /// switches, and the apply/discard buttons.
    pub(super) fn midi_take_window(&mut self, ctx: &egui::Context) {
        let Some(view) = self.midi_take_view.as_mut() else {
            return;
        };
        // Rebuild the settled list only when the take opens or its tools change.
        let key = (view.tools, view.notes.len());
        if view.cached != Some(key) {
            let project = &self.project;
            let settled = midi::settle_take(
                &view.notes,
                |p| project.pattern_rows(p),
                view.tools,
            );
            view.to_write = settled.len();
            view.lines = settled
                .iter()
                .map(|n| {
                    midi::take_note_line(
                        n,
                        &project.pattern_name(n.pattern),
                        &project.track_name(n.track),
                    )
                })
                .collect();
            view.cached = Some(key);
        }
        let total = view.notes.len();
        let to_write = view.to_write;
        let lines = &view.lines;
        let mut tools = view.tools;
        let mut apply = false;
        let mut discard = false;
        let mut close = false;
        // A real modal: its backdrop blocks clicks on the editor behind it.
        egui::Modal::new(egui::Id::new("midi_take_modal")).show(ctx, |ui| {
            ui.set_width(620.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tr("MIDI take"))
                        .size(16.0)
                        .strong()
                        .color(pal().text),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("x").clicked() {
                        close = true;
                    }
                });
            });
            ui.separator();
            ui.label(
                RichText::new(format!(
                    "{total} recorded note{} → {to_write} to write",
                    if total == 1 { "" } else { "s" }
                ))
                .size(12.0)
                .strong()
                .color(pal().text),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.checkbox(&mut tools.quantize, tr("Quantize to nearest row"));
                ui.checkbox(
                    &mut tools.monophonic,
                    tr("Make monophonic (last note per row and track)"),
                );
            });
            ui.add_space(6.0);
            if lines.is_empty() {
                ui.label(
                    RichText::new(tr("The take had no row to write to"))
                        .size(11.0)
                        .color(pal().dim),
                );
            } else {
                egui::ScrollArea::vertical()
                    .max_height(300.0)
                    .show_rows(ui, 16.0, lines.len(), |ui, range| {
                        for line in &lines[range] {
                            ui.label(
                                RichText::new(line)
                                    .monospace()
                                    .size(11.0)
                                    .color(pal().text_2),
                            );
                        }
                    });
            }
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary_btn(ui, &tr("Apply to pattern"), false).clicked() {
                    apply = true;
                }
                if btn(ui, &tr("Discard"), false).clicked() {
                    discard = true;
                }
            });
        });
        if let Some(v) = self.midi_take_view.as_mut() {
            v.tools = tools;
        }
        if apply {
            self.apply_midi_take();
        } else if discard || close {
            self.discard_midi_take();
        }
    }
}

/// Host messages for one learned control move, plus an instrument index when
/// the move needs a full chain resend. Audio-lane gain is kept in the song
/// only: Native has no audio-lane playback yet, and host tracks 18 and 19 are
/// audition voices, so sending `trkmix` there would change held MIDI notes.
fn midi_effect_messages(
    project: &Project,
    effect: MidiControlEffect,
) -> (Vec<Value>, Option<usize>) {
    match effect {
        MidiControlEffect::Master => (
            vec![json!({"t": "master", "v": project.master_gain()})],
            None,
        ),
        MidiControlEffect::Tempo => (
            vec![json!({"t": "tempo", "bpm": project.bpm()})],
            None,
        ),
        MidiControlEffect::Swing => (Vec::new(), None),
        MidiControlEffect::TrackGain(tr) => (vec![json!({
            "t": "trkmix", "trk": tr, "gain": project.track_gain(tr)
        })], None),
        MidiControlEffect::ReturnGain(r) => {
            let bus = project.return_bus(r);
            (vec![super::boards::return_message(r, &bus)], None)
        }
        MidiControlEffect::InstrumentChain(inst) => (Vec::new(), Some(inst)),
        MidiControlEffect::AudioGain(_) => (Vec::new(), None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn learned_controls_build_the_host_messages() {
        let mut project = Project::from_json_str(
            r#"{"patterns":[],
                "tracks":[{"name":"Kick","gain":1}],
                "returns":[{"name":"Room","gain":0.7}],
                "instruments":[{"name":"Bass","cutoff":900,"res":0.3}],
                "audioTracks":[{"name":"Audio 1","gain":0.9}]}"#,
        )
        .unwrap();
        let effect = project.apply_midi_control("master", 0.5).unwrap();
        let (msgs, chain) = midi_effect_messages(&project, effect);
        assert_eq!(msgs, vec![json!({"t": "master", "v": 0.7})]);
        assert_eq!(chain, None);

        let effect = project.apply_midi_control("tempo", 0.5).unwrap();
        let (msgs, chain) = midi_effect_messages(&project, effect);
        assert_eq!(msgs, vec![json!({"t": "tempo", "bpm": 510.0})]);
        assert_eq!(chain, None);

        let effect = project.apply_midi_control("track:0:gain", 0.4).unwrap();
        let (msgs, chain) = midi_effect_messages(&project, effect);
        assert_eq!(msgs, vec![json!({"t": "trkmix", "trk": 0, "gain": 0.4})]);
        assert_eq!(chain, None);

        let effect = project.apply_midi_control("return:0:gain", 0.3).unwrap();
        let (msgs, chain) = midi_effect_messages(&project, effect);
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0]["t"], "ret");
        assert_eq!(msgs[0]["ret"], 0);
        assert!((msgs[0]["gain"].as_f64().unwrap() - 0.3).abs() < 1e-9);
        assert_eq!(chain, None);

        let effect = project.apply_midi_control("inst:0:cutoff", 0.5).unwrap();
        assert!((project.instrument_amp(0).cutoff - 8050.0).abs() < 1e-6);
        let (msgs, chain) = midi_effect_messages(&project, effect);
        assert!(msgs.is_empty());
        assert_eq!(chain, Some(0));

        let effect = project.apply_midi_control("inst:0:res", 0.25).unwrap();
        assert!((project.instrument_amp(0).res - 0.25).abs() < 1e-9);
        let (msgs, chain) = midi_effect_messages(&project, effect);
        assert!(msgs.is_empty());
        assert_eq!(chain, Some(0));

        let effect = project.apply_midi_control("swing", 0.5).unwrap();
        let (msgs, chain) = midi_effect_messages(&project, effect);
        assert!(msgs.is_empty());
        assert_eq!(chain, None);

        let effect = project.apply_midi_control("audio:0:gain", 0.25).unwrap();
        assert!((project.audio_track_gain(0) - 0.25).abs() < 1e-9);
        let (msgs, chain) = midi_effect_messages(&project, effect);
        assert!(msgs.is_empty());
        assert_eq!(chain, None);
    }

    #[test]
    fn take_tools_settle_as_the_window_shows_them() {
        let notes = vec![
            MidiTakeNote {
                pattern: 0,
                row: 1,
                frac: 0.7,
                track: 0,
                degree: 36.0,
                vel: 0.5,
                inst: 0,
            },
            MidiTakeNote {
                pattern: 0,
                row: 2,
                frac: 0.1,
                track: 0,
                degree: 40.0,
                vel: 0.8,
                inst: 0,
            },
            MidiTakeNote {
                pattern: 0,
                row: 2,
                frac: 0.1,
                track: 1,
                degree: 43.0,
                vel: 0.9,
                inst: 0,
            },
        ];
        let settled = midi::settle_take(
            &notes,
            |_| 4,
            TakeTools {
                quantize: true,
                monophonic: true,
            },
        );
        // The first two notes land on the same row and track; the last on that
        // row keeps it, while the other track's note survives.
        assert_eq!(settled.len(), 2);
        assert_eq!(settled[0].row, 2);
        assert_eq!(settled[0].degree, 40.0);
        assert_eq!(settled[1].row, 2);
        assert_eq!(settled[1].degree, 43.0);
    }
}
