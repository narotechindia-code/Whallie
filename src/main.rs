#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio_engine;
mod config;
mod db;
mod diagnostics;
mod dsp;
mod icons;
mod metadata;
mod models;
mod mpv_ffi;
mod scanner;
mod shortcuts;
mod tests;
mod theme;
mod ui;
mod video_engine;
mod visualizer;
mod win_integration;

use app::WhallieApp;
use config::{AppPaths, APP_NAME};
use eframe::egui;

fn load_window_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/brand/whallie_icon.png");
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = img.to_rgba8();
    Some(egui::IconData {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

fn main() -> eframe::Result<()> {
    let paths = AppPaths::resolve();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_inner_size([1240.0, 780.0])
        .with_min_inner_size([860.0, 560.0])
        .with_decorations(true)
        .with_transparent(false);

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| Ok(Box::new(WhallieApp::new(cc, paths)))),
    )
}
