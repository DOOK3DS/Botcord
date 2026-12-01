#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod admin;
mod audio;
mod audio_processing;
mod cdn_http;
mod config;
mod discord;
mod events;
mod token;
mod worker;
mod gateway;
mod models;
mod voice;
mod rendering;
mod ui_gpui;

// O WebView antigo só é selecionado explicitamente para diagnóstico comparativo.
#[cfg(feature = "legacy-webview")]
mod ui;

#[cfg(not(feature = "legacy-webview"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    ui_gpui::run_app()
}

#[cfg(feature = "legacy-webview")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    ui::run_app()
}
