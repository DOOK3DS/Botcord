use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct DiscordUser {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub username: String,
    pub global_name: Option<String>,
    pub avatar: Option<String>,
    pub banner: Option<String>,
    /// Moldura do avatar (JSON do Discord com `asset`).
    #[serde(default)]
    pub avatar_decoration_data: Option<serde_json::Value>,
    /// Itens colecionáveis, como a placa de identificação (`nameplate`).
    #[serde(default)]
    pub collectibles: Option<serde_json::Value>,
    /// Efeito de perfil (`{ id }`), disponível no objeto do usuário.
    #[serde(default)]
    pub profile_effect: Option<serde_json::Value>,
    #[serde(default)]
    #[allow(dead_code)]
    pub bot: bool,
}

impl DiscordUser {
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Guild {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub icon: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Channel {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(rename = "type", default)]
    pub kind: u64,
    pub parent_id: Option<String>,
    #[serde(default)]
    pub position: i64,
}

impl Channel {
    /// 0 = texto; 5 = anúncios.
    pub fn is_text_channel(&self) -> bool {
        matches!(self.kind, 0 | 5)
    }

    /// 2 = voz; 13 = palco.
    pub fn is_voice_channel(&self) -> bool {
        matches!(self.kind, 2 | 13)
    }

    /// 4 = categoria (agrupa os canais, não recebe mensagens).
    pub fn is_category(&self) -> bool {
        self.kind == 4
    }

    pub fn is_displayable(&self) -> bool {
        self.is_text_channel() || self.is_voice_channel()
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Role {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// Cor RGB em inteiro; 0 significa sem cor própria.
    #[serde(default)]
    pub color: u32,
    #[serde(default)]
    pub position: i64,
    #[serde(default)]
    pub managed: bool,
    /// Cargo exibido separado na lista de membros.
    #[serde(default)]
    pub hoist: bool,
    /// Bits de permissão do cargo, como texto (o Discord envia u64 como string).
    #[serde(default)]
    pub permissions: String,
}

impl Role {
}

/// Membro de um servidor, com o status de presença quando disponível.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Member {
    pub user_id: String,
    pub name: String,
    /// Hash do avatar no CDN do Discord; sem ele o app mostra iniciais.
    pub avatar: Option<String>,
    pub roles: Vec<String>,
    #[allow(dead_code)]
    pub bot: bool,
    /// online, idle, dnd, offline ou invisible.
    #[allow(dead_code)]
    pub status: String,
    /// Moldura do avatar (JSON do Discord com `asset`).
    #[serde(default)]
    pub avatar_decoration_data: Option<serde_json::Value>,
    /// Itens colecionáveis, como a placa de identificação (`nameplate`).
    #[serde(default)]
    pub collectibles: Option<serde_json::Value>,
    /// Efeito de perfil (JSON do Discord com `id`/`sku_id`).
    #[serde(default)]
    pub profile_effect: Option<serde_json::Value>,
    /// Bio específica do servidor (vem no objeto do membro, quando definida).
    #[serde(default)]
    pub bio: Option<String>,
}

impl Member {
}



/// Canal de mensagem direta: tipo 1 (com uma pessoa) ou tipo 3 (grupo).
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct DmChannel {
    #[serde(default)]
    pub id: String,
    #[serde(rename = "type", default)]
    pub kind: u64,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub last_message_id: Option<String>,
    #[serde(default)]
    pub recipients: Vec<MessageAuthor>,
}

impl DmChannel {

}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Attachment {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub filename: String,
    #[serde(default)]
    pub url: String,
    pub content_type: Option<String>,
    pub size: Option<u64>,
    /// Flags do anexo (ex.: 4 = animado).
    #[serde(default)]
    pub flags: u64,
    /// Duração em segundos (áudio e vídeo).
    #[serde(default)]
    pub duration_secs: Option<f64>,
    /// Forma de onda da mensagem de voz, em base64 (1 byte por amostra).
    #[serde(default)]
    pub waveform: Option<String>,
    #[serde(default)]
    pub width: Option<u64>,
    #[serde(default)]
    pub height: Option<u64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct MessageAuthor {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub username: String,
    pub global_name: Option<String>,
    /// Hash do avatar no CDN do Discord.
    #[serde(default)]
    pub avatar: Option<String>,
    /// Moldura do avatar (JSON do Discord com `asset`).
    #[serde(default)]
    pub avatar_decoration_data: Option<serde_json::Value>,
    /// Itens colecionáveis, como a placa de identificação (`nameplate`).
    #[serde(default)]
    pub collectibles: Option<serde_json::Value>,
    /// Efeito de perfil (JSON do Discord com `id`/`sku_id`).
    #[serde(default)]
    pub profile_effect: Option<serde_json::Value>,
    #[serde(default)]
    pub bot: bool,
}


#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct StickerItem {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub format_type: u64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct DiscordMessage {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub channel_id: String,
    pub guild_id: Option<String>,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub timestamp: String,
    #[serde(default)]
    pub author: MessageAuthor,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    #[serde(rename = "type", default)]
    pub kind: u64,
    #[serde(default)]
    pub flags: u64,
    #[serde(default)]
    pub embeds: Vec<serde_json::Value>,
    #[serde(default)]
    pub sticker_items: Vec<StickerItem>,
    #[serde(default)]
    pub webhook_id: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct StickerPack {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub stickers: Vec<StickerItem>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct GifResult {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub src: String,
    #[serde(default)]
    pub width: u64,
    #[serde(default)]
    pub height: u64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct GuildEmoji {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub animated: bool,
}


#[cfg(test)]
mod message_tests {
    use super::DiscordMessage;

    /// Mensagem como o Gateway manda: webhook com embed, figurinha, GIF e áudio de voz.
    #[test]
    fn parses_media_webhook_and_system_messages() {
        let webhook: DiscordMessage = serde_json::from_str(r#"{
            "id": "1", "channel_id": "2", "guild_id": "3", "content": "",
            "timestamp": "2026-11-28T00:00:00+00:00",
            "author": {"id": "9", "username": "Lorita", "avatar": null, "bot": true},
            "type": 0, "flags": 0, "webhook_id": "77",
            "embeds": [{"type": "rich", "title": "Bem-vindo", "color": 5793266,
                        "fields": [{"name": "Membros", "value": "10", "inline": true}]}],
            "sticker_items": [{"id": "55", "name": "oi", "format_type": 4}],
            "attachments": []
        }"#).expect("mensagem de webhook deve ser lida");
        assert_eq!(webhook.webhook_id.as_deref(), Some("77"));
        assert_eq!(webhook.embeds.len(), 1);
        assert_eq!(webhook.sticker_items[0].format_type, 4);

        let voice: DiscordMessage = serde_json::from_str(r#"{
            "id": "1", "channel_id": "2", "content": "", "timestamp": "t",
            "author": {"id": "9", "username": "x"}, "flags": 8192,
            "attachments": [{"id": "5", "filename": "voice-message.ogg", "url": "u",
                             "content_type": "audio/ogg", "size": 100,
                             "duration_secs": 12.5, "waveform": "AAE="}]
        }"#).expect("mensagem de voz deve ser lida");
        assert_eq!(voice.flags & 8192, 8192);
        assert_eq!(voice.attachments[0].duration_secs, Some(12.5));

        let join: DiscordMessage = serde_json::from_str(r#"{
            "id": "1", "channel_id": "2", "content": "", "timestamp": "t",
            "author": {"id": "9", "username": "x"}, "type": 7
        }"#).expect("mensagem de entrada deve ser lida");
        assert_eq!(join.kind, 7);

        let json = serde_json::to_value(&webhook).unwrap();
        assert_eq!(json["webhookId"], "77");
        assert_eq!(json["stickerItems"][0]["name"], "oi");
        assert_eq!(json["type"], 0);
    }
}
