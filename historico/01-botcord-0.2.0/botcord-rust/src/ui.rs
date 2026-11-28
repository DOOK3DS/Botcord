use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::mpsc,
};

use eframe::egui;
use tokio::sync::mpsc as tokio_mpsc;

use crate::{
    discord::DiscordApi,
    gateway::{self, GatewayCommand, GatewayPhase},
    voice,
    audio::{self, DeviceList},
    config::{self, AppConfig},
    models::{build_sections, Channel, DiscordMessage, DiscordUser, Guild, Member, Role},
};

#[derive(Debug)]
pub enum UiCommand {
    Connect { token: String, remember: bool },
    Disconnect,
    LoadChannels { token: String, guild_id: String },
    LoadMessages { token: String, channel_id: String },
    SendMessage { token: String, channel_id: String, content: String },
    UploadFile { token: String, channel_id: String, path: PathBuf, caption: String },
    UpdateAvatar { token: String, path: PathBuf },
    UpdateBanner { token: String, path: PathBuf },
    FetchImage { key: String, url: String },
    LoadRoles { token: String, guild_id: String },
    JoinVoice { guild_id: String, channel_id: String, input_device: Option<String>, output_device: Option<String> },
    LeaveVoice { guild_id: String },
    SetSelfState { muted: bool, deafened: bool },
}

#[derive(Debug)]
pub enum UiEvent {
    Connected(DiscordUser),
    ConnectionFailed(String),
    TokenSaved(bool),
    TokenStorageError(String),
    GatewayPhase(GatewayPhase),
    GatewayOffline(String),
    GatewayFailed { message: String, details: String },
    GuildUpsert(Guild),
    GuildRemoved(String),
    ChannelsLoaded(Vec<Channel>),
    MessagesLoaded(Vec<DiscordMessage>),
    MessageCreated(DiscordMessage),
    ProfileUpdated { user: DiscordUser, is_banner: bool },
    GatewayStatus(String),
    ImageLoaded { key: String, width: usize, height: usize, rgba: Vec<u8> },
    ImageFailed(String),
    VoiceStatus { channel_id: Option<String>, connected: bool, text: String },
    VoiceStateChanged { user_id: String, channel_id: Option<String> },
    RolesLoaded { guild_id: String, roles: Vec<Role> },
    MembersChunk { guild_id: String, members: Vec<Member>, presences: Vec<(String, String)> },
    MemberUpsert { guild_id: String, member: Member },
    MemberRemoved { guild_id: String, user_id: String },
    PresenceUpdate { guild_id: String, user_id: String, status: String },
    Error(String),
}

/// Membros e presenças de um servidor, recebidos pelo Gateway.
#[derive(Default)]
struct GuildMembers {
    members: HashMap<String, Member>,
    presences: HashMap<String, String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    Voice,
    Account,
}

struct MemberRow {
    name: String,
    status: String,
    color: egui::Color32,
}

struct MemberGroup {
    title: String,
    rows: Vec<MemberRow>,
}

pub struct BotcordApp {
    token_input: String,
    token: Option<String>,
    remember_token: bool,
    token_saved: bool,
    user: Option<DiscordUser>,
    gateway_phase: GatewayPhase,
    gateway_online: bool,
    gateway_message_content: bool,
    guilds: Vec<Guild>,
    channels: Vec<Channel>,
    messages: Vec<DiscordMessage>,
    selected_guild: Option<Guild>,
    selected_channel: Option<Channel>,
    composer: String,
    status: String,
    error: Option<String>,
    show_profile: bool,
    profile_mode_banner: bool,
    avatar_preview_path: Option<PathBuf>,
    banner_preview_path: Option<PathBuf>,
    avatar_preview_texture: Option<egui::TextureHandle>,
    banner_preview_texture: Option<egui::TextureHandle>,
    profile_message: Option<String>,
    images: HashMap<String, egui::TextureHandle>,
    image_requests: HashSet<String>,
    image_failed: HashSet<String>,
    roles: Vec<Role>,
    voice_users: HashMap<String, String>,
    voice_guild_id: Option<String>,
    voice_channel_id: Option<String>,
    voice_connected: bool,
    voice_text: String,
    self_muted: bool,
    self_deafened: bool,
    members_by_guild: HashMap<String, GuildMembers>,
    show_settings: bool,
    settings_tab: SettingsTab,
    audio_devices: DeviceList,
    config: AppConfig,
    command_tx: tokio_mpsc::UnboundedSender<UiCommand>,
    event_rx: mpsc::Receiver<UiEvent>,
}

impl BotcordApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        let (command_tx, command_rx) = tokio_mpsc::unbounded_channel();
        let (event_tx, event_rx) = mpsc::channel();
        spawn_worker(command_rx, event_tx);

        let saved_token = load_saved_token();
        let mut app = Self {
            token_input: saved_token.clone().unwrap_or_default(),
            token: None,
            remember_token: true,
            token_saved: saved_token.is_some(),
            user: None,
            gateway_phase: GatewayPhase::Idle,
            gateway_online: false,
            gateway_message_content: false,
            guilds: Vec::new(),
            channels: Vec::new(),
            messages: Vec::new(),
            selected_guild: None,
            selected_channel: None,
            composer: String::new(),
            status: if saved_token.is_some() {
                "Reconectando usando o token salvo…".to_owned()
            } else {
                "Desconectado".to_owned()
            },
            error: None,
            show_profile: false,
            profile_mode_banner: false,
            avatar_preview_path: None,
            banner_preview_path: None,
            avatar_preview_texture: None,
            banner_preview_texture: None,
            profile_message: None,
            images: HashMap::new(),
            image_requests: HashSet::new(),
            image_failed: HashSet::new(),
            roles: Vec::new(),
            voice_users: HashMap::new(),
            voice_guild_id: None,
            voice_channel_id: None,
            voice_connected: false,
            voice_text: String::new(),
            self_muted: false,
            self_deafened: false,
            members_by_guild: HashMap::new(),
            show_settings: false,
            settings_tab: SettingsTab::Voice,
            audio_devices: DeviceList::default(),
            config: config::load(),
            command_tx,
            event_rx,
        };

        // A credencial fica no Gerenciador de Credenciais do Windows. O app tenta
        // reconectar automaticamente, sem pedir que o usuário cole o token de novo.
        if let Some(token) = saved_token {
            app.token = Some(token.clone());
            app.send_command(UiCommand::Connect {
                token,
                remember: true,
            });
        }

        app
    }

    /// Único ponto que altera o estado do Gateway. Os campos booleanos são derivados
    /// da fase, para a interface nunca mostrar estados contraditórios.
    fn set_gateway_phase(&mut self, phase: GatewayPhase) {
        self.gateway_phase = phase;
        self.gateway_online = matches!(phase, GatewayPhase::Online { .. });
        self.gateway_message_content = matches!(phase, GatewayPhase::Online { message_content: true });
    }

    fn disconnect(&mut self) {
        self.send_command(UiCommand::Disconnect);
        self.token = None;
        self.user = None;
        self.set_gateway_phase(GatewayPhase::Idle);
        self.guilds.clear();
        self.channels.clear();
        self.messages.clear();
        self.roles.clear();
        self.members_by_guild.clear();
        self.voice_users.clear();
        self.voice_channel_id = None;
        self.voice_guild_id = None;
        self.voice_text.clear();
        self.self_muted = false;
        self.self_deafened = false;
        self.selected_guild = None;
        self.selected_channel = None;
        self.token_input.clear();
        self.status = "Desconectado".to_owned();
    }

    fn push_self_state(&mut self) {
        let (muted, deafened) = (self.self_muted, self.self_deafened);
        self.send_command(UiCommand::SetSelfState { muted, deafened });
    }

    /// Pede o download de uma imagem uma única vez. O resultado chega como `ImageLoaded`.
    fn request_image(&mut self, key: String, url: String) {
        if self.images.contains_key(&key) || !self.image_requests.insert(key.clone()) {
            return;
        }
        self.send_command(UiCommand::FetchImage { key, url });
    }

    fn send_command(&mut self, command: UiCommand) {
        if self.command_tx.send(command).is_err() {
            self.error = Some("O serviço interno do aplicativo foi encerrado.".to_owned());
        }
    }

    fn process_events(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.event_rx.try_recv() {
            match event {
                UiEvent::Connected(user) => {
                    self.status = format!("Token validado; aguardando o Gateway — {}", user.display_name());
                    self.user = Some(user);
                    self.set_gateway_phase(GatewayPhase::Connecting);
                    self.error = None;
                }
                UiEvent::ConnectionFailed(error) => {
                    self.token = None;
                    self.user = None;
                    self.set_gateway_phase(GatewayPhase::Idle);
                    self.status = "Falha ao validar o token".to_owned();
                    self.error = Some(error);
                }
                UiEvent::TokenSaved(saved) => self.token_saved = saved,
                UiEvent::TokenStorageError(error) => {
                    self.token_saved = false;
                    self.error = Some(format!(
                        "O bot foi validado, mas não consegui guardar o token no Gerenciador de Credenciais do Windows: {error}"
                    ));
                }
                UiEvent::GatewayPhase(phase) => {
                    self.set_gateway_phase(phase);
                    match phase {
                        GatewayPhase::Connecting => {
                            self.status = "Conectando ao Gateway do Discord…".to_owned();
                        }
                        GatewayPhase::Authenticating => {
                            self.status = "Autenticando o bot no Gateway…".to_owned();
                        }
                        GatewayPhase::Online { message_content } => {
                            self.status = if message_content {
                                "Bot online — Gateway conectado".to_owned()
                            } else {
                                "Bot online — modo limitado: conteúdo de mensagens bloqueado".to_owned()
                            };
                            self.error = None;
                        }
                        GatewayPhase::Idle | GatewayPhase::Reconnecting | GatewayPhase::Failed => {}
                    }
                }
                UiEvent::GatewayOffline(details) => {
                    self.set_gateway_phase(GatewayPhase::Reconnecting);
                    self.status = "Nova tentativa de conexão em instantes…".to_owned();
                    self.error = Some(format!("Detalhes da conexão com o Discord:\n{details}"));
                }
                UiEvent::GatewayFailed { message, details } => {
                    self.set_gateway_phase(GatewayPhase::Failed);
                    self.status = message;
                    self.error = Some(format!("Detalhes da conexão com o Discord:\n{details}"));
                }
                UiEvent::GuildUpsert(guild) => {
                    if let Some(existing) = self.guilds.iter_mut().find(|item| item.id == guild.id) {
                        *existing = guild;
                    } else {
                        self.guilds.push(guild);
                    }
                    self.guilds.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
                }
                UiEvent::GuildRemoved(id) => {
                    self.guilds.retain(|guild| guild.id != id);
                    if self.selected_guild.as_ref().is_some_and(|guild| guild.id == id) {
                        self.selected_guild = None;
                        self.channels.clear();
                        self.selected_channel = None;
                        self.messages.clear();
                    }
                }
                UiEvent::ChannelsLoaded(channels) => {
                    self.channels = channels;
                    if self.selected_channel.is_none() {
                        if let Some(first) = self.channels.iter().find(|c| c.is_text_channel()).cloned() {
                            self.choose_channel(first);
                        }
                    }
                }
                UiEvent::MessagesLoaded(messages) => self.messages = messages,
                UiEvent::MessageCreated(message) => {
                    if self.selected_channel.as_ref().is_some_and(|channel| channel.id == message.channel_id)
                        && !self.messages.iter().any(|item| item.id == message.id)
                    {
                        self.messages.push(message);
                    }
                }
                UiEvent::ProfileUpdated { user, is_banner } => {
                    self.user = Some(user);
                    self.profile_message = Some(if is_banner {
                        "Banner atualizado com sucesso no Discord.".to_owned()
                    } else {
                        "Avatar atualizado com sucesso no Discord.".to_owned()
                    });
                    if is_banner {
                        self.banner_preview_path = None;
                    } else {
                        self.avatar_preview_path = None;
                    }
                    self.status = "Perfil do bot atualizado".to_owned();
                }
                UiEvent::GatewayStatus(status) => self.status = status,
                UiEvent::ImageLoaded { key, width, height, rgba } => {
                    let color = egui::ColorImage::from_rgba_unmultiplied([width, height], &rgba);
                    let texture = ctx.load_texture(key.clone(), color, egui::TextureOptions::LINEAR);
                    self.images.insert(key, texture);
                }
                UiEvent::ImageFailed(key) => {
                    self.image_failed.insert(key);
                }
                UiEvent::VoiceStatus { channel_id, connected, text } => {
                    match channel_id {
                        Some(channel) => self.voice_channel_id = Some(channel),
                        None => {
                            self.voice_channel_id = None;
                            self.voice_guild_id = None;
                        }
                    }
                    self.voice_connected = connected;
                    self.voice_text = text;
                }
                UiEvent::VoiceStateChanged { user_id, channel_id } => match channel_id {
                    Some(channel) => {
                        self.voice_users.insert(user_id, channel);
                    }
                    None => {
                        self.voice_users.remove(&user_id);
                    }
                },
                UiEvent::RolesLoaded { guild_id, roles } => {
                    if self.selected_guild.as_ref().is_some_and(|guild| guild.id == guild_id) {
                        self.roles = roles;
                    }
                }
                UiEvent::MembersChunk { guild_id, members, presences } => {
                    let entry = self.members_by_guild.entry(guild_id).or_default();
                    for member in members {
                        entry.members.insert(member.user_id.clone(), member);
                    }
                    for (user_id, status) in presences {
                        entry.presences.insert(user_id, status);
                    }
                }
                UiEvent::MemberUpsert { guild_id, member } => {
                    self.members_by_guild.entry(guild_id).or_default().members.insert(member.user_id.clone(), member);
                }
                UiEvent::MemberRemoved { guild_id, user_id } => {
                    if let Some(entry) = self.members_by_guild.get_mut(&guild_id) {
                        entry.members.remove(&user_id);
                    }
                }
                UiEvent::PresenceUpdate { guild_id, user_id, status } => {
                    self.members_by_guild.entry(guild_id).or_default().presences.insert(user_id, status);
                }
                UiEvent::Error(error) => self.error = Some(error),
            }
        }
    }

    fn connect(&mut self) {
        let token = self.token_input.trim().to_owned();
        if token.is_empty() {
            self.error = Some("Cole o token do bot para conectar.".to_owned());
            return;
        }

        self.status = "Validando token do bot…".to_owned();
        self.error = None;
        self.set_gateway_phase(GatewayPhase::Idle);
        self.guilds.clear();
        self.channels.clear();
        self.messages.clear();
        self.roles.clear();
        self.voice_users.clear();
        self.voice_channel_id = None;
        self.voice_guild_id = None;
        self.voice_text.clear();
        self.members_by_guild.clear();
        self.selected_guild = None;
        self.selected_channel = None;
        self.token = Some(token.clone());
        self.send_command(UiCommand::Connect {
            token,
            remember: self.remember_token,
        });
    }

    fn choose_guild(&mut self, guild: Guild) {
        self.selected_guild = Some(guild.clone());
        self.selected_channel = None;
        self.channels.clear();
        self.messages.clear();
        self.roles.clear();
        if let Some(token) = self.token.clone() {
            self.send_command(UiCommand::LoadRoles { token: token.clone(), guild_id: guild.id.clone() });
            self.send_command(UiCommand::LoadChannels { token, guild_id: guild.id });
        }
    }

    fn choose_channel(&mut self, channel: Channel) {
        self.selected_channel = Some(channel.clone());
        self.messages.clear();
        if let Some(token) = self.token.clone() {
            self.send_command(UiCommand::LoadMessages { token, channel_id: channel.id });
        }
    }

    fn send_current_message(&mut self) {
        let Some(channel) = self.selected_channel.clone() else { return; };
        let content = self.composer.trim().to_owned();
        if content.is_empty() { return; }
        if let Some(token) = self.token.clone() {
            self.send_command(UiCommand::SendMessage {
                token,
                channel_id: channel.id,
                content,
            });
            self.composer.clear();
        }
    }

    fn attach_file(&mut self) {
        let Some(channel) = self.selected_channel.clone() else { return; };
        let Some(path) = rfd::FileDialog::new().set_title("Escolher arquivo para enviar").pick_file() else { return; };
        if let Some(token) = self.token.clone() {
            let caption = self.composer.trim().to_owned();
            self.send_command(UiCommand::UploadFile {
                token,
                channel_id: channel.id,
                path,
                caption,
            });
            self.composer.clear();
        }
    }

    fn select_profile_image(&mut self, ctx: &egui::Context, is_banner: bool) {
        let title = if is_banner { "Escolher banner do bot" } else { "Escolher avatar do bot" };
        let Some(path) = rfd::FileDialog::new()
            .set_title(title)
            .add_filter("Imagens", &["png", "jpg", "jpeg", "webp", "gif"])
            .pick_file() else { return; };

        match image::open(&path) {
            Ok(decoded) => {
                let preview = if is_banner {
                    decoded.thumbnail(1200, 360)
                } else {
                    decoded.thumbnail(420, 420)
                };
                let rgba = preview.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                let texture_name = if is_banner {
                    "botcord-banner-preview"
                } else {
                    "botcord-avatar-preview"
                };
                let texture = ctx.load_texture(texture_name, color_image, egui::TextureOptions::LINEAR);

                if is_banner {
                    self.banner_preview_path = Some(path);
                    self.banner_preview_texture = Some(texture);
                } else {
                    self.avatar_preview_path = Some(path);
                    self.avatar_preview_texture = Some(texture);
                }
                self.profile_message = None;
            }
            Err(error) => {
                self.error = Some(format!("Não consegui abrir a imagem selecionada: {error}"));
            }
        }
    }

    fn apply_profile_image(&mut self, is_banner: bool) {
        let path = if is_banner {
            self.banner_preview_path.clone()
        } else {
            self.avatar_preview_path.clone()
        };
        let Some(path) = path else {
            self.profile_message = Some("Escolha uma imagem e confira a prévia antes de aplicar.".to_owned());
            return;
        };
        let Some(token) = self.token.clone() else { return; };

        self.status = if is_banner {
            "Atualizando banner do bot…".to_owned()
        } else {
            "Atualizando avatar do bot…".to_owned()
        };
        self.profile_message = Some("Enviando a imagem para o Discord…".to_owned());
        let command = if is_banner {
            UiCommand::UpdateBanner { token, path }
        } else {
            UiCommand::UpdateAvatar { token, path }
        };
        self.send_command(command);
    }

    fn forget_saved_token(&mut self) {
        match delete_saved_token() {
            Ok(()) => {
                self.token_saved = false;
                self.profile_message = Some("Token removido do Gerenciador de Credenciais do Windows.".to_owned());
            }
            Err(error) => self.error = Some(format!("Não foi possível remover o token salvo: {error}")),
        }
    }

    fn login_screen(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(76.0);
                ui.heading(egui::RichText::new("BOTCORD").size(36.0).strong());
                ui.label(egui::RichText::new("Seu bot. Sua interface. Tudo em Rust.").color(egui::Color32::LIGHT_BLUE));
                ui.add_space(30.0);
                ui.label("Conecte uma conta de bot criada no Discord Developer Portal.");
                ui.add_space(12.0);
                ui.set_max_width(500.0);
                ui.add(egui::TextEdit::singleline(&mut self.token_input)
                    .password(true)
                    .hint_text("Cole aqui o token do seu bot")
                    .desired_width(470.0));
                ui.add_space(8.0);
                ui.checkbox(&mut self.remember_token, "Lembrar token com segurança neste computador");
                ui.add_space(10.0);
                if ui.add_sized([190.0, 40.0], egui::Button::new("Conectar bot")).clicked() {
                    self.connect();
                }
                ui.add_space(16.0);
                ui.label(egui::RichText::new(&self.status).color(egui::Color32::GRAY));
                if self.token_saved {
                    ui.label(egui::RichText::new("Há um token guardado no Gerenciador de Credenciais do Windows.")
                        .small().color(egui::Color32::LIGHT_GREEN));
                    if ui.small_button("Esquecer token salvo").clicked() {
                        self.forget_saved_token();
                    }
                }
                if let Some(error) = self.error.clone() {
                    ui.add_space(12.0);
                    ui.label(egui::RichText::new(error).color(egui::Color32::LIGHT_RED));
                }
                ui.add_space(20.0);
                ui.hyperlink_to("Abrir Discord Developer Portal", "https://discord.com/developers/applications");
                ui.add_space(10.0);
                ui.label(egui::RichText::new("O token salvo é protegido pelo Gerenciador de Credenciais do Windows.")
                    .small().color(egui::Color32::GRAY));
            });
        });
    }

    fn user_panel(&mut self, ui: &mut egui::Ui) {
        egui::TopBottomPanel::bottom("user_panel")
            .show_separator_line(false)
            .frame(egui::Frame::new()
                .fill(egui::Color32::from_rgb(30, 31, 34))
                .inner_margin(egui::Margin::symmetric(8, 6)))
            .show_inside(ui, |ui| {
                if self.voice_channel_id.is_some() || !self.voice_text.is_empty() {
                    let channel_name = self.voice_channel_id.as_ref()
                        .and_then(|id| self.channels.iter().find(|c| &c.id == id))
                        .map(|c| c.name.clone())
                        .unwrap_or_default();
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            let (title, color) = if self.voice_connected {
                                ("🔊 Voz conectada", egui::Color32::LIGHT_GREEN)
                            } else {
                                ("🔊 Conectando à voz", egui::Color32::YELLOW)
                            };
                            ui.label(egui::RichText::new(title).small().strong().color(color));
                            if !channel_name.is_empty() {
                                ui.label(egui::RichText::new(format!("# {channel_name}")).small().color(egui::Color32::GRAY));
                            }
                            ui.label(egui::RichText::new(&self.voice_text).small().color(egui::Color32::GRAY));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if self.voice_channel_id.is_some() && ui.small_button("Sair").clicked() {
                                if let Some(voice_guild) = self.voice_guild_id.clone() {
                                    self.send_command(UiCommand::LeaveVoice { guild_id: voice_guild });
                                }
                            }
                        });
                    });
                    ui.separator();
                }

                ui.horizontal(|ui| {
                    self.avatar(ui, 34.0);
                    ui.vertical(|ui| {
                        let name = self.user.as_ref().map(|u| u.display_name().to_owned()).unwrap_or_default();
                        ui.label(egui::RichText::new(name).strong());
                        ui.label(egui::RichText::new(&self.status).small().color(egui::Color32::GRAY));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Button::new("⚙").min_size(egui::vec2(30.0, 30.0)))
                            .on_hover_text("Configurações")
                            .clicked()
                        {
                            self.audio_devices = audio::list_devices();
                            self.show_settings = true;
                        }
                        if ui.add(egui::Button::new("🎧").selected(self.self_deafened).min_size(egui::vec2(30.0, 30.0)))
                            .on_hover_text(if self.self_deafened { "Ativar som" } else { "Ensurdecer" })
                            .clicked()
                        {
                            self.self_deafened = !self.self_deafened;
                            if self.self_deafened {
                                self.self_muted = true;
                            }
                            self.push_self_state();
                        }
                        if ui.add(egui::Button::new("🎤").selected(self.self_muted).min_size(egui::vec2(30.0, 30.0)))
                            .on_hover_text(if self.self_muted { "Ativar microfone" } else { "Silenciar microfone" })
                            .clicked()
                        {
                            self.self_muted = !self.self_muted;
                            if !self.self_muted {
                                self.self_deafened = false;
                            }
                            self.push_self_state();
                        }
                    });
                });
            });
    }

    fn avatar(&mut self, ui: &mut egui::Ui, size: f32) {
        let Some(user) = self.user.clone() else { return };
        if let Some(hash) = user.avatar.clone() {
            let key = format!("avatar:{}:{}", user.id, hash);
            let url = format!("https://cdn.discordapp.com/avatars/{}/{}.png?size=64", user.id, hash);
            self.request_image(key.clone(), url);
            if let Some(texture) = self.images.get(&key) {
                ui.add(egui::Image::from_texture((texture.id(), texture.size_vec2()))
                    .fit_to_exact_size(egui::vec2(size, size))
                    .corner_radius(egui::CornerRadius::same((size / 2.0) as u8)));
                return;
            }
        }
        let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
        ui.painter().circle_filled(rect.center(), size / 2.0, egui::Color32::from_rgb(75, 91, 125));
        let initial = user.display_name().chars().next().unwrap_or('B').to_string();
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            initial,
            egui::FontId::proportional(size * 0.5),
            egui::Color32::WHITE,
        );
    }

    fn channel_list_body(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().show_inside(ui, |ui| {
            if self.selected_guild.is_none() {
                if self.gateway_online && self.guilds.is_empty() {
                    ui.label("Este bot ainda não está em nenhum servidor.");
                } else if !self.gateway_online {
                    ui.label("Aguardando o Gateway carregar os servidores do bot…");
                } else {
                    ui.label("Selecione um servidor na barra lateral.");
                }
                return;
            }
            if self.channels.is_empty() {
                ui.label("Nenhum canal encontrado, ou o bot não tem permissão para vê-los.");
                return;
            }

            let guild_id = self.selected_guild.as_ref().map(|g| g.id.clone()).unwrap_or_default();
            let sections = build_sections(&self.channels);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for section in sections {
                    if let Some(category) = &section.category {
                        ui.add_space(10.0);
                        ui.label(egui::RichText::new(category.name.to_uppercase())
                            .small().strong().color(egui::Color32::GRAY));
                    }
                    for channel in section.channels {
                        if channel.is_voice_channel() {
                            let occupants = self.voice_users.values().filter(|c| **c == channel.id).count();
                            let in_this_channel = self.voice_channel_id.as_deref() == Some(channel.id.as_str());
                            let text = if occupants > 0 {
                                format!("🔊  {}  ·  {}", channel.name, occupants)
                            } else {
                                format!("🔊  {}", channel.name)
                            };
                            let hover = if in_this_channel {
                                "Clique para sair do canal de voz"
                            } else {
                                "Clique para entrar no canal de voz"
                            };
                            if ui.selectable_label(in_this_channel, text).on_hover_text(hover).clicked() {
                                if in_this_channel {
                                    if let Some(voice_guild) = self.voice_guild_id.clone() {
                                        self.send_command(UiCommand::LeaveVoice { guild_id: voice_guild });
                                    }
                                } else {
                                    self.voice_guild_id = Some(guild_id.clone());
                                    self.send_command(UiCommand::JoinVoice {
                                        guild_id: guild_id.clone(),
                                        channel_id: channel.id.clone(),
                                        input_device: self.config.input_device.clone(),
                                        output_device: self.config.output_device.clone(),
                                    });
                                }
                            }
                        } else {
                            let selected = self.selected_channel.as_ref().is_some_and(|c| c.id == channel.id);
                            let text = format!("#  {}", channel.name);
                            if ui.selectable_label(selected, text).clicked() {
                                self.choose_channel(channel);
                            }
                        }
                    }
                }
            });
        });
    }

    fn member_groups(&self, guild_id: &str) -> Vec<MemberGroup> {
        let Some(data) = self.members_by_guild.get(guild_id) else { return Vec::new() };
        let role_by_id: HashMap<&str, &Role> = self.roles.iter().map(|role| (role.id.as_str(), role)).collect();

        // título -> (prioridade, posição do cargo, linhas)
        let mut buckets: HashMap<String, (u8, i64, Vec<MemberRow>)> = HashMap::new();
        for member in data.members.values() {
            let status = data.presences.get(&member.user_id).cloned().unwrap_or_else(|| "offline".to_owned());
            let online = matches!(status.as_str(), "online" | "idle" | "dnd");

            let mut roles: Vec<&Role> = member
                .roles
                .iter()
                .filter_map(|id| role_by_id.get(id.as_str()).copied())
                .filter(|role| !role.is_everyone(guild_id))
                .collect();
            roles.sort_by(|a, b| b.position.cmp(&a.position));
            let color = roles
                .iter()
                .find(|role| role.color != 0)
                .map(|role| {
                    egui::Color32::from_rgb(
                        ((role.color >> 16) & 0xFF) as u8,
                        ((role.color >> 8) & 0xFF) as u8,
                        (role.color & 0xFF) as u8,
                    )
                })
                .unwrap_or(egui::Color32::from_gray(220));

            let (title, priority, position) = if !online {
                ("OFFLINE".to_owned(), 2u8, 0i64)
            } else if let Some(role) = roles.iter().find(|role| role.hoist) {
                (role.name.clone(), 0u8, role.position)
            } else {
                ("ONLINE".to_owned(), 1u8, 0i64)
            };

            buckets
                .entry(title)
                .or_insert((priority, position, Vec::new()))
                .2
                .push(MemberRow { name: member.name.clone(), status, color });
        }

        let mut groups: Vec<(u8, i64, String, Vec<MemberRow>)> = buckets
            .into_iter()
            .map(|(title, (priority, position, rows))| (priority, position, title, rows))
            .collect();
        groups.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));

        groups
            .into_iter()
            .map(|(_, _, title, mut rows)| {
                rows.sort_by_key(|row| row.name.to_lowercase());
                MemberGroup { title, rows }
            })
            .collect()
    }

    fn members_panel(&mut self, ctx: &egui::Context) {
        let Some(guild) = self.selected_guild.clone() else { return };
        egui::SidePanel::right("members")
            .default_width(240.0)
            .resizable(true)
            .show(ctx, |ui| {
                let groups = self.member_groups(&guild.id);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    if groups.is_empty() {
                        ui.label(egui::RichText::new("Carregando membros…").color(egui::Color32::GRAY));
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new(
                            "Para ver membros e quem está online, habilite Server Members Intent e Presence Intent no Developer Portal.",
                        ).small().color(egui::Color32::GRAY));
                    }
                    for group in groups {
                        ui.add_space(10.0);
                        ui.label(egui::RichText::new(format!("{} — {}", group.title.to_uppercase(), group.rows.len()))
                            .small().strong().color(egui::Color32::GRAY));
                        for row in group.rows {
                            ui.horizontal(|ui| {
                                let dot = match row.status.as_str() {
                                    "online" => egui::Color32::from_rgb(35, 165, 90),
                                    "idle" => egui::Color32::from_rgb(240, 178, 50),
                                    "dnd" => egui::Color32::from_rgb(242, 63, 67),
                                    _ => egui::Color32::GRAY,
                                };
                                let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                                ui.painter().circle_filled(rect.center(), 4.5, dot);
                                let text = if row.status == "offline" {
                                    egui::RichText::new(&row.name).color(egui::Color32::GRAY)
                                } else {
                                    egui::RichText::new(&row.name).color(row.color)
                                };
                                ui.label(text);
                            });
                        }
                    }
                });
            });
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }
        let before = self.config.clone();
        egui::Window::new("Configurações")
            .collapsible(false)
            .resizable(true)
            .default_width(540.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.settings_tab, SettingsTab::Voice, "🔊 Voz e áudio");
                    ui.selectable_value(&mut self.settings_tab, SettingsTab::Account, "👤 Conta");
                });
                ui.separator();
                match self.settings_tab {
                    SettingsTab::Voice => self.voice_settings(ui),
                    SettingsTab::Account => self.account_settings(ui),
                }
                ui.separator();
                if ui.button("Fechar").clicked() {
                    self.show_settings = false;
                }
            });
        if self.config.input_device != before.input_device || self.config.output_device != before.output_device {
            config::save(&self.config);
        }
    }

    fn voice_settings(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("Dispositivos de áudio").strong());
        ui.add_space(6.0);
        device_combo(ui, "Microfone", "input_device", &mut self.config.input_device, &self.audio_devices.inputs);
        device_combo(ui, "Saída de som", "output_device", &mut self.config.output_device, &self.audio_devices.outputs);
        if ui.button("↻ Atualizar lista de dispositivos").clicked() {
            self.audio_devices = audio::list_devices();
        }
        ui.add_space(6.0);
        ui.label(egui::RichText::new(
            "As escolhas valem na próxima vez que você entrar em um canal de voz.",
        ).small().color(egui::Color32::GRAY));
    }

    fn account_settings(&mut self, ui: &mut egui::Ui) {
        if let Some(user) = self.user.clone() {
            ui.label(format!("Bot: {} (@{})", user.display_name(), user.username));
        }
        ui.add_space(6.0);
        if ui.button("⚙ Perfil do bot (foto e banner)").clicked() {
            self.show_profile = true;
            self.profile_message = None;
        }
        if ui.button("Desconectar").clicked() {
            self.disconnect();
            self.show_settings = false;
        }
        if self.token_saved && ui.button("Esquecer token salvo").clicked() {
            self.forget_saved_token();
        }
        ui.add_space(6.0);
        ui.label(egui::RichText::new(
            "O token fica guardado no Gerenciador de Credenciais do Windows.",
        ).small().color(egui::Color32::GRAY));
    }

    fn chat_screen(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("guild_rail")
            .exact_width(76.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("B").size(25.0).strong().color(egui::Color32::LIGHT_BLUE));
                    ui.separator();
                    for guild in self.guilds.clone() {
                        let selected = self.selected_guild.as_ref().is_some_and(|g| g.id == guild.id);
                        let icon = guild_icon_source(&guild);
                        if let Some((key, url)) = icon.clone() {
                            self.request_image(key, url);
                        }
                        let texture = icon
                            .as_ref()
                            .and_then(|(key, _)| self.images.get(key))
                            .map(|texture| (texture.id(), texture.size_vec2()));
                        let radius = egui::CornerRadius::same(if selected { 16 } else { 24 });
                        let button = match texture {
                            Some((id, size)) => egui::Button::image(
                                egui::Image::from_texture((id, size))
                                    .fit_to_exact_size(egui::vec2(48.0, 48.0))
                                    .corner_radius(radius),
                            )
                            .selected(selected)
                            .min_size(egui::vec2(48.0, 48.0)),
                            None => {
                                let label = guild.name.chars().next().unwrap_or('?').to_uppercase().to_string();
                                egui::Button::new(egui::RichText::new(label).size(18.0).strong())
                                    .selected(selected)
                                    .min_size(egui::vec2(48.0, 48.0))
                            }
                        };
                        if ui.add(button).on_hover_text(&guild.name).clicked() {
                            self.choose_guild(guild);
                        }
                        if selected {
                            ui.label(egui::RichText::new("•").color(egui::Color32::LIGHT_BLUE));
                        }
                        ui.add_space(5.0);
                    }
                });
            });

        let header_icon = match self.selected_guild.clone().and_then(|guild| guild_icon_source(&guild)) {
            Some((key, url)) => {
                self.request_image(key.clone(), url);
                self.images.get(&key).map(|texture| (texture.id(), texture.size_vec2()))
            }
            None => None,
        };
        egui::SidePanel::left("channel_list")
            .default_width(245.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some((id, size)) = header_icon {
                        ui.add(egui::Image::from_texture((id, size))
                            .fit_to_exact_size(egui::vec2(28.0, 28.0))
                            .corner_radius(egui::CornerRadius::same(8)));
                    }
                    ui.heading(self.selected_guild.as_ref().map(|g| g.name.as_str()).unwrap_or("Servidores"));
                });
                ui.separator();
                self.user_panel(ui);
                self.channel_list_body(ui);
            });

        self.members_panel(ctx);

        // Painel inferior fixo: precisa ser declarado antes do CentralPanel. Dentro do
        // painel central, o ScrollArea ocupava toda a altura e empurrava o campo para fora.
        egui::TopBottomPanel::bottom("composer")
            .show_separator_line(false)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                let enabled = self.selected_channel.is_some();
                let hint = if enabled { "Mensagem para o canal…" } else { "Escolha um canal para escrever" };
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(enabled, egui::Button::new(" ＋ ").min_size(egui::vec2(34.0, 34.0)))
                        .on_hover_text("Enviar arquivo ou imagem")
                        .clicked()
                    {
                        self.attach_file();
                    }
                    let width = (ui.available_width() - 90.0).max(120.0);
                    let edit = ui.add_enabled(
                        enabled,
                        egui::TextEdit::singleline(&mut self.composer)
                            .hint_text(hint)
                            .margin(egui::Margin::symmetric(10, 8))
                            .desired_width(width),
                    );
                    let enter = edit.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                    let send = ui
                        .add_enabled(enabled, egui::Button::new("Enviar").min_size(egui::vec2(70.0, 34.0)))
                        .clicked();
                    if (send || enter) && enabled {
                        self.send_current_message();
                        edit.request_focus();
                    }
                });
                ui.add_space(8.0);
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            let channel_name = self.selected_channel.as_ref().map(|c| c.name.clone())
                .unwrap_or_else(|| "Selecione um canal".to_owned());
            ui.horizontal(|ui| {
                ui.heading(format!("# {channel_name}"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("↻ Atualizar mensagens").clicked() {
                        if let (Some(token), Some(channel)) = (self.token.clone(), self.selected_channel.clone()) {
                            self.send_command(UiCommand::LoadMessages { token, channel_id: channel.id });
                        }
                    }
                });
            });
            ui.separator();
            if self.gateway_online && !self.gateway_message_content {
                ui.colored_label(
                    egui::Color32::YELLOW,
                    "Modo limitado: habilite Message Content Intent em Developer Portal > Bot > Privileged Gateway Intents; depois desconecte e conecte o bot novamente para liberar a leitura completa das mensagens.",
                );
            }

            egui::ScrollArea::vertical()
                .stick_to_bottom(true)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if self.selected_channel.is_none() {
                        ui.centered_and_justified(|ui| ui.label("Escolha um servidor e um canal para começar."));
                    } else if self.messages.is_empty() {
                        ui.label("Ainda não há mensagens carregadas neste canal.");
                    }
                    for message in self.messages.clone() {
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(egui::RichText::new(message.author.display_name()).strong());
                            ui.label(egui::RichText::new(message.timestamp.replace('T', " ").replace('Z', " UTC"))
                                .small().color(egui::Color32::GRAY));
                        });
                        if !message.content.is_empty() {
                            ui.label(message.content);
                        }
                        for attachment in message.attachments {
                            let is_image = attachment
                                .content_type
                                .as_deref()
                                .is_some_and(|kind| kind.starts_with("image/"));
                            if is_image {
                                let key = format!("att:{}", attachment.id);
                                self.request_image(key.clone(), attachment.url.clone());
                                if let Some(texture) = self.images.get(&key) {
                                    ui.add(egui::Image::from_texture((texture.id(), texture.size_vec2()))
                                        .max_width(360.0)
                                        .corner_radius(egui::CornerRadius::same(8)));
                                } else if self.image_failed.contains(&key) {
                                    ui.label(egui::RichText::new("Não foi possível carregar a prévia desta imagem.")
                                        .small().color(egui::Color32::GRAY));
                                } else {
                                    ui.label(egui::RichText::new("Carregando imagem…").small().color(egui::Color32::GRAY));
                                }
                            }
                            let label = format!("📎 {}", attachment.filename);
                            ui.hyperlink_to(label, attachment.url);
                        }
                        ui.separator();
                    }
                });

        });

        self.settings_window(ctx);

        if self.show_profile {
            egui::Window::new("Perfil do bot")
                .collapsible(false)
                .resizable(true)
                .default_width(520.0)
                .show(ctx, |ui| {
                    if let Some(user) = self.user.clone() {
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut self.profile_mode_banner, false, "Avatar");
                            ui.selectable_value(&mut self.profile_mode_banner, true, "Banner");
                        });
                        ui.separator();
                        ui.label(egui::RichText::new("PRÉVIA DO PERFIL").small().strong().color(egui::Color32::GRAY));

                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.set_min_width(455.0);
                            if let Some(texture) = self.banner_preview_texture.as_ref() {
                                ui.add(egui::Image::from_texture((texture.id(), texture.size_vec2()))
                                    .fit_to_exact_size(egui::vec2(455.0, 112.0))
                                    .corner_radius(egui::CornerRadius::same(8)));
                            } else {
                                let (rect, _) = ui.allocate_exact_size(egui::vec2(455.0, 112.0), egui::Sense::hover());
                                ui.painter().rect_filled(rect, egui::CornerRadius::same(8), egui::Color32::from_rgb(55, 65, 91));
                                ui.painter().text(
                                    rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "Prévia do banner",
                                    egui::FontId::proportional(16.0),
                                    egui::Color32::from_rgb(205, 211, 226),
                                );
                            }
                            ui.add_space(7.0);
                            ui.horizontal(|ui| {
                                if let Some(texture) = self.avatar_preview_texture.as_ref() {
                                    ui.add(egui::Image::from_texture((texture.id(), texture.size_vec2()))
                                        .fit_to_exact_size(egui::vec2(76.0, 76.0))
                                        .corner_radius(egui::CornerRadius::same(38)));
                                } else {
                                    let (rect, _) = ui.allocate_exact_size(egui::vec2(76.0, 76.0), egui::Sense::hover());
                                    ui.painter().circle_filled(rect.center(), 36.0, egui::Color32::from_rgb(75, 91, 125));
                                    let initial = user.display_name().chars().next().unwrap_or('B').to_string();
                                    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, initial,
                                        egui::FontId::proportional(30.0), egui::Color32::WHITE);
                                }
                                ui.vertical(|ui| {
                                    ui.add_space(12.0);
                                    ui.label(egui::RichText::new(user.display_name()).size(18.0).strong());
                                    ui.label(egui::RichText::new(format!("@{}  ·  BOT", user.username))
                                        .small().color(egui::Color32::GRAY));
                                });
                            });
                        });

                        ui.add_space(12.0);
                        if self.profile_mode_banner {
                            if ui.button("＋ Escolher imagem para o banner").clicked() {
                                self.select_profile_image(ctx, true);
                            }
                            if let Some(path) = self.banner_preview_path.as_ref() {
                                ui.label(egui::RichText::new(path.display().to_string()).small().color(egui::Color32::GRAY));
                            }
                            ui.label(egui::RichText::new("O banner pode depender dos recursos habilitados para o bot no Discord.")
                                .small().color(egui::Color32::GRAY));
                            if self.banner_preview_path.is_some() && ui.button("Aplicar banner no Discord").clicked() {
                                self.apply_profile_image(true);
                            }
                        } else {
                            if ui.button("＋ Escolher imagem para o avatar").clicked() {
                                self.select_profile_image(ctx, false);
                            }
                            if let Some(path) = self.avatar_preview_path.as_ref() {
                                ui.label(egui::RichText::new(path.display().to_string()).small().color(egui::Color32::GRAY));
                            }
                            if self.avatar_preview_path.is_some() && ui.button("Aplicar avatar no Discord").clicked() {
                                self.apply_profile_image(false);
                            }
                        }
                        if let Some(message) = self.profile_message.as_ref() {
                            ui.add_space(5.0);
                            ui.label(egui::RichText::new(message).small().color(egui::Color32::LIGHT_BLUE));
                        }
                        ui.add_space(5.0);
                        ui.label(egui::RichText::new("A imagem é pré-visualizada aqui antes de ser enviada ao Discord.")
                            .small().color(egui::Color32::GRAY));
                    }
                    if ui.button("Fechar").clicked() {
                        self.show_profile = false;
                    }
                });
        }

        if let Some(error) = self.error.clone() {
            egui::Window::new("Aviso")
                .collapsible(false)
                .resizable(true)
                .default_width(460.0)
                .show(ctx, |ui| {
                    ui.label(egui::RichText::new(error).color(egui::Color32::LIGHT_RED));
                    if ui.button("Fechar").clicked() {
                        self.error = None;
                    }
                });
        }
    }
}

impl eframe::App for BotcordApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_events(ctx);
        if self.token.is_some() {
            self.chat_screen(ctx);
        } else {
            self.login_screen(ctx);
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    }
}

/// Chave de cache e URL do ícone de um servidor. A chave inclui o hash do ícone,
/// então um ícone trocado é baixado de novo.
fn guild_icon_source(guild: &Guild) -> Option<(String, String)> {
    let icon = guild.icon.as_ref()?;
    Some((
        format!("guild:{}:{}", guild.id, icon),
        format!("https://cdn.discordapp.com/icons/{}/{}.png?size=128", guild.id, icon),
    ))
}

fn device_combo(ui: &mut egui::Ui, label: &str, id: &str, selected: &mut Option<String>, devices: &[String]) {
    ui.label(egui::RichText::new(label).strong());
    let shown = selected.clone().unwrap_or_else(|| "Padrão do sistema".to_owned());
    egui::ComboBox::from_id_salt(id)
        .width(420.0)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            if ui.selectable_label(selected.is_none(), "Padrão do sistema").clicked() {
                *selected = None;
            }
            for device in devices {
                if ui.selectable_label(selected.as_deref() == Some(device.as_str()), device).clicked() {
                    *selected = Some(device.clone());
                }
            }
        });
    ui.add_space(8.0);
}

fn spawn_worker(
    mut command_rx: tokio_mpsc::UnboundedReceiver<UiCommand>,
    event_tx: mpsc::Sender<UiEvent>,
) {
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("não foi possível iniciar o runtime Tokio");
        runtime.block_on(async move {
            let mut gateway_cancel: Option<tokio::sync::watch::Sender<bool>> = None;
            let mut gateway_commands: Option<tokio_mpsc::UnboundedSender<GatewayCommand>> = None;
            let self_state = std::sync::Arc::new(voice::SelfState::default());
            while let Some(command) = command_rx.recv().await {
                match command {
                    UiCommand::Disconnect => {
                        gateway_commands = None;
                        if let Some(cancel) = gateway_cancel.take() {
                            let _ = cancel.send(true);
                        }
                    }
                    UiCommand::Connect { token, remember } => {
                        if let Some(cancel) = gateway_cancel.take() {
                            let _ = cancel.send(true);
                        }
                        let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
                        gateway_cancel = Some(cancel_tx);
                        let (gateway_tx, gateway_rx) = tokio_mpsc::unbounded_channel();
                        gateway_commands = Some(gateway_tx);
                        let events = event_tx.clone();
                        let self_state = self_state.clone();
                        tokio::spawn(async move {
                            let api = DiscordApi::new(token.clone());
                            match api.current_user().await {
                                Ok(user) if user.bot => {
                                    if remember {
                                        match save_token(&token) {
                                            Ok(()) => { let _ = events.send(UiEvent::TokenSaved(true)); }
                                            Err(error) => { let _ = events.send(UiEvent::TokenStorageError(error)); }
                                        }
                                    } else {
                                        match delete_saved_token() {
                                            Ok(()) => { let _ = events.send(UiEvent::TokenSaved(false)); }
                                            Err(error) => { let _ = events.send(UiEvent::TokenStorageError(error)); }
                                        }
                                    }

                                    let _ = events.send(UiEvent::Connected(user));
                                    match api.gateway_url().await {
                                        Ok(url) => {
                                            tokio::spawn(gateway::run_gateway(token, url, events.clone(), cancel_rx, gateway_rx, self_state.clone()));
                                        }
                                        Err(error) => {
                                            let _ = events.send(UiEvent::GatewayOffline(format!("não foi possível obter o endereço do Gateway: {error:#}")));
                                        }
                                    }
                                }
                                Ok(_) => {
                                    let _ = events.send(UiEvent::ConnectionFailed(
                                        "Esta credencial não pertence a uma conta de bot. Use somente o token do bot criado no Developer Portal.".to_owned(),
                                    ));
                                }
                                Err(error) => {
                                    let _ = events.send(UiEvent::ConnectionFailed(format!("{error:#}")));
                                }
                            }
                        });
                    }
                    UiCommand::JoinVoice { guild_id, channel_id, input_device, output_device } => {
                        if let Some(tx) = &gateway_commands {
                            let _ = tx.send(GatewayCommand::VoiceJoin { guild_id, channel_id, input_device, output_device });
                        }
                    }
                    UiCommand::SetSelfState { muted, deafened } => {
                        if let Some(tx) = &gateway_commands {
                            let _ = tx.send(GatewayCommand::SetSelfState { muted, deafened });
                        }
                    }
                    UiCommand::LeaveVoice { guild_id } => {
                        if let Some(tx) = &gateway_commands {
                            let _ = tx.send(GatewayCommand::VoiceLeave { guild_id });
                        }
                    }
                    other => {
                        let events = event_tx.clone();
                        tokio::spawn(async move {
                            let result = match other {
                                UiCommand::LoadChannels { token, guild_id } => {
                                    let api = DiscordApi::new(token);
                                    match api.guild_channels(&guild_id).await {
                                        Ok(channels) => {
                                            let _ = events.send(UiEvent::ChannelsLoaded(channels));
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::LoadMessages { token, channel_id } => {
                                    let api = DiscordApi::new(token);
                                    match api.channel_messages(&channel_id).await {
                                        Ok(messages) => {
                                            let _ = events.send(UiEvent::MessagesLoaded(messages));
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::SendMessage { token, channel_id, content } => {
                                    DiscordApi::new(token).send_message(&channel_id, &content).await
                                }
                                UiCommand::UploadFile { token, channel_id, path, caption } => {
                                    DiscordApi::new(token).upload_file(&channel_id, &path, &caption).await
                                }
                                UiCommand::UpdateAvatar { token, path } => {
                                    match DiscordApi::new(token).update_profile_image(&path, false).await {
                                        Ok(user) => {
                                            let _ = events.send(UiEvent::ProfileUpdated { user, is_banner: false });
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::UpdateBanner { token, path } => {
                                    match DiscordApi::new(token).update_profile_image(&path, true).await {
                                        Ok(user) => {
                                            let _ = events.send(UiEvent::ProfileUpdated { user, is_banner: true });
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::FetchImage { key, url } => {
                                    match crate::discord::fetch_image_rgba(&url).await {
                                        Ok((width, height, rgba)) => {
                                            let _ = events.send(UiEvent::ImageLoaded { key, width, height, rgba });
                                        }
                                        Err(_) => {
                                            let _ = events.send(UiEvent::ImageFailed(key));
                                        }
                                    }
                                    Ok(())
                                }
                                UiCommand::LoadRoles { token, guild_id } => {
                                    match DiscordApi::new(token).guild_roles(&guild_id).await {
                                        Ok(roles) => {
                                            let _ = events.send(UiEvent::RolesLoaded { guild_id, roles });
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::Connect { .. }
                                | UiCommand::Disconnect
                                | UiCommand::JoinVoice { .. }
                                | UiCommand::LeaveVoice { .. }
                                | UiCommand::SetSelfState { .. } => Ok(()),
                            };
                            if let Err(error) = result {
                                let _ = events.send(UiEvent::Error(format!("{error:#}")));
                            }
                        });
                    }
                }
            }
            if let Some(cancel) = gateway_cancel {
                let _ = cancel.send(true);
            }
        });
    });
}

#[cfg(windows)]
fn saved_token_entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new("Botcord", "discord-bot-token").map_err(|error| error.to_string())
}

#[cfg(windows)]
fn load_saved_token() -> Option<String> {
    saved_token_entry().ok()?.get_password().ok()
}

#[cfg(windows)]
fn save_token(token: &str) -> Result<(), String> {
    saved_token_entry()?.set_password(token).map_err(|error| error.to_string())
}

#[cfg(windows)]
fn delete_saved_token() -> Result<(), String> {
    let entry = saved_token_entry()?;
    // A ausência de credencial é um estado normal: não há nada a remover.
    if entry.get_password().is_err() {
        return Ok(());
    }
    entry.delete_credential().map_err(|error| error.to_string())
}

#[cfg(not(windows))]
fn load_saved_token() -> Option<String> {
    None
}

#[cfg(not(windows))]
fn save_token(_token: &str) -> Result<(), String> {
    Err("o armazenamento seguro está configurado para Windows".to_owned())
}

#[cfg(not(windows))]
fn delete_saved_token() -> Result<(), String> {
    Ok(())
}
