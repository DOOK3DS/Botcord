//! Tipos trocados entre a interface e as tarefas assíncronas (Gateway, REST, voz).
//! A interface envia [`UiCommand`] para o worker e consome [`UiEvent`].

use std::path::PathBuf;

use crate::gateway::GatewayPhase;
use crate::models::{Channel, DiscordMessage, DiscordUser, DmChannel, Guild, Member, Role};

/// Comandos que a interface pede para o worker executar.
#[derive(Debug)]
pub enum UiCommand {
    Connect { token: String, remember: bool },
    Disconnect,
    LoadChannels { token: String, guild_id: String },
    /// `before` carrega uma página mais antiga do histórico (paginação).
    LoadMessages { token: String, channel_id: String, before: Option<String> },
    SendMessage { token: String, channel_id: String, content: String },
    UploadFile { token: String, channel_id: String, path: PathBuf, caption: String },
    UpdateAvatar { token: String, path: PathBuf },
    UpdateBanner { token: String, path: PathBuf },
    UpdateName { token: String, name: String },
    FetchImage { key: String, url: String },
    LoadRoles { token: String, guild_id: String },
    JoinVoice { guild_id: String, channel_id: String, input_device: Option<String>, output_device: Option<String> },
    LeaveVoice { guild_id: String },
    SetSelfState { muted: bool, deafened: bool },
    LoadDms { token: String },
    OpenDm { token: String, recipient_id: String },
    /// Perfil completo de um usuário (avatar, banner, nome global).
    FetchProfile { token: String, user_id: String },
}

/// Eventos que o worker entrega de volta para a interface.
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
    /// Primeira página do histórico de um canal.
    MessagesLoaded(Vec<DiscordMessage>),
    /// Página mais antiga pedida pelo botão "Carregar mensagens anteriores".
    OlderMessagesLoaded(Vec<DiscordMessage>),
    /// Mensagem nova de outra pessoa, chegada pelo Gateway.
    MessageCreated(DiscordMessage),
    /// Mensagem que o próprio bot enviou (o Gateway não ecoa as próprias
    /// mensagens, então a interface anexa a partir da resposta do REST).
    MessageSent(DiscordMessage),
    ProfileLoaded { user: DiscordUser },
    ProfileUpdated { user: DiscordUser, is_banner: bool },
    GatewayStatus(String),
    ImageLoaded { key: String, width: usize, height: usize, rgba: Vec<u8> },
    ImageFailed(String),
    VoiceStatus { channel_id: Option<String>, connected: bool, text: String },
    VoiceStateChanged { user_id: String, channel_id: Option<String>, name: Option<String> },
    RolesLoaded { guild_id: String, roles: Vec<Role> },
    MembersChunk { guild_id: String, members: Vec<Member>, presences: Vec<(String, String)> },
    MemberUpsert { guild_id: String, member: Member },
    MemberRemoved { guild_id: String, user_id: String },
    PresenceUpdate { guild_id: String, user_id: String, status: String },
    DmsLoaded(Vec<DmChannel>),
    DmOpened(DmChannel),
    Error(String),
}
