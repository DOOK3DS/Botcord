//! Interface desktop nativa do Botcord em GPUI.
//!
//! A interface não implementa autenticação nem transporte Discord. Ela conversa com
//! o worker já existente por UiCommand/UiEvent. O token é mantido somente no processo
//! Rust, no campo do login até a conexão; após Connected, o campo visual é limpo.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use gpui::{
    px, size, App, AppContext, Bounds, Context, IntoElement, Render, ScrollHandle, Window, WindowBounds, WindowOptions,
};
use gpui_component::input::{InputEvent, InputState, TextareaState};
use tokio::sync::mpsc::UnboundedSender;

use crate::admin::{AdminAction, BanEntry, GuildAccess};
use crate::config::{self, AppConfig};
use crate::events::{UiCommand, UiEvent};
use crate::models::{Channel, DmChannel, DiscordMessage, DiscordUser, Guild, Member, Role};
use crate::{token, worker};

mod icons;
mod image_edit;
mod render;
mod theme;
mod widgets;
#[cfg(feature = "design-demo")]
mod demo;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ComposerPanel { None, Emoji, Stickers, Gif }

/// Abas da janela de administração do servidor (como `.gs-tab` no WebView).
#[derive(Clone, Copy, PartialEq, Eq)]
enum GsTab { Overview, Channels, Roles, Members, Bans }

/// Participante de uma call de voz, para a lista embaixo do canal (como `.voice-user`).
#[derive(Clone)]
struct VoiceUser {
    user_id: String,
    channel_id: String,
    name: String,
}

pub fn run_app() -> Result<(), Box<dyn std::error::Error>> {
    let (command_tx, command_rx) = tokio::sync::mpsc::unbounded_channel();
    let (event_tx, event_rx) = mpsc::channel();
    worker::spawn(command_rx, event_tx);

    let media_runtime = crate::cdn_http::runtime()?;
    let media_client = Arc::new(crate::cdn_http::CdnHttpClient::new(
        media_runtime.handle().clone(),
        "Botcord/0.3.2 (Discord bot desktop client)",
    ));

    gpui_platform::application().with_assets(icons::BotcordAssets).run(move |cx: &mut App| {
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

/// Ordem do Discord: canais sem categoria primeiro; depois cada categoria seguida dos seus canais.
fn sort_channels(channels: &mut [Channel]) {
    let category_positions: std::collections::HashMap<String, i64> = channels
        .iter()
        .filter(|c| c.is_category())
        .map(|c| (c.id.clone(), c.position))
        .collect();
    channels.sort_by_key(|c| {
        if c.is_category() {
            (c.position, 0, 0, c.name.clone())
        } else if let Some(parent) = c.parent_id.as_ref().and_then(|id| category_positions.get(id)) {
            (*parent, 1, c.position, c.name.clone())
        } else {
            (-1, 0, c.position, c.name.clone())
        }
    });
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
    /// Membros de cada servidor já recebidos do Gateway, para não perder a lista ao trocar de servidor.
    members_by_guild: HashMap<String, Vec<Member>>,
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
    collapsed_categories: HashSet<String>,
    search_input: gpui::Entity<InputState>,
    voice_users: Vec<VoiceUser>,
    gs_tab: GsTab,
    messages_scroll: ScrollHandle,
    image_editor: Option<ImageEditor>,
}

/// Ajuste de foto ou banner antes do envio: zoom e arraste dentro da área de pré-visualização.
#[derive(Clone)]
struct ImageEditor {
    path: std::path::PathBuf,
    is_banner: bool,
    natural: (u32, u32),
    zoom: f32,
    offset: (f32, f32),
    /// Arraste em andamento: (ponteiro inicial, deslocamento inicial).
    drag: Option<((f32, f32), (f32, f32))>,
}

impl ImageEditor {
    fn frame(&self) -> (f32, f32) {
        if self.is_banner { image_edit::BANNER_FRAME } else { image_edit::AVATAR_FRAME }
    }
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
        let search_input = cx.new(|cx| InputState::new(window, cx).placeholder("Pesquisar mensagens"));
        let events = Arc::new(Mutex::new(event_rx));
        let mut view = Self {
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
            members_by_guild: HashMap::new(),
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
            collapsed_categories: HashSet::new(),
            search_input,
            voice_users: Vec::new(),
            gs_tab: GsTab::Overview,
            messages_scroll: ScrollHandle::new(),
            image_editor: None,
        };

        // Enter envia a mensagem (como no WebView); Shift+Enter continua quebrando a linha.
        cx.subscribe_in(&view.composer, window, |this: &mut Self, _, event: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { secondary: false, shift: false } = event {
                this.send_message(window, cx);
            }
        })
        .detach();

        #[cfg(feature = "design-demo")]
        demo::seed(&mut view);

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
                sort_channels(&mut self.channels);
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
                    self.messages_scroll.scroll_to_bottom();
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
                    self.messages_scroll.scroll_to_bottom();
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
                if !connected {
                    self.voice_guild_id = None;
                    self.voice_users.clear();
                }
                self.voice_status = text;
            }
            UiEvent::VoiceDiagnostics(diagnostics) => self.voice_diagnostics = Some(diagnostics),
            UiEvent::MembersChunk { guild_id, members, .. } => {
                // Discord envia a lista em vários pedaços; cada pedaço é somado ao que já chegou.
                let entry = self.members_by_guild.entry(guild_id.clone()).or_default();
                for member in members {
                    if let Some(existing) = entry.iter_mut().find(|m| m.user_id == member.user_id) { *existing = member; }
                    else { entry.push(member); }
                }
                self.sync_members(&guild_id);
            }
            UiEvent::MemberUpsert { guild_id, member } => {
                let entry = self.members_by_guild.entry(guild_id.clone()).or_default();
                if let Some(existing) = entry.iter_mut().find(|m| m.user_id == member.user_id) { *existing = member; }
                else { entry.push(member); }
                self.sync_members(&guild_id);
            }
            UiEvent::MemberRemoved { guild_id, user_id } => {
                if let Some(entry) = self.members_by_guild.get_mut(&guild_id) { entry.retain(|m| m.user_id != user_id); }
                self.sync_members(&guild_id);
            }
            UiEvent::PresenceUpdate { guild_id, user_id, status } => {
                if let Some(member) = self.members_by_guild.get_mut(&guild_id).and_then(|list| list.iter_mut().find(|m| m.user_id == user_id)) {
                    member.status = status;
                }
                self.sync_members(&guild_id);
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
            UiEvent::VoiceStateChanged { user_id, channel_id, name } => {
                self.voice_users.retain(|item| item.user_id != user_id);
                if let Some(channel_id) = channel_id {
                    let name = name.unwrap_or_else(|| user_id.clone());
                    self.voice_users.push(VoiceUser { user_id, channel_id, name });
                }
            }
            UiEvent::ProfileLoaded { user } | UiEvent::ProfileUpdated { user, .. } => {
                // Só o próprio bot muda o cabeçalho do perfil; outros perfis não são guardados aqui.
                if self.current_user.as_ref().is_some_and(|me| me.id == user.id) {
                    self.current_user = Some(user);
                }
            }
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

    /// Atualiza a lista exibida quando o servidor alterado é o que está aberto.
    fn sync_members(&mut self, guild_id: &str) {
        if self.selected_guild.as_deref() == Some(guild_id) {
            self.members = self.members_by_guild.get(guild_id).cloned().unwrap_or_default();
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
        self.members = self.members_by_guild.get(guild_id.as_str()).cloned().unwrap_or_default();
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
        self.messages_scroll.scroll_to_bottom();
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

    /// Abre o editor de foto ou banner com o arquivo escolhido.
    fn open_image_editor(&mut self, path: std::path::PathBuf, is_banner: bool, cx: &mut Context<Self>) {
        match image_edit::natural_size(&path) {
            Ok(natural) => {
                self.image_editor = Some(ImageEditor {
                    path,
                    is_banner,
                    natural,
                    zoom: 1.0,
                    offset: (0.0, 0.0),
                    drag: None,
                });
            }
            Err(error) => self.status = format!("{error:#}"),
        }
        cx.notify();
    }

    fn close_image_editor(&mut self, cx: &mut Context<Self>) {
        self.image_editor = None;
        cx.notify();
    }

    /// Muda o zoom do editor e mantém a imagem cobrindo a área.
    fn change_editor_zoom(&mut self, delta: f32, cx: &mut Context<Self>) {
        if let Some(editor) = self.image_editor.as_mut() {
            let (min, max) = image_edit::ZOOM_RANGE;
            editor.zoom = (editor.zoom + delta).clamp(min, max);
            editor.offset = image_edit::clamp_offset(editor.natural, editor.frame(), editor.zoom, editor.offset);
        }
        cx.notify();
    }

    /// Recorta a foto ou o banner ajustados e envia ao Discord pelo worker.
    fn save_image_editor(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.image_editor.take() else { return };
        let (frame, output, kind) = if editor.is_banner {
            (image_edit::BANNER_FRAME, image_edit::BANNER_OUTPUT, "banner")
        } else {
            (image_edit::AVATAR_FRAME, image_edit::AVATAR_OUTPUT, "avatar")
        };
        let destination = image_edit::temp_output_path(kind);
        match image_edit::export_crop(&editor.path, frame, output, editor.zoom, editor.offset, &destination) {
            Ok(()) => {
                if editor.is_banner {
                    self.with_token(|token| self.send_command(UiCommand::UpdateBanner { token, path: destination.clone() }));
                } else {
                    self.with_token(|token| self.send_command(UiCommand::UpdateAvatar { token, path: destination.clone() }));
                }
                self.status = format!("Enviando o novo {kind} do bot...");
            }
            Err(error) => {
                self.image_editor = Some(editor);
                self.status = format!("{error:#}");
            }
        }
        cx.notify();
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
