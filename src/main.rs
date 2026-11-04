#![windows_subsystem = "windows"]
#[global_allocator]

static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod app;
mod audio;
mod config;
mod download;
mod engine;
mod events;
mod hardware;
mod model;
mod osc;
mod text;
mod theme;

use app::PerihelionApp;
use eframe::egui;
use theme::{load_custom_font, setup_custom_style};

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([600.0, 500.0])
            .with_min_inner_size([600.0, 500.0])
            .with_max_inner_size([600.0, 500.0])
            .with_resizable(false)
            .with_decorations(false)
            .with_transparent(true),
        ..Default::default()
    };

    eframe::run_native(
        "Perihelion",
        options,
        Box::new(|cc| {
            load_custom_font(cc);
            setup_custom_style(&cc.egui_ctx);
            Ok(Box::new(PerihelionApp::default()))
        }),
    )
}
