//! App settings saved through eframe storage.
//!
//! eframe keeps its state in one RON file under the platform data directory
//! (`eframe::storage_dir(APP_ID)`). `eframe::set_value` / `get_value` serialize
//! this struct into that file with serde, next to egui's own memory and window
//! state. Window size and position and the resizable panel widths are saved by
//! eframe and egui themselves; this holds the editor settings that only the
//! native app knows.

use crate::chordlibrary::ChordLibrary;
use crate::model::Project;
use eframe::Storage;
use serde::{Deserialize, Serialize};

/// The app id eframe uses for the storage folder and the Wayland app id.
pub const APP_ID: &str = "daruma-native";

/// The storage key for this struct inside eframe's file.
pub const SETTINGS_KEY: &str = "daruma-native-settings";

/// Fold state of the native side panels. Kept in one value with a named field
/// per panel, so the app saves and restores the whole layout together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelLayout {
    /// Left rail folded to a slim edge strip.
    pub left_min: bool,
    /// Right instrument inspector folded to a slim edge strip.
    pub right_min: bool,
    /// Open state of the four left cards.
    pub tuning_open: bool,
    pub order_open: bool,
    pub instruments_open: bool,
    pub song_open: bool,
}

impl Default for PanelLayout {
    fn default() -> Self {
        Self {
            left_min: false,
            right_min: false,
            tuning_open: true,
            order_open: true,
            instruments_open: true,
            song_open: true,
        }
    }
}

/// Editor settings kept across restarts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub pattern: usize,
    pub cursor_row: usize,
    pub cursor_track: usize,
    pub octave: i32,
    pub instrument: usize,
    /// Interface language code: en, ru, zh-Hans, es, fr or ar.
    pub locale: String,
    /// Palette id from `theme::THEMES`; "default" is the original charcoal look.
    pub theme: String,
    /// Saved voicings, progressions and named root motions. Kept outside the
    /// song, like the HTML app's chord library, so it travels between projects.
    pub chord_library: ChordLibrary,
    /// MIDI input port to listen to, from the host's open ports. Empty listens
    /// to every connected controller.
    pub midi_input: String,
    /// The user's own tunings, kept outside any one song like the web app's
    /// tuning bank, so a scale travels between projects.
    pub tuning_bank: Vec<crate::tuning::SavedTuning>,
    /// Side panel fold state; old files without it open all panels.
    pub panels: PanelLayout,
    /// First note column spelling (a `Notation::id`), default "names".
    pub notation: String,
    /// Every active note column, primary first (a list of `Notation::id`).
    pub columns: Vec<String>,
    /// Euclidean generator lines; `None` seeds the first-run pair on open.
    pub euclid_lines: Option<Vec<crate::generative::EuclidUiLine>>,
    /// PolyMetatron controls; `None` picks a fresh seed on first open.
    pub generator: Option<crate::generative::GenerativeOptions>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            pattern: 0,
            cursor_row: 0,
            cursor_track: 0,
            octave: 4,
            instrument: 0,
            locale: "en".into(),
            theme: "default".into(),
            chord_library: ChordLibrary::default(),
            midi_input: String::new(),
            tuning_bank: Vec::new(),
            panels: PanelLayout::default(),
            notation: "names".into(),
            columns: Vec::new(),
            euclid_lines: None,
            generator: None,
        }
    }
}

impl Settings {
    /// Read the settings from eframe storage, or use the defaults.
    pub fn load(storage: Option<&dyn Storage>) -> Self {
        let mut settings = storage
            .and_then(|s| eframe::get_value::<Settings>(s, SETTINGS_KEY))
            .unwrap_or_default();
        // Drop corrupt shelf entries and clamp stored ranges on read; the rest
        // of the settings still load.
        settings.chord_library = settings.chord_library.normalised();
        settings.tuning_bank = crate::tuning::normalise_bank(std::mem::take(&mut settings.tuning_bank));
        if crate::notation::Notation::from_id(&settings.notation).is_none() {
            settings.notation = "names".into();
        }
        settings.columns.retain(|id| crate::notation::Notation::from_id(id).is_some());
        settings.euclid_lines = settings
            .euclid_lines
            .take()
            .map(crate::generative::normalise_euclid_lines);
        settings.generator = settings
            .generator
            .take()
            .map(|g| crate::generative::normalize_generative_options(&g));
        settings
    }

    /// Write the settings into eframe storage.
    pub fn save(&self, storage: &mut dyn Storage) {
        eframe::set_value(storage, SETTINGS_KEY, self);
    }

    /// Keep saved indices inside the loaded project's bounds. A restart can
    /// open a different, smaller project than the one the settings came from.
    pub fn clamped(mut self, project: &Project) -> Self {
        self.octave = self.octave.clamp(0, 9);
        let patterns = project.pattern_count();
        if patterns == 0 {
            self.pattern = 0;
            self.cursor_row = 0;
            self.cursor_track = 0;
        } else {
            self.pattern = self.pattern.min(patterns - 1);
            let rows = project.pattern_rows(self.pattern);
            self.cursor_row = if rows == 0 {
                0
            } else {
                self.cursor_row.min(rows - 1)
            };
            let tracks = project.track_count(self.pattern);
            self.cursor_track = if tracks == 0 {
                0
            } else {
                self.cursor_track.min(tracks - 1)
            };
        }
        let instruments = project.instrument_count();
        self.instrument = if instruments == 0 {
            0
        } else {
            self.instrument.min(instruments - 1)
        };
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A small file-backed storage with the same contract as eframe's own:
    /// a key-value map flushed to one file, values serialized with serde.
    struct TestStorage {
        path: PathBuf,
        kv: HashMap<String, String>,
    }

    impl TestStorage {
        fn open(path: PathBuf) -> Self {
            let kv = std::fs::read_to_string(&path)
                .ok()
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default();
            Self { path, kv }
        }
    }

    impl Storage for TestStorage {
        fn get_string(&self, key: &str) -> Option<String> {
            self.kv.get(key).cloned()
        }

        fn set_string(&mut self, key: &str, value: String) {
            self.kv.insert(key.to_owned(), value);
        }

        fn flush(&mut self) {
            if let Some(parent) = self.path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let text = serde_json::to_string(&self.kv).unwrap();
            std::fs::write(&self.path, text).unwrap();
        }
    }

    fn temp_path(name: &str) -> PathBuf {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "daruma-native-settings-test-{}-{}-{}.json",
            std::process::id(),
            n,
            name
        ))
    }

    #[test]
    fn settings_write_and_load_again() {
        let path = temp_path("roundtrip");
        let _ = std::fs::remove_file(&path);
        let wanted = Settings {
            pattern: 3,
            cursor_row: 17,
            cursor_track: 2,
            octave: 6,
            instrument: 4,
            locale: "ru".into(),
            theme: "daruma-yoru".into(),
            chord_library: ChordLibrary::default(),
            midi_input: "Keystation".into(),
            tuning_bank: Vec::new(),
            panels: PanelLayout {
                left_min: true,
                right_min: false,
                order_open: false,
                song_open: false,
                ..PanelLayout::default()
            },
            notation: "sargam".into(),
            columns: vec!["sargam".into(), "jianpu".into()],
            euclid_lines: Some(vec![crate::generative::EuclidUiLine {
                track: 1,
                pulses: 5,
                steps: 16,
                rotate: 2,
                note: "G-4".into(),
                vol: 40,
            }]),
            generator: Some(crate::generative::GenerativeOptions {
                seed: 1234,
                bars: 8,
                density: 0.6,
                evolution: 0.7,
                intro: false,
                breakbeats: true,
            }),
        };
        {
            let mut storage = TestStorage::open(path.clone());
            wanted.save(&mut storage);
            storage.flush();
        }
        assert!(path.exists(), "the settings file was not written");
        let storage = TestStorage::open(path.clone());
        let loaded = Settings::load(Some(&storage));
        assert_eq!(loaded, wanted);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn older_settings_without_panel_layout_keep_panels_open() {
        // A file written before the panel fold controls existed has no panel
        // fields. Decode it through the real eframe storage path: the song
        // settings must survive and both rails plus all four cards stay open.
        #[derive(Serialize)]
        struct OldSettings {
            pattern: usize,
            locale: String,
            theme: String,
        }
        let path = temp_path("old-panel-layout");
        let _ = std::fs::remove_file(&path);
        {
            let mut storage = TestStorage::open(path.clone());
            eframe::set_value(
                &mut storage,
                SETTINGS_KEY,
                &OldSettings {
                    pattern: 3,
                    locale: "ru".into(),
                    theme: "daruma-yoru".into(),
                },
            );
            storage.flush();
        }
        let storage = TestStorage::open(path.clone());
        let loaded = Settings::load(Some(&storage));
        assert_eq!(loaded.pattern, 3);
        assert_eq!(loaded.locale, "ru");
        assert_eq!(loaded.theme, "daruma-yoru");
        assert_eq!(loaded.panels, PanelLayout::default());
        assert!(!loaded.panels.left_min);
        assert!(!loaded.panels.right_min);
        assert!(loaded.panels.tuning_open);
        assert!(loaded.panels.order_open);
        assert!(loaded.panels.instruments_open);
        assert!(loaded.panels.song_open);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn missing_or_broken_storage_falls_back_to_defaults() {
        let path = temp_path("defaults");
        let _ = std::fs::remove_file(&path);
        assert_eq!(Settings::load(None), Settings::default());
        let storage = TestStorage::open(path.clone());
        assert_eq!(Settings::load(Some(&storage)), Settings::default());
        // A bad stored value must not stop the app from opening.
        let mut broken = TestStorage::open(path.clone());
        broken.set_string(SETTINGS_KEY, "not a settings value".into());
        assert_eq!(Settings::load(Some(&broken)), Settings::default());
    }

    #[test]
    fn out_of_range_values_are_clamped_to_the_project() {
        let project = crate::empty_project();
        let settings = Settings {
            pattern: 99,
            cursor_row: 999,
            cursor_track: 42,
            octave: 99,
            instrument: 99,
            locale: "ru".into(),
            ..Settings::default()
        }
        .clamped(&project);
        assert_eq!(settings.pattern, project.pattern_count() - 1);
        assert_eq!(settings.cursor_row, project.pattern_rows(settings.pattern) - 1);
        assert_eq!(
            settings.cursor_track,
            project.track_count(settings.pattern) - 1
        );
        assert_eq!(settings.octave, 9);
        assert_eq!(settings.instrument, project.instrument_count() - 1);
        let low = Settings {
            octave: -5,
            ..Settings::default()
        }
        .clamped(&project);
        assert_eq!(low.octave, 0);
    }

    #[test]
    fn chord_library_survives_a_storage_round_trip() {
        use crate::chordlibrary::{ProgressionStep, SavedChord, SavedProgression};
        let path = temp_path("chord-library");
        let _ = std::fs::remove_file(&path);
        let mut library = ChordLibrary::default();
        let chord = library
            .save_chord(SavedChord {
                name: "Bright".into(),
                shape_id: "maj".into(),
                inversion: 1,
                spread: "open".into(),
                start: Some(2),
                step: 2,
                ..SavedChord::default()
            })
            .unwrap();
        library
            .save_progression(SavedProgression {
                name: "Cadence".into(),
                steps: vec![ProgressionStep {
                    chord,
                    motion: 7.0 / 12.0,
                }],
                ..SavedProgression::default()
            })
            .unwrap();
        let wanted = Settings {
            chord_library: library.clone(),
            ..Settings::default()
        };
        {
            let mut storage = TestStorage::open(path.clone());
            wanted.save(&mut storage);
            storage.flush();
        }
        let storage = TestStorage::open(path.clone());
        let loaded = Settings::load(Some(&storage));
        assert_eq!(loaded.chord_library, library);
        assert_eq!(loaded.chord_library.chords[0].name, "Bright");
        assert_eq!(loaded.chord_library.progressions[0].steps.len(), 1);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn tuning_bank_survives_storage_and_drops_corrupt_entries() {
        use crate::tuning::{save_tuning_to_bank, system_tuning, SavedTuning, Tuning};
        let path = temp_path("tuning-bank");
        let _ = std::fs::remove_file(&path);
        let mut bank = Vec::new();
        let saved = save_tuning_to_bank(&mut bank, &system_tuning("just", 261.6256)).unwrap();
        let saved_id = saved.id.clone();
        // A corrupt entry (zero root) must be skipped on read, not break settings.
        bank.push(SavedTuning {
            id: "bad".into(),
            tuning: Tuning {
                root_hz: 0.0,
                ..Tuning::default()
            },
            saved_at: 0,
        });
        let wanted = Settings {
            tuning_bank: bank,
            ..Settings::default()
        };
        {
            let mut storage = TestStorage::open(path.clone());
            wanted.save(&mut storage);
            storage.flush();
        }
        let storage = TestStorage::open(path.clone());
        let loaded = Settings::load(Some(&storage));
        assert_eq!(loaded.tuning_bank.len(), 1);
        assert_eq!(loaded.tuning_bank[0].id, saved_id);
        assert_eq!(loaded.tuning_bank[0].tuning.name, "Just (5-limit)");
        assert!(loaded.tuning_bank[0].tuning.steps.is_some());
        assert!(loaded.tuning_bank[0].tuning.root_hz > 261.0);
        let _ = std::fs::remove_file(&path);
    }
}
