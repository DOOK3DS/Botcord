//! Configurações guardadas no computador. Só contêm escolhas de áudio, nunca o token.

use std::{fs, path::PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct AppConfig {
    /// Nome do microfone escolhido. `None` = padrão do sistema.
    #[serde(default)]
    pub input_device: Option<String>,
    /// Nome da saída de som escolhida. `None` = padrão do sistema.
    #[serde(default)]
    pub output_device: Option<String>,
    /// Supressão WebRTC NS (High). É alternativa ao RNNoise para evitar cascata excessiva.
    pub noise_suppression: bool,
    /// RNNoise neural. É alternativa ao WebRTC NS; os dois não são ativados juntos.
    #[serde(default)]
    pub noise_cancellation: bool,
    /// Cancelamento de eco acústico (AEC3), usando a referência real da saída.
    pub echo_cancellation: bool,
    /// Controle automático de ganho (AGC2).
    pub auto_gain_control: bool,
    /// Compressão dinâmica suave após o processamento WebRTC.
    pub dynamic_compression: bool,
    /// Atraso estimado entre a saída reproduzida e a captura do microfone (0–250 ms).
    pub echo_delay_ms: u16,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            input_device: None,
            output_device: None,
            noise_suppression: true,
            noise_cancellation: false,
            echo_cancellation: true,
            auto_gain_control: true,
            dynamic_compression: true,
            echo_delay_ms: 60,
        }
    }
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


#[cfg(test)]
mod tests {
    use super::AppConfig;

    #[test]
    fn noise_suppression_is_enabled_by_default_and_rnnoise_is_optional() {
        assert!(AppConfig::default().noise_suppression);
        assert!(!AppConfig::default().noise_cancellation);
    }

    #[test]
    fn older_config_files_keep_audio_processing_defaults() {
        let config: AppConfig = serde_json::from_str(r#"{"input_device":null,"output_device":null}"#)
            .expect("config antiga deve continuar compatível");
        assert!(config.noise_suppression);
        assert!(!config.noise_cancellation);
        assert!(config.echo_cancellation);
        assert!(config.auto_gain_control);
        assert!(config.dynamic_compression);
        assert_eq!(config.echo_delay_ms, 60);
    }

    #[test]
    fn audio_options_round_trip_without_secrets() {
        let config = AppConfig { echo_delay_ms: 90, ..AppConfig::default() };
        let encoded = serde_json::to_string(&config).expect("config serializável");
        assert!(!encoded.to_lowercase().contains("token"));
        let decoded: AppConfig = serde_json::from_str(&encoded).expect("config válida");
        assert_eq!(decoded.echo_delay_ms, 90);
    }
}
