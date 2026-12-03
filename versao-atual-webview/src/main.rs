mod admin;
mod audio;
mod config;
mod discord;
mod events;
mod token;
mod worker;
mod gateway;
mod models;
mod soundboard;
mod ui;
mod voice;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    ui::run_app()
}
