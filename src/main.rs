#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app;
mod ask;
mod build;
mod chat;
mod compare;
mod data;
mod guides;
mod keys;
mod rates;
mod settings;
#[cfg(test)]
mod tests;
mod written;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PoE 2 Build Helper")
            .with_inner_size([460.0, 660.0])
            .with_min_inner_size([340.0, 260.0])
            .with_position([24.0, 90.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top(),
        ..Default::default()
    };
    eframe::run_native("PoE 2 Build Helper", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}
