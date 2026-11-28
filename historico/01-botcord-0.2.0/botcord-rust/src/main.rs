mod audio;
mod config;
mod discord;
mod gateway;
mod models;
mod voice;
mod ui;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([900.0, 620.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Botcord — cliente para bots do Discord",
        options,
        Box::new(|cc| Ok(Box::new(ui::BotcordApp::new(cc)))),
    )
}
