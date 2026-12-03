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

const INDEX_HTML: &str = include_str!("../ui/web/index.html");
const APP_CSS: &str = include_str!("../ui/web/app.css");
const APP_JS: &str = include_str!("../ui/web/app.js");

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
    LoadStickerPacks,
    LoadGuildStickers { guild_id: String },
    LoadGuildEmojis { guild_id: String },
    SearchGifs { query: String },
    TrendingGifs,
    SendSticker { channel_id: String, sticker_id: String },
    SendGif { channel_id: String, gif_url: String },
    /// Painel do soundboard: lista as categorias do Myinstants.
    LoadSoundboard,
    /// Sons de uma categoria do Myinstants.
    LoadSounds { category: String },
    /// Busca de sons no Myinstants.
    SearchSounds { query: String },
    /// Toca um som injetando-o no microfone da call.
    PlaySound { url: String, name: String },
    UploadFile { channel_id: String, caption: String },
    UpdateAvatar,
    UpdateBanner,
    /// Envia o recorte feito na tela (PNG em data URI) para o upload da foto ou do banner.
    SaveProfileImage { kind: String, data_uri: String },
    UpdateName { name: String },
    FetchProfile { user_id: String, guild_id: Option<String> },
    FetchCosmetics { guild_id: Option<String>, user_ids: Vec<String> },
    LoadAccess { guild_id: String },
    Admin { guild_id: String, action: AdminAction },
    PickGuildIcon { guild_id: String },
    /// Envia o recorte do ícone do servidor (PNG em data URI) para o upload.
    SaveGuildIcon { guild_id: String, data_uri: String },
    JoinVoice { guild_id: String, channel_id: String },
    LeaveVoice { guild_id: String },
    SetSelfState { muted: bool, deafened: bool },
    SetPresence { status: String },
    SaveGuildLayout { items: Vec<config::LayoutItem> },
    LoadDms,
    OpenDm { recipient_id: String },
    OpenSettings,
    PickDevice { kind: String, name: Option<String> },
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

    /// Lê a imagem escolhida e pede à interface que abra o editor de ajuste.
    /// `guild_id` só é usado no ícone de servidor, para saber onde salvar o recorte.
    fn open_image_for_edit(&self, kind: &str, path: &std::path::Path, guild_id: Option<&str>) {
        match image_data_uri(path) {
            Ok(data_uri) => {
                let mut data = json!({ "kind": kind, "dataUri": data_uri });
                if let Some(guild_id) = guild_id {
                    data["guildId"] = json!(guild_id);
                }
                self.emit(json!({ "kind": "profileImagePicked", "data": data }))
            }
            Err(error) => self.error(error),
        }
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
                let layout = self.config().guild_layout;
                self.emit(json!({ "kind": "guildLayout", "data": layout }));
            }
            WebMessage::SaveGuildLayout { items } => {
                let Ok(mut config) = self.config.lock() else { return };
                config.guild_layout = config::GuildLayout { items: sanitize_layout(items) };
                config::save(&config);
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
            WebMessage::PickGuildIcon { guild_id } => self.with_token(|_| {
                if let Some(path) = pick_image("Escolher ícone do servidor") {
                    self.open_image_for_edit("guild_icon", &path, Some(&guild_id));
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
            WebMessage::LoadStickerPacks => self.with_token(|token| {
                self.send(UiCommand::LoadStickerPacks { token });
            }),
            WebMessage::LoadGuildStickers { guild_id } => self.with_token(|token| {
                self.send(UiCommand::LoadGuildStickers { token, guild_id });
            }),
            WebMessage::LoadGuildEmojis { guild_id } => self.with_token(|token| {
                self.send(UiCommand::LoadGuildEmojis { token, guild_id });
            }),
            WebMessage::SearchGifs { query } => self.with_token(|token| {
                self.send(UiCommand::SearchGifs { token, query });
            }),
            WebMessage::TrendingGifs => self.with_token(|token| {
                self.send(UiCommand::TrendingGifs { token });
            }),
            WebMessage::SendSticker { channel_id, sticker_id } => self.with_token(|token| {
                self.send(UiCommand::SendSticker { token, channel_id, sticker_id });
            }),
            WebMessage::SendGif { channel_id, gif_url } => self.with_token(|token| {
                self.send(UiCommand::SendGif { token, channel_id, gif_url });
            }),
            WebMessage::UploadFile { channel_id, caption } => self.with_token(|token| {
                let picked = rfd::FileDialog::new()
                    .set_title("Escolher arquivo para enviar")
                    .pick_file();
                if let Some(path) = picked {
                    self.send(UiCommand::UploadFile { token, channel_id, path, caption });
                }
            }),
            WebMessage::UpdateAvatar => self.with_token(|_| {
                if let Some(path) = pick_image("Escolher foto do bot") {
                    self.open_image_for_edit("avatar", &path, None);
                }
            }),
            WebMessage::SaveProfileImage { kind, data_uri } => self.with_token(|token| {
                match save_profile_image(&kind, &data_uri) {
                    Ok(path) if kind == "avatar" => self.send(UiCommand::UpdateAvatar { token, path }),
                    Ok(path) => self.send(UiCommand::UpdateBanner { token, path }),
                    Err(error) => self.error(error),
                }
            }),
            WebMessage::SaveGuildIcon { guild_id, data_uri } => self.with_token(|token| {
                match save_profile_image("guild_icon", &data_uri) {
                    Ok(path) => self.send(UiCommand::GuildIcon { token, guild_id, path }),
                    Err(error) => self.error(error),
                }
            }),
            WebMessage::UpdateBanner => self.with_token(|_| {
                if let Some(path) = pick_image("Escolher banner do bot") {
                    self.open_image_for_edit("banner", &path, None);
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
            WebMessage::FetchProfile { user_id, guild_id } => self.with_token(|token| {
                self.send(UiCommand::FetchProfile { token, user_id, guild_id });
            }),
            WebMessage::FetchCosmetics { guild_id, user_ids } => self.with_token(|token| {
                self.send(UiCommand::FetchCosmetics {
                    token,
                    guild_id: guild_id.unwrap_or_default(),
                    user_ids,
                });
            }),
            WebMessage::JoinVoice { guild_id, channel_id } => {
                let config = self.config();
                self.send(UiCommand::JoinVoice {
                    guild_id,
                    channel_id,
                    input_device: config.input_device,
                    output_device: config.output_device,
                });
            }
            WebMessage::LeaveVoice { guild_id } => self.send(UiCommand::LeaveVoice { guild_id }),
            WebMessage::SetSelfState { muted, deafened } => {
                self.send(UiCommand::SetSelfState { muted, deafened });
            }
            WebMessage::SetPresence { status } => {
                self.send(UiCommand::SetPresence { status });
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
            WebMessage::OpenLink { url } => open_in_browser(&url),
            // O Myinstants é público: não precisa do token do bot.
            WebMessage::LoadSoundboard => self.send(UiCommand::LoadSoundboard),
            WebMessage::LoadSounds { category } => {
                self.send(UiCommand::LoadSounds { category });
            }
            WebMessage::SearchSounds { query } => self.send(UiCommand::SearchSounds { query }),
            WebMessage::PlaySound { url, name } => self.send(UiCommand::PlaySound { url, name }),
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

/// Limita o tamanho dos dados da lateral (pastas e nomes) antes de gravar no computador.
fn sanitize_layout(items: Vec<config::LayoutItem>) -> Vec<config::LayoutItem> {
    use config::LayoutItem;
    let valid_color = |value: &str| {
        value.len() == 7 && value.starts_with('#') && value[1..].chars().all(|c| c.is_ascii_hexdigit())
    };
    items
        .into_iter()
        .take(300)
        .map(|item| match item {
            LayoutItem::Folder { id, name, color, guild_ids } => LayoutItem::Folder {
                id: id.chars().take(64).collect(),
                name: name.trim().chars().take(32).collect(),
                color: if valid_color(&color) { color } else { "#5865f2".to_owned() },
                guild_ids: guild_ids.into_iter().take(300).collect(),
            },
            other => other,
        })
        .collect()
}

/// Limite de tamanho da imagem original escolhida (10 MB).
const MAX_SOURCE_BYTES: usize = 10 * 1024 * 1024;
/// Limite do recorte enviado pela tela (8 MB em base64).
const MAX_CROP_BASE64: usize = 8 * 1024 * 1024;

/// Converte a imagem escolhida em data URI para a tela de ajuste.
fn image_data_uri(path: &std::path::Path) -> Result<String, String> {
    use base64::Engine;
    let mime = match path.extension().and_then(|ext| ext.to_str()).map(|ext| ext.to_ascii_lowercase()).as_deref() {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        _ => return Err("Formato de imagem não suportado. Use PNG, JPG, GIF ou WEBP.".to_owned()),
    };
    let bytes = std::fs::read(path).map_err(|error| format!("não foi possível ler a imagem: {error}"))?;
    if bytes.len() > MAX_SOURCE_BYTES {
        return Err("A imagem passa de 10 MB. Escolha uma imagem menor.".to_owned());
    }
    Ok(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

/// Grava o recorte (PNG em data URI) num arquivo temporário para o worker enviar ao Discord.
fn save_profile_image(kind: &str, data_uri: &str) -> Result<std::path::PathBuf, String> {
    use base64::Engine;
    if kind != "avatar" && kind != "banner" && kind != "guild_icon" {
        return Err("Tipo de imagem desconhecido.".to_owned());
    }
    let encoded = data_uri
        .strip_prefix("data:image/png;base64,")
        .ok_or_else(|| "O recorte da imagem não está no formato esperado.".to_owned())?;
    if encoded.len() > MAX_CROP_BASE64 {
        return Err("O recorte ficou grande demais. Diminua o zoom e tente de novo.".to_owned());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|_| "Não consegui ler o recorte da imagem.".to_owned())?;
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!("botcord-{kind}-{millis}.png"));
    std::fs::write(&path, bytes).map_err(|error| format!("não foi possível salvar o recorte: {error}"))?;
    Ok(path)
}

/// HTML completo: o CSS e o JavaScript entram no próprio arquivo, sem arquivos externos.
fn build_html() -> String {
    INDEX_HTML
        .replace("/*__CSS__*/", APP_CSS)
        .replace("/*__JS__*/", APP_JS)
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

    let ipc_shell = shell.clone();
    let builder = WebViewBuilder::new()
        .with_html(build_html())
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
                let script = format!("window.botcord && window.botcord.onBackend({json});");
                let _ = webview.evaluate_script(&script);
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
            r#"{"type":"uploadFile","channelId":"2","caption":""}"#,
            r#"{"type":"updateAvatar"}"#,
            r#"{"type":"updateBanner"}"#,
            r#"{"type":"saveProfileImage","kind":"avatar","dataUri":"data:image/png;base64,AAAA"}"#,
            r#"{"type":"saveGuildIcon","guildId":"1","dataUri":"data:image/png;base64,AAAA"}"#,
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
            r#"{"type":"pickDevice","kind":"input","name":null}"#,
            r#"{"type":"pickDevice","kind":"output","name":"Alto-falantes"}"#,
            r#"{"type":"loadSoundboard"}"#,
            r#"{"type":"loadSounds","category":"games"}"#,
            r#"{"type":"searchSounds","query":"risada"}"#,
            r#"{"type":"playSound","url":"https://www.myinstants.com/media/sounds/a.mp3","name":"Risada"}"#,
            r#"{"type":"openLink","url":"https://exemplo.com"}"#,
        ];
        for sample in samples {
            let parsed: Result<WebMessage, _> = serde_json::from_str(sample);
            assert!(parsed.is_ok(), "não entendeu {sample}: {:?}", parsed.err());
        }
    }
}
