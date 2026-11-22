#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// Domain layer. Partly unused until plan step 3 wires the dictation pipeline.
#[allow(dead_code)]
mod core;
mod features;
mod pipeline;
mod ui;

use std::path::PathBuf;

use eframe::egui;

/// Config path: `--config <path>`, otherwise `config.toml` in the working directory.
fn config_path() -> PathBuf {
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--config" {
            if let Some(p) = args.next() {
                return PathBuf::from(p);
            }
        }
    }
    PathBuf::from("config.toml")
}

fn main() -> eframe::Result {
    let path = config_path();
    let store = features::settings::TomlProvider::new(path);
    let cfg = match store.load() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}; using defaults");
            core::types::Settings::default()
        }
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("rustyfish")
            .with_inner_size([760.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "rustyfish",
        options,
        Box::new(move |cc| Ok(Box::new(ui::RustyfishApp::new(cc, cfg, store)))),
    )
}
