//! Configurações guardadas no computador. Só contêm escolhas de dispositivo, nunca o token.

use std::{fs, path::PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct AppConfig {
    /// Nome do microfone escolhido. `None` = padrão do sistema.
    #[serde(default)]
    pub input_device: Option<String>,
    /// Nome da saída de som escolhida. `None` = padrão do sistema.
    #[serde(default)]
    pub output_device: Option<String>,
    /// Ordem dos servidores na lateral e as pastas criadas pelo usuário.
    #[serde(default)]
    pub guild_layout: GuildLayout,
}

/// Ordem da lateral de servidores. Fica só no computador do usuário, nunca no Discord.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct GuildLayout {
    #[serde(default)]
    pub items: Vec<LayoutItem>,
}

/// Um item da lateral: um servidor solto ou uma pasta com servidores dentro.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum LayoutItem {
    Guild {
        id: String,
    },
    Folder {
        id: String,
        name: String,
        color: String,
        #[serde(default)]
        guild_ids: Vec<String>,
    },
}

fn config_path() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))?;
    Some(base.join("Botcord").join("config.json"))
}

pub fn load() -> AppConfig {
    config_path()
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save(config: &AppConfig) {
    let Some(path) = config_path() else { return };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(config) {
        let _ = fs::write(path, text);
    }
}

/// Acrescenta uma linha ao `voz.log` na pasta de configuração, para diagnosticar a voz.
/// Nunca recebe token; só eventos e códigos de fechamento.
pub fn log_line(message: &str) {
    use std::io::Write;
    let Some(path) = config_path().and_then(|p| p.parent().map(|dir| dir.join("voz.log"))) else { return };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "[{stamp}] {message}");
    }
}
