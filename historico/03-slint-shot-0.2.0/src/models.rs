use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct DiscordUser {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub username: String,
    pub global_name: Option<String>,
    pub avatar: Option<String>,
    pub banner: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    pub bot: bool,
}

impl DiscordUser {
    pub fn display_name(&self) -> &str {
        self.global_name
            .as_deref()
            .filter(|name| !name.is_empty())
            .unwrap_or(&self.username)
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Guild {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub icon: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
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
}

impl Role {
    /// O cargo @everyone tem o mesmo id do servidor.
    pub fn is_everyone(&self, guild_id: &str) -> bool {
        self.id == guild_id
    }
}

/// Membro de um servidor, com o status de presença quando disponível.
#[derive(Clone, Debug, Default)]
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
}

impl Member {
}

/// URL pública do avatar de um usuário no CDN do Discord.
pub fn avatar_url(user_id: &str, hash: &str, size: u32) -> String {
    format!("https://cdn.discordapp.com/avatars/{user_id}/{hash}.png?size={size}")
}

/// URL pública do banner de um usuário no CDN do Discord.
pub fn banner_url(user_id: &str, hash: &str, size: u32) -> String {
    format!("https://cdn.discordapp.com/banners/{user_id}/{hash}.png?size={size}")
}

/// Canal de mensagem direta: tipo 1 (com uma pessoa) ou tipo 3 (grupo).
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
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
    pub fn is_group(&self) -> bool {
        self.kind == 3
    }

    /// Nome exibido: o do grupo, ou os participantes separados por vírgula.
    pub fn display_name(&self) -> String {
        if let Some(name) = self.name.as_deref().filter(|name| !name.is_empty()) {
            return name.to_owned();
        }
        let names: Vec<&str> = self.recipients.iter().map(|user| user.display_name()).collect();
        if names.is_empty() {
            "Conversa vazia".to_owned()
        } else {
            names.join(", ")
        }
    }
}

/// Uma categoria e os canais dela, na mesma ordem do servidor. `category` é `None`
/// para os canais que ficam fora de qualquer categoria (aparecem primeiro).
#[derive(Clone, Debug, Default)]
pub struct ChannelSection {
    pub category: Option<Channel>,
    pub channels: Vec<Channel>,
}

fn by_position(a: &Channel, b: &Channel) -> std::cmp::Ordering {
    a.position.cmp(&b.position).then_with(|| a.id.cmp(&b.id))
}

/// Organiza os canais como o Discord mostra: primeiro os canais sem categoria, depois
/// cada categoria (por posição) com os próprios canais (por posição). Canais cuja
/// categoria não veio na lista também ficam no bloco sem categoria.
pub fn build_sections(channels: &[Channel]) -> Vec<ChannelSection> {
    let mut categories: Vec<Channel> = channels.iter().filter(|c| c.is_category()).cloned().collect();
    categories.sort_by(by_position);
    let category_ids: std::collections::HashSet<&str> = categories.iter().map(|c| c.id.as_str()).collect();

    let mut sections = Vec::new();

    let mut loose: Vec<Channel> = channels
        .iter()
        .filter(|c| c.is_displayable())
        .filter(|c| c.parent_id.as_deref().map_or(true, |parent| !category_ids.contains(parent)))
        .cloned()
        .collect();
    loose.sort_by(by_position);
    if !loose.is_empty() {
        sections.push(ChannelSection { category: None, channels: loose });
    }

    for category in categories {
        let mut children: Vec<Channel> = channels
            .iter()
            .filter(|c| c.is_displayable() && c.parent_id.as_deref() == Some(category.id.as_str()))
            .cloned()
            .collect();
        children.sort_by(by_position);
        sections.push(ChannelSection { category: Some(category), channels: children });
    }

    sections
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(id: &str, kind: u64, parent: Option<&str>, position: i64) -> Channel {
        Channel {
            id: id.to_owned(),
            name: id.to_owned(),
            kind,
            parent_id: parent.map(str::to_owned),
            position,
        }
    }

    #[test]
    fn orders_by_discord_position_not_by_name() {
        let channels = vec![
            channel("cat-b", 4, None, 1),
            channel("zeta", 0, Some("cat-a"), 5),
            channel("alpha", 0, Some("cat-a"), 2),
            channel("cat-a", 4, None, 0),
            channel("voz", 2, Some("cat-b"), 0),
            channel("geral", 0, None, 0),
        ];
        let sections = build_sections(&channels);
        assert_eq!(sections.len(), 3);
        assert!(sections[0].category.is_none());
        assert_eq!(sections[0].channels[0].id, "geral");
        assert_eq!(sections[1].category.as_ref().unwrap().id, "cat-a");
        let a: Vec<&str> = sections[1].channels.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(a, ["alpha", "zeta"]);
        assert_eq!(sections[2].category.as_ref().unwrap().id, "cat-b");
        assert!(sections[2].channels[0].is_voice_channel());
    }

    #[test]
    fn orphan_channels_stay_visible() {
        let channels = vec![channel("perdido", 0, Some("categoria-inexistente"), 0)];
        let sections = build_sections(&channels);
        assert_eq!(sections.len(), 1);
        assert!(sections[0].category.is_none());
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Attachment {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub filename: String,
    #[serde(default)]
    pub url: String,
    pub content_type: Option<String>,
    pub size: Option<u64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct MessageAuthor {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub username: String,
    pub global_name: Option<String>,
    /// Hash do avatar no CDN do Discord.
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub bot: bool,
}

impl MessageAuthor {
    pub fn display_name(&self) -> &str {
        self.global_name
            .as_deref()
            .filter(|name| !name.is_empty())
            .unwrap_or(&self.username)
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct DiscordMessage {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub channel_id: String,
    /// Ausente em mensagens diretas — é assim que o app distingue DMs de canais.
    pub guild_id: Option<String>,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub timestamp: String,
    #[serde(default)]
    pub author: MessageAuthor,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
}
