mod audio;
mod config;
mod discord;
mod events;
mod gateway;
mod models;
mod ui;
mod voice;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    ui::run_app()
}
