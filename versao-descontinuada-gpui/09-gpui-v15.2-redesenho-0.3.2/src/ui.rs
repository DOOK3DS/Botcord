//! Janela e ponte com a interface web. A interface (HTML, CSS e JavaScript em
//! `ui/web/`) roda dentro de um WebView (WebView2 no Windows). Este módulo só traduz:
//!
//! - JavaScript → Rust: mensagens JSON pelo IPC (`window.ipc.postMessage`).
//! - Rust → JavaScript: eventos JSON chamando `window.botcord.onBackend(evento)`.
//!
//! O token do bot fica só no Rust: a interface o envia uma vez, no login.

use std::sync::{Arc, Mutex};

use serde::Deserialize;
use serde_json::{json, Value};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::WindowBuilder;
use wry::{NewWindowResponse, WebViewBuilder};

use crate::admin::AdminAction;
use crate::audio;
use crate::config::{self, AppConfig};
use crate::events::{UiCommand, UiEvent};
use crate::token;
use crate::worker;
use crate::rendering::{RendererAction, RendererBackend, RendererSurface, WebViewRenderer};

/// Mensagens que o worker ou o próprio Rust mandam para o JavaScript (já em JSON).
#[derive(Debug)]
enum UserEvent {
    Backend(String),
}

/// Pedidos que a interface faz. O campo `type` escolhe a ação.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum WebMessage {
    Ready,
    Connect { token: String, remember: bool },
    LoadChannels { guild_id: String },
    LoadRoles { guild_id: String },
    LoadMessages { channel_id: String, before: Option<String> },
    SendMessage { channel_id: String, content: String },
    LoadGuildStickers { guild_id: String },
    LoadGuildEmojis { guild_id: String },
    SendSticker { channel_id: String, sticker_id: String, caption: String },
    SaveGiphyKey { api_key: String },
    UploadFile { channel_id: String, caption: String },
    UpdateAvatar,
    UpdateBanner,
    UpdateName { name: String },
    FetchProfile { user_id: String },
    LoadAccess { guild_id: String },
    Admin { guild_id: String, action: AdminAction },
    PickGuildIcon { guild_id: String },
    JoinVoice { guild_id: String, channel_id: String },
    LeaveVoice { guild_id: String },
    SetSelfState { muted: bool, deafened: bool },
    LoadDms,
    OpenDm { recipient_id: String },
    OpenSettings,
    PickDevice { kind: String, name: Option<String> },
    SetNoiseSuppression { enabled: bool },
    SetEchoCancellation { enabled: bool },
    SetAutoGainControl { enabled: bool },
    SetDynamicCompression { enabled: bool },
    SetEchoDelay { value: u16 },
    OpenLink { url: String },
}

/// Estado compartilhado entre a janela e os pedidos da interface.
struct Shell {
    token: Mutex<Option<String>>,
    config: Mutex<AppConfig>,
    commands: tokio::sync::mpsc::UnboundedSender<UiCommand>,
    proxy: EventLoopProxy<UserEvent>,
}

impl Shell {
    /// Envia um evento JSON para a interface (vai para o fio da janela).
    fn emit(&self, value: Value) {
        let _ = self.proxy.send_event(UserEvent::Backend(value.to_string()));
    }

    fn error(&self, message: impl Into<String>) {
        self.emit(json!({ "kind": "error", "data": message.into() }));
    }

    fn token(&self) -> Option<String> {
        self.token.lock().ok()?.clone()
    }

    fn send(&self, command: UiCommand) {
        let _ = self.commands.send(command);
    }

    fn config(&self) -> AppConfig {
        self.config.lock().map(|config| config.clone()).unwrap_or_default()
    }

    /// Executa a ação só se houver um token conectado; senão avisa a interface.
    fn with_token(&self, action: impl FnOnce(String)) {
        match self.token() {
            Some(token) => action(token),
            None => self.error("Conecte-se com o token do bot primeiro."),
        }
    }

    fn handle(&self, message: WebMessage) {
        match message {
            WebMessage::Ready => {
                self.emit(json!({ "kind": "tokenPrefill", "data": token::load() }));
                self.emit(json!({ "kind": "giphyKey", "data": token::load_giphy_key() }));
            }
            WebMessage::Connect { token: value, remember } => {
                let value = value.trim().to_owned();
                if value.is_empty() {
                    self.error("Cole o token do bot para entrar.");
                    return;
                }
                if let Ok(mut slot) = self.token.lock() {
                    *slot = Some(value.clone());
                }
                self.send(UiCommand::Connect { token: value, remember });
            }
            WebMessage::LoadChannels { guild_id } => self.with_token(|token| {
                self.send(UiCommand::LoadChannels { token, guild_id });
            }),
            WebMessage::LoadAccess { guild_id } => self.with_token(|token| {
                self.send(UiCommand::LoadAccess { token, guild_id });
            }),
            WebMessage::Admin { guild_id, action } => self.with_token(|token| {
                self.send(UiCommand::Admin { token, guild_id, action });
            }),
            WebMessage::PickGuildIcon { guild_id } => self.with_token(|token| {
                if let Some(path) = pick_image("Escolher ícone do servidor") {
                    self.send(UiCommand::GuildIcon { token, guild_id, path });
                }
            }),
            WebMessage::LoadRoles { guild_id } => self.with_token(|token| {
                self.send(UiCommand::LoadRoles { token, guild_id });
            }),
            WebMessage::LoadMessages { channel_id, before } => self.with_token(|token| {
                self.send(UiCommand::LoadMessages { token, channel_id, before });
            }),
            WebMessage::SendMessage { channel_id, content } => {
                let content = content.trim().to_owned();
                if content.is_empty() {
                    return;
                }
                self.with_token(|token| {
                    self.send(UiCommand::SendMessage { token, channel_id, content });
                });
            }
            WebMessage::LoadGuildStickers { guild_id } => self.with_token(|token| {
                self.send(UiCommand::LoadGuildStickers { token, guild_id });
            }),
            WebMessage::LoadGuildEmojis { guild_id } => self.with_token(|token| {
                self.send(UiCommand::LoadGuildEmojis { token, guild_id });
            }),
            WebMessage::SendSticker { channel_id, sticker_id, caption } => self.with_token(|token| {
                self.send(UiCommand::SendSticker { token, channel_id, sticker_id, caption });
            }),
            WebMessage::SaveGiphyKey { api_key } => {
                let api_key = api_key.trim().to_owned();
                if !(8..=128).contains(&api_key.len()) {
                    self.error("A chave do GIPHY parece inválida. Confira o valor no painel de desenvolvedor.");
                    return;
                }
                match token::save_giphy_key(&api_key) {
                    Ok(()) => self.emit(json!({ "kind": "giphyKeySaved", "data": true })),
                    Err(error) => self.error(format!("Não foi possível guardar a chave do GIPHY: {error}")),
                }
            }
            WebMessage::UploadFile { channel_id, caption } => self.with_token(|token| {
                let picked = rfd::FileDialog::new()
                    .set_title("Escolher arquivo para enviar")
                    .pick_file();
                if let Some(path) = picked {
                    self.send(UiCommand::UploadFile { token, channel_id, path, caption });
                }
            }),
            WebMessage::UpdateAvatar => self.with_token(|token| {
                if let Some(path) = pick_image("Escolher foto do bot") {
                    self.send(UiCommand::UpdateAvatar { token, path });
                }
            }),
            WebMessage::UpdateBanner => self.with_token(|token| {
                if let Some(path) = pick_image("Escolher banner do bot") {
                    self.send(UiCommand::UpdateBanner { token, path });
                }
            }),
            WebMessage::UpdateName { name } => {
                let name = name.trim().to_owned();
                if !(2..=32).contains(&name.chars().count()) {
                    self.error("O nome do bot precisa ter de 2 a 32 caracteres.");
                    return;
                }
                self.with_token(|token| self.send(UiCommand::UpdateName { token, name }));
            }
            WebMessage::FetchProfile { user_id } => self.with_token(|token| {
                self.send(UiCommand::FetchProfile { token, user_id });
            }),
            WebMessage::JoinVoice { guild_id, channel_id } => {
                let config = self.config();
                self.send(UiCommand::JoinVoice {
                    guild_id,
                    channel_id,
                    input_device: config.input_device,
                    output_device: config.output_device,
                    noise_suppression: config.noise_suppression,
                    noise_cancellation: config.noise_cancellation,
                    echo_cancellation: config.echo_cancellation,
                    auto_gain_control: config.auto_gain_control,
                    dynamic_compression: config.dynamic_compression,
                    echo_delay_ms: config.echo_delay_ms,
                });
            }
            WebMessage::LeaveVoice { guild_id } => self.send(UiCommand::LeaveVoice { guild_id }),
            WebMessage::SetSelfState { muted, deafened } => {
                self.send(UiCommand::SetSelfState { muted, deafened });
            }
            WebMessage::LoadDms => self.with_token(|token| self.send(UiCommand::LoadDms { token })),
            WebMessage::OpenDm { recipient_id } => self.with_token(|token| {
                self.send(UiCommand::OpenDm { token, recipient_id });
            }),
            WebMessage::OpenSettings => {
                let devices = audio::list_devices();
                let config = self.config();
                self.emit(json!({
                    "kind": "devices",
                    "data": {
                        "inputs": devices.inputs,
                        "outputs": devices.outputs,
                        "input": config.input_device,
                        "output": config.output_device,
                        "noiseSuppression": config.noise_suppression,
                        "echoCancellation": config.echo_cancellation,
                        "autoGainControl": config.auto_gain_control,
                        "dynamicCompression": config.dynamic_compression,
                        "echoDelayMs": config.echo_delay_ms,
                    }
                }));
            }
            WebMessage::PickDevice { kind, name } => {
                let Ok(mut config) = self.config.lock() else { return };
                match kind.as_str() {
                    "input" => config.input_device = name.clone(),
                    "output" => config.output_device = name.clone(),
                    _ => return,
                }
                config::save(&config);
                self.emit(json!({ "kind": "deviceSaved", "data": { "kind": kind, "name": name } }));
            }
            WebMessage::SetNoiseSuppression { enabled } => {
                let Ok(mut config) = self.config.lock() else { return };
                config.noise_suppression = enabled;
                config::save(&config);
                self.emit(json!({ "kind": "deviceSaved", "data": { "kind": "noiseSuppression", "enabled": enabled } }));
            }
            WebMessage::SetEchoCancellation { enabled } => {
                let Ok(mut config) = self.config.lock() else { return };
                config.echo_cancellation = enabled;
                config::save(&config);
                self.emit(json!({ "kind": "deviceSaved", "data": { "kind": "echoCancellation", "enabled": enabled } }));
            }
            WebMessage::SetAutoGainControl { enabled } => {
                let Ok(mut config) = self.config.lock() else { return };
                config.auto_gain_control = enabled;
                config::save(&config);
                self.emit(json!({ "kind": "deviceSaved", "data": { "kind": "autoGainControl", "enabled": enabled } }));
            }
            WebMessage::SetDynamicCompression { enabled } => {
                let Ok(mut config) = self.config.lock() else { return };
                config.dynamic_compression = enabled;
                config::save(&config);
                self.emit(json!({ "kind": "deviceSaved", "data": { "kind": "dynamicCompression", "enabled": enabled } }));
            }
            WebMessage::SetEchoDelay { value } => {
                let Ok(mut config) = self.config.lock() else { return };
                config.echo_delay_ms = value.clamp(0, 250);
                config::save(&config);
                self.emit(json!({ "kind": "deviceSaved", "data": { "kind": "echoDelayMs", "value": config.echo_delay_ms } }));
            }
            WebMessage::OpenLink { url } => open_in_browser(&url),
        }
    }
}

/// Abre um link no navegador padrão (só http e https).
fn open_in_browser(url: &str) {
    if !(url.starts_with("https://") || url.starts_with("http://")) || url.contains(['\n', '\r', ' ']) {
        return;
    }
    #[cfg(windows)]
    let result = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn();
    #[cfg(target_os = "macos")]
    let result = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let result = std::process::Command::new("xdg-open").arg(url).spawn();
    let _ = result;
}

/// Diálogo para escolher uma imagem (foto ou banner do bot).
fn pick_image(title: &str) -> Option<std::path::PathBuf> {
    rfd::FileDialog::new()
        .set_title(title)
        .add_filter("Imagens", &["png", "jpg", "jpeg", "gif", "webp"])
        .pick_file()
}

pub fn run_app() -> Result<(), Box<dyn std::error::Error>> {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let (command_tx, command_rx) = tokio::sync::mpsc::unbounded_channel();
    let (event_tx, event_rx) = std::sync::mpsc::channel::<UiEvent>();
    worker::spawn(command_rx, event_tx);

    // Eventos do worker são convertidos em JSON e entregues ao fio da janela.
    let forward_proxy = proxy.clone();
    std::thread::spawn(move || {
        for event in event_rx {
            let Ok(json) = serde_json::to_string(&event) else { continue };
            if forward_proxy.send_event(UserEvent::Backend(json)).is_err() {
                break;
            }
        }
    });

    let shell = Arc::new(Shell {
        token: Mutex::new(None),
        config: Mutex::new(config::load()),
        commands: command_tx,
        proxy,
    });

    let window = WindowBuilder::new()
        .with_title("Botcord")
        .with_inner_size(LogicalSize::new(1280.0, 800.0))
        .with_min_inner_size(LogicalSize::new(960.0, 600.0))
        .build(&event_loop)?;

    // O núcleo escolhe um backend de apresentação. Nesta versão ele continua sendo
    // WebView; a interface de eventos não precisa conhecer GPUI/WGPU.
    let renderer = WebViewRenderer;
    let initial_document = match renderer.surface() {
        RendererSurface::WebViewDocument(document) => document,
        RendererSurface::NativeSurface => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                "o backend de superfície nativa ainda não está habilitado nesta versão",
            ).into());
        }
    };
    let event_renderer = WebViewRenderer;
    let ipc_shell = shell.clone();
    let builder = WebViewBuilder::new()
        .with_html(initial_document)
        .with_devtools(true)
        .with_ipc_handler(move |request| match serde_json::from_str::<WebMessage>(request.body()) {
            Ok(message) => ipc_shell.handle(message),
            Err(error) => ipc_shell.error(format!("mensagem inválida da interface: {error}")),
        })
        // A página nunca navega para a web: links abrem no navegador padrão.
        .with_navigation_handler(|url| !(url.starts_with("http://") || url.starts_with("https://")))
        .with_new_window_req_handler(|_url, _features| NewWindowResponse::Deny);

    #[cfg(any(
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd"
    ))]
    let webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        let vbox = window.default_vbox().ok_or("a janela não tem área de conteúdo GTK")?;
        builder.build_gtk(vbox)?
    };
    #[cfg(not(any(
        target_os = "linux",
        target_os = "dragonfly",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd"
    )))]
    let webview = builder.build(&window)?;

    event_loop.run(move |event, _target, control_flow| {
        *control_flow = ControlFlow::Wait;
        // `window` e `webview` precisam continuar vivos enquanto o laço roda.
        let _ = (&window, &webview);
        match event {
            Event::UserEvent(UserEvent::Backend(json)) => {
                match event_renderer.dispatch_event(&json) {
                    RendererAction::EvaluateWebScript(script) => {
                        let _ = webview.evaluate_script(&script);
                    }
                    RendererAction::NativeEvent(_) => {
                        // Reservado para o futuro loop GPUI/WGPU. O backend atual
                        // sempre produz EvaluateWebScript.
                    }
                }
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::WebMessage;

    /// Mensagens exatamente como o JavaScript (ui/web/app.js) as envia.
    #[test]
    fn page_messages_deserialize() {
        let samples = [
            r#"{"type":"ready"}"#,
            r#"{"type":"connect","token":"abc","remember":true}"#,
            r#"{"type":"loadChannels","guildId":"1"}"#,
            r#"{"type":"loadRoles","guildId":"1"}"#,
            r#"{"type":"loadMessages","channelId":"2"}"#,
            r#"{"type":"loadMessages","channelId":"2","before":"3"}"#,
            r#"{"type":"sendMessage","channelId":"2","content":"oi"}"#,
            r#"{"type":"loadGuildStickers","guildId":"1"}"#,
            r#"{"type":"loadGuildEmojis","guildId":"1"}"#,
            r#"{"type":"sendSticker","channelId":"2","stickerId":"3","caption":"oi"}"#,
            r#"{"type":"saveGiphyKey","apiKey":"abcdefghijklmnop"}"#,
            r#"{"type":"uploadFile","channelId":"2","caption":""}"#,
            r#"{"type":"updateAvatar"}"#,
            r#"{"type":"updateBanner"}"#,
            r#"{"type":"updateName","name":"Bot"}"#,
            r#"{"type":"fetchProfile","userId":"9"}"#,
            r#"{"type":"joinVoice","guildId":"1","channelId":"5"}"#,
            r#"{"type":"leaveVoice","guildId":"1"}"#,
            r#"{"type":"setSelfState","muted":true,"deafened":false}"#,
            r#"{"type":"loadAccess","guildId":"1"}"#,
            r#"{"type":"admin","guildId":"1","action":{"action":"renameGuild","name":"Novo"}}"#,
            r#"{"type":"admin","guildId":"1","action":{"action":"createChannel","name":"sala","kind":2,"parentId":null}}"#,
            r#"{"type":"admin","guildId":"1","action":{"action":"editChannel","channelId":"5","name":null,"topic":"oi"}}"#,
            r#"{"type":"admin","guildId":"1","action":{"action":"deleteChannel","channelId":"5"}}"#,
            r#"{"type":"admin","guildId":"1","action":{"action":"createRole","name":"Equipe"}}"#,
            r#"{"type":"admin","guildId":"1","action":{"action":"editRole","roleId":"6","name":null,"color":16711680,"hoist":true}}"#,
            r#"{"type":"admin","guildId":"1","action":{"action":"deleteRole","roleId":"6"}}"#,
            r#"{"type":"admin","guildId":"1","action":{"action":"setMemberRoles","userId":"9","roles":["6"]}}"#,
            r#"{"type":"admin","guildId":"1","action":{"action":"setNickname","userId":"9","nick":null}}"#,
            r#"{"type":"admin","guildId":"1","action":{"action":"timeout","userId":"9","minutes":10}}"#,
            r#"{"type":"admin","guildId":"1","action":{"action":"kick","userId":"9","reason":"spam"}}"#,
            r#"{"type":"admin","guildId":"1","action":{"action":"ban","userId":"9","reason":"","deleteDays":1}}"#,
            r#"{"type":"admin","guildId":"1","action":{"action":"loadBans"}}"#,
            r#"{"type":"admin","guildId":"1","action":{"action":"unban","userId":"9"}}"#,
            r#"{"type":"pickGuildIcon","guildId":"1"}"#,
            r#"{"type":"loadDms"}"#,
            r#"{"type":"openDm","recipientId":"8"}"#,
            r#"{"type":"openSettings"}"#,
            r#"{"type":"setNoiseSuppression","enabled":true}"#,
            r#"{"type":"setEchoCancellation","enabled":true}"#,
            r#"{"type":"setAutoGainControl","enabled":true}"#,
            r#"{"type":"setDynamicCompression","enabled":true}"#,
            r#"{"type":"setEchoDelay","value":60}"#,
            r#"{"type":"pickDevice","kind":"input","name":null}"#,
            r#"{"type":"pickDevice","kind":"output","name":"Alto-falantes"}"#,
            r#"{"type":"openLink","url":"https://exemplo.com"}"#,
        ];
        for sample in samples {
            let parsed: Result<WebMessage, _> = serde_json::from_str(sample);
            assert!(parsed.is_ok(), "não entendeu {sample}: {:?}", parsed.err());
        }
    }
}
