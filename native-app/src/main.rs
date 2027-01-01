//! Daruma Rusty — the Rust desktop app forked from the HTML interface.
//!
//! The native app edits the same `.drmi` projects and plays them through the
//! same `edo-host` audio process. It is its own crate and binary, so the web
//! app can keep shipping separately.

mod app;
mod automation;
mod chordlibrary;
mod generative;
mod host_proc;
mod i18n;
mod instance;
mod ladspa;
mod midi;
mod model;
mod modparams;
mod notation;
mod plugins;
mod ps;
mod sampler;
mod settings;
mod theme;
mod tuning;

use app::{empty_project, NativeApp};
use eframe::egui;
use model::Project;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let flag_value = |name: &str| -> Option<String> {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "daruma-native — Daruma Rusty, the native Rust desktop app\n\n\
             USAGE:\n  daruma-native [--open FILE.drmi]\n  daruma-native --check FILE.drmi\n  daruma-native --ladspa-paths | --ladspa-scan | --ladspa-probe FILE\n\n\
             The audio host (edo-host) must run for playback: `bun run host`.\n\
             One window runs at a time: --open FILE goes to the window that is already open."
        );
        return;
    }
    if args.get(1).map(|s| s.as_str()) == Some("--ladspa-paths") {
        for root in ladspa::scan_roots() {
            println!("{}", root.display());
        }
        return;
    }
    if args.get(1).map(|s| s.as_str()) == Some("--ladspa-scan") {
        let list = ladspa::scan();
        if list.is_empty() {
            println!("No LADSPA plugins found.");
        }
        for d in list {
            println!(
                "{}  [{}]  {} in / {} out  {} controls  {}",
                d.display_name(),
                d.maker,
                d.audio_inputs(),
                d.audio_outputs(),
                d.controls(),
                d.path
            );
        }
        return;
    }
    if args.get(1).map(|s| s.as_str()) == Some("--ladspa-probe") {
        let Some(file) = args.get(2) else {
            eprintln!("usage: daruma-native --ladspa-probe FILE");
            std::process::exit(2);
        };
        ladspa::probe_file(std::path::Path::new(file));
        return;
    }
    if args.get(1).map(|s| s.as_str()) == Some("--check") {
        let Some(path) = args.get(2) else {
            eprintln!("usage: daruma-native --check FILE.drmi");
            std::process::exit(2);
        };
        match Project::load(std::path::Path::new(path)) {
            Ok(p) => {
                println!(
                    "daruma-native: {} — {} patterns, {} tracks, {} instruments, {} {}",
                    p.title(),
                    p.pattern_count(),
                    p.track_count_song(),
                    p.instrument_count(),
                    p.tuning_name(),
                    if p.order().is_empty() {
                        "no order"
                    } else {
                        "order present"
                    }
                );
            }
            Err(e) => {
                eprintln!("daruma-native: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    let open = flag_value("--open").map(PathBuf::from);
    // One window owns edo-host. When a window is already open, it receives
    // the document (or stays open when no file was given) and this process
    // exits, so no second window can replace the first window's host plugins.
    let inbox = match instance::claim(open.as_deref()) {
        instance::Claim::Forwarded => return,
        instance::Claim::Failed => std::process::exit(1),
        instance::Claim::Primary(inbox) => inbox,
    };
    let (initial, initial_path) = match open {
        Some(path) => match Project::load(&path) {
            Ok(p) => (p, Some(path)),
            Err(e) => {
                eprintln!("daruma-native: {e}");
                std::process::exit(1);
            }
        },
        // Without a file the app opens on the start screen. The built-in
        // Techno 01 demo, New project and Open project live there.
        None => (empty_project(), None),
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id(settings::APP_ID)
            .with_inner_size([1360.0, 860.0])
            .with_min_inner_size([1040.0, 640.0])
            .with_title("Daruma Rusty"),
        ..Default::default()
    };
    if let Err(e) = eframe::run_native(
        "Daruma Rusty",
        options,
        Box::new(move |cc| {
            theme::install(&cc.egui_ctx);
            inbox.attach(&cc.egui_ctx);
            Ok(Box::new(NativeApp::new(
                &cc.egui_ctx,
                initial,
                initial_path,
                cc.storage,
                inbox,
            )))
        }),
    ) {
        eprintln!("daruma-native: {e}");
        std::process::exit(1);
    }
}
