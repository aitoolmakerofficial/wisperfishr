#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod config;
// Domain layer. Not wired into the app until plan steps 2–3; tests cover it now.
#[allow(dead_code)]
mod core;
mod download;
mod engine;
mod error;
mod hotkey;
mod metrics;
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
    let cfg = match config::Config::load(&path) {
        Ok(c) => c,
        Err(e) => {
            // Don't overwrite a broken user file; run with defaults and say so.
            eprintln!("{e}; using defaults (file left untouched)");
            config::Config::default()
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
        Box::new(move |cc| Ok(Box::new(ui::RustyfishApp::new(cc, cfg, path)))),
    )
}
