mod audio;
mod demo;
mod config;
mod discord;
mod events;
mod gateway;
mod models;
mod ui;
mod voice;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if let Ok(mode) = std::env::var("BOTCORD_DEMO") {
        return demo::run(&mode, std::env::var("BOTCORD_SHOT").unwrap_or_else(|_| "shot.png".into()));
    }
    ui::run_app()
}
