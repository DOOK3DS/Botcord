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
    LoadGuildStickers { token: String, guild_id: String },
    LoadGuildEmojis { token: String, guild_id: String },
    SendSticker { token: String, channel_id: String, sticker_id: String, caption: String },
    /// Pesquisa GIFs no GIPHY usando a chave armazenada no Credential Manager.
    SearchGiphy { query: String },
    UploadFile { token: String, channel_id: String, path: PathBuf, caption: String },
    UpdateAvatar { token: String, path: PathBuf },
    UpdateBanner { token: String, path: PathBuf },
    UpdateName { token: String, name: String },
    LoadRoles { token: String, guild_id: String },
    JoinVoice {
        guild_id: String,
        channel_id: String,
        input_device: Option<String>,
        output_device: Option<String>,
        noise_suppression: bool,
        noise_cancellation: bool,
        echo_cancellation: bool,
        auto_gain_control: bool,
        dynamic_compression: bool,
        echo_delay_ms: u16,
    },
    LeaveVoice { guild_id: String },
    SetSelfState { muted: bool, deafened: bool },
    LoadDms { token: String },
    OpenDm { token: String, recipient_id: String },
    /// Perfil completo de um usuário (avatar, banner, nome global).
    FetchProfile { token: String, user_id: String },
    /// Quais permissões o bot tem neste servidor (define as abas da configuração).
    LoadAccess { token: String, guild_id: String },
    /// Ação de administração do servidor (canais, cargos, membros, banimentos).
    Admin { token: String, guild_id: String, action: AdminAction },
    /// Troca o ícone do servidor por uma imagem escolhida no computador.
    GuildIcon { token: String, guild_id: String, path: PathBuf },
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GiphyGif {
    pub id: String,
    pub title: String,
    /// URL direta a ser enviada na mensagem do Discord.
    pub url: String,
    /// URL menor para exibição na lista de seleção.
    pub preview_url: String,
}


#[derive(Clone, Copy, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceDiagnostics {
    pub input_rms_dbfs: f32,
    pub output_rms_dbfs: f32,
    /// Diferença RMS global entre entrada e saída; não representa SNR isoladamente.
    pub rms_reduction_db: f32,
    pub vad_probability: f32,
    pub processing_micros: u64,
    pub render_blocks: u64,
    pub render_queue_drops: u64,
    pub echo_return_loss_enhancement_db: Option<f32>,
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
    GuildStickersLoaded { guild_id: String, stickers: Vec<serde_json::Value> },
    GuildEmojisLoaded { guild_id: String, emojis: Vec<serde_json::Value> },
    GiphyResults(Vec<GiphyGif>),
    /// Primeira página do histórico, identificada para descartar respostas atrasadas de outro canal.
    MessagesLoaded { channel_id: String, messages: Vec<DiscordMessage> },
    /// Página mais antiga pedida pelo botão "Carregar mensagens anteriores".
    OlderMessagesLoaded { channel_id: String, messages: Vec<DiscordMessage> },
    /// Mensagem nova de outra pessoa, chegada pelo Gateway.
    MessageCreated(DiscordMessage),
    /// Mensagem que o próprio bot enviou (o Gateway não ecoa as próprias mensagens).
    MessageSent(DiscordMessage),
    ProfileLoaded { user: DiscordUser },
    ProfileUpdated { user: DiscordUser, is_banner: bool },
    VoiceStatus { channel_id: Option<String>, connected: bool, text: String },
    /// Diagnóstico em tempo real enviado pelo pipeline local, sem dados privados.
    VoiceDiagnostics(VoiceDiagnostics),
    VoiceStateChanged { user_id: String, channel_id: Option<String>, name: Option<String> },
    RolesLoaded { guild_id: String, roles: Vec<Role> },
    MembersChunk { guild_id: String, members: Vec<Member>, presences: Vec<(String, String)> },
    MemberUpsert { guild_id: String, member: Member },
    MemberRemoved { guild_id: String, user_id: String },
    PresenceUpdate { guild_id: String, user_id: String, status: String },
    DmsLoaded(Vec<DmChannel>),
    DmOpened(DmChannel),
    GuildAccess { guild_id: String, access: GuildAccess },
    /// Ação concluída com sucesso; a interface recarrega canais, cargos e permissões.
    AdminDone { guild_id: String, message: String },
    GuildBans { guild_id: String, bans: Vec<BanEntry> },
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

        let loaded = as_json(UiEvent::MessagesLoaded {
            channel_id: "1".into(),
            messages: vec![DiscordMessage { id: "6".into(), channel_id: "1".into(), ..Default::default() }],
        });
        assert_eq!(loaded["kind"], "messagesLoaded");
        assert_eq!(loaded["data"]["channelId"], "1");
        assert_eq!(loaded["data"]["messages"][0]["id"], "6");

        let older = as_json(UiEvent::OlderMessagesLoaded { channel_id: "1".into(), messages: vec![] });
        assert_eq!(older["kind"], "olderMessagesLoaded");
        assert_eq!(older["data"]["channelId"], "1");

        let member = Member { user_id: "7".into(), name: "Ana".into(), roles: vec!["r".into()], ..Default::default() };
        let json = as_json(UiEvent::MembersChunk { guild_id: "g".into(), members: vec![member], presences: vec![("7".into(), "online".into())] });
        assert_eq!(json["data"]["guildId"], "g");
        assert_eq!(json["data"]["members"][0]["userId"], "7");
        assert_eq!(json["data"]["presences"][0][1], "online");

        let stickers = as_json(UiEvent::GuildStickersLoaded {
            guild_id: "g".into(),
            stickers: vec![json!({ "id": "s", "name": "Joinha", "format_type": 2 })],
        });
        assert_eq!(stickers["kind"], "guildStickersLoaded");
        assert_eq!(stickers["data"]["guildId"], "g");
        assert_eq!(stickers["data"]["stickers"][0]["format_type"], 2);

        let emojis = as_json(UiEvent::GuildEmojisLoaded {
            guild_id: "g".into(),
            emojis: vec![json!({ "id": "e", "name": "ola", "animated": true })],
        });
        assert_eq!(emojis["kind"], "guildEmojisLoaded");
        assert_eq!(emojis["data"]["guildId"], "g");
        assert_eq!(emojis["data"]["emojis"][0]["name"], "ola");

        let json = as_json(UiEvent::GatewayPhase(GatewayPhase::Online { message_content: true }));
        assert_eq!(json["data"]["online"]["messageContent"], true);
        let json = as_json(UiEvent::GatewayPhase(GatewayPhase::Connecting));
        assert_eq!(json, json!({ "kind": "gatewayPhase", "data": "connecting" }));

        let json = as_json(UiEvent::VoiceStatus { channel_id: Some("c".into()), connected: true, text: "ok".into() });
        assert_eq!(json["data"]["channelId"], "c");
        assert_eq!(json["data"]["connected"], true);

        let metrics = as_json(UiEvent::VoiceDiagnostics(super::VoiceDiagnostics {
            input_rms_dbfs: -24.0,
            output_rms_dbfs: -34.0,
            rms_reduction_db: 10.0,
            vad_probability: 0.7,
            processing_micros: 120,
            ..Default::default()
        }));
        assert_eq!(metrics["kind"], "voiceDiagnostics");
        assert_eq!(metrics["data"]["rmsReductionDb"], 10.0);
        assert_eq!(metrics["data"]["processingMicros"], 120);
    }
}
