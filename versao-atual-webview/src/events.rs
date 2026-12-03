//! Tipos trocados entre a interface web e as tarefas assíncronas (Gateway, REST, voz).
//! A interface envia [`UiCommand`] para o worker e recebe [`UiEvent`] como JSON.

use std::path::PathBuf;

use serde::Serialize;

use crate::admin::{AdminAction, BanEntry, GuildAccess};
use crate::gateway::GatewayPhase;
use crate::models::{Channel, DiscordMessage, DiscordUser, DmChannel, Guild, Member, Role};

/// Comandos que a interface pede para o worker executar.
#[derive(Debug)]
pub enum UiCommand {
    Connect { token: String, remember: bool },
    LoadChannels { token: String, guild_id: String },
    /// `before` carrega uma página mais antiga do histórico (paginação).
    LoadMessages { token: String, channel_id: String, before: Option<String> },
    SendMessage { token: String, channel_id: String, content: String },
    UploadFile { token: String, channel_id: String, path: PathBuf, caption: String },
    UpdateAvatar { token: String, path: PathBuf },
    UpdateBanner { token: String, path: PathBuf },
    UpdateName { token: String, name: String },
    LoadRoles { token: String, guild_id: String },
    LoadStickerPacks { token: String },
    LoadGuildStickers { token: String, guild_id: String },
    /// Emojis personalizados do servidor (aba Emoji do seletor).
    LoadGuildEmojis { token: String, guild_id: String },
    SearchGifs { token: String, query: String },
    TrendingGifs { token: String },
    SendSticker { token: String, channel_id: String, sticker_id: String },
    SendGif { token: String, channel_id: String, gif_url: String },
    JoinVoice { guild_id: String, channel_id: String, input_device: Option<String>, output_device: Option<String> },
    LeaveVoice { guild_id: String },
    SetSelfState { muted: bool, deafened: bool },
    /// Muda o status do bot: online, idle (ausente), dnd (não perturbe) ou invisible.
    SetPresence { status: String },
    LoadDms { token: String },
    OpenDm { token: String, recipient_id: String },
    /// Perfil completo de um usuário (avatar, banner, nome global).
    FetchProfile { token: String, user_id: String, guild_id: Option<String> },
    /// Busca molduras e placas de identificação de vários usuários, usando o
    /// membro do servidor (um por vez, com pausa).
    FetchCosmetics { token: String, guild_id: String, user_ids: Vec<String> },
    /// Quais permissões o bot tem neste servidor (define as abas da configuração).
    LoadAccess { token: String, guild_id: String },
    /// Ação de administração do servidor (canais, cargos, membros, banimentos).
    Admin { token: String, guild_id: String, action: AdminAction },
    /// Troca o ícone do servidor por uma imagem escolhida no computador.
    GuildIcon { token: String, guild_id: String, path: PathBuf },
    /// Categorias de sons do Myinstants (painel do soundboard).
    LoadSoundboard,
    /// Sons de uma categoria do Myinstants (`category` é o slug do endereço).
    LoadSounds { category: String },
    /// Busca de sons no Myinstants.
    SearchSounds { query: String },
    /// Baixa, decodifica e injeta um som no fluxo do microfone da call.
    PlaySound { url: String, name: String },
}

/// Bio e relações públicas de um perfil. Alguns campos só existem para contas
/// de usuário (o endpoint de perfil completo recusa tokens de bot).
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct ProfileDetails {
    pub bio: Option<String>,
    pub pronouns: Option<String>,
    pub mutual_guilds: Vec<ProfileMutualGuild>,
}

/// Servidor em comum entre o perfil e a conta que consulta.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct ProfileMutualGuild {
    pub id: String,
    pub nick: Option<String>,
}

/// Eventos que o worker entrega de volta para a interface. Vão para o JavaScript
/// como `{"kind": "...", "data": ...}`, com os campos em camelCase.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", content = "data", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum UiEvent {
    Connected(DiscordUser),
    ConnectionFailed(String),
    TokenSaved(bool),
    TokenStorageError(String),
    GatewayPhase(GatewayPhase),
    GatewayOffline(String),
    GatewayStatus(String),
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
    /// Mensagem que o próprio bot enviou (o Gateway não ecoa as próprias mensagens).
    MessageSent(DiscordMessage),
    ProfileLoaded { user: DiscordUser },
    /// Bio/pronomes e servidores em comum. O endpoint de perfil completo é
    /// restrito a contas de usuário; quando falhar, nada é enviado.
    ProfileDetailsLoaded { user_id: String, details: ProfileDetails },
    /// Moldura/placa/efeito de um membro, lidos do objeto do membro no servidor.
    CosmeticsLoaded {
        user_id: String,
        avatar_decoration_data: Option<serde_json::Value>,
        collectibles: Option<serde_json::Value>,
        profile_effect: Option<serde_json::Value>,
        /// Produto colecionável (`/collectibles-products/{sku}`) com as camadas do efeito.
        profile_effect_product: Option<serde_json::Value>,
        /// Produto colecionável com as camadas da moldura nova.
        profile_frame_product: Option<serde_json::Value>,
    },
    ProfileUpdated { user: DiscordUser, is_banner: bool },
    VoiceStatus { channel_id: Option<String>, connected: bool, text: String },
    /// Status de presença confirmado pelo Gateway (também usado na reconexão).
    PresenceChanged { status: String },
    VoiceStateChanged { user_id: String, channel_id: Option<String>, name: Option<String> },
    RolesLoaded { guild_id: String, roles: Vec<Role> },
    MembersChunk { guild_id: String, members: Vec<Member>, presences: Vec<(String, String)> },
    MemberUpsert { guild_id: String, member: Member },
    MemberRemoved { guild_id: String, user_id: String },
    PresenceUpdate { guild_id: String, user_id: String, status: String },
    /// Status personalizado (atividade do tipo 4) confirmado pelo Gateway.
    CustomStatusChanged { guild_id: String, user_id: String, text: Option<String> },
    DmsLoaded(Vec<DmChannel>),
    DmOpened(DmChannel),
    GuildAccess { guild_id: String, access: GuildAccess },
    /// Ação concluída com sucesso; a interface recarrega canais, cargos e permissões.
    AdminDone { guild_id: String, message: String },
    GuildBans { guild_id: String, bans: Vec<BanEntry> },
    StickerPacksLoaded(Vec<crate::models::StickerPack>),
    GuildStickersLoaded { guild_id: String, stickers: Vec<crate::models::StickerItem> },
    /// GIFs de uma busca (`Some(query)`) ou em alta (`None`).
    GifsLoaded { query: Option<String>, gifs: Vec<crate::models::GifResult> },
    GuildEmojisLoaded { guild_id: String, emojis: Vec<crate::models::GuildEmoji> },
    /// Categorias de sons do Myinstants para o painel do soundboard.
    SoundboardCategories(Vec<crate::soundboard::SoundCategory>),
    /// Sons de uma categoria (`source` é o título da lista na interface).
    SoundsLoaded { source: String, sounds: Vec<crate::soundboard::SoundboardSound> },
    /// Som aceito e enfileirado no microfone da call.
    SoundQueued { name: String, seconds: f32 },
    Error(String),
}

#[cfg(test)]
mod tests {
    use super::UiEvent;
    use crate::gateway::GatewayPhase;
    use crate::models::{Channel, DiscordMessage, Member};
    use serde_json::{json, Value};

    fn as_json(event: UiEvent) -> Value {
        serde_json::to_value(event).expect("evento deve virar JSON")
    }

    /// A interface (ui/web/app.js) lê exatamente estes nomes de campo.
    #[test]
    fn events_use_the_names_the_page_reads() {
        let channel = Channel { id: "1".into(), name: "geral".into(), kind: 0, parent_id: Some("9".into()), position: 2 };
        let json = as_json(UiEvent::ChannelsLoaded(vec![channel]));
        assert_eq!(json["kind"], "channelsLoaded");
        assert_eq!(json["data"][0]["parentId"], "9");
        assert_eq!(json["data"][0]["type"], 0);

        let message = DiscordMessage { id: "5".into(), channel_id: "1".into(), ..Default::default() };
        let json = as_json(UiEvent::MessageCreated(message));
        assert_eq!(json["kind"], "messageCreated");
        assert_eq!(json["data"]["channelId"], "1");
        assert!(json["data"]["guildId"].is_null());

        let member = Member { user_id: "7".into(), name: "Ana".into(), roles: vec!["r".into()], ..Default::default() };
        let json = as_json(UiEvent::MembersChunk { guild_id: "g".into(), members: vec![member], presences: vec![("7".into(), "online".into())] });
        assert_eq!(json["data"]["guildId"], "g");
        assert_eq!(json["data"]["members"][0]["userId"], "7");
        assert_eq!(json["data"]["presences"][0][1], "online");

        let json = as_json(UiEvent::GatewayPhase(GatewayPhase::Online { message_content: true }));
        assert_eq!(json["data"]["online"]["messageContent"], true);
        let json = as_json(UiEvent::GatewayPhase(GatewayPhase::Connecting));
        assert_eq!(json, json!({ "kind": "gatewayPhase", "data": "connecting" }));

        let json = as_json(UiEvent::VoiceStatus { channel_id: Some("c".into()), connected: true, text: "ok".into() });
        assert_eq!(json["data"]["channelId"], "c");
        assert_eq!(json["data"]["connected"], true);

        let json = as_json(UiEvent::CustomStatusChanged {
            guild_id: "g".into(),
            user_id: "7".into(),
            text: Some("ouvindo música".into()),
        });
        assert_eq!(json["kind"], "customStatusChanged");
        assert_eq!(json["data"]["userId"], "7");
        assert_eq!(json["data"]["text"], "ouvindo música");

        let json = as_json(UiEvent::SoundsLoaded {
            source: "Games".into(),
            sounds: vec![crate::soundboard::SoundboardSound {
                name: "Risada".into(),
                url: "https://www.myinstants.com/media/sounds/risada.mp3".into(),
            }],
        });
        assert_eq!(json["kind"], "soundsLoaded");
        assert_eq!(json["data"]["source"], "Games");
        assert_eq!(json["data"]["sounds"][0]["name"], "Risada");
        assert_eq!(json["data"]["sounds"][0]["url"], "https://www.myinstants.com/media/sounds/risada.mp3");

        let json = as_json(UiEvent::SoundQueued { name: "Risada".into(), seconds: 1.5 });
        assert_eq!(json["kind"], "soundQueued");
        assert_eq!(json["data"]["name"], "Risada");
        assert_eq!(json["data"]["seconds"], 1.5);
    }
}
