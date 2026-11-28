//! Interface desktop nativa do Botcord em GPUI.
//!
//! A interface não implementa autenticação nem transporte Discord. Ela conversa com
//! o worker já existente por UiCommand/UiEvent. O token é mantido somente no processo
//! Rust, no campo do login até a conexão; após Connected, o campo visual é limpo.

use std::collections::VecDeque;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use gpui::{
    div, img, px, rgb, size, App, AppContext, Bounds, Context, FontWeight, ImageSource,
    IntoElement, ParentElement, Render, Styled, Window, WindowBounds, WindowOptions,
};
use gpui::prelude::*;
use gpui_component::input::{Input, InputState, Textarea, TextareaState};
use tokio::sync::mpsc::UnboundedSender;

use crate::admin::{AdminAction, BanEntry, GuildAccess};
use crate::config::{self, AppConfig};
use crate::events::{UiCommand, UiEvent};
use crate::models::{Channel, DmChannel, DiscordMessage, DiscordUser, Guild, Member, Role};
use crate::{token, worker};

const BG: u32 = 0x1e1f22;
const SIDEBAR: u32 = 0x2b2d31;
const CHAT: u32 = 0x313338;
const PANEL: u32 = 0x232428;
const ELEVATED: u32 = 0x383a40;
const TEXT: u32 = 0xf2f3f5;
const MUTED: u32 = 0xb5bac1;
const ACCENT: u32 = 0x5865f2;
const GREEN: u32 = 0x23a55a;
const RED: u32 = 0xda373c;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ComposerPanel { None, Emoji, Stickers, Gif }

pub fn run_app() -> Result<(), Box<dyn std::error::Error>> {
    let (command_tx, command_rx) = tokio::sync::mpsc::unbounded_channel();
    let (event_tx, event_rx) = mpsc::channel();
    worker::spawn(command_rx, event_tx);

    let media_runtime = crate::cdn_http::runtime()?;
    let media_client = Arc::new(crate::cdn_http::CdnHttpClient::new(
        media_runtime.handle().clone(),
        "Botcord/0.3.1 (Discord bot desktop client)",
    ));

    gpui_platform::application().run(move |cx: &mut App| {
        gpui_component::init(cx);
        cx.set_http_client(media_client.clone());
        let initial_bounds = Bounds::centered(None, size(px(1440.), px(900.)), cx);
        cx.open_window(WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(initial_bounds)),
            window_min_size: Some(size(px(1100.), px(680.))),
            ..WindowOptions::default()
        }, move |window, cx| {
            cx.new(|cx| BotcordUi::new(window, cx, command_tx, event_rx, media_runtime.clone()))
        }).expect("não foi possível abrir a janela GPUI do Botcord");
        cx.activate(true);
    });
    Ok(())
}

struct BotcordUi {
    // Mantém vivo o runtime usado pelo cliente de imagens/CDN do GPUI.
    _media_runtime: Arc<tokio::runtime::Runtime>,
    commands: UnboundedSender<UiCommand>,
    token: Option<String>,
    remember_token: bool,
    token_input: gpui::Entity<InputState>,
    composer: gpui::Entity<TextareaState>,
    giphy_search_input: gpui::Entity<InputState>,
    giphy_key_input: gpui::Entity<InputState>,
    bot_name_input: gpui::Entity<InputState>,
    admin_name_input: gpui::Entity<InputState>,
    admin_target_input: gpui::Entity<InputState>,
    admin_reason_input: gpui::Entity<InputState>,
    admin_roles_input: gpui::Entity<InputState>,
    pending_admin_confirmation: Option<String>,
    current_user: Option<DiscordUser>,
    guilds: Vec<Guild>,
    dm_channels: Vec<DmChannel>,
    show_dms: bool,
    selected_dm_name: Option<String>,
    channels: Vec<Channel>,
    messages: Vec<DiscordMessage>,
    /// Cache LRU simples em memória: até 20 canais, 100 mensagens por canal.
    message_cache: VecDeque<(String, Vec<DiscordMessage>)>,
    members: Vec<Member>,
    roles: Vec<Role>,
    bans: Vec<BanEntry>,
    stickers: Vec<serde_json::Value>,
    emojis: Vec<serde_json::Value>,
    gif_results: Vec<crate::events::GiphyGif>,
    gif_status: String,
    selected_guild: Option<String>,
    selected_channel: Option<String>,
    voice_channel: Option<String>,
    voice_guild_id: Option<String>,
    voice_status: String,
    voice_diagnostics: Option<crate::events::VoiceDiagnostics>,
    audio_devices: crate::audio::DeviceList,
    gateway_status: String,
    status: String,
    config: AppConfig,
    composer_panel: ComposerPanel,
    muted: bool,
    deafened: bool,
    show_members: bool,
    show_settings: bool,
    show_profile: bool,
    show_admin: bool,
    guild_access: Option<GuildAccess>,
}

impl BotcordUi {
    fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        commands: UnboundedSender<UiCommand>,
        event_rx: mpsc::Receiver<UiEvent>,
        _media_runtime: Arc<tokio::runtime::Runtime>,
    ) -> Self {
        let saved = token::load();
        let token_input = cx.new(|cx| {
            let state = InputState::new(window, cx).placeholder("Token do bot do Discord");
            if let Some(value) = saved.as_deref() {
                state.default_value(value)
            } else {
                state
            }
        });
        let composer = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 5)
                .placeholder("Conversar em um canal...")
        });
        let giphy_search_input = cx.new(|cx| InputState::new(window, cx).placeholder("Pesquisar GIFs"));
        let saved_giphy_key = token::load_giphy_key();
        let giphy_key_input = cx.new(|cx| {
            let state = InputState::new(window, cx).placeholder("Chave de API GIPHY");
            if let Some(key) = saved_giphy_key.as_deref() { state.default_value(key) } else { state }
        });
        let bot_name_input = cx.new(|cx| InputState::new(window, cx).placeholder("Novo nome do bot"));
        let admin_name_input = cx.new(|cx| InputState::new(window, cx).placeholder("Nome do servidor, canal, cargo ou apelido"));
        let admin_target_input = cx.new(|cx| InputState::new(window, cx).placeholder("ID do membro (copie do Discord)"));
        let admin_reason_input = cx.new(|cx| InputState::new(window, cx).placeholder("Motivo para auditoria/moderação"));
        let admin_roles_input = cx.new(|cx| InputState::new(window, cx).placeholder("IDs dos cargos separados por vírgula"));
        let events = Arc::new(Mutex::new(event_rx));
        let view = Self {
            _media_runtime,
            commands,
            token: None,
            remember_token: saved.is_some(),
            token_input,
            composer,
            giphy_search_input,
            giphy_key_input,
            bot_name_input,
            admin_name_input,
            admin_target_input,
            admin_reason_input,
            admin_roles_input,
            pending_admin_confirmation: None,
            current_user: None,
            guilds: Vec::new(),
            dm_channels: Vec::new(),
            show_dms: false,
            selected_dm_name: None,
            channels: Vec::new(),
            messages: Vec::new(),
            message_cache: VecDeque::new(),
            members: Vec::new(),
            roles: Vec::new(),
            bans: Vec::new(),
            stickers: Vec::new(),
            emojis: Vec::new(),
            gif_results: Vec::new(),
            gif_status: "Pesquise um GIF para inserir na conversa.".into(),
            selected_guild: None,
            selected_channel: None,
            voice_channel: None,
            voice_guild_id: None,
            voice_status: "Desconectado".into(),
            voice_diagnostics: None,
            audio_devices: crate::audio::list_devices(),
            gateway_status: "Aguardando conexão".into(),
            status: "Pronto para conectar".into(),
            config: config::load(),
            composer_panel: ComposerPanel::None,
            muted: false,
            deafened: false,
            show_members: true,
            show_settings: false,
            show_profile: false,
            show_admin: false,
            guild_access: None,
        };

        // O worker entrega eventos fora da thread da interface. GPUI os consome em
        // pequenos lotes na thread principal, sem bloquear a renderização.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(40)).await;
                let batch = match events.lock() {
                    Ok(receiver) => receiver.try_iter().collect::<Vec<_>>(),
                    Err(_) => Vec::new(),
                };
                if batch.is_empty() { continue; }
                let _ = this.update(cx, |view, cx| {
                    for event in batch { view.handle_event(event, cx); }
                    cx.notify();
                });
            }
        }).detach();

        view
    }

    fn send_command(&self, command: UiCommand) {
        let _ = self.commands.send(command);
    }

    fn with_token(&self, action: impl FnOnce(String)) {
        if let Some(token) = self.token.clone() { action(token); }
    }

    fn cache_current_channel(&mut self) {
        let Some(channel_id) = self.selected_channel.clone() else { return; };
        if self.messages.is_empty() { return; }
        let mut messages = self.messages.clone();
        if messages.len() > 100 {
            messages.drain(..messages.len() - 100);
        }
        if let Some(index) = self.message_cache.iter().position(|(id, _)| id == &channel_id) {
            self.message_cache.remove(index);
        }
        self.message_cache.push_back((channel_id, messages));
        while self.message_cache.len() > 20 { self.message_cache.pop_front(); }
    }

    fn take_cached_channel(&mut self, channel_id: &str) -> Option<Vec<DiscordMessage>> {
        let index = self.message_cache.iter().position(|(id, _)| id == channel_id)?;
        let entry = self.message_cache.remove(index)?;
        let messages = entry.1.clone();
        self.message_cache.push_back(entry);
        Some(messages)
    }

    fn connect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let value = self.token_input.read(cx).value().to_string().trim().to_owned();
        if value.is_empty() {
            self.status = "Cole o token do bot para entrar.".into();
            cx.notify();
            return;
        }
        self.token = Some(value.clone());
        self.status = "Validando credencial de bot...".into();
        self.send_command(UiCommand::Connect { token: value, remember: self.remember_token });
        self.token_input.update(cx, |state, cx| state.set_value("", window, cx));
        cx.notify();
    }

    fn handle_event(&mut self, event: UiEvent, cx: &mut Context<Self>) {
        match event {
            UiEvent::Connected(user) => {
                self.status = format!("Conectado como bot: {}", user.global_name.clone().unwrap_or_else(|| user.username.clone()));
                self.current_user = Some(user);
                self.gateway_status = "Gateway iniciando".into();
                self.with_token(|token| self.send_command(UiCommand::LoadDms { token }));
            }
            UiEvent::ConnectionFailed(message) => {
                self.status = format!("Falha no login: {message}");
                self.token = None;
            }
            UiEvent::TokenSaved(saved) => {
                self.remember_token = saved;
                self.status = if saved { "Token protegido no Gerenciador de Credenciais do Windows".into() } else { "Token não será lembrado neste computador".into() };
            }
            UiEvent::TokenStorageError(error) | UiEvent::Error(error) => self.status = error,
            UiEvent::GatewayPhase(phase) => self.gateway_status = format!("Gateway: {phase:?}"),
            UiEvent::GatewayOffline(message) => self.gateway_status = format!("Gateway offline: {message}"),
            UiEvent::GatewayStatus(message) => self.gateway_status = message,
            UiEvent::GatewayFailed { message, details } => self.gateway_status = format!("{message}: {details}"),
            UiEvent::GuildUpsert(guild) => {
                if let Some(existing) = self.guilds.iter_mut().find(|g| g.id == guild.id) { *existing = guild.clone(); }
                else { self.guilds.push(guild.clone()); }
                if self.selected_guild.is_none() && !self.show_dms { self.open_guild(guild.id, cx); }
            }
            UiEvent::GuildRemoved(id) => self.guilds.retain(|g| g.id != id),
            UiEvent::ChannelsLoaded(channels) => {
                self.channels = channels.into_iter().filter(|channel| channel.is_displayable() || channel.is_category()).collect();
                self.channels.sort_by_key(|c| (c.position, c.name.clone()));
                if self.selected_channel.as_ref().is_none_or(|id| !self.channels.iter().any(|c| &c.id == id)) {
                    if let Some(channel) = self.channels.iter().find(|c| c.is_text_channel()).cloned() {
                        self.open_channel(channel, cx);
                    }
                }
            }
            UiEvent::MessagesLoaded { channel_id, messages } => {
                if self.selected_channel.as_deref() == Some(channel_id.as_str()) {
                    self.messages = messages;
                    self.cache_current_channel();
                }
            }
            UiEvent::OlderMessagesLoaded { channel_id, messages } => {
                if self.selected_channel.as_deref() == Some(channel_id.as_str()) {
                    let mut older = messages;
                    older.append(&mut self.messages);
                    self.messages = older;
                    self.cache_current_channel();
                }
            }
            UiEvent::MessageCreated(message) | UiEvent::MessageSent(message) => {
                if self.selected_channel.as_deref() == Some(message.channel_id.as_str()) {
                    if !self.messages.iter().any(|m| m.id == message.id) { self.messages.push(message); }
                    self.cache_current_channel();
                }
            }
            UiEvent::GuildStickersLoaded { stickers, .. } => self.stickers = stickers,
            UiEvent::GuildEmojisLoaded { emojis, .. } => self.emojis = emojis,
            UiEvent::GiphyResults(results) => {
                self.gif_status = if results.is_empty() { "Nenhum GIF encontrado.".into() } else { format!("{} GIFs encontrados.", results.len()) };
                self.gif_results = results;
            },
            UiEvent::VoiceStatus { channel_id, connected, text } => {
                self.voice_channel = if connected { channel_id } else { None };
                if !connected { self.voice_guild_id = None; }
                self.voice_status = text;
            }
            UiEvent::VoiceDiagnostics(diagnostics) => self.voice_diagnostics = Some(diagnostics),
            UiEvent::MembersChunk { guild_id, members, .. } => {
                if self.selected_guild.as_deref() == Some(guild_id.as_str()) { self.members = members; }
            }
            UiEvent::MemberUpsert { guild_id, member } => {
                if self.selected_guild.as_deref() == Some(guild_id.as_str()) {
                    if let Some(existing) = self.members.iter_mut().find(|m| m.user_id == member.user_id) { *existing = member; }
                    else { self.members.push(member); }
                }
            }
            UiEvent::MemberRemoved { guild_id, user_id } => {
                if self.selected_guild.as_deref() == Some(guild_id.as_str()) { self.members.retain(|m| m.user_id != user_id); }
            }
            UiEvent::PresenceUpdate { guild_id, user_id, status } => {
                if self.selected_guild.as_deref() == Some(guild_id.as_str()) {
                    if let Some(member) = self.members.iter_mut().find(|m| m.user_id == user_id) { member.status = status; }
                }
            }
            UiEvent::DmsLoaded(channels) => self.dm_channels = channels.into_iter().filter(|dm| dm.kind == 1).collect(),
            UiEvent::DmOpened(dm) => {
                let name = dm.name.clone().or_else(|| dm.recipients.first().map(|user| user.global_name.clone().unwrap_or_else(|| user.username.clone()))).unwrap_or_else(|| "Mensagem direta".into());
                if !self.dm_channels.iter().any(|item| item.id == dm.id) { self.dm_channels.push(dm.clone()); }
                self.cache_current_channel();
                self.show_dms = true;
                self.selected_guild = None;
                self.selected_dm_name = Some(name);
                self.selected_channel = Some(dm.id.clone());
                self.messages = self.take_cached_channel(&dm.id).unwrap_or_default();
                self.with_token(|token| self.send_command(UiCommand::LoadMessages { token, channel_id: dm.id.clone(), before: None }));
            }
            UiEvent::RolesLoaded { guild_id, roles } => {
                if self.selected_guild.as_deref() == Some(guild_id.as_str()) { self.roles = roles; }
            }
            UiEvent::GuildBans { guild_id, bans } => {
                if self.selected_guild.as_deref() == Some(guild_id.as_str()) { self.bans = bans; }
            }
            UiEvent::VoiceStateChanged { .. }
            | UiEvent::ProfileLoaded { .. }
            | UiEvent::ProfileUpdated { .. } => {}
            UiEvent::GuildAccess { guild_id, access } => {
                if self.selected_guild.as_deref() == Some(guild_id.as_str()) { self.guild_access = Some(access); }
            }
            UiEvent::AdminDone { guild_id, message } => {
                self.status = message;
                if self.selected_guild.as_deref() == Some(guild_id.as_str()) {
                    let reload_bans = self.guild_access.is_some_and(|access| access.ban_members || access.administrator);
                    self.with_token(|token| {
                        self.send_command(UiCommand::LoadChannels { token: token.clone(), guild_id: guild_id.clone() });
                        self.send_command(UiCommand::LoadRoles { token: token.clone(), guild_id: guild_id.clone() });
                        self.send_command(UiCommand::LoadAccess { token: token.clone(), guild_id: guild_id.clone() });
                        if reload_bans {
                            self.send_command(UiCommand::Admin { token, guild_id: guild_id.clone(), action: AdminAction::LoadBans });
                        }
                    });
                }
            }
        }
    }

    fn open_guild(&mut self, guild_id: String, _cx: &mut Context<Self>) {
        if self.selected_guild.as_deref() == Some(guild_id.as_str()) { return; }
        self.cache_current_channel();
        self.show_dms = false;
        self.selected_dm_name = None;
        self.selected_guild = Some(guild_id.clone());
        self.guild_access = None;
        self.show_admin = false;
        self.selected_channel = None;
        self.channels.clear();
        self.messages.clear();
        self.members.clear();
        self.roles.clear();
        self.bans.clear();
        self.stickers.clear();
        self.emojis.clear();
        self.with_token(|token| self.send_command(UiCommand::LoadChannels { token, guild_id: guild_id.clone() }));
        self.with_token(|token| self.send_command(UiCommand::LoadGuildStickers { token, guild_id: guild_id.clone() }));
        self.with_token(|token| {
            self.send_command(UiCommand::LoadGuildEmojis { token: token.clone(), guild_id: guild_id.clone() });
            self.send_command(UiCommand::LoadAccess { token: token.clone(), guild_id: guild_id.clone() });
            self.send_command(UiCommand::LoadRoles { token, guild_id: guild_id.clone() });
        });
        _cx.notify();
    }

    fn open_dm_channel(&mut self, dm: DmChannel, cx: &mut Context<Self>) {
        let name = dm.name.clone().or_else(|| dm.recipients.first().map(|user| user.global_name.clone().unwrap_or_else(|| user.username.clone()))).unwrap_or_else(|| "Mensagem direta".into());
        self.show_dms = true;
        self.selected_guild = None;
        self.selected_dm_name = Some(name);
        self.cache_current_channel();
        self.selected_channel = Some(dm.id.clone());
        self.messages = self.take_cached_channel(&dm.id).unwrap_or_default();
        self.composer_panel = ComposerPanel::None;
        self.with_token(|token| self.send_command(UiCommand::LoadMessages { token, channel_id: dm.id.clone(), before: None }));
        cx.notify();
    }

    fn open_dm_for_user(&mut self, user_id: String) {
        self.with_token(|token| self.send_command(UiCommand::OpenDm { token, recipient_id: user_id }));
    }

    fn open_channel(&mut self, channel: Channel, cx: &mut Context<Self>) {
        // Canais de voz também possuem chat de texto. Primeiro abrimos o histórico
        // do canal na coluna central; em seguida solicitamos a entrada na call.
        self.cache_current_channel();
        self.show_dms = false;
        self.selected_dm_name = None;
        self.selected_channel = Some(channel.id.clone());
        self.messages = self.take_cached_channel(&channel.id).unwrap_or_default();
        self.composer_panel = ComposerPanel::None;
        self.with_token(|token| self.send_command(UiCommand::LoadMessages {
            token,
            channel_id: channel.id.clone(),
            before: None,
        }));

        if channel.is_voice_channel() {
            let Some(guild_id) = self.selected_guild.clone() else {
                self.status = "Selecione um servidor antes de entrar em um canal de voz.".into();
                cx.notify();
                return;
            };
            let settings = self.config.clone();
            self.voice_guild_id = Some(guild_id.clone());
            self.send_command(UiCommand::JoinVoice {
                guild_id,
                channel_id: channel.id,
                input_device: settings.input_device,
                output_device: settings.output_device,
                noise_suppression: settings.noise_suppression,
                noise_cancellation: settings.noise_cancellation,
                echo_cancellation: settings.echo_cancellation,
                auto_gain_control: settings.auto_gain_control,
                dynamic_compression: settings.dynamic_compression,
                echo_delay_ms: settings.echo_delay_ms,
            });
            self.status = "Abrindo o chat e solicitando conexão de voz...".into();
        }
        cx.notify();
    }

    fn send_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(channel_id) = self.selected_channel.clone() else {
            self.status = "Selecione um canal de texto primeiro.".into();
            cx.notify();
            return;
        };
        let content = self.composer.read(cx).value().to_string().trim().to_owned();
        if content.is_empty() { return; }
        self.with_token(|token| self.send_command(UiCommand::SendMessage { token, channel_id, content }));
        self.composer.update(cx, |state, cx| state.set_value("", window, cx));
        cx.notify();
    }

    fn add_emoji(&mut self, emoji: &str, window: &mut Window, cx: &mut Context<Self>) {
        let existing = self.composer.read(cx).value().to_string();
        let next = format!("{existing}{emoji}");
        self.composer.update(cx, |state, cx| state.set_value(next, window, cx));
        self.composer_panel = ComposerPanel::None;
        cx.notify();
    }

    fn send_sticker(&mut self, sticker: &serde_json::Value) {
        let Some(channel_id) = self.selected_channel.clone() else { return; };
        let Some(sticker_id) = sticker.get("id").and_then(|v| v.as_str()).map(str::to_owned) else { return; };
        self.with_token(|token| self.send_command(UiCommand::SendSticker { token, channel_id, sticker_id, caption: String::new() }));
        self.composer_panel = ComposerPanel::None;
    }

    fn search_gifs(&mut self, cx: &mut Context<Self>) {
        let query = self.giphy_search_input.read(cx).value().to_string().trim().to_owned();
        if query.is_empty() {
            self.gif_status = "Digite um termo para pesquisar.".into();
            cx.notify();
            return;
        }
        self.gif_status = "Pesquisando no GIPHY...".into();
        self.gif_results.clear();
        self.send_command(UiCommand::SearchGiphy { query });
        cx.notify();
    }

    fn save_giphy_key(&mut self, cx: &mut Context<Self>) {
        let key = self.giphy_key_input.read(cx).value().to_string().trim().to_owned();
        if !(8..=128).contains(&key.len()) {
            self.gif_status = "A chave parece inválida. Confira no painel de desenvolvedor do GIPHY.".into();
        } else {
            match token::save_giphy_key(&key) {
                Ok(()) => self.gif_status = "Chave GIPHY salva no Gerenciador de Credenciais.".into(),
                Err(error) => self.gif_status = format!("Não foi possível salvar a chave: {error}"),
            }
        }
        cx.notify();
    }

    fn send_gif(&mut self, gif: &crate::events::GiphyGif) {
        let Some(channel_id) = self.selected_channel.clone() else {
            self.status = "Selecione um canal antes de enviar um GIF.".into();
            return;
        };
        self.with_token(|token| self.send_command(UiCommand::SendMessage { token, channel_id, content: gif.url.clone() }));
        self.composer_panel = ComposerPanel::None;
    }

    fn submit_admin_action(&mut self, action: AdminAction) {
        let Some(guild_id) = self.selected_guild.clone() else {
            self.status = "Selecione um servidor para administrar.".into();
            return;
        };
        self.with_token(|token| self.send_command(UiCommand::Admin { token, guild_id, action }));
    }

    fn update_bot_name(&mut self, cx: &mut Context<Self>) {
        let name = self.bot_name_input.read(cx).value().to_string().trim().to_owned();
        if !(2..=32).contains(&name.chars().count()) {
            self.status = "O nome do bot precisa ter entre 2 e 32 caracteres.".into();
        } else {
            self.with_token(|token| self.send_command(UiCommand::UpdateName { token, name }));
            self.status = "Solicitando atualização do nome do bot...".into();
        }
        cx.notify();
    }

    fn toggle_audio_setting(&mut self, field: &str) {
        match field {
            "noise" => {
                self.config.noise_suppression = !self.config.noise_suppression;
                if self.config.noise_suppression { self.config.noise_cancellation = false; }
            },
            "rnnoise" => {
                self.config.noise_cancellation = !self.config.noise_cancellation;
                if self.config.noise_cancellation { self.config.noise_suppression = false; }
            },
            "echo" => self.config.echo_cancellation = !self.config.echo_cancellation,
            "gain" => self.config.auto_gain_control = !self.config.auto_gain_control,
            "compress" => self.config.dynamic_compression = !self.config.dynamic_compression,
            _ => {}
        }
        config::save(&self.config);
        self.status = "Configuração de áudio salva. Reconecte à call para aplicar.".into();
    }

    fn choose_input_device(&mut self, selected: Option<String>) {
        self.config.input_device = selected;
        config::save(&self.config);
        self.status = "Microfone salvo. Reconecte à call para aplicar.".into();
    }

    fn choose_output_device(&mut self, selected: Option<String>) {
        self.config.output_device = selected;
        config::save(&self.config);
        self.status = "Saída de áudio salva. Reconecte à call para aplicar.".into();
    }

    fn adjust_echo_delay(&mut self, delta: i16) {
        let value = self.config.echo_delay_ms as i16 + delta;
        self.config.echo_delay_ms = value.clamp(0, 250) as u16;
        config::save(&self.config);
        self.status = "Atraso AEC salvo. Reconecte à call para aplicar.".into();
    }

    fn render_login(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().flex().items_center().justify_center().bg(rgb(BG)).text_color(rgb(TEXT))
            .child(
                div().w(px(460.)).p(px(32.)).rounded_xl().bg(rgb(SIDEBAR)).flex().flex_col().gap_4()
                    .child(div().text_3xl().font_weight(FontWeight::BOLD).text_color(rgb(TEXT)).child("BOTCORD"))
                    .child(div().text_sm().text_color(rgb(MUTED)).child("Seu painel desktop para gerenciar comunidades com um bot oficial do Discord."))
                    .child(div().h(px(1.)).bg(rgb(ELEVATED)))
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Entrar com bot oficial"))
                    .child(Input::new(&self.token_input).mask_toggle().w_full().h(px(44.)))
                    .child(
                        div().flex().items_center().gap_2().child(
                            div().w(px(20.)).h(px(20.)).rounded_md().bg(rgb(if self.remember_token { ACCENT } else { ELEVATED })).items_center().justify_center()
                                .child(if self.remember_token { "✓" } else { " " })
                                .id("remember-token").on_click(cx.listener(|this, _, _, cx| { this.remember_token = !this.remember_token; cx.notify(); }))
                        ).child(div().text_sm().text_color(rgb(MUTED)).child("Lembrar token neste computador (Gerenciador de Credenciais)"))
                    )
                    .child(
                        div().h(px(44.)).rounded_md().bg(rgb(ACCENT)).items_center().justify_center().cursor_pointer()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child("Conectar ao Discord"))
                            .id("connect-button").on_click(cx.listener(|this, _, window, cx| this.connect(window, cx)))
                    )
                    .child(div().text_xs().text_color(rgb(MUTED)).child("Somente tokens de bot criados no Discord Developer Portal. Tokens de usuário não são aceitos."))
                    .child(div().text_sm().text_color(rgb(MUTED)).child(self.status.clone()))
            )
    }

    fn render_workspace(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let guilds = self.guilds.clone();
        let selected_guild = self.selected_guild.clone();
        let server_rail = div().w(px(72.)).flex_none().h_full().min_h_0().bg(rgb(BG)).p(px(10.)).gap_2().flex().flex_col().items_center().overflow_hidden()
            .child(div().w(px(48.)).h(px(48.)).rounded_xl().bg(rgb(ACCENT)).items_center().justify_center()
                .child(div().font_weight(FontWeight::BOLD).text_color(rgb(TEXT)).child("B")))
            .child(div().w(px(36.)).h(px(2.)).bg(rgb(ELEVATED)).my(px(5.)))
            .child(div().w(px(48.)).h(px(48.)).rounded_lg().bg(rgb(if self.show_dms { ACCENT } else { ELEVATED })).items_center().justify_center().cursor_pointer()
                .child(div().font_weight(FontWeight::BOLD).text_color(rgb(TEXT)).child("DM"))
                .id("dm-home").on_click(cx.listener(|this, _, _, cx| {
                    this.cache_current_channel();
                    this.show_dms = true;
                    this.selected_guild = None;
                    this.selected_channel = None;
                    this.selected_dm_name = None;
                    this.channels.clear();
                    this.messages.clear();
                    this.with_token(|token| this.send_command(UiCommand::LoadDms { token }));
                    cx.notify();
                })))
            .child(div().id("guild-list").w_full().flex_1().min_h_0().overflow_scroll().flex().flex_col().items_center().gap_2()
                .children(guilds.into_iter().map(|guild| {
                let id = guild.id.clone();
                let active = selected_guild.as_deref() == Some(id.as_str());
                div().w(px(52.)).h(px(52.)).flex_none().flex().items_center().justify_center().rounded_lg()
                    .bg(rgb(if active { 0x36383f } else { BG }))
                    .hover(|style| style.bg(rgb(0x36383f)))
                    .child(render_guild_icon(&guild, 48., active))
                    .cursor_pointer()
                    .id(format!("guild-{id}")).on_click(cx.listener(move |this, _, _, cx| this.open_guild(id.clone(), cx)))
            })));

        let channels = self.channels.clone();
        let channel_id = self.selected_channel.clone();
        let channel_sidebar = div().w(px(248.)).flex_none().h_full().min_h_0().bg(rgb(SIDEBAR)).flex().flex_col().overflow_hidden()
            .child(div().h(px(58.)).px(px(16.)).flex().items_center().border_b_1().border_color(rgb(BG))
                .child(div().font_weight(FontWeight::BOLD).text_color(rgb(TEXT)).child(if self.show_dms { "Mensagens diretas".to_owned() } else { self.selected_guild.as_ref().and_then(|id| self.guilds.iter().find(|g| &g.id == id)).map(|g| g.name.clone()).unwrap_or_else(|| "Selecione um servidor".into()) })))
            .child(if self.show_dms {
                let dms = self.dm_channels.clone();
                div().flex_1().min_h_0().w_full().id("dm-list").overflow_scroll().p(px(10.)).gap_1().children(dms.into_iter().map(|dm| {
                    let name = dm.name.clone().or_else(|| dm.recipients.first().map(|user| user.global_name.clone().unwrap_or_else(|| user.username.clone()))).unwrap_or_else(|| "Mensagem direta".into());
                    let active = channel_id.as_deref() == Some(dm.id.as_str());
                    div().h(px(40.)).flex_none().px(px(10.)).rounded_md().flex().items_center().cursor_pointer()
                        .bg(rgb(if active { 0x404249 } else { SIDEBAR }))
                        .hover(|style| style.bg(rgb(if active { 0x404249 } else { 0x35373d })))
                        .child(div().text_sm().text_color(rgb(if active { TEXT } else { MUTED })).child(format!("@  {name}")))
                        .id(format!("dm-{}", dm.id)).on_click(cx.listener(move |this, _, _, cx| this.open_dm_channel(dm.clone(), cx)))
                }))
            } else {
                div().flex_1().min_h_0().w_full().id("channel-list").overflow_scroll().p(px(10.)).gap_1().children(channels.into_iter().map(|channel| {
                    if channel.is_category() {
                        return div().id(format!("category-{}", channel.id)).h(px(30.)).px(px(7.)).flex().items_end()
                            .child(div().text_xs().font_weight(FontWeight::BOLD).text_color(rgb(MUTED)).child(channel.name.to_uppercase()));
                    }
                    let id = channel.id.clone();
                    let active = channel_id.as_deref() == Some(id.as_str());
                    let is_voice = channel.is_voice_channel();
                    let prefix = if is_voice { "◖" } else { "#" };
                    let indent = if channel.parent_id.is_some() { 18.0 } else { 9.0 };
                    div().h(px(34.)).flex_none().pl(px(indent)).pr(px(9.)).rounded_md().flex().items_center().cursor_pointer()
                        .bg(rgb(if active { 0x404249 } else { SIDEBAR }))
                        .hover(|style| style.bg(rgb(if active { 0x404249 } else { 0x35373d })))
                        .child(div().text_sm().text_color(rgb(if active { TEXT } else { MUTED })).child(format!("{prefix}  {}", channel.name)))
                        .id(format!("channel-{id}")).on_click(cx.listener(move |this, _, _, cx| this.open_channel(channel.clone(), cx)))
                }))
            })
            .child(div().p(px(12.)).bg(rgb(PANEL)).flex().flex_col().gap_1()
                .child(div().text_xs().text_color(rgb(MUTED)).child(self.voice_status.clone()))
                .child(div().text_xs().text_color(rgb(MUTED)).child(self.gateway_status.clone()))
                .child(div().text_xs().text_color(rgb(MUTED)).child(format!("Sessão de voz: {}", if self.voice_channel.is_some() { "ativa" } else { "inativa" })))
                .child(div().flex().items_center().gap_2()
                    .child(div().flex_1().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(TEXT)).child(self.current_user.as_ref().map(|u| u.username.clone()).unwrap_or_else(|| "Bot".into())))
                    .child(div().px(px(8.)).py(px(5.)).rounded_md().bg(rgb(ELEVATED)).cursor_pointer().child("⚙")
                        .id("sidebar-settings").on_click(cx.listener(|this, _, _, cx| { this.show_settings = !this.show_settings; cx.notify(); })))
                ));

        let message_views = self.messages.iter().cloned().map(|message| render_message(message));
        let selected_channel_name = self.selected_dm_name.clone().or_else(|| self.selected_channel.as_ref().and_then(|id| self.channels.iter().find(|c| &c.id == id)).map(|c| c.name.clone())).unwrap_or_else(|| "nenhum canal selecionado".into());
        let chat_header = div().h(px(56.)).flex_none().px(px(20.)).bg(rgb(CHAT)).border_b_1().border_color(rgb(0x292a2e)).flex().items_center().justify_between()
            .child(div().flex().items_center().gap_2()
                .child(div().text_lg().font_weight(FontWeight::BOLD).child(if self.show_dms { "@" } else { "#" }))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(selected_channel_name))
            )
            .child(div().flex().gap_2()
                .child(small_action("Perfil do bot", cx.listener(|this, _, _, cx| { this.show_profile = !this.show_profile; this.show_admin = false; cx.notify(); })))
                .child(small_action("Servidor", cx.listener(|this, _, _, cx| {
                    this.show_admin = !this.show_admin;
                    this.show_profile = false;
                    if this.show_admin {
                        if let Some(guild_id) = this.selected_guild.clone() {
                            this.with_token(|token| this.send_command(UiCommand::LoadAccess { token, guild_id }));
                        }
                    }
                    cx.notify();
                })))
                .child(small_action("Membros", cx.listener(|this, _, _, cx| { this.show_members = !this.show_members; cx.notify(); })))
                .child(small_action(if self.muted { "Ativar microfone" } else { "Silenciar" }, cx.listener(|this, _, _, cx| {
                    this.muted = !this.muted;
                    if this.muted { this.deafened = false; }
                    this.send_command(UiCommand::SetSelfState { muted: this.muted, deafened: this.deafened });
                    cx.notify();
                })))
                .child(small_action(if self.deafened { "Ativar áudio" } else { "Ensurdecer" }, cx.listener(|this, _, _, cx| {
                    this.deafened = !this.deafened;
                    if this.deafened { this.muted = false; }
                    this.send_command(UiCommand::SetSelfState { muted: this.muted, deafened: this.deafened });
                    cx.notify();
                })))
                .child(small_action("Sair da voz", cx.listener(|this, _, _, cx| {
                    if let Some(guild_id) = this.voice_guild_id.clone() {
                        this.send_command(UiCommand::LeaveVoice { guild_id });
                        this.voice_channel = None;
                        this.voice_guild_id = None;
                        this.voice_status = "Desconectando da call...".into();
                    }
                    cx.notify();
                })))
            );

        let mut chat_body = div().flex_1().min_h_0().overflow_hidden().bg(rgb(CHAT)).flex().flex_col();
        if self.messages.is_empty() {
            chat_body = chat_body.child(div().flex_1().items_center().justify_center().child(
                div().text_sm().text_color(rgb(MUTED)).child(if self.selected_channel.is_some() { "Este canal ainda não tem mensagens ou o bot não possui acesso ao histórico." } else { "Escolha um canal na barra lateral para começar." })
            ));
        } else {
            let before = self.messages.first().map(|message| message.id.clone());
            let channel_for_history = self.selected_channel.clone();
            chat_body = chat_body
                .child(div().px(px(18.)).pt(px(10.)).child(
                    tool_button("Carregar mensagens anteriores", cx.listener(move |this, _, _, cx| {
                        if let (Some(channel_id), Some(before)) = (channel_for_history.clone(), before.clone()) {
                            this.with_token(|token| this.send_command(UiCommand::LoadMessages {
                                token, channel_id, before: Some(before),
                            }));
                        }
                        cx.notify();
                    }))
                ))
                .child(div().flex_1().min_h_0().w_full().id("message-list").overflow_scroll().px(px(18.)).py(px(14.)).gap_1().children(message_views));
        }

        let panel = self.composer_panel;
        let composer_tools = div().flex().items_center().gap_2()
            .child(tool_button("＋ Arquivo", cx.listener(|this, _, _, cx| {
                let Some(channel_id) = this.selected_channel.clone() else { this.status = "Selecione um canal primeiro.".into(); cx.notify(); return; };
                if let Some(path) = rfd::FileDialog::new().set_title("Escolher arquivo para enviar").pick_file() {
                    this.with_token(|token| this.send_command(UiCommand::UploadFile { token, channel_id, path, caption: String::new() }));
                }
            })))
            .child(tool_button("GIF", cx.listener(|this, _, _, cx| { this.composer_panel = if this.composer_panel == ComposerPanel::Gif { ComposerPanel::None } else { ComposerPanel::Gif }; cx.notify(); })))
            .child(tool_button("Figurinhas", cx.listener(|this, _, _, cx| { this.composer_panel = if this.composer_panel == ComposerPanel::Stickers { ComposerPanel::None } else { ComposerPanel::Stickers }; cx.notify(); })))
            .child(tool_button("Emoji", cx.listener(|this, _, _, cx| { this.composer_panel = if this.composer_panel == ComposerPanel::Emoji { ComposerPanel::None } else { ComposerPanel::Emoji }; cx.notify(); })));

        let composer_panel_view = match panel {
            ComposerPanel::None => div().child(""),
            ComposerPanel::Emoji => {
                let unicode = ["😀", "😄", "😁", "😂", "🥹", "😊", "😍", "😘", "😎", "🤔", "😭", "😡", "👍", "👎", "👏", "🙏", "❤️", "🔥", "🎉", "✅", "💀", "🤝", "🚀", "✨"];
                let custom = self.emojis.iter().filter_map(|emoji| {
                    let id = emoji.get("id")?.as_str()?.to_owned();
                    let name = emoji.get("name")?.as_str()?.to_owned();
                    if emoji.get("available").and_then(|v| v.as_bool()) == Some(false) { return None; }
                    let animated = emoji.get("animated").and_then(|v| v.as_bool()).unwrap_or(false);
                    let syntax = if animated { format!("<a:{name}:{id}>") } else { format!("<:{name}:{id}>") };
                    Some((syntax, Some((id, animated))))
                }).collect::<Vec<_>>();
                let mut items = unicode.iter().map(|value| ((*value).to_owned(), None)).collect::<Vec<_>>();
                items.extend(custom);
                div().p(px(10.)).rounded_md().bg(rgb(PANEL)).flex().flex_row().flex_wrap().gap_2()
                    .children(items.into_iter().map(|(symbol, custom)| {
                        let element = if let Some((id, animated)) = custom {
                            let extension = if animated { "gif" } else { "png" };
                            let url = format!("https://cdn.discordapp.com/emojis/{id}.{extension}?size=64");
                            img(ImageSource::from(gpui::SharedString::from(url))).size(px(32.)).rounded_md().into_any_element()
                        } else {
                            div().min_w(px(36.)).h(px(36.)).items_center().justify_center().child(symbol.clone()).into_any_element()
                        };
                        div().w(px(42.)).h(px(42.)).items_center().justify_center().rounded_md().bg(rgb(ELEVATED)).cursor_pointer().child(element)
                            .id(format!("emoji-{symbol}")).on_click(cx.listener(move |this, _, window, cx| this.add_emoji(&symbol, window, cx)))
                    }))
            }
            ComposerPanel::Stickers => {
                let stickers = self.stickers.clone();
                div().p(px(10.)).rounded_md().bg(rgb(PANEL)).flex().flex_row().flex_wrap().gap_2()
                    .children(stickers.into_iter().map(|sticker| {
                        let name = sticker.get("name").and_then(|v| v.as_str()).unwrap_or("Figurinha").to_owned();
                        let id = sticker.get("id").and_then(|v| v.as_str()).unwrap_or("").to_owned();
                        let format_type = sticker.get("format_type").and_then(|v| v.as_u64()).unwrap_or(1);
                        let preview = if !id.is_empty() && format_type != 3 {
                            let extension = if format_type == 4 { "gif" } else { "png" };
                            let url = format!("https://cdn.discordapp.com/stickers/{id}.{extension}?size=160");
                            img(ImageSource::from(gpui::SharedString::from(url))).size(px(88.)).rounded_md().into_any_element()
                        } else {
                            div().size(px(88.)).items_center().justify_center().text_xs().child(if format_type == 3 { "Lottie" } else { "Figurinha" }).into_any_element()
                        };
                        div().w(px(112.)).p(px(8.)).rounded_md().bg(rgb(ELEVATED)).cursor_pointer().flex().flex_col().items_center().gap_1()
                            .child(preview)
                            .child(div().text_xs().text_color(rgb(TEXT)).child(name))
                            .id(format!("sticker-{id}")).on_click(cx.listener(move |this, _, _, cx| { this.send_sticker(&sticker); cx.notify(); }))
                    }))
            }
            ComposerPanel::Gif => {
                let results = self.gif_results.clone();
                div().p(px(12.)).rounded_md().bg(rgb(PANEL)).flex().flex_col().gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("GIFs do GIPHY"))
                    .child(div().flex().items_center().gap_2()
                        .child(div().flex_1().child(Input::new(&self.giphy_search_input).w_full()))
                        .child(tool_button("Pesquisar", cx.listener(|this, _, _, cx| this.search_gifs(cx))))
                    )
                    .child(div().flex().items_center().gap_2()
                        .child(div().flex_1().child(Input::new(&self.giphy_key_input).mask_toggle().w_full()))
                        .child(tool_button("Salvar chave", cx.listener(|this, _, _, cx| this.save_giphy_key(cx))))
                    )
                    .child(div().text_xs().text_color(rgb(MUTED)).child("A chave fica no Gerenciador de Credenciais do Windows. O GIF é enviado como link do GIPHY."))
                    .child(div().text_sm().text_color(rgb(MUTED)).child(self.gif_status.clone()))
                    .child(div().flex().flex_row().flex_wrap().gap_2().children(results.into_iter().map(|gif| {
                        let label = if gif.title.chars().count() > 26 { format!("{}…", gif.title.chars().take(26).collect::<String>()) } else { gif.title.clone() };
                        div().w(px(160.)).p(px(9.)).rounded_md().bg(rgb(ELEVATED)).flex().flex_col().gap_1().cursor_pointer()
                            .child(img(ImageSource::from(gpui::SharedString::from(gif.preview_url.clone()))).w(px(142.)).h(px(92.)).rounded_md())
                            .child(div().text_xs().text_color(rgb(TEXT)).child(label))
                            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(ACCENT)).child("Enviar GIF"))
                            .id(format!("gif-{}", gif.preview_url)).on_click(cx.listener(move |this, _, _, cx| { this.send_gif(&gif); cx.notify(); }))
                    })))
            },
        };

        let composer = div().flex_none().px(px(16.)).pt(px(10.)).pb(px(16.)).bg(rgb(CHAT)).flex().flex_col().gap_2()
            .child(composer_panel_view)
            .child(composer_tools)
            .child(div().p(px(8.)).rounded_lg().bg(rgb(ELEVATED)).border_1().border_color(rgb(0x45474d)).flex().flex_row().items_end().gap_2()
                .child(div().flex_1().child(Textarea::new(&self.composer).h(px(76.)).bordered(false).w_full()))
                .child(div().px(px(14.)).py(px(10.)).rounded_md().bg(rgb(ACCENT)).cursor_pointer().child("Enviar")
                    .id("send-button").on_click(cx.listener(|this, _, window, cx| this.send_message(window, cx))))
            );

        let center = div().flex_1().min_w_0().min_h_0().h_full().overflow_hidden().bg(rgb(CHAT)).flex().flex_col()
            .child(chat_header).child(chat_body).child(composer);

        let members_panel = if self.show_members && !self.show_dms {
            div().id("members-panel").w(px(240.)).flex_none().h_full().min_h_0().overflow_scroll().border_l_1().border_color(rgb(0x292a2e)).bg(rgb(SIDEBAR)).p(px(14.)).gap_2().flex().flex_col()
                .child(div().font_weight(FontWeight::BOLD).text_color(rgb(MUTED)).text_xs().child(format!("MEMBROS — {}", self.members.len())))
                .children(self.members.iter().take(100).cloned().map(|member| {
                    let user_id = member.user_id.clone();
                    div().h(px(36.)).flex_none().flex().items_center().gap_2().px(px(6.)).rounded_md().cursor_pointer()
                        .hover(|style| style.bg(rgb(0x35373d)))
                        .child(render_member(member))
                        .id(format!("member-{user_id}")).on_click(cx.listener(move |this, _, _, cx| { this.open_dm_for_user(user_id.clone()); cx.notify(); }))
                }))
        } else { div().child("") };

        let profile_panel = if self.show_profile {
            div().absolute().top(px(70.)).right(px(230.)).w(px(320.)).p(px(16.)).rounded_lg().bg(rgb(PANEL)).border_1().border_color(rgb(ELEVATED)).flex().flex_col().gap_3()
                .child(div().font_weight(FontWeight::BOLD).child("Perfil do bot"))
                .child(div().text_xs().text_color(rgb(MUTED)).child("Essas alterações são aplicadas ao bot autenticado, não a uma conta pessoal."))
                .child(Input::new(&self.bot_name_input).w_full())
                .child(tool_button("Salvar nome", cx.listener(|this, _, _, cx| this.update_bot_name(cx))))
                .child(tool_button("Alterar avatar", cx.listener(|this, _, _, cx| {
                    if let Some(path) = rfd::FileDialog::new().set_title("Escolher avatar do bot").add_filter("Imagens", &["png", "jpg", "jpeg", "webp"]).pick_file() {
                        this.with_token(|token| this.send_command(UiCommand::UpdateAvatar { token, path }));
                    }
                    cx.notify();
                })))
                .child(tool_button("Alterar banner", cx.listener(|this, _, _, cx| {
                    if let Some(path) = rfd::FileDialog::new().set_title("Escolher banner do bot").add_filter("Imagens", &["png", "jpg", "jpeg", "webp"]).pick_file() {
                        this.with_token(|token| this.send_command(UiCommand::UpdateBanner { token, path }));
                    }
                    cx.notify();
                })))
        } else { div().child("") };

        let admin_panel = if self.show_admin && self.selected_guild.is_some() {
            let access = self.guild_access;
            let can_manage_guild = access.is_some_and(|a| a.manage_guild || a.administrator);
            let can_manage_channels = access.is_some_and(|a| a.manage_channels || a.administrator);
            let can_manage_roles = access.is_some_and(|a| a.manage_roles || a.administrator);
            let can_manage_nicknames = access.is_some_and(|a| a.manage_nicknames || a.administrator);
            let can_moderate = access.is_some_and(|a| a.moderate_members || a.administrator);
            let can_kick = access.is_some_and(|a| a.kick_members || a.administrator);
            let can_ban = access.is_some_and(|a| a.ban_members || a.administrator);
            let mut panel = div().absolute().top(px(70.)).right(px(560.)).w(px(360.)).max_h(px(700.)).id("admin-panel").overflow_scroll().p(px(16.)).rounded_lg().bg(rgb(PANEL)).border_1().border_color(rgb(ELEVATED)).flex().flex_col().gap_3()
                .child(div().font_weight(FontWeight::BOLD).child("Administração do servidor"))
                .child(div().text_xs().text_color(rgb(MUTED)).child("A interface respeita as permissões do bot. Informe o ID do membro para moderar."))
                .child(Input::new(&self.admin_name_input).w_full());
            if can_manage_guild {
                panel = panel.child(tool_button("Renomear servidor", cx.listener(|this, _, _, cx| {
                    let name = this.admin_name_input.read(cx).value().to_string().trim().to_owned();
                    if !name.is_empty() { this.submit_admin_action(AdminAction::RenameGuild { name }); }
                    cx.notify();
                })));
            }
            if can_manage_channels {
                panel = panel.child(div().flex().flex_row().gap_2()
                    .child(tool_button("Criar canal de texto", cx.listener(|this, _, _, cx| {
                        let name = this.admin_name_input.read(cx).value().to_string().trim().to_owned();
                        if !name.is_empty() { this.submit_admin_action(AdminAction::CreateChannel { name, kind: 0, parent_id: None }); }
                        cx.notify();
                    })))
                    .child(tool_button("Criar canal de voz", cx.listener(|this, _, _, cx| {
                        let name = this.admin_name_input.read(cx).value().to_string().trim().to_owned();
                        if !name.is_empty() { this.submit_admin_action(AdminAction::CreateChannel { name, kind: 2, parent_id: None }); }
                        cx.notify();
                    }))));
            }
            if can_manage_roles {
                panel = panel.child(tool_button("Criar cargo", cx.listener(|this, _, _, cx| {
                    let name = this.admin_name_input.read(cx).value().to_string().trim().to_owned();
                    if !name.is_empty() { this.submit_admin_action(AdminAction::CreateRole { name }); }
                    cx.notify();
                })));
            }
            if can_manage_nicknames || can_moderate || can_kick || can_ban || can_manage_roles {
                panel = panel
                    .child(div().h(px(1.)).bg(rgb(ELEVATED)))
                    .child(div().text_xs().font_weight(FontWeight::BOLD).text_color(rgb(MUTED)).child("MEMBRO / MODERAÇÃO"))
                    .child(Input::new(&self.admin_target_input).w_full())
                    .child(Input::new(&self.admin_reason_input).w_full());
            }
            if can_manage_nicknames {
                panel = panel.child(tool_button("Aplicar apelido", cx.listener(|this, _, _, cx| {
                    let user_id = this.admin_target_input.read(cx).value().to_string().trim().to_owned();
                    let nick = this.admin_name_input.read(cx).value().to_string().trim().to_owned();
                    if !user_id.is_empty() { this.submit_admin_action(AdminAction::SetNickname { user_id, nick: Some(nick) }); }
                    cx.notify();
                })));
            }
            if can_manage_roles {
                panel = panel.child(Input::new(&self.admin_roles_input).w_full())
                    .child(tool_button("Aplicar IDs de cargos ao membro", cx.listener(|this, _, _, cx| {
                        let user_id = this.admin_target_input.read(cx).value().to_string().trim().to_owned();
                        let roles = this.admin_roles_input.read(cx).value().to_string().split(',').map(str::trim).filter(|id| !id.is_empty()).map(str::to_owned).collect::<Vec<_>>();
                        if !user_id.is_empty() { this.submit_admin_action(AdminAction::SetMemberRoles { user_id, roles }); }
                        cx.notify();
                    })));
            }
            if can_moderate {
                panel = panel.child(tool_button("Aplicar timeout de 10 minutos", cx.listener(|this, _, _, cx| {
                    let user_id = this.admin_target_input.read(cx).value().to_string().trim().to_owned();
                    if !user_id.is_empty() { this.submit_admin_action(AdminAction::Timeout { user_id, minutes: Some(10) }); }
                    cx.notify();
                })))
                .child(tool_button("Remover timeout", cx.listener(|this, _, _, cx| {
                    let user_id = this.admin_target_input.read(cx).value().to_string().trim().to_owned();
                    if !user_id.is_empty() { this.submit_admin_action(AdminAction::Timeout { user_id, minutes: None }); }
                    cx.notify();
                })));
            }
            if can_kick {
                panel = panel.child(tool_button(if self.pending_admin_confirmation.as_deref().is_some_and(|v| v.starts_with("kick:")) { "Confirmar expulsão (clique novamente)" } else { "Expulsar membro…" }, cx.listener(|this, _, _, cx| {
                    let user_id = this.admin_target_input.read(cx).value().to_string().trim().to_owned();
                    let reason = this.admin_reason_input.read(cx).value().to_string().trim().to_owned();
                    let key = format!("kick:{user_id}");
                    if user_id.is_empty() { this.status = "Informe o ID do membro.".into(); }
                    else if this.pending_admin_confirmation.as_deref() == Some(key.as_str()) {
                        this.pending_admin_confirmation = None;
                        this.submit_admin_action(AdminAction::Kick { user_id, reason });
                    } else {
                        this.pending_admin_confirmation = Some(key);
                        this.status = "Clique novamente para confirmar a expulsão do ID informado.".into();
                    }
                    cx.notify();
                })));
            }
            if can_ban {
                panel = panel.child(tool_button(if self.pending_admin_confirmation.as_deref().is_some_and(|v| v.starts_with("ban:")) { "Confirmar banimento (clique novamente)" } else { "Banir membro…" }, cx.listener(|this, _, _, cx| {
                    let user_id = this.admin_target_input.read(cx).value().to_string().trim().to_owned();
                    let reason = this.admin_reason_input.read(cx).value().to_string().trim().to_owned();
                    let key = format!("ban:{user_id}");
                    if user_id.is_empty() { this.status = "Informe o ID do membro.".into(); }
                    else if this.pending_admin_confirmation.as_deref() == Some(key.as_str()) {
                        this.pending_admin_confirmation = None;
                        this.submit_admin_action(AdminAction::Ban { user_id, reason, delete_days: 0 });
                    } else {
                        this.pending_admin_confirmation = Some(key);
                        this.status = "Clique novamente para confirmar o banimento do ID informado.".into();
                    }
                    cx.notify();
                })))
                .child(tool_button("Atualizar lista de banimentos", cx.listener(|this, _, _, cx| {
                    this.submit_admin_action(AdminAction::LoadBans);
                    cx.notify();
                })));
                for ban in self.bans.iter().cloned() {
                    let user_id = ban.user_id.clone();
                    let key = format!("unban:{user_id}");
                    let label = if self.pending_admin_confirmation.as_deref() == Some(key.as_str()) {
                        format!("Confirmar desbanimento de {}", ban.name)
                    } else {
                        format!("Desbanir {}…", ban.name)
                    };
                    panel = panel.child(tool_button(label, cx.listener(move |this, _, _, cx| {
                        if this.pending_admin_confirmation.as_deref() == Some(key.as_str()) {
                            this.pending_admin_confirmation = None;
                            this.submit_admin_action(AdminAction::Unban { user_id: user_id.clone() });
                        } else {
                            this.pending_admin_confirmation = Some(key.clone());
                            this.status = "Clique novamente para confirmar o desbanimento.".into();
                        }
                        cx.notify();
                    })));
                }
            }
            panel.child(div().text_xs().text_color(rgb(MUTED)).child(if access.is_none() { "Consultando permissões…".to_owned() } else { format!("Cargos carregados: {} · Banimentos: {} · confirmação em dois cliques para expulsar/banir", self.roles.len(), self.bans.len()) }))
        } else { div().id("admin-panel-empty").child("") };

        let settings_panel = if self.show_settings {
            let mut panel = div().absolute().top(px(70.)).right(px(230.)).w(px(340.)).max_h(px(620.)).id("settings-panel").overflow_scroll().p(px(16.)).rounded_lg().bg(rgb(PANEL)).border_1().border_color(rgb(ELEVATED)).flex().flex_col().gap_3()
                .child(div().font_weight(FontWeight::BOLD).child("Áudio e voz"))
                .child(setting_row("Supressão de ruído WebRTC — Alta", self.config.noise_suppression, cx.listener(|this, _, _, cx| { this.toggle_audio_setting("noise"); cx.notify(); })))
                .child(setting_row("RNNoise — filtro neural", self.config.noise_cancellation, cx.listener(|this, _, _, cx| { this.toggle_audio_setting("rnnoise"); cx.notify(); })))
                .child(div().text_xs().text_color(rgb(MUTED)).child("Escolha apenas um modo de redução de ruído por vez. A alteração vale na próxima conexão de voz."))
                .child(setting_row("Cancelamento de eco AEC3", self.config.echo_cancellation, cx.listener(|this, _, _, cx| { this.toggle_audio_setting("echo"); cx.notify(); })))
                .child(setting_row("Ganho automático AGC2", self.config.auto_gain_control, cx.listener(|this, _, _, cx| { this.toggle_audio_setting("gain"); cx.notify(); })))
                .child(setting_row("Compressão dinâmica", self.config.dynamic_compression, cx.listener(|this, _, _, cx| { this.toggle_audio_setting("compress"); cx.notify(); })))
                .child(div().text_xs().text_color(rgb(MUTED)).child(format!("Atraso de referência AEC: {} ms", self.config.echo_delay_ms)))
                .child(div().flex().flex_row().gap_2()
                    .child(tool_button("− 10 ms", cx.listener(|this, _, _, cx| { this.adjust_echo_delay(-10); cx.notify(); })))
                    .child(tool_button("+ 10 ms", cx.listener(|this, _, _, cx| { this.adjust_echo_delay(10); cx.notify(); }))))
                .child(div().text_xs().font_weight(FontWeight::BOLD).text_color(rgb(MUTED)).child("MICROFONE"));
            let input_choices = std::iter::once(None).chain(self.audio_devices.inputs.iter().cloned().map(Some)).collect::<Vec<_>>();
            panel = panel.child(div().flex().flex_row().flex_wrap().gap_1().children(input_choices.into_iter().map(|device| {
                let label = device.as_deref().unwrap_or("Padrão").to_owned();
                let active = self.config.input_device == device;
                div().px(px(8.)).py(px(5.)).rounded_md().bg(rgb(if active { ACCENT } else { ELEVATED })).cursor_pointer()
                    .text_xs().child(label.clone())
                    .id(format!("input-device-{label}")).on_click(cx.listener(move |this, _, _, cx| { this.choose_input_device(device.clone()); cx.notify(); }))
            })));
            panel = panel.child(div().text_xs().font_weight(FontWeight::BOLD).text_color(rgb(MUTED)).child("SAÍDA DE ÁUDIO"));
            let output_choices = std::iter::once(None).chain(self.audio_devices.outputs.iter().cloned().map(Some)).collect::<Vec<_>>();
            panel = panel.child(div().flex().flex_row().flex_wrap().gap_1().children(output_choices.into_iter().map(|device| {
                let label = device.as_deref().unwrap_or("Padrão").to_owned();
                let active = self.config.output_device == device;
                div().px(px(8.)).py(px(5.)).rounded_md().bg(rgb(if active { ACCENT } else { ELEVATED })).cursor_pointer()
                    .text_xs().child(label.clone())
                    .id(format!("output-device-{label}")).on_click(cx.listener(move |this, _, _, cx| { this.choose_output_device(device.clone()); cx.notify(); }))
            })));
            panel = panel.child(div().h(px(1.)).bg(rgb(ELEVATED)))
                .child(div().font_weight(FontWeight::SEMIBOLD).child("Diagnóstico de áudio"));
            if let Some(metrics) = self.voice_diagnostics {
                panel = panel.child(div().text_xs().text_color(rgb(MUTED)).child(format!("Microfone: {:.1} dBFS  →  processado: {:.1} dBFS", metrics.input_rms_dbfs, metrics.output_rms_dbfs)))
                    .child(div().text_xs().text_color(rgb(MUTED)).child(format!("Diferença RMS: {:.1} dB  ·  VAD: {:.0}%", metrics.rms_reduction_db, metrics.vad_probability * 100.0)))
                    .child(div().text_xs().text_color(rgb(MUTED)).child(format!("Tempo do processamento: {} µs/bloco", metrics.processing_micros)))
                    .child(div().text_xs().text_color(rgb(MUTED)).child(format!("Referência render: {} blocos · descartes: {}", metrics.render_blocks, metrics.render_queue_drops)))
                    .child(div().text_xs().text_color(rgb(MUTED)).child(format!("AEC ERLE: {}", metrics.echo_return_loss_enhancement_db.map(|v| format!("{v:.1} dB")).unwrap_or_else(|| "sem medição (aguardando áudio de saída)".into()))));
            } else {
                panel = panel.child(div().text_xs().text_color(rgb(MUTED)).child("Entre em uma call para receber medições em tempo real."));
            }
            panel.child(div().text_xs().text_color(rgb(MUTED)).child("A diferença RMS mede a variação total de nível, não o SNR isolado. AEC só cancela o som que o Botcord reproduz e depende da latência real dos dispositivos."))
        } else { div().id("settings-panel-empty").child("") };

        div().size_full().min_w_0().min_h_0().overflow_hidden().flex().flex_row().bg(rgb(BG)).text_color(rgb(TEXT))
            .child(server_rail).child(channel_sidebar).child(center).child(members_panel).child(settings_panel).child(profile_panel).child(admin_panel)
    }
}

impl Render for BotcordUi {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // As duas telas têm árvores de elementos concretas diferentes. O GPUI usa
        // AnyElement para apagar o tipo antes de devolver a árvore ao renderer.
        if self.current_user.is_some() {
            self.render_workspace(window, cx).into_any_element()
        } else {
            self.render_login(window, cx).into_any_element()
        }
    }
}

fn render_message(message: DiscordMessage) -> impl IntoElement {
    let author = message.author.global_name.clone().unwrap_or_else(|| message.author.username.clone());
    let initial = author.chars().next().unwrap_or('D').to_uppercase().to_string();
    let mut body = div().text_sm().text_color(rgb(TEXT)).child(message.content.clone());
    for attachment in message.attachments.iter() {
        let media_kind = attachment.content_type.as_deref().unwrap_or("");
        if media_kind.starts_with("image/") && !attachment.url.is_empty() {
            body = body.child(div().mt(px(6.)).child(
                img(ImageSource::from(gpui::SharedString::from(attachment.url.clone())))
                    .w(px(420.)).max_h(px(320.)).rounded_md().object_fit(gpui::ObjectFit::Contain)
            ));
        } else {
            let label = if media_kind.starts_with("video/") { "Vídeo" }
                else if media_kind.starts_with("audio/") { "Áudio" }
                else { "Arquivo" };
            body = body.child(div().mt(px(4.)).px(px(10.)).py(px(8.)).rounded_md().bg(rgb(PANEL)).flex().flex_row().items_center().gap_2()
                .child(div().text_xs().font_weight(FontWeight::BOLD).text_color(rgb(ACCENT)).child(label))
                .child(div().text_xs().text_color(rgb(TEXT)).child(attachment.filename.clone())));
        }
    }
    for sticker in message.sticker_items.iter() {
        let name = sticker.get("name").and_then(|value| value.as_str()).unwrap_or("Figurinha");
        let id = sticker.get("id").and_then(|value| value.as_str()).unwrap_or("");
        let format_type = sticker.get("format_type").and_then(|value| value.as_u64()).unwrap_or(1);
        let preview = if !id.is_empty() && format_type != 3 {
            let extension = if format_type == 4 { "gif" } else { "png" };
            let url = format!("https://cdn.discordapp.com/stickers/{id}.{extension}?size=160");
            img(ImageSource::from(gpui::SharedString::from(url))).size(px(112.)).into_any_element()
        } else {
            div().child(format!("Figurinha Lottie: {name}")).into_any_element()
        };
        body = body.child(div().mt(px(4.)).px(px(10.)).py(px(8.)).rounded_md().bg(rgb(PANEL)).child(preview));
    }
    for embed in message.embeds.iter() {
        if let Some(title) = embed.get("title").and_then(|value| value.as_str()) {
            body = body.child(div().mt(px(5.)).border_l_2().border_color(rgb(ACCENT)).bg(rgb(PANEL)).p(px(10.)).rounded_md()
                .child(div().font_weight(FontWeight::SEMIBOLD).text_sm().child(title.to_owned()))
                .child(div().text_xs().text_color(rgb(MUTED)).child(embed.get("description").and_then(|value| value.as_str()).unwrap_or("").to_owned())));
        }
    }
    div().px(px(12.)).py(px(9.)).rounded_md().flex().flex_row().gap_3()
        .hover(|style| style.bg(rgb(0x2b2d31)))
        .child(render_avatar(&message.author.id, message.author.avatar.as_deref(), &initial, 40., message.author.bot))
        .child(div().flex_1().min_w_0().flex().flex_col().gap_1()
            .child(div().flex().items_center().gap_2()
                .child(div().font_weight(FontWeight::SEMIBOLD).text_sm().child(if author.is_empty() { "Bot/Usuário".to_string() } else { author }))
                .child(div().text_xs().text_color(rgb(MUTED)).child(message.timestamp.chars().take(16).collect::<String>())))
            .child(body))
}

fn render_member(member: Member) -> impl IntoElement {
    let dot = match member.status.as_str() { "online" => GREEN, "idle" => 0xf0b232, "dnd" => RED, _ => 0x747f8d };
    let initial = member.name.chars().next().unwrap_or('D').to_uppercase().to_string();
    div().h(px(38.)).flex().items_center().gap_2()
        .child(render_avatar(&member.user_id, member.avatar.as_deref(), &initial, 30., member.bot))
        .child(div().flex_1().min_w_0().text_sm().text_color(rgb(if member.status == "offline" { MUTED } else { TEXT })).child(member.name))
        .child(div().w(px(8.)).h(px(8.)).rounded_full().bg(rgb(dot)))
}

fn render_guild_icon(guild: &Guild, size: f32, active: bool) -> gpui::AnyElement {
    if let Some(hash) = guild.icon.as_deref().filter(|value| !value.is_empty()) {
        let extension = if hash.starts_with("a_") { "gif" } else { "png" };
        let url = format!("https://cdn.discordapp.com/icons/{}/{hash}.{extension}?size=96", guild.id);
        img(ImageSource::from(gpui::SharedString::from(url))).size(px(size)).rounded(px(15.)).into_any_element()
    } else {
        let letter = guild.name.chars().next().unwrap_or('D').to_uppercase().to_string();
        div().size(px(size)).rounded(px(15.)).bg(rgb(if active { ACCENT } else { ELEVATED }))
            .items_center().justify_center()
            .child(div().font_weight(FontWeight::BOLD).text_color(rgb(TEXT)).child(letter))
            .into_any_element()
    }
}

fn render_avatar(user_id: &str, hash: Option<&str>, fallback: &str, size: f32, bot: bool) -> gpui::AnyElement {
    if let Some(hash) = hash.filter(|value| !value.is_empty()) {
        let extension = if hash.starts_with("a_") { "gif" } else { "png" };
        let url = format!("https://cdn.discordapp.com/avatars/{user_id}/{hash}.{extension}?size=80");
        img(ImageSource::from(gpui::SharedString::from(url))).size(px(size)).rounded_full().into_any_element()
    } else {
        div().size(px(size)).rounded_full().bg(rgb(if bot { ACCENT } else { ELEVATED }))
            .items_center().justify_center()
            .child(div().font_weight(FontWeight::BOLD).text_sm().text_color(rgb(TEXT)).child(fallback.to_owned()))
            .into_any_element()
    }
}

fn small_action(label: &'static str, on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static) -> impl IntoElement {
    div().px(px(10.)).py(px(7.)).rounded_md().bg(rgb(ELEVATED)).hover(|style| style.bg(rgb(0x4a4d55))).text_sm().cursor_pointer().child(label).id(label).on_click(on_click)
}

fn tool_button(label: impl Into<String>, on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static) -> impl IntoElement {
    let label: String = label.into();
    div().id(label.clone()).px(px(10.)).py(px(7.)).rounded_md().bg(rgb(ELEVATED)).hover(|style| style.bg(rgb(0x4a4d55))).text_xs().text_color(rgb(TEXT)).cursor_pointer().child(label).on_click(on_click)
}

fn setting_row(label: &'static str, active: bool, on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static) -> impl IntoElement {
    div().flex().items_center().justify_between().gap_2().child(div().text_sm().child(label))
        .child(div().px(px(9.)).py(px(5.)).rounded_md().bg(rgb(if active { GREEN } else { ELEVATED })).cursor_pointer()
            .id(label).text_xs().child(if active { "Ligado" } else { "Desligado" }).on_click(on_click))
}
