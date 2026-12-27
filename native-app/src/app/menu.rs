//! Native macOS menu bar and the commands it sends to the editor.
//!
//! The items follow the desktop shell's menu bar: the app menu, File, Edit,
//! View with the language list, Pattern, Song, Instrument, Window and Help.
//! Clicks arrive as stable ids and run the same actions as the toolbar buttons
//! and keyboard shortcuts. On other platforms `NativeMenu` is a no-op because
//! the window toolkit has no global menu there.

use super::*;
use crate::i18n::{self, tr};

/// How long the Instrument > Test Note audition sounds, in milliseconds.
const TEST_NOTE_MS: u64 = 900;

#[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuAction {
    NewProject,
    Open,
    Save,
    SaveAs,
    CloseWindow,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    ClearLane,
    Preferences,
    View(Tab),
    ToggleLeftPanels,
    ToggleRightPanels,
    Language(i18n::Locale),
    StartScreen,
    ChordWheel,
    ChordLibrary,
    TuningEditor,
    ScaleExplorer,
    SpiralKeyboard,
    EuclidGenerator,
    PolyMetatron,
    NewPattern,
    DuplicatePattern,
    AddToOrder,
    RemoveFromOrder,
    TransposeDown,
    TransposeUp,
    FollowPlayhead,
    LoopSong,
    LoopPattern,
    ModulationMatrix,
    PluginParameters,
    TestNote,
    PluginBrowser,
    Guide,
}

impl MenuAction {
    /// Stable menu item id, matching the desktop shell where the action exists.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(crate) fn id(self) -> &'static str {
        match self {
            MenuAction::NewProject => "new-project",
            MenuAction::Open => "open",
            MenuAction::Save => "save",
            MenuAction::SaveAs => "save-as",
            MenuAction::CloseWindow => "close-window",
            MenuAction::Undo => "undo",
            MenuAction::Redo => "redo",
            MenuAction::Cut => "cut",
            MenuAction::Copy => "copy",
            MenuAction::Paste => "paste",
            MenuAction::SelectAll => "select-all",
            MenuAction::ClearLane => "clear-pattern",
            MenuAction::Preferences => "preferences",
            MenuAction::View(Tab::Pattern) => "view-pattern",
            MenuAction::View(Tab::Roll) => "view-roll",
            MenuAction::View(Tab::Arranger) => "view-arranger",
            MenuAction::View(Tab::Mixer) => "view-mixer",
            MenuAction::View(Tab::Studio) => "view-studio",
            MenuAction::ToggleLeftPanels => "panels-left",
            MenuAction::ToggleRightPanels => "panels-right",
            MenuAction::Language(i18n::Locale::En) => "language-en",
            MenuAction::Language(i18n::Locale::Ru) => "language-ru",
            MenuAction::Language(i18n::Locale::Zh) => "language-zh",
            MenuAction::Language(i18n::Locale::Es) => "language-es",
            MenuAction::Language(i18n::Locale::Fr) => "language-fr",
            MenuAction::Language(i18n::Locale::Ar) => "language-ar",
            MenuAction::StartScreen => "start-screen",
            MenuAction::ChordWheel => "pattern-chord",
            MenuAction::ChordLibrary => "chord-library",
            MenuAction::TuningEditor => "tuning-editor",
            MenuAction::ScaleExplorer => "scale-explorer",
            MenuAction::SpiralKeyboard => "pattern-spiral",
            MenuAction::EuclidGenerator => "pattern-euclid",
            MenuAction::PolyMetatron => "pattern-generate",
            MenuAction::NewPattern => "pattern-new",
            MenuAction::DuplicatePattern => "pattern-dupe",
            MenuAction::AddToOrder => "order-add",
            MenuAction::RemoveFromOrder => "order-del",
            MenuAction::TransposeDown => "transpose-down",
            MenuAction::TransposeUp => "transpose-up",
            MenuAction::FollowPlayhead => "follow",
            MenuAction::LoopSong => "song-loop",
            MenuAction::LoopPattern => "pattern-loop",
            MenuAction::ModulationMatrix => "instrument-matrix",
            MenuAction::PluginParameters => "instrument-params",
            MenuAction::TestNote => "instrument-test",
            MenuAction::PluginBrowser => "plugin-browser",
            MenuAction::Guide => "guide",
        }
    }

    #[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
    pub(crate) fn from_id(id: &str) -> Option<MenuAction> {
        Some(match id {
            "new-project" => MenuAction::NewProject,
            "open" => MenuAction::Open,
            "save" => MenuAction::Save,
            "save-as" => MenuAction::SaveAs,
            "close-window" => MenuAction::CloseWindow,
            "undo" => MenuAction::Undo,
            "redo" => MenuAction::Redo,
            "cut" => MenuAction::Cut,
            "copy" => MenuAction::Copy,
            "paste" => MenuAction::Paste,
            "select-all" => MenuAction::SelectAll,
            "clear-pattern" => MenuAction::ClearLane,
            "preferences" => MenuAction::Preferences,
            "view-pattern" => MenuAction::View(Tab::Pattern),
            "view-roll" => MenuAction::View(Tab::Roll),
            "view-arranger" => MenuAction::View(Tab::Arranger),
            "view-mixer" => MenuAction::View(Tab::Mixer),
            "view-studio" => MenuAction::View(Tab::Studio),
            "panels-left" => MenuAction::ToggleLeftPanels,
            "panels-right" => MenuAction::ToggleRightPanels,
            "start-screen" => MenuAction::StartScreen,
            "pattern-chord" => MenuAction::ChordWheel,
            "chord-library" => MenuAction::ChordLibrary,
            "tuning-editor" => MenuAction::TuningEditor,
            "scale-explorer" => MenuAction::ScaleExplorer,
            "pattern-spiral" => MenuAction::SpiralKeyboard,
            "pattern-euclid" => MenuAction::EuclidGenerator,
            "pattern-generate" => MenuAction::PolyMetatron,
            "pattern-new" => MenuAction::NewPattern,
            "pattern-dupe" => MenuAction::DuplicatePattern,
            "order-add" => MenuAction::AddToOrder,
            "order-del" => MenuAction::RemoveFromOrder,
            "transpose-down" => MenuAction::TransposeDown,
            "transpose-up" => MenuAction::TransposeUp,
            "follow" => MenuAction::FollowPlayhead,
            "song-loop" => MenuAction::LoopSong,
            "pattern-loop" => MenuAction::LoopPattern,
            "instrument-matrix" => MenuAction::ModulationMatrix,
            "instrument-params" => MenuAction::PluginParameters,
            "instrument-test" => MenuAction::TestNote,
            "plugin-browser" => MenuAction::PluginBrowser,
            "guide" => MenuAction::Guide,
            _ => {
                let locale = id.strip_prefix("language-").and_then(i18n::Locale::from_code)?;
                MenuAction::Language(locale)
            }
        })
    }
}

/// The live menu bar. Keeps the `muda::Menu` alive and collects item ids
/// clicked since the last frame.
///
/// Unit tests build `NativeApp` on worker threads, where AppKit menu items
/// cannot be created, so the menu bar is skipped under `cfg(test)` and the
/// real menu is built only in the running app.
pub(crate) struct NativeMenu {
    #[cfg(all(target_os = "macos", not(test)))]
    menu: Option<muda::Menu>,
    #[cfg(all(target_os = "macos", not(test)))]
    events: std::sync::mpsc::Receiver<MenuAction>,
    locale: i18n::Locale,
}

impl NativeMenu {
    pub(crate) fn new(ctx: &egui::Context) -> NativeMenu {
        #[cfg(all(target_os = "macos", not(test)))]
        {
            let (tx, events) = std::sync::mpsc::channel::<MenuAction>();
            let tx = std::sync::Mutex::new(tx);
            let repaint = ctx.clone();
            muda::MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event| {
                if let Some(action) = MenuAction::from_id(&event.id.0) {
                    if let Ok(tx) = tx.lock() {
                        let _ = tx.send(action);
                    }
                }
                repaint.request_repaint();
            })));
            let mut menu = NativeMenu {
                menu: None,
                events,
                locale: i18n::active_locale(),
            };
            menu.install();
            menu
        }
        #[cfg(not(all(target_os = "macos", not(test))))]
        {
            let _ = ctx;
            NativeMenu {
                locale: i18n::active_locale(),
            }
        }
    }

    /// Rebuild the menu with the current language labels after a language
    /// switch from the menu, Preferences or the top bar.
    pub(crate) fn sync_locale(&mut self) {
        if self.locale == i18n::active_locale() {
            return;
        }
        #[cfg(all(target_os = "macos", not(test)))]
        self.install();
        #[cfg(not(all(target_os = "macos", not(test))))]
        {
            self.locale = i18n::active_locale();
        }
    }

    pub(crate) fn take_actions(&self) -> Vec<MenuAction> {
        #[cfg(all(target_os = "macos", not(test)))]
        {
            let mut out = Vec::new();
            while let Ok(action) = self.events.try_recv() {
                out.push(action);
            }
            out
        }
        #[cfg(not(all(target_os = "macos", not(test))))]
        {
            Vec::new()
        }
    }

    #[cfg(all(target_os = "macos", not(test)))]
    fn install(&mut self) {
        if let Some(old) = self.menu.take() {
            old.remove_for_nsapp();
        }
        let built = build_menu();
        built.menu.init_for_nsapp();
        built.window.set_as_windows_menu_for_nsapp();
        built.help.set_as_help_menu_for_nsapp();
        self.menu = Some(built.menu);
        self.locale = i18n::active_locale();
    }
}

#[cfg(all(target_os = "macos", not(test)))]
struct BuiltMenu {
    menu: muda::Menu,
    window: muda::Submenu,
    help: muda::Submenu,
}

#[cfg(all(target_os = "macos", not(test)))]
fn build_menu() -> BuiltMenu {
    use muda::accelerator::{Accelerator, Code, Modifiers, CMD_OR_CTRL};
    use muda::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu};

    let sep = PredefinedMenuItem::separator;
    let cmd = |code: Code| Some(Accelerator::new(CMD_OR_CTRL, code));
    let cmd_shift = |code: Code| Some(Accelerator::new(CMD_OR_CTRL | Modifiers::SHIFT, code));
    let cmd_alt = |code: Code| Some(Accelerator::new(CMD_OR_CTRL | Modifiers::ALT, code));
    let item = |action: MenuAction, key: &str, acc: Option<Accelerator>| {
        MenuItem::with_id(action.id(), tr(key), true, acc)
    };

    let about = PredefinedMenuItem::about(
        Some(&tr("About Daruma")),
        Some(AboutMetadata {
            name: Some("Daruma Native".into()),
            version: Some(env!("CARGO_PKG_VERSION").into()),
            credits: Some("Microtonal tracker sequencer · GPL-3.0-or-later".into()),
            ..Default::default()
        }),
    );
    let services = PredefinedMenuItem::services(Some(&tr("Services")));
    let hide = PredefinedMenuItem::hide(Some(&tr("Hide")));
    let hide_others = PredefinedMenuItem::hide_others(Some(&tr("Hide Others")));
    let show_all = PredefinedMenuItem::show_all(Some(&tr("Show All")));
    let quit = PredefinedMenuItem::quit(Some(&tr("Quit Daruma")));
    let app_menu = Submenu::with_items(
        "Daruma Native",
        true,
        &[
            &about,
            &sep(),
            &services,
            &sep(),
            &hide,
            &hide_others,
            &show_all,
            &sep(),
            &quit,
        ],
    )
    .expect("app menu");

    let file = Submenu::with_items(
        &tr("File"),
        true,
        &[
            &item(MenuAction::NewProject, "New Project", cmd(Code::KeyN)),
            &item(MenuAction::Open, "Open…", cmd(Code::KeyO)),
            &sep(),
            &item(MenuAction::Save, "Save", cmd(Code::KeyS)),
            &item(MenuAction::SaveAs, "Save As…", cmd_shift(Code::KeyS)),
            &sep(),
            &item(MenuAction::CloseWindow, "Close Window", cmd(Code::KeyW)),
        ],
    )
    .expect("file menu");

    let edit = Submenu::with_items(
        &tr("Edit"),
        true,
        &[
            &item(MenuAction::Undo, "Undo", cmd(Code::KeyZ)),
            &item(MenuAction::Redo, "Redo", cmd_shift(Code::KeyZ)),
            &sep(),
            &item(MenuAction::Cut, "Cut", cmd(Code::KeyX)),
            &item(MenuAction::Copy, "Copy", cmd(Code::KeyC)),
            &item(MenuAction::Paste, "Paste", cmd(Code::KeyV)),
            &item(MenuAction::SelectAll, "Select All", cmd(Code::KeyA)),
            &sep(),
            &item(MenuAction::ClearLane, "Clear Lane…", cmd(Code::Backspace)),
            &sep(),
            &item(MenuAction::Preferences, "Preferences…", cmd(Code::Comma)),
        ],
    )
    .expect("edit menu");

    let lang = |locale: i18n::Locale| {
        MenuItem::with_id(
            MenuAction::Language(locale).id(),
            locale.label(),
            true,
            None::<Accelerator>,
        )
    };
    let lang_en = lang(i18n::Locale::En);
    let lang_ru = lang(i18n::Locale::Ru);
    let lang_zh = lang(i18n::Locale::Zh);
    let lang_es = lang(i18n::Locale::Es);
    let lang_fr = lang(i18n::Locale::Fr);
    let lang_ar = lang(i18n::Locale::Ar);
    let language = Submenu::with_items(
        &tr("Language"),
        true,
        &[&lang_en, &lang_ru, &lang_zh, &lang_es, &lang_fr, &lang_ar],
    )
    .expect("language menu");

    let view = Submenu::with_items(
        &tr("View"),
        true,
        &[
            &item(MenuAction::View(Tab::Pattern), "Pattern", cmd(Code::Digit1)),
            &item(MenuAction::View(Tab::Roll), "Piano Scroll", cmd(Code::Digit2)),
            &item(MenuAction::View(Tab::Arranger), "Arranger", cmd(Code::Digit3)),
            &item(MenuAction::View(Tab::Mixer), "Mixer", cmd(Code::Digit4)),
            &item(MenuAction::View(Tab::Studio), "Studio", cmd(Code::Digit5)),
            &sep(),
            &item(MenuAction::ToggleLeftPanels, "Left Panels", None),
            &item(MenuAction::ToggleRightPanels, "Right Panel", None),
            &sep(),
            &item(MenuAction::StartScreen, "Start Screen", None),
            &sep(),
            &language,
        ],
    )
    .expect("view menu");

    let pattern = Submenu::with_items(
        &tr("Pattern"),
        true,
        &[
            &item(MenuAction::ChordWheel, "Chordomat", cmd(Code::KeyK)),
            &item(MenuAction::ChordLibrary, "Chord Library…", None),
            &sep(),
            &item(MenuAction::SpiralKeyboard, "Snail Keys", cmd(Code::KeyJ)),
            &item(MenuAction::EuclidGenerator, "Euclidean Generator…", cmd(Code::KeyE)),
            &item(MenuAction::PolyMetatron, "PolyMetatron…", cmd(Code::KeyG)),
            &sep(),
            &item(MenuAction::TuningEditor, "Tuning Editor…", None),
            &item(MenuAction::ScaleExplorer, "Scale Explorer…", None),
            &sep(),
            &item(MenuAction::NewPattern, "New Pattern", None),
            &item(MenuAction::DuplicatePattern, "Duplicate Pattern", None),
            &sep(),
            &item(MenuAction::AddToOrder, "Add to Order", None),
            &item(MenuAction::RemoveFromOrder, "Remove from Order", None),
            &sep(),
            &item(MenuAction::TransposeDown, "Transpose Down an Octave", None),
            &item(MenuAction::TransposeUp, "Transpose Up an Octave", None),
        ],
    )
    .expect("pattern menu");

    let song = Submenu::with_items(
        &tr("Song"),
        true,
        &[
            &item(MenuAction::FollowPlayhead, "Follow Playhead", None),
            &item(MenuAction::LoopSong, "Loop Song", None),
            &item(MenuAction::LoopPattern, "Loop Pattern", None),
        ],
    )
    .expect("song menu");

    let instrument = Submenu::with_items(
        &tr("Instrument"),
        true,
        &[
            &item(MenuAction::ModulationMatrix, "Modulation Matrix", cmd_alt(Code::KeyM)),
            &item(MenuAction::PluginParameters, "Plugin Parameters…", cmd_alt(Code::KeyP)),
            &item(MenuAction::TestNote, "Test Note", None),
            &sep(),
            &item(MenuAction::PluginBrowser, "Plugin Browser…", cmd(Code::KeyP)),
        ],
    )
    .expect("instrument menu");

    let window = Submenu::with_items(
        &tr("Window"),
        true,
        &[
            &PredefinedMenuItem::minimize(Some(&tr("Minimize"))),
            &PredefinedMenuItem::maximize(Some(&tr("Zoom"))),
            &PredefinedMenuItem::fullscreen(Some(&tr("Toggle Full Screen"))),
            &sep(),
            &PredefinedMenuItem::bring_all_to_front(Some(&tr("Bring All to Front"))),
        ],
    )
    .expect("window menu");

    let help = Submenu::with_items(
        &tr("Help"),
        true,
        &[&item(
            MenuAction::Guide,
            "Guide",
            Some(Accelerator::new(Modifiers::empty(), Code::F1)),
        )],
    )
    .expect("help menu");

    let menu = Menu::with_items(&[
        &app_menu,
        &file,
        &edit,
        &view,
        &pattern,
        &song,
        &instrument,
        &window,
        &help,
    ])
    .expect("main menu");
    BuiltMenu { menu, window, help }
}

impl NativeApp {
    /// Process one menu bar command. File and window commands work even while
    /// a text field or modal sheet has focus; editing commands go to the
    /// focused text field first, then to the song when no overlay is open.
    pub(crate) fn perform_menu_action(&mut self, action: MenuAction, ctx: &egui::Context) {
        match action {
            MenuAction::Language(locale) => {
                if i18n::active_locale() != locale {
                    i18n::set_locale(locale);
                    self.status = format!("{}: {}", tr("Language"), locale.label());
                    ctx.request_repaint();
                }
                return;
            }
            MenuAction::NewProject => {
                // Ask on the start screen before discarding unsaved edits.
                if self.dirty {
                    self.close_floating_windows();
                    self.welcome_pending = Some(WelcomeAction::NewProject);
                    self.show_welcome = true;
                } else {
                    self.new_project();
                }
                return;
            }
            MenuAction::Open => {
                if self.dirty {
                    self.close_floating_windows();
                    self.welcome_pending = Some(WelcomeAction::Open);
                    self.show_welcome = true;
                } else {
                    self.open_dialog();
                }
                return;
            }
            MenuAction::Save => {
                self.save(false);
                return;
            }
            MenuAction::SaveAs => {
                self.save(true);
                return;
            }
            MenuAction::CloseWindow => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            MenuAction::Preferences => {
                self.close_floating_windows();
                self.show_welcome = false;
                self.welcome_pending = None;
                self.show_prefs = true;
                return;
            }
            MenuAction::Guide => {
                self.close_floating_windows();
                self.show_welcome = false;
                self.welcome_pending = None;
                self.show_guide = true;
                return;
            }
            _ => {}
        }

        // Editing commands edit the focused text field when one is active;
        // with no text field they act on the Pattern tab's block selection.
        if matches!(
            action,
            MenuAction::Cut
                | MenuAction::Copy
                | MenuAction::Paste
                | MenuAction::SelectAll
        ) {
            if ctx.wants_keyboard_input() {
                apply_text_edit_action(ctx, action);
                return;
            }
            if self.pattern_block_active() {
                match action {
                    MenuAction::Cut => self.cut_block(ctx),
                    MenuAction::Copy => self.copy_block(ctx),
                    MenuAction::Paste => self.paste_selection(),
                    MenuAction::SelectAll => self.select_all_pattern(),
                    _ => {}
                }
            }
            return;
        }
        if ctx.wants_keyboard_input() {
            if matches!(action, MenuAction::Undo | MenuAction::Redo) {
                apply_text_edit_action(ctx, action);
            }
            return;
        }

        // The start screen, take review, plugin browser and parameter sheet
        // are modal; only the app commands above reach past them.
        if self.show_welcome
            || self.midi_take_view.is_some()
            || self.tuning_editor.is_some()
            || self.browser.open
            || self.param_sheet.is_some()
        {
            return;
        }

        // Preferences, Guide, the chord wheel and the chord library keep the
        // rest of the menu locked until they close. The chord tools can still
        // switch between each other or close themselves.
        if self.show_prefs || self.show_guide {
            return;
        }
        let tool_open = self.chord_wheel.open || self.chord_library.open;
        let modal_open = self.rhythm.open || self.scale_explorer.open;
        match action {
            MenuAction::ChordWheel => {
                if self.chord_library.open {
                    self.chord_library.open = false;
                    self.chord_wheel.open = true;
                } else {
                    self.chord_wheel.open = !self.chord_wheel.open;
                }
                if self.chord_wheel.open {
                    self.drop_spiral_hold();
                    self.close_spiral();
                    self.close_rhythm();
                    self.scale_explorer.open = false;
                }
                self.chord_wheel.hover = -1;
            }
            MenuAction::ChordLibrary => {
                self.drop_spiral_hold();
                self.close_spiral();
                self.close_rhythm();
                self.scale_explorer.open = false;
                self.chord_wheel.open = false;
                self.chord_wheel.hover = -1;
                if !self.chord_wheel.hold {
                    self.stop_chord_audition();
                }
                self.chord_library.open = true;
            }
            MenuAction::SpiralKeyboard => self.toggle_spiral(),
            MenuAction::EuclidGenerator => self.toggle_rhythm(rhythm::RhythmTab::Euclid),
            MenuAction::PolyMetatron => self.toggle_rhythm(rhythm::RhythmTab::PolyMetatron),
            MenuAction::ScaleExplorer => {
                self.drop_spiral_hold();
                self.close_spiral();
                self.close_rhythm();
                self.drop_chord_hold();
                self.chord_wheel.open = false;
                self.chord_wheel.hover = -1;
                self.chord_library.open = false;
                self.scale_explorer.open = true;
                self.scale_explorer.selected = None;
            }
            MenuAction::TuningEditor => {
                self.close_floating_windows();
                self.open_tuning_editor(self.project.tuning());
            }
            _ if tool_open || modal_open => {}
            MenuAction::View(tab) => self.tab = tab,
            MenuAction::ToggleLeftPanels => self.panels.left_min = !self.panels.left_min,
            MenuAction::ToggleRightPanels => self.panels.right_min = !self.panels.right_min,
            MenuAction::StartScreen => {
                self.welcome_pending = None;
                self.show_welcome = true;
            }
            MenuAction::Undo => self.undo(),
            MenuAction::Redo => self.redo(),
            MenuAction::ClearLane => self.clear_current_lane(),
            MenuAction::NewPattern => self.new_pattern(),
            MenuAction::DuplicatePattern => self.duplicate_current_pattern(),
            MenuAction::AddToOrder => self.add_current_to_order(),
            MenuAction::RemoveFromOrder => self.remove_selected_order(),
            MenuAction::TransposeDown => {
                let dpo = self.project.degrees_per_octave();
                self.transpose_pattern(-dpo);
            }
            MenuAction::TransposeUp => {
                let dpo = self.project.degrees_per_octave();
                self.transpose_pattern(dpo);
            }
            MenuAction::FollowPlayhead => self.follow = !self.follow,
            MenuAction::LoopSong => {
                let on = !self.loop_song;
                self.set_loop_song(on);
            }
            MenuAction::LoopPattern => {
                let on = !self.loop_pattern;
                self.set_loop_pattern(on);
            }
            MenuAction::ModulationMatrix => self.inst_tab = InstTab::Mod,
            MenuAction::PluginParameters => self.open_current_plugin_params(),
            MenuAction::TestNote => self.test_current_instrument(),
            MenuAction::PluginBrowser => {
                self.open_plugin_browser(plugins::PickMode::Instrument);
            }
            _ => {}
        }
    }

    /// Close Preferences, Guide and the chord tools before opening another
    /// full-window screen or dialog.
    pub(super) fn close_floating_windows(&mut self) {
        self.show_prefs = false;
        self.show_guide = false;
        self.tuning_editor = None;
        self.drop_spiral_hold();
        self.close_spiral();
        self.close_rhythm();
        self.scale_explorer.open = false;
        self.chord_wheel.open = false;
        self.chord_wheel.hover = -1;
        self.chord_library.open = false;
        self.drop_chord_hold();
    }

    /// Clear every field (note, instrument, volume and FX) on the cursor
    /// track, shared by the Pattern toolbar and Edit > Clear Lane.
    pub(crate) fn clear_current_lane(&mut self) {
        let (p, t) = (self.pattern, self.cursor_track);
        self.push_undo();
        if self.project.clear_track(p, t) {
            self.dirty = true;
            self.status = format!("Cleared {}", self.project.track_name(t));
        } else {
            self.undo.pop();
            self.status = "Track lane is already empty".into();
        }
    }

    /// Append the current pattern to the order, shared by the toolbar buttons
    /// and Pattern > Add to Order.
    pub(crate) fn add_current_to_order(&mut self) {
        if self.pattern >= self.project.pattern_count() {
            return;
        }
        self.push_undo();
        if self.project.add_order_slot(self.pattern) {
            self.selected_order = self.project.order().len() - 1;
            self.dirty = true;
            self.status = "Added order slot".into();
        }
    }

    /// Remove the selected order slot, shared by the toolbar buttons, Pattern >
    /// Remove from Order and Alt+Shift+X. A single remaining slot is refused
    /// before push_undo so the redo stack stays intact.
    pub(crate) fn remove_selected_order(&mut self) {
        if self.project.order().len() <= 1 {
            self.status = "Keep at least one order slot".into();
            return;
        }
        self.push_undo();
        if self.project.remove_order_slot(self.selected_order) {
            self.clamp_state();
            if let Some(pat) = self.project.order().get(self.selected_order).copied() {
                self.pattern = pat;
            }
            self.dirty = true;
            self.status = "Removed order slot".into();
        } else {
            self.undo.pop();
            self.status = "Keep at least one order slot".into();
        }
    }

    /// Open the parameter sheet for the current instrument's source plugin,
    /// or for its first active insert plugin when it uses the internal synth.
    fn open_current_plugin_params(&mut self) {
        let inst = self.instrument;
        if inst >= self.project.instrument_count() {
            self.status = "No instrument selected".into();
            return;
        }
        if let Some(id) = self.project.instrument_plugin(inst) {
            let name = self.plugin_name(&id);
            self.open_plugin_params(inst, None, &name);
            return;
        }
        if let Some(dev) = plugins::plugin_devices(&self.project, inst)
            .into_iter()
            .find(|d| d.active)
        {
            self.open_plugin_params(inst, Some(dev.slot), &dev.name);
            return;
        }
        self.status = format!(
            "No plugin on {}",
            self.project.instrument_name(inst)
        );
    }

    /// Sound the current instrument once for the Instrument > Test Note
    /// command: the first unmuted sample zone's root, or middle C.
    fn test_current_instrument(&mut self) {
        self.release_picker_holds();
        self.stop_roll_audition();
        self.stop_test_note();
        let inst = self.instrument;
        if inst >= self.project.instrument_count() {
            self.status = "No instrument selected".into();
            return;
        }
        if !self.host_online {
            self.host.connect();
            self.status = "Audio host is offline — start edo-host to hear the test note".into();
            return;
        }
        let degree = if self.project.instrument_is_sample(inst) {
            let root = self.project.json["instruments"][inst]
                .get("zones")
                .and_then(|v| v.as_array())
                .and_then(|zones| {
                    zones.iter().find_map(|z| {
                        let muted = z.get("mute").and_then(|v| v.as_bool()).unwrap_or(false);
                        if muted {
                            None
                        } else {
                            Some(z.get("root").and_then(|v| v.as_f64()).unwrap_or(0.0))
                        }
                    })
                });
            match root {
                Some(root) => root,
                None => {
                    self.status = format!(
                        "{} has no unmuted sample zones",
                        self.project.instrument_name(inst)
                    );
                    return;
                }
            }
        } else {
            let divisions = self.project.tuning_divisions();
            (60.0 * divisions / 12.0).round().max(0.0)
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
        let voice_msgs = self.project.audition_note_messages(inst, &[degree], 0.85);
        let voices = voice_msgs.len();
        if voices == 0 {
            return;
        }
        msgs.extend(voice_msgs);
        self.host.send(msgs);
        self.test_note = Some((Instant::now(), inst, voices));
        self.status = format!("Heard {}", self.project.instrument_name(inst));
    }

    /// Release a Test Note audition when its short window ends.
    pub(crate) fn stop_test_note(&mut self) {
        if let Some((_since, inst, voices)) = self.test_note.take() {
            if voices > 0 {
                self.host
                    .send(self.project.audition_off_messages(inst, voices));
            }
        }
    }

    pub(crate) fn poll_test_note(&mut self, ctx: &egui::Context) {
        if let Some((started, _, _)) = self.test_note {
            let total = Duration::from_millis(TEST_NOTE_MS);
            let elapsed = started.elapsed();
            if elapsed >= total {
                self.stop_test_note();
            } else {
                ctx.request_repaint_after(total - elapsed);
            }
        }
    }
}

/// Send a menu editing command to the focused egui text field as the key
/// event the window toolkit would normally deliver.
fn apply_text_edit_action(ctx: &egui::Context, action: MenuAction) {
    match action {
        MenuAction::Cut => ctx.input_mut(|i| i.events.push(egui::Event::Cut)),
        MenuAction::Copy => ctx.input_mut(|i| i.events.push(egui::Event::Copy)),
        MenuAction::Paste => {
            #[cfg(target_os = "macos")]
            if let Ok(mut clipboard) = arboard::Clipboard::new() {
                if let Ok(text) = clipboard.get_text() {
                    let text = text.replace("\r\n", "\n");
                    if !text.is_empty() {
                        ctx.input_mut(|i| i.events.push(egui::Event::Paste(text)));
                    }
                }
            }
        }
        MenuAction::SelectAll => ctx.input_mut(|i| i.events.push(text_key(egui::Key::A, false))),
        MenuAction::Undo => ctx.input_mut(|i| i.events.push(text_key(egui::Key::Z, false))),
        MenuAction::Redo => ctx.input_mut(|i| i.events.push(text_key(egui::Key::Z, true))),
        _ => {}
    }
}

fn text_key(key: egui::Key, shift: bool) -> egui::Event {
    let mut modifiers = egui::Modifiers::COMMAND;
    modifiers.shift = shift;
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_item_ids_round_trip() {
        let actions = [
            MenuAction::NewProject,
            MenuAction::Open,
            MenuAction::Save,
            MenuAction::SaveAs,
            MenuAction::CloseWindow,
            MenuAction::Undo,
            MenuAction::Redo,
            MenuAction::Cut,
            MenuAction::Copy,
            MenuAction::Paste,
            MenuAction::SelectAll,
            MenuAction::ClearLane,
            MenuAction::Preferences,
            MenuAction::View(Tab::Pattern),
            MenuAction::View(Tab::Roll),
            MenuAction::View(Tab::Arranger),
            MenuAction::View(Tab::Mixer),
            MenuAction::View(Tab::Studio),
            MenuAction::ToggleLeftPanels,
            MenuAction::ToggleRightPanels,
            MenuAction::Language(i18n::Locale::En),
            MenuAction::Language(i18n::Locale::Ru),
            MenuAction::Language(i18n::Locale::Zh),
            MenuAction::Language(i18n::Locale::Es),
            MenuAction::Language(i18n::Locale::Fr),
            MenuAction::Language(i18n::Locale::Ar),
            MenuAction::StartScreen,
            MenuAction::ChordWheel,
            MenuAction::ChordLibrary,
            MenuAction::TuningEditor,
            MenuAction::ScaleExplorer,
            MenuAction::SpiralKeyboard,
            MenuAction::EuclidGenerator,
            MenuAction::PolyMetatron,
            MenuAction::NewPattern,
            MenuAction::DuplicatePattern,
            MenuAction::AddToOrder,
            MenuAction::RemoveFromOrder,
            MenuAction::TransposeDown,
            MenuAction::TransposeUp,
            MenuAction::FollowPlayhead,
            MenuAction::LoopSong,
            MenuAction::LoopPattern,
            MenuAction::ModulationMatrix,
            MenuAction::PluginParameters,
            MenuAction::TestNote,
            MenuAction::PluginBrowser,
            MenuAction::Guide,
        ];
        for action in actions {
            assert_eq!(MenuAction::from_id(action.id()), Some(action));
        }
        assert_eq!(MenuAction::from_id("unknown"), None);
        assert_eq!(MenuAction::from_id("language-de"), None);
    }
}
