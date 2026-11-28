//! Camada de interface: o shell é declarado em `ui/app.slint` (Slint) e este
//! módulo é a cola entre a interface e o resto do aplicativo (Gateway, REST,
//! voz). O estado do app vive aqui em [`UiState`], espelhado nos modelos do
//! Slint por `sync_all`/`sync_*`.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

slint::include_modules!();

use crate::audio;
use crate::config::{self, AppConfig};
use crate::discord::DiscordApi;
use crate::events::{UiCommand, UiEvent};
use crate::gateway::{self, GatewayCommand, GatewayPhase};
use crate::models::{
    avatar_url, banner_url, build_sections, Channel, DiscordMessage, DiscordUser, DmChannel, Guild,
    Member, Role,
};
use crate::voice;

use tokio::sync::mpsc as tokio_mpsc;

/// Quantidade de mensagens por página de histórico.
const HISTORY_PAGE: usize = 100;

/// Pixels crus de uma imagem baixada (enviáveis entre fios, ao contrário de
/// `slint::Image`). A conversão para `slint::Image` acontece só no fio da
/// interface.
#[derive(Clone)]
struct CachedImage {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

#[derive(Default, Clone)]
struct GuildMembers {
    members: HashMap<String, Member>,
    presences: HashMap<String, String>,
}

/// Estado completo do aplicativo, no fio da interface.
#[derive(Default)]
struct UiState {
    token: Option<String>,
    user: Option<DiscordUser>,
    gateway_online: bool,
    gateway_message_content: bool,

    guilds: Vec<Guild>,
    channels: Vec<Channel>,
    roles: Vec<Role>,
    selected_guild: Option<String>,
    selected_channel: Option<String>,
    selected_dm: Option<DmChannel>,
    dm_mode: bool,

    messages: Vec<DiscordMessage>,
    oldest_message_id: Option<String>,
    has_more_history: bool,

    members_by_guild: HashMap<String, GuildMembers>,
    dm_channels: Vec<DmChannel>,
    dm_unread: HashMap<String, u64>,

    voice_users: HashMap<String, Option<String>>,
    voice_user_names: HashMap<String, String>,
    voice_channel_id: Option<String>,
    voice_guild_id: Option<String>,
    self_muted: bool,
    self_deafened: bool,

    images: HashMap<String, CachedImage>,
    image_requests: HashSet<String>,
    image_failed: HashSet<String>,

    config: AppConfig,
    command_tx: Option<tokio::sync::mpsc::UnboundedSender<UiCommand>>,
}

impl UiState {
    fn new() -> Self {
        Self {
            config: config::load(),
            ..Default::default()
        }
    }

    fn send(&self, command: UiCommand) {
        if let Some(tx) = &self.command_tx {
            let _ = tx.send(command);
        }
    }

    fn token(&self) -> Option<String> {
        self.token.clone()
    }

    fn current_channel_id(&self) -> Option<String> {
        self.selected_channel.clone()
    }

    fn user_name(&self, user_id: &str) -> String {
        self.members_by_guild.values().find_map(|data| {
            data.members
                .get(user_id)
                .map(|member| member.name.clone())
        })
        .or_else(|| self.voice_user_names.get(user_id).cloned())
        .unwrap_or_else(|| "Usuário".to_owned())
    }

    fn user_avatar_hash(&self, user_id: &str) -> Option<String> {
        self.members_by_guild.values().find_map(|data| {
            data.members.get(user_id).and_then(|member| member.avatar.clone())
        })
    }

    fn user_status(&self, user_id: &str) -> String {
        self.members_by_guild
            .values()
            .find_map(|data| data.presences.get(user_id).cloned())
            .unwrap_or_else(|| "offline".to_owned())
    }

    /// Devolve a imagem do cache, convertendo os pixels crus para `slint::Image`
    /// (só pode ser chamado no fio da interface).
    fn image_of(&self, key: &str) -> slint::Image {
        match self.images.get(key) {
            Some(cached) => {
                let buffer = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                    &cached.rgba,
                    cached.width,
                    cached.height,
                );
                slint::Image::from_rgba8(buffer)
            }
            None => slint::Image::default(),
        }
    }

    /// Avatar do usuário: baixa a foto se existe e devolve a imagem do cache.
    fn avatar_image(&mut self, user_id: &str, hash: Option<&str>) -> slint::Image {
        let Some(hash) = hash.filter(|hash| !hash.is_empty()) else {
            return slint::Image::default();
        };
        let key = format!("user:{user_id}:{hash}");
        self.request_image(key.clone(), avatar_url(user_id, hash, 64));
        self.image_of(&key)
    }

    fn request_image(&mut self, key: String, url: String) {
        if self.images.contains_key(&key)
            || self.image_requests.contains(&key)
            || self.image_failed.contains(&key)
        {
            return;
        }
        self.image_requests.insert(key.clone());
        self.send(UiCommand::FetchImage { key, url });
    }

    fn store_image(&mut self, key: String, width: usize, height: usize, rgba: &[u8]) {
        self.images.insert(
            key,
            CachedImage {
                width: width as u32,
                height: height as u32,
                rgba: rgba.to_vec(),
            },
        );
    }

    /// Entra num servidor: seleciona e pede cargos + canais.
    fn choose_guild(&mut self, guild_id: &str) {
        self.selected_guild = Some(guild_id.to_owned());
        self.selected_channel = None;
        self.selected_dm = None;
        self.dm_mode = false;
        self.channels.clear();
        self.roles.clear();
        self.messages.clear();
        self.has_more_history = false;
        if let Some(token) = self.token() {
            self.send(UiCommand::LoadRoles {
                token: token.clone(),
                guild_id: guild_id.to_owned(),
            });
            self.send(UiCommand::LoadChannels { token, guild_id: guild_id.to_owned() });
        }
    }

    /// Entra num canal de texto: seleciona e pede a primeira página do histórico.
    fn choose_channel(&mut self, channel_id: &str) {
        self.selected_channel = Some(channel_id.to_owned());
        self.selected_dm = None;
        self.messages.clear();
        self.oldest_message_id = None;
        self.has_more_history = false;
        if let Some(token) = self.token() {
            self.send(UiCommand::LoadMessages { token, channel_id: channel_id.to_owned(), before: None });
        }
    }

    /// Abre uma conversa privada e pede o histórico dela.
    fn open_dm(&mut self, dm: DmChannel) {
        if let Some(existing) = self.dm_channels.iter_mut().find(|item| item.id == dm.id) {
            *existing = dm.clone();
        } else {
            self.dm_channels.push(dm.clone());
        }
        self.dm_unread.remove(&dm.id);
        self.selected_guild = None;
        self.dm_mode = true;
        self.selected_dm = Some(dm.clone());
        self.selected_channel = Some(dm.id.clone());
        self.messages.clear();
        self.oldest_message_id = None;
        self.has_more_history = false;
        if let Some(token) = self.token() {
            self.send(UiCommand::LoadMessages { token, channel_id: dm.id, before: None });
        }
    }

    fn mark_voice_users_synced(&mut self) {
        // remove quem saiu de qualquer canal
        self.voice_users.retain(|_, channel| channel.is_some());
    }
}

// ---------------------------------------------------------------------------
// Helpers de apresentação
// ---------------------------------------------------------------------------

/// Duas letras para o avatar sem foto: as iniciais das duas primeiras palavras,
/// ou as duas primeiras letras do nome.
fn initials_of(name: &str) -> String {
    let parts: Vec<&str> = name.split_whitespace().filter(|part| !part.is_empty()).collect();
    let text: String = match parts.len() {
        0 => "?".to_owned(),
        1 => parts[0].chars().take(2).collect(),
        _ => {
            let mut joined = String::new();
            joined.push(parts[0].chars().next().unwrap_or('?'));
            joined.push(parts[1].chars().next().unwrap_or('?'));
            joined
        }
    };
    text.to_uppercase()
}

/// Código de presença usado pela interface: 0 online, 1 ausente, 2 não
/// perturbe, 3 offline.
fn status_code(status: &str) -> i32 {
    match status {
        "online" => 0,
        "idle" => 1,
        "dnd" => 2,
        _ => 3,
    }
}

/// `2024-05-07T14:32:11.000+00:00` → `07/05 14:32`.
fn fmt_time(timestamp: &str) -> String {
    let bytes = timestamp.as_bytes();
    if bytes.len() >= 16 {
        format!(
            "{}/{}/{} {}",
            &timestamp[8..10],
            &timestamp[5..7],
            &timestamp[0..4],
            &timestamp[11..16]
        )
    } else {
        timestamp.to_owned()
    }
}

fn guild_icon_source(guild: &Guild) -> Option<(String, String)> {
    let icon = guild.icon.as_ref()?;
    Some((
        format!("guild:{}:{}", guild.id, icon),
        format!("https://cdn.discordapp.com/icons/{}/{}.png?size=128", guild.id, icon),
    ))
}

fn role_color(member: &Member, roles: &[Role]) -> slint::Color {
    roles
        .iter()
        .filter(|role| role.color != 0 && member.roles.contains(&role.id))
        .max_by_key(|role| role.position)
        .map(|role| slint::Color::from_rgb_u8((role.color >> 16) as u8, (role.color >> 8) as u8, role.color as u8))
        .unwrap_or_else(|| slint::Color::from_rgb_u8(238, 240, 243))
}

// ---------------------------------------------------------------------------
// Sincronização com os modelos do Slint
// ---------------------------------------------------------------------------

fn sync_guilds(app: &AppWindow, state: &mut UiState) {
    // Primeira passada (somente leitura): coleta os dados e os pedidos de imagem.
    let entries: Vec<(String, String, String, Option<(String, String)>, bool)> = state
        .guilds
        .iter()
        .map(|guild| {
            let icon_request = guild_icon_source(guild);
            (
                guild.id.clone(),
                guild.name.clone(),
                initials_of(&guild.name),
                icon_request,
                state.selected_guild.as_deref() == Some(guild.id.as_str()),
            )
        })
        .collect();
    for (_, _, _, icon_request, _) in &entries {
        if let Some((key, url)) = icon_request {
            state.request_image(key.clone(), url.clone());
        }
    }
    // Segunda passada: monta as linhas usando o cache (somente leitura).
    let rows: Vec<GuildRow> = entries
        .into_iter()
        .map(|(id, name, initials, icon_request, selected)| {
            let icon = icon_request
                .and_then(|(key, _)| Some(state.image_of(&key)))
                .unwrap_or_default();
            GuildRow {
                id: id.into(),
                name: name.into(),
                initials: initials.into(),
                icon,
                selected,
            }
        })
        .collect();
    app.set_guilds(ModelRc::from(Rc::new(VecModel::from(rows))));
}

fn sync_channels(app: &AppWindow, state: &mut UiState) {
    // Lista de canais na ordem do Discord (categorias + filhos).
    let mut rows: Vec<ChannelRow> = Vec::new();
    for section in build_sections(&state.channels) {
        if let Some(category) = &section.category {
            rows.push(ChannelRow {
                id: category.id.clone().into(),
                name: category.name.clone().into(),
                kind: 2,
                selected: false,
            });
        }
        for channel in &section.channels {
            let kind = if channel.is_voice_channel() { 1 } else { 0 };
            rows.push(ChannelRow {
                id: channel.id.clone().into(),
                name: channel.name.clone().into(),
                kind,
                selected: state.selected_channel.as_deref() == Some(channel.id.as_str()),
            });
        }
    }
    app.set_channels(ModelRc::from(Rc::new(VecModel::from(rows))));

    // Quem está dentro de cada canal de voz.
    let entries: Vec<(String, String, String, Option<String>)> = state
        .voice_users
        .iter()
        .filter_map(|(user_id, channel_id)| {
            let channel_id = channel_id.clone()?;
            let name = state.user_name(user_id);
            let hash = state.user_avatar_hash(user_id);
            Some((user_id.clone(), channel_id, name, hash))
        })
        .collect();
    let voice_rows: Vec<VoiceMemberRow> = entries
        .into_iter()
        .map(|(user_id, channel_id, name, hash)| VoiceMemberRow {
            channel_id: channel_id.into(),
            user_id: user_id.clone().into(),
            name: name.clone().into(),
            initials: initials_of(&name).into(),
            avatar: state.avatar_image(&user_id, hash.as_deref()),
        })
        .collect();
    app.set_voice_members(ModelRc::from(Rc::new(VecModel::from(voice_rows))));
}

fn sync_messages(app: &AppWindow, state: &mut UiState) {
    // Primeira passada (somente leitura): coleta os dados e pedidos de imagem.
    let entries: Vec<(String, String, String, bool, String, String, Vec<(String, String, bool, Option<String>)>, Option<String>, Option<String>)> = state
        .messages
        .iter()
        .map(|message| {
            let attachments = message
                .attachments
                .iter()
                .map(|attachment| {
                    let is_image = attachment
                        .content_type
                        .as_deref()
                        .is_some_and(|kind| kind.starts_with("image/"));
                    let key = if is_image {
                        Some(format!("att:{}", attachment.id))
                    } else {
                        None
                    };
                    (
                        attachment.filename.clone(),
                        attachment.url.clone(),
                        is_image,
                        key,
                    )
                })
                .collect();
            (
                message.id.clone(),
                message.author.display_name().to_owned(),
                initials_of(message.author.display_name()),
                message.author.bot,
                fmt_time(&message.timestamp),
                message.content.clone(),
                attachments,
                message.author.avatar.clone(),
                Some(message.author.id.clone()),
            )
        })
        .collect();
    // Pedidos de imagem (mutação).
    for (_, _, _, _, _, _, attachments, _, _) in &entries {
        for (_, url, is_image, key) in attachments {
            if *is_image {
                if let Some(key) = key {
                    state.request_image(key.clone(), url.clone());
                }
            }
        }
    }
    // Segunda passada: monta as linhas (somente leitura).
    let rows: Vec<MessageRow> = entries
        .into_iter()
        .map(|(id, author_name, author_initials, is_bot, time, content, attachments, author_avatar_hash, author_id)| {
            let author_avatar = author_id
                .as_deref()
                .map(|uid| state.avatar_image(uid, author_avatar_hash.as_deref()))
                .unwrap_or_default();
            let attachment_rows: Vec<AttachmentRow> = attachments
                .into_iter()
                .map(|(filename, url, is_image, key)| {
                    let preview = key
                        .map(|key| state.image_of(&key))
                        .unwrap_or_default();
                    AttachmentRow {
                        filename: filename.into(),
                        url: url.into(),
                        preview,
                        is_image,
                    }
                })
                .collect();
            MessageRow {
                id: id.into(),
                author_name: author_name.into(),
                author_initials: author_initials.into(),
                author_avatar,
                is_bot,
                time: time.into(),
                content: content.into(),
                attachments: ModelRc::from(Rc::new(VecModel::from(attachment_rows))),
            }
        })
        .collect();
    app.set_messages(ModelRc::from(Rc::new(VecModel::from(rows))));
    app.set_has_more_history(state.has_more_history);
}

fn sync_members(app: &mut AppWindow, state: &mut UiState) {
    let Some(guild_id) = state.selected_guild.clone() else {
        app.set_member_groups(ModelRc::from(Rc::new(VecModel::from(Vec::<MemberGroupRow>::new()))));
        app.set_member_intents_hint(false);
        return;
    };
    let data = state.members_by_guild.get(&guild_id).cloned();
    app.set_member_intents_hint(
        state.gateway_online && data.as_ref().map(|d| d.members.is_empty()).unwrap_or(true),
    );

    let Some(data) = data else {
        app.set_member_groups(ModelRc::from(Rc::new(VecModel::from(Vec::<MemberGroupRow>::new()))));
        return;
    };
    let roles = state.roles.clone();
    // Primeiro coletamos tudo do estado (imutável); depois pedimos as imagens
    // (mutação) e só então montamos as linhas.
    let collected: Vec<(String, String, Option<String>, i32, slint::Color, u8, i64)> = data
        .members
        .iter()
        .map(|(user_id, member)| {
            let status = data
                .presences
                .get(user_id)
                .cloned()
                .unwrap_or_else(|| "offline".to_owned());
            let color = roles
                .iter()
                .filter(|role| role.color != 0 && member.roles.contains(&role.id))
                .max_by_key(|role| role.position)
                .map(|role| {
                    slint::Color::from_rgb_u8(
                        (role.color >> 16) as u8,
                        (role.color >> 8) as u8,
                        role.color as u8,
                    )
                })
                .unwrap_or_else(|| slint::Color::from_rgb_u8(238, 240, 243));
            let hoist = roles
                .iter()
                .find(|role| role.hoist && member.roles.contains(&role.id))
                .map(|role| (role.name.clone(), role.position));
            let (title, priority, position) = if !matches!(
                status.as_str(),
                "online" | "idle" | "dnd" | "invisible"
            ) {
                ("OFFLINE".to_owned(), 2u8, 0i64)
            } else if let Some((role_name, role_position)) = hoist {
                (role_name, 0u8, role_position)
            } else {
                ("ONLINE".to_owned(), 1u8, 0i64)
            };
            (
                user_id.clone(),
                member.name.clone(),
                member.avatar.clone(),
                status_code(&status),
                color,
                priority,
                position,
            )
        })
        .collect();

    // Pedidos de imagem (mutação do estado).
    for (user_id, _, avatar_hash, _, _, _, _) in &collected {
        state.avatar_image(user_id, avatar_hash.as_deref());
    }

    // Agrupa por título de seção (cargos com destaque primeiro).
    let mut buckets: HashMap<String, (u8, i64, Vec<MemberRow>)> = HashMap::new();
    for (user_id, name, avatar_hash, status, color, priority, position) in collected {
        let title = roles
            .iter()
            .filter(|role| role.hoist)
            .find(|role| {
                data.members
                    .get(&user_id)
                    .is_some_and(|member| member.roles.contains(&role.id))
            })
            .map(|role| role.name.clone());
        let section = if priority == 2 {
            "OFFLINE".to_owned()
        } else {
            title.unwrap_or_else(|| "ONLINE".to_owned())
        };
        let avatar = state.avatar_image(&user_id, avatar_hash.as_deref());
        buckets
            .entry(section)
            .or_insert((priority, position, Vec::new()))
            .2
            .push(MemberRow {
                user_id: user_id.into(),
                name: name.clone().into(),
                initials: initials_of(&name).into(),
                avatar,
                status,
                color,
            });
    }

    let mut groups: Vec<(u8, i64, String, Vec<MemberRow>)> = buckets
        .into_iter()
        .map(|(title, (priority, position, rows))| (priority, position, title, rows))
        .collect();
    groups.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));

    let group_rows: Vec<MemberGroupRow> = groups
        .into_iter()
        .map(|(_, _, title, mut rows)| {
            rows.sort_by_key(|row| row.name.to_string().to_lowercase());
            MemberGroupRow {
                title: title.into(),
                rows: ModelRc::from(Rc::new(VecModel::from(rows))),
            }
        })
        .collect();
    app.set_member_groups(ModelRc::from(Rc::new(VecModel::from(group_rows))));
}

fn sync_dms(app: &AppWindow, state: &mut UiState) {
    // Primeiro coletamos os dados (somente leitura) e pedimos as imagens.
    let entries: Vec<(String, String, String, String, Option<String>, Option<String>, bool)> = state
        .dm_channels
        .iter()
        .map(|dm| {
            let (peer_id, peer_name, peer_avatar) = match dm.recipients.first() {
                Some(user) => (Some(user.id.clone()), user.display_name().to_owned(), user.avatar.clone()),
                None => (None, dm.display_name(), None),
            };
            let initials =
                initials_of(dm.recipients.first().map(|user| user.display_name()).unwrap_or("?"));
            let unread = state.dm_unread.get(&dm.id).copied().unwrap_or(0).to_string();
            (
                dm.id.clone(),
                peer_name,
                initials,
                unread,
                peer_id,
                peer_avatar,
                dm.is_group(),
            )
        })
        .collect();
    for (_, _, _, _, peer_id, peer_avatar, _) in &entries {
        if let Some(id) = peer_id {
            state.avatar_image(id, peer_avatar.as_deref());
        }
    }
    let mut rows: Vec<DmRow> = entries
        .into_iter()
        .map(|(id, name, initials, unread, peer_id, peer_avatar, is_group)| {
            let avatar = peer_id
                .as_deref()
                .map(|pid| state.avatar_image(pid, peer_avatar.as_deref()))
                .unwrap_or_default();
            DmRow {
                id: id.into(),
                name: name.into(),
                initials: initials.into(),
                avatar,
                unread: unread.into(),
                is_group,
            }
        })
        .collect();
    rows.sort_by_key(|row| row.name.to_string().to_lowercase());
    let total: u64 = state.dm_unread.values().sum();
    app.set_dms(ModelRc::from(Rc::new(VecModel::from(rows))));
    app.set_dm_unread_total(total as i32);
}

/// Sincroniza tudo que depende da seleção atual (cabeçalho do chat, dock, aviso).
fn sync_selection(app: &AppWindow, state: &mut UiState) {
    // Dock do usuário
    if let Some(user) = state.user.clone() {
        app.set_self_name(user.display_name().to_owned().into());
        app.set_self_initials(initials_of(user.display_name()).into());
        app.set_self_avatar(state.avatar_image(&user.id, user.avatar.as_deref()));
        match user.banner.as_deref().filter(|banner| !banner.is_empty()) {
            Some(banner) => {
                let key = format!("banner:{}:{banner}", user.id);
                state.request_image(key.clone(), banner_url(&user.id, banner, 600));
                app.set_self_banner(state.image_of(&key));
            }
            None => app.set_self_banner(slint::Image::default()),
        }
    }
    app.set_self_online(state.gateway_online);
    app.set_self_muted(state.self_muted);
    app.set_self_deafened(state.self_deafened);

    // Título da barra lateral
    let sidebar_title = if state.dm_mode {
        "Mensagens diretas".to_owned()
    } else {
        state
            .guilds
            .iter()
            .find(|guild| Some(&guild.id) == state.selected_guild.as_ref())
            .map(|guild| guild.name.clone())
            .unwrap_or_else(|| "Botcord".to_owned())
    };
    app.set_sidebar_title(sidebar_title.into());
    app.set_dm_mode(state.dm_mode);

    // Cabeçalho do chat
    let chat_ready = state.current_channel_id().is_some();
    app.set_chat_ready(chat_ready);
    if let Some(dm) = state.selected_dm.clone() {
        let peer = dm.recipients.first().cloned();
        app.set_is_dm_chat(true);
        app.set_chat_title(
            peer.as_ref()
                .map(|user| user.display_name().to_owned())
                .unwrap_or_else(|| dm.display_name())
                .into(),
        );
        if let Some(user) = peer {
            app.set_chat_peer_avatar(state.avatar_image(&user.id, user.avatar.as_deref()));
            app.set_chat_peer_initials(initials_of(user.display_name()).into());
        }
    } else {
        app.set_is_dm_chat(false);
        let title = state
            .channels
            .iter()
            .find(|channel| Some(&channel.id) == state.selected_channel.as_ref())
            .map(|channel| channel.name.clone())
            .unwrap_or_else(|| "Escolha um canal".to_owned());
        app.set_chat_title(title.into());
    }

    // Voz
    app.set_voice_connected(state.voice_channel_id.is_some());
    let voice_name = state
        .voice_channel_id
        .as_deref()
        .and_then(|id| state.channels.iter().find(|channel| channel.id == id))
        .map(|channel| channel.name.clone())
        .unwrap_or_else(|| "canal de voz".to_owned());
    app.set_voice_channel_name(voice_name.into());

    // Aviso do intent de mensagens
    let warning = if state.gateway_online && !state.gateway_message_content {
        "Ative o intent \"Message Content\" no Developer Portal para o bot ler e enviar mensagens.".to_owned()
    } else {
        String::new()
    };
    app.set_warning_text(warning.into());
}

/// Sincroniza todos os modelos de uma vez (usado após qualquer evento).
fn sync_all(app: &mut AppWindow, state: &mut UiState) {
    sync_guilds(app, state);
    sync_channels(app, state);
    sync_messages(app, state);
    sync_members(app, state);
    sync_dms(app, state);
    sync_selection(app, state);
}

// ---------------------------------------------------------------------------
// Despacho de eventos do worker para a interface
// ---------------------------------------------------------------------------

fn dispatch(app: &mut AppWindow, state: &mut UiState, event: UiEvent) {
    match event {
        UiEvent::Connected(user) => {
            state.user = Some(user.clone());
            state.gateway_online = false;
            app.set_screen(1);
            app.set_status_text("Conectado ao Discord.".into());
            sync_all(app, state);
        }
        UiEvent::ConnectionFailed(message) => {
            app.set_screen(0);
            app.set_status_text(message.into());
        }
        UiEvent::TokenSaved(_) | UiEvent::TokenStorageError(_) => {}
        UiEvent::GatewayPhase(phase) => {
            state.gateway_online = matches!(phase, GatewayPhase::Online { .. });
            state.gateway_message_content =
                matches!(phase, GatewayPhase::Online { message_content: true });
            let text = match &phase {
                GatewayPhase::Idle => "Desconectado".to_owned(),
                GatewayPhase::Connecting => "Conectando ao Gateway…".to_owned(),
                GatewayPhase::Authenticating => "Autenticando…".to_owned(),
                GatewayPhase::Online { .. } => "Conectado ao Discord.".to_owned(),
                GatewayPhase::Reconnecting => "Reconectando ao Discord…".to_owned(),
                GatewayPhase::Failed => "Desconectado. Tentando de novo…".to_owned(),
            };
            app.set_status_text(text.into());
            // Primeiro servidor entra selecionado automaticamente.
            if state.gateway_online && state.selected_guild.is_none() && !state.dm_mode {
                if let Some(guild) = state.guilds.first() {
                    let id = guild.id.clone();
                    state.choose_guild(&id);
                }
            }
            sync_all(app, state);
        }
        UiEvent::GatewayOffline(message) => {
            app.set_status_text(message.into());
        }
        UiEvent::GatewayFailed { message, details } => {
            app.set_status_text(format!("{message} — {details}").into());
        }
        UiEvent::GuildUpsert(guild) => {
            if let Some(existing) = state.guilds.iter_mut().find(|item| item.id == guild.id) {
                *existing = guild.clone();
            } else {
                state.guilds.push(guild.clone());
            }
            if state.selected_guild.is_none() && !state.dm_mode && state.gateway_online {
                let id = guild.id.clone();
                state.choose_guild(&id);
            }
            sync_guilds(app, state);
            sync_selection(app, state);
        }
        UiEvent::GuildRemoved(id) => {
            state.guilds.retain(|guild| guild.id != id);
            if state.selected_guild.as_deref() == Some(id.as_str()) {
                state.selected_guild = None;
                state.channels.clear();
                state.messages.clear();
            }
            sync_all(app, state);
        }
        UiEvent::ChannelsLoaded(channels) => {
            state.channels = channels;
            sync_channels(app, state);
            sync_selection(app, state);
        }
        UiEvent::MessagesLoaded(messages) => {
            state.has_more_history = messages.len() >= HISTORY_PAGE;
            state.oldest_message_id = messages.first().map(|message| message.id.clone());
            state.messages = messages;
            sync_messages(app, state);
        }
        UiEvent::OlderMessagesLoaded(messages) => {
            if messages.is_empty() {
                state.has_more_history = false;
            } else {
                state.oldest_message_id = messages.first().map(|message| message.id.clone());
                state.has_more_history = messages.len() >= HISTORY_PAGE;
                let mut combined = messages;
                combined.extend(state.messages.drain(..));
                state.messages = combined;
            }
            sync_messages(app, state);
        }
        UiEvent::MessageCreated(message) => {
            let current = state.current_channel_id();
            if current.as_deref() == Some(message.channel_id.as_str()) {
                if !state.messages.iter().any(|item| item.id == message.id) {
                    state.messages.push(message.clone());
                }
                sync_messages(app, state);
            } else if message.guild_id.is_none() {
                // Mensagem privada em conversa que não está aberta.
                let nova = !state.dm_channels.iter().any(|dm| dm.id == message.channel_id);
                *state.dm_unread.entry(message.channel_id.clone()).or_insert(0) += 1;
                if nova {
                    if let Some(token) = state.token() {
                        state.send(UiCommand::LoadDms { token });
                    }
                }
                sync_dms(app, state);
            }
        }
        UiEvent::MessageSent(message) => {
            if state.current_channel_id().as_deref() == Some(message.channel_id.as_str())
                && !state.messages.iter().any(|item| item.id == message.id)
            {
                state.messages.push(message);
                sync_messages(app, state);
            }
            app.set_status_text("Mensagem enviada.".into());
        }
        UiEvent::ProfileLoaded { user } => {
            if app.get_profile_open() {
                let mut profile = app.get_profile();
                profile.username = user.username.clone().into();
                profile.name = user.display_name().to_owned().into();
                profile.initials = initials_of(user.display_name()).into();
                profile.is_bot = user.bot;
                profile.avatar = state.avatar_image(&user.id, user.avatar.as_deref());
                if let Some(banner) = user.banner.as_deref().filter(|banner| !banner.is_empty()) {
                    let key = format!("banner:{}:{banner}", user.id);
                    state.request_image(key.clone(), banner_url(&user.id, banner, 600));
                    profile.banner = state.image_of(&key);
                }
                app.set_profile(profile);
            }
        }
        UiEvent::ProfileUpdated { user, .. } => {
            state.user = Some(user.clone());
            sync_selection(app, state);
            app.set_status_text("Perfil do bot atualizado.".into());
        }
        UiEvent::GatewayStatus(_) => {}
        UiEvent::ImageLoaded { key, width, height, rgba } => {
            state.store_image(key.clone(), width, height, &rgba);
            sync_all(app, state);
            // Se o cartão de perfil está aberto, atualiza a foto/banner dele também.
            if app.get_profile_open() {
                let mut profile = app.get_profile();
                if let Some(hash) = state.user_avatar_hash(&profile.user_id.to_string()) {
                    profile.avatar = state.avatar_image(&profile.user_id.to_string(), Some(&hash));
                }
                let banner_key = format!("banner:{}:", profile.user_id);
                if let Some(banner_key) = state
                    .images
                    .keys()
                    .find(|key| key.starts_with(&banner_key))
                    .cloned()
                {
                    profile.banner = state.image_of(&banner_key);
                }
                app.set_profile(profile);
            }
        }
        UiEvent::ImageFailed(key) => {
            state.image_requests.remove(&key);
            state.image_failed.insert(key);
            sync_all(app, state);
        }
        UiEvent::VoiceStatus { channel_id, connected, .. } => {
            state.voice_channel_id = if connected { channel_id } else { None };
            if !connected {
                state.voice_guild_id = None;
            }
            sync_selection(app, state);
        }
        UiEvent::VoiceStateChanged { user_id, channel_id, name } => {
            if let Some(name) = name {
                state.voice_user_names.insert(user_id.clone(), name);
            }
            if let Some(channel) = channel_id {
                state.voice_users.insert(user_id, Some(channel));
            } else {
                state.voice_users.remove(&user_id);
            }
            state.mark_voice_users_synced();
            sync_channels(app, state);
        }
        UiEvent::RolesLoaded { guild_id, roles } => {
            if state.selected_guild.as_deref() == Some(guild_id.as_str()) {
                state.roles = roles;
                sync_members(app, state);
            }
        }
        UiEvent::MembersChunk { guild_id, members, presences } => {
            let data = state.members_by_guild.entry(guild_id).or_default();
            for member in members {
                data.members.insert(member.user_id.clone(), member);
            }
            for (user_id, status) in presences {
                data.presences.insert(user_id, status);
            }
            sync_members(app, state);
        }
        UiEvent::MemberUpsert { guild_id, member } => {
            state
                .members_by_guild
                .entry(guild_id)
                .or_default()
                .members
                .insert(member.user_id.clone(), member);
            sync_members(app, state);
        }
        UiEvent::MemberRemoved { guild_id, user_id } => {
            if let Some(data) = state.members_by_guild.get_mut(&guild_id) {
                data.members.remove(&user_id);
                data.presences.remove(&user_id);
            }
            sync_members(app, state);
        }
        UiEvent::PresenceUpdate { guild_id, user_id, status } => {
            state
                .members_by_guild
                .entry(guild_id)
                .or_default()
                .presences
                .insert(user_id, status);
            sync_members(app, state);
        }
        UiEvent::DmsLoaded(channels) => {
            state.dm_channels = channels;
            sync_dms(app, state);
        }
        UiEvent::DmOpened(dm) => {
            state.open_dm(dm);
            app.set_status_text("Conversa privada aberta.".into());
            sync_all(app, state);
        }
        UiEvent::Error(message) => {
            app.set_status_text(message.into());
        }
    }
}

// ---------------------------------------------------------------------------
// Callbacks da interface
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Ponto de entrada da interface
// ---------------------------------------------------------------------------

pub fn run_app() -> Result<(), Box<dyn std::error::Error>> {
    let app = AppWindow::new()?;
    let state = Arc::new(Mutex::new(UiState::new()));

    let (command_tx, command_rx) = tokio::sync::mpsc::unbounded_channel();
    state.lock().unwrap().command_tx = Some(command_tx);

    register_callbacks(&app, &state);

    spawn_worker(command_rx, app.as_weak(), state.clone());

    // Token salvo do último uso (nunca fica em arquivo, só no Windows Credential Manager).
    if let Some(saved) = load_saved_token() {
        app.set_token_input(saved.into());
    }

    app.run()?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Worker assíncrono (REST + Gateway + voz)
// ---------------------------------------------------------------------------

fn spawn_worker(
    mut command_rx: tokio::sync::mpsc::UnboundedReceiver<UiCommand>,
    weak: slint::Weak<AppWindow>,
    state: Arc<Mutex<UiState>>,
) {
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("não foi possível iniciar o runtime Tokio");
        runtime.block_on(async move {
            // Eventos fluem por um canal std (o Gateway e a voz já usam esse tipo).
            let (event_tx, event_rx) = std::sync::mpsc::channel::<UiEvent>();

            // Encaminha cada evento para o fio da interface (thread dedicada).
            let forward_weak = weak.clone();
            let forward_state = state.clone();
            std::thread::spawn(move || {
                for event in event_rx {
                    let weak = forward_weak.clone();
                    let shared = forward_state.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        let mut app = weak.upgrade();
                        let Ok(mut state) = shared.lock() else { return };
                        if let Some(app) = app.as_mut() {
                            dispatch(app, &mut state, event);
                        }
                    });
                }
            });

            let mut gateway_cancel: Option<tokio::sync::watch::Sender<bool>> = None;
            let mut gateway_commands: Option<tokio_mpsc::UnboundedSender<GatewayCommand>> = None;
            let self_state = Arc::new(voice::SelfState::default());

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
                                            tokio::spawn(gateway::run_gateway(
                                                token,
                                                url,
                                                events.clone(),
                                                cancel_rx,
                                                gateway_rx,
                                                self_state.clone(),
                                            ));
                                        }
                                        Err(error) => {
                                            let _ = events.send(UiEvent::GatewayOffline(format!(
                                                "não foi possível obter o endereço do Gateway: {error:#}"
                                            )));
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
                                    match DiscordApi::new(token).guild_channels(&guild_id).await {
                                        Ok(channels) => {
                                            let _ = events.send(UiEvent::ChannelsLoaded(channels));
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::LoadMessages { token, channel_id, before } => {
                                    match DiscordApi::new(token).channel_messages(&channel_id, before.as_deref()).await {
                                        Ok(messages) => {
                                            let event = if before.is_some() {
                                                UiEvent::OlderMessagesLoaded(messages)
                                            } else {
                                                UiEvent::MessagesLoaded(messages)
                                            };
                                            let _ = events.send(event);
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::SendMessage { token, channel_id, content } => {
                                    match DiscordApi::new(token).send_message(&channel_id, &content).await {
                                        Ok(message) => {
                                            let _ = events.send(UiEvent::MessageSent(message));
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::UploadFile { token, channel_id, path, caption } => {
                                    match DiscordApi::new(token).upload_file(&channel_id, &path, &caption).await {
                                        Ok(message) => {
                                            let _ = events.send(UiEvent::MessageSent(message));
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
                                UiCommand::LoadDms { token } => {
                                    match DiscordApi::new(token).dm_channels().await {
                                        Ok(channels) => {
                                            let _ = events.send(UiEvent::DmsLoaded(channels));
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::OpenDm { token, recipient_id } => {
                                    match DiscordApi::new(token).open_dm(&recipient_id).await {
                                        Ok(dm) => {
                                            let _ = events.send(UiEvent::DmOpened(dm));
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
                                }
                                UiCommand::FetchProfile { token, user_id } => {
                                    match DiscordApi::new(token).user_profile(&user_id).await {
                                        Ok(user) => {
                                            let _ = events.send(UiEvent::ProfileLoaded { user });
                                            Ok(())
                                        }
                                        Err(error) => Err(error),
                                    }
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
                                UiCommand::UpdateName { token, name } => {
                                    match DiscordApi::new(token).update_username(&name).await {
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

// ---------------------------------------------------------------------------
// Token salvo no Windows Credential Manager (nunca em arquivo)
// ---------------------------------------------------------------------------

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
    Ok(())
}

#[cfg(not(windows))]
fn delete_saved_token() -> Result<(), String> {
    Ok(())
}

// ---------------------------------------------------------------------------
// Callbacks da interface
// ---------------------------------------------------------------------------

fn register_callbacks(app: &AppWindow, state: &Arc<Mutex<UiState>>) {
    // Conectar (tela de login)
    {
        let weak = app.as_weak();
        let shared = state.clone();
        app.on_connect(move || {
            let Some(mut app) = weak.upgrade() else { return };
            let Ok(mut state) = shared.lock() else { return };
            let token = app.get_token_input().trim().to_owned();
            if token.is_empty() {
                app.set_status_text("Cole o token do bot para entrar.".into());
                return;
            }
            state.token = Some(token.clone());
            state.send(UiCommand::Connect { token, remember: true });
            app.set_status_text("Conectando…".into());
        });
    }

    // Clicar em um servidor no rail
    {
        let weak = app.as_weak();
        let shared = state.clone();
        app.on_guild_clicked(move |id| {
            let Some(mut app) = weak.upgrade() else { return };
            let Ok(mut state) = shared.lock() else { return };
            let id = id.to_string();
            state.choose_guild(&id);
            sync_all(&mut app, &mut state);
        });
    }

    // Abrir a lista de mensagens diretas
    {
        let weak = app.as_weak();
        let shared = state.clone();
        app.on_dm_mode_clicked(move || {
            let Some(mut app) = weak.upgrade() else { return };
            let Ok(mut state) = shared.lock() else { return };
            state.dm_mode = true;
            if let Some(token) = state.token() {
                state.send(UiCommand::LoadDms { token });
            }
            sync_all(&mut app, &mut state);
        });
    }

    // Clicar em uma conversa privada da lista
    {
        let weak = app.as_weak();
        let shared = state.clone();
        app.on_dm_clicked(move |id| {
            let Some(mut app) = weak.upgrade() else { return };
            let Ok(mut state) = shared.lock() else { return };
            let id = id.to_string();
            if let Some(dm) = state.dm_channels.iter().find(|dm| dm.id == id).cloned() {
                state.open_dm(dm);
                sync_all(&mut app, &mut state);
            }
        });
    }

    // Abrir conversa pelo ID digitado na lista de DMs
    {
        let weak = app.as_weak();
        let shared = state.clone();
        app.on_dm_open_by_id(move || {
            let Some(mut app) = weak.upgrade() else { return };
            let Ok(mut state) = shared.lock() else { return };
            let id = app.get_dm_id_input().trim().to_owned();
            if id.is_empty() {
                app.set_status_text("Digite o ID do usuário para abrir a conversa.".into());
                return;
            }
            app.set_dm_id_input("".into());
            state.send(UiCommand::OpenDm {
                token: state.token().unwrap_or_default(),
                recipient_id: id,
            });
            app.set_status_text("Abrindo conversa privada…".into());
        });
    }

    // Clicar em um canal (texto = abrir chat; voz = entrar/sair)
    {
        let weak = app.as_weak();
        let shared = state.clone();
        app.on_channel_clicked(move |id| {
            let Some(mut app) = weak.upgrade() else { return };
            let Ok(mut state) = shared.lock() else { return };
            let id = id.to_string();
            let Some(channel) = state.channels.iter().find(|channel| channel.id == id).cloned() else { return };
            if channel.is_voice_channel() {
                if state.voice_channel_id.as_deref() == Some(channel.id.as_str()) {
                    if let Some(guild) = state.voice_guild_id.clone() {
                        state.send(UiCommand::LeaveVoice { guild_id: guild });
                    }
                } else {
                    state.voice_guild_id = state.selected_guild.clone();
                    state.send(UiCommand::JoinVoice {
                        guild_id: state.selected_guild.clone().unwrap_or_default(),
                        channel_id: channel.id.clone(),
                        input_device: state.config.input_device.clone(),
                        output_device: state.config.output_device.clone(),
                    });
                    app.set_status_text("Conectando à voz…".into());
                }
            } else {
                state.choose_channel(&channel.id);
            }
            sync_all(&mut app, &mut state);
        });
    }

    // Clicar em um membro da lista: abre o cartão de perfil (igual ao Discord)
    {
        let weak = app.as_weak();
        let shared = state.clone();
        app.on_member_clicked(move |user_id| {
            let Some(mut app) = weak.upgrade() else { return };
            let Ok(mut state) = shared.lock() else { return };
            let user_id = user_id.to_string();
            let name = state.user_name(&user_id);
            let status = state.user_status(&user_id);
            let hash = state.user_avatar_hash(&user_id);
            let is_bot = state
                .members_by_guild
                .values()
                .find_map(|data| data.members.get(&user_id).map(|member| member.bot))
                .unwrap_or(false);
            let profile = ProfileData {
                user_id: user_id.clone().into(),
                name: name.clone().into(),
                username: format!("@{user_id}").into(),
                initials: initials_of(&name).into(),
                avatar: state.avatar_image(&user_id, hash.as_deref()),
                banner: slint::Image::default(),
                status: status_code(&status),
                is_bot,
            };
            app.set_profile(profile);
            app.set_profile_open(true);
            if let Some(token) = state.token() {
                state.send(UiCommand::FetchProfile { token, user_id });
            }
        });
    }

    // Botão "Enviar mensagem privada" no cartão de perfil
    {
        let weak = app.as_weak();
        let shared = state.clone();
        app.on_dm_from_profile(move |user_id| {
            let Some(mut app) = weak.upgrade() else { return };
            let Ok(mut state) = shared.lock() else { return };
            app.set_profile_open(false);
            state.send(UiCommand::OpenDm {
                token: state.token().unwrap_or_default(),
                recipient_id: user_id.to_string(),
            });
            app.set_status_text("Abrindo conversa privada…".into());
        });
    }

    // Fechar o cartão de perfil
    {
        let weak = app.as_weak();
        let shared = state.clone();
        app.on_profile_close(move || {
            if let Some(app) = weak.upgrade() {
                app.set_profile_open(false);
            }
        });
    }

    // Carregar mais uma página do histórico
    {
        let weak = app.as_weak();
        let shared = state.clone();
        app.on_load_history(move || {
            let Some(mut app) = weak.upgrade() else { return };
            let Ok(mut state) = shared.lock() else { return };
            let (Some(oldest), Some(channel), Some(token)) =
                (state.oldest_message_id.clone(), state.current_channel_id(), state.token())
            else {
                return;
            };
            state.send(UiCommand::LoadMessages { token, channel_id: channel, before: Some(oldest) });
            app.set_status_text("Carregando mensagens anteriores…".into());
        });
    }

    // Enviar mensagem (Enter ou botão)
    {
        let weak = app.as_weak();
        let shared = state.clone();
        app.on_send(move || {
            let Some(mut app) = weak.upgrade() else { return };
            let Ok(mut state) = shared.lock() else { return };
            let content = app.get_composer().trim().to_owned();
            let (Some(channel), Some(token)) = (state.current_channel_id(), state.token()) else { return };
            if content.is_empty() {
                return;
            }
            app.set_composer("".into());
            state.send(UiCommand::SendMessage { token, channel_id: channel, content });
            app.set_status_text("Enviando mensagem…".into());
        });
    }

    // Anexar arquivo
    {
        let weak = app.as_weak();
        let shared = state.clone();
        app.on_attach(move || {
            let Some(mut app) = weak.upgrade() else { return };
            let Ok(mut state) = shared.lock() else { return };
            let (Some(channel), Some(token)) = (state.current_channel_id(), state.token()) else { return };
            let Some(path) = rfd::FileDialog::new()
                .set_title("Escolher arquivo para enviar")
                .pick_file()
            else {
                return;
            };
            let caption = app.get_composer().trim().to_owned();
            app.set_composer("".into());
            state.send(UiCommand::UploadFile {
                token,
                channel_id: channel,
                path,
                caption,
            });
            app.set_status_text("Enviando arquivo…".into());
        });
    }

    // Microfone mudo
    {
        let weak = app.as_weak();
        let shared = state.clone();
        app.on_mute_toggle(move || {
            let Some(mut app) = weak.upgrade() else { return };
            let Ok(mut state) = shared.lock() else { return };
            state.self_muted = !state.self_muted;
            state.send(UiCommand::SetSelfState {
                muted: state.self_muted,
                deafened: state.self_deafened,
            });
            sync_selection(&app, &mut state);
        });
    }

    // Áudio ensurdecido
    {
        let weak = app.as_weak();
        let shared = state.clone();
        app.on_deafen_toggle(move || {
            let Some(mut app) = weak.upgrade() else { return };
            let Ok(mut state) = shared.lock() else { return };
            state.self_deafened = !state.self_deafened;
            state.send(UiCommand::SetSelfState {
                muted: state.self_muted,
                deafened: state.self_deafened,
            });
            sync_selection(&app, &mut state);
        });
    }

    // Sair do canal de voz
    {
        let weak = app.as_weak();
        let shared = state.clone();
        app.on_leave_voice(move || {
            let Some(mut app) = weak.upgrade() else { return };
            let Ok(mut state) = shared.lock() else { return };
            if let Some(guild) = state.voice_guild_id.clone() {
                state.send(UiCommand::LeaveVoice { guild_id: guild });
            }
        });
    }

    // Abrir configurações de voz
    {
        let weak = app.as_weak();
        let shared = state.clone();
        app.on_open_settings(move || {
            let Some(mut app) = weak.upgrade() else { return };
            let Ok(mut state) = shared.lock() else { return };
            let devices = audio::list_devices();
            app.set_input_devices(ModelRc::from(Rc::new(VecModel::from(
                devices.inputs.iter().map(|name| name.clone().into()).collect::<Vec<SharedString>>(),
            ))));
            app.set_output_devices(ModelRc::from(Rc::new(VecModel::from(
                devices.outputs.iter().map(|name| name.clone().into()).collect::<Vec<SharedString>>(),
            ))));
            app.set_input_device(
                state
                    .config
                    .input_device
                    .clone()
                    .unwrap_or_else(|| "Padrão do sistema".to_owned())
                    .into(),
            );
            app.set_output_device(
                state
                    .config
                    .output_device
                    .clone()
                    .unwrap_or_else(|| "Padrão do sistema".to_owned())
                    .into(),
            );
            if let Some(user) = state.user.clone() {
                app.set_bot_name_input(user.username.clone().into());
            }
            app.set_settings_open(true);
        });
    }

    // Trocar foto do bot
    {
        let weak = app.as_weak();
        let shared = state.clone();
        app.on_edit_avatar(move || {
            let Some(mut app) = weak.upgrade() else { return };
            let Ok(mut state) = shared.lock() else { return };
            let Some(token) = state.token() else { return };
            let Some(path) = rfd::FileDialog::new()
                .set_title("Escolher a nova foto do bot")
                .add_filter("Imagens", &["png", "jpg", "jpeg", "gif", "webp"])
                .pick_file()
            else {
                return;
            };
            state.send(UiCommand::UpdateAvatar { token, path });
            app.set_status_text("Enviando a nova foto do bot…".into());
        });
    }

    // Trocar banner do bot
    {
        let weak = app.as_weak();
        let shared = state.clone();
        app.on_edit_banner(move || {
            let Some(mut app) = weak.upgrade() else { return };
            let Ok(mut state) = shared.lock() else { return };
            let Some(token) = state.token() else { return };
            let Some(path) = rfd::FileDialog::new()
                .set_title("Escolher o novo banner do bot")
                .add_filter("Imagens", &["png", "jpg", "jpeg", "gif", "webp"])
                .pick_file()
            else {
                return;
            };
            state.send(UiCommand::UpdateBanner { token, path });
            app.set_status_text("Enviando o novo banner do bot…".into());
        });
    }

    // Trocar nome do bot
    {
        let weak = app.as_weak();
        let shared = state.clone();
        app.on_save_bot_name(move |name| {
            let Some(mut app) = weak.upgrade() else { return };
            let Ok(mut state) = shared.lock() else { return };
            let name = name.trim().to_owned();
            let length = name.chars().count();
            if !(2..=32).contains(&length) {
                app.set_status_text("O nome do bot precisa ter entre 2 e 32 caracteres.".into());
                return;
            }
            let Some(token) = state.token() else { return };
            state.send(UiCommand::UpdateName { token, name });
            app.set_status_text("Salvando o novo nome do bot…".into());
        });
    }

    // Fechar configurações
    {
        let weak = app.as_weak();
        let shared = state.clone();
        app.on_settings_close(move || {
            if let Some(app) = weak.upgrade() {
                app.set_settings_open(false);
            }
        });
    }

    // Escolher microfone
    {
        let weak = app.as_weak();
        let shared = state.clone();
        app.on_pick_input_device(move |name| {
            let Some(mut app) = weak.upgrade() else { return };
            let Ok(mut state) = shared.lock() else { return };
            let name = name.to_string();
            state.config.input_device = (name != "Padrão do sistema").then_some(name.clone());
            config::save(&state.config);
            app.set_input_device(name.into());
            app.set_status_text("Microfone salvo. Entra em vigor na próxima conexão de voz.".into());
        });
    }

    // Escolher saída de áudio
    {
        let weak = app.as_weak();
        let shared = state.clone();
        app.on_pick_output_device(move |name| {
            let Some(mut app) = weak.upgrade() else { return };
            let Ok(mut state) = shared.lock() else { return };
            let name = name.to_string();
            state.config.output_device = (name != "Padrão do sistema").then_some(name.clone());
            config::save(&state.config);
            app.set_output_device(name.into());
            app.set_status_text("Saída de áudio salva. Entra em vigor na próxima conexão de voz.".into());
        });
    }
}

