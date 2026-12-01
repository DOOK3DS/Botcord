//! Permissões do bot em cada servidor e ações de administração (servidor, canais,
//! cargos, membros e banimentos).
//!
//! O bot só age com as permissões que o próprio Discord concede a ele. A interface
//! esconde os controles que o bot não pode usar, mas cada ação continua sendo validada
//! pela API: se faltar permissão, o Discord responde com erro e o app mostra a mensagem.
//! Ações de moderação enviam `X-Audit-Log-Reason` para o registro de auditoria.

use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, Result};
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::discord::DiscordApi;
use crate::models::Role;

/// Bits de permissão do Discord usados pelo app (documentação de permissões da API v10).
pub const KICK_MEMBERS: u64 = 1 << 1;
pub const BAN_MEMBERS: u64 = 1 << 2;
pub const ADMINISTRATOR: u64 = 1 << 3;
pub const MANAGE_CHANNELS: u64 = 1 << 4;
pub const MANAGE_GUILD: u64 = 1 << 5;
pub const MANAGE_NICKNAMES: u64 = 1 << 27;
pub const MANAGE_ROLES: u64 = 1 << 28;
pub const MODERATE_MEMBERS: u64 = 1 << 40;

/// Limites da API: timeout máximo de 28 dias e apagar mensagens de até 7 dias.
const MAX_TIMEOUT_MINUTES: u64 = 28 * 24 * 60;
const MAX_DELETE_DAYS: u8 = 7;

/// O que o bot pode fazer no servidor. A interface usa estas flags para mostrar só
/// as abas e os botões permitidos.
#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GuildAccess {
    pub administrator: bool,
    pub manage_guild: bool,
    pub manage_channels: bool,
    pub manage_roles: bool,
    pub manage_nicknames: bool,
    pub kick_members: bool,
    pub ban_members: bool,
    pub moderate_members: bool,
}

impl GuildAccess {
    pub fn from_bits(bits: u64) -> Self {
        let has = |flag: u64| bits & (ADMINISTRATOR | flag) != 0;
        Self {
            administrator: bits & ADMINISTRATOR != 0,
            manage_guild: has(MANAGE_GUILD),
            manage_channels: has(MANAGE_CHANNELS),
            manage_roles: has(MANAGE_ROLES),
            manage_nicknames: has(MANAGE_NICKNAMES),
            kick_members: has(KICK_MEMBERS),
            ban_members: has(BAN_MEMBERS),
            moderate_members: has(MODERATE_MEMBERS),
        }
    }
}

/// Permissões efetivas do bot: o dono do servidor e quem tem ADMINISTRATOR recebem tudo.
/// Soma o `@everyone` (cargo com o mesmo id do servidor) e os cargos do bot. As
/// sobrescritas de permissão por canal não entram nesta conta.
pub fn effective_permissions(
    owner_id: &str,
    bot_id: &str,
    guild_id: &str,
    roles: &[Role],
    bot_roles: &[String],
) -> u64 {
    if owner_id == bot_id {
        return u64::MAX;
    }
    let bits_of = |role: &Role| role.permissions.parse::<u64>().unwrap_or(0);
    let mut bits = roles
        .iter()
        .filter(|role| role.id == guild_id)
        .fold(0, |acc, role| acc | bits_of(role));
    for role in roles.iter().filter(|role| bot_roles.contains(&role.id)) {
        bits |= bits_of(role);
    }
    if bits & ADMINISTRATOR != 0 {
        u64::MAX
    } else {
        bits
    }
}

/// Consulta o dono do servidor, os cargos e os cargos do próprio bot, e devolve o acesso.
pub async fn load_access(api: &DiscordApi, guild_id: &str) -> Result<GuildAccess> {
    let bot = api.current_user().await?;
    let guild: Value = api.get(&format!("/guilds/{guild_id}")).await?;
    let owner = guild["owner_id"].as_str().unwrap_or_default().to_owned();
    let roles = api.guild_roles(guild_id).await?;
    let member: Value = api.get(&format!("/guilds/{guild_id}/members/{}", bot.id)).await?;
    let bot_roles: Vec<String> = member["roles"]
        .as_array()
        .map(|items| items.iter().filter_map(|item| item.as_str().map(str::to_owned)).collect())
        .unwrap_or_default();
    let bits = effective_permissions(&owner, &bot.id, guild_id, &roles, &bot_roles);
    Ok(GuildAccess::from_bits(bits))
}

/// Ação pedida pela tela de configurações. Chega da interface como
/// `{"action": "kick", "userId": "...", ...}`.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum AdminAction {
    RenameGuild { name: String },
    CreateChannel { name: String, kind: u8, parent_id: Option<String> },
    EditChannel { channel_id: String, name: Option<String>, topic: Option<String> },
    DeleteChannel { channel_id: String },
    CreateRole { name: String },
    EditRole { role_id: String, name: Option<String>, color: Option<u32>, hoist: Option<bool> },
    DeleteRole { role_id: String },
    SetMemberRoles { user_id: String, roles: Vec<String> },
    SetNickname { user_id: String, nick: Option<String> },
    /// `minutes` vazio remove o castigo.
    Timeout { user_id: String, minutes: Option<u64> },
    Kick { user_id: String, reason: String },
    Ban { user_id: String, reason: String, delete_days: u8 },
    LoadBans,
    Unban { user_id: String },
}

/// Entrada da lista de banimentos enviada à interface.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BanEntry {
    pub user_id: String,
    pub name: String,
    pub reason: Option<String>,
}

/// Resultado de uma ação: uma mensagem curta ou a lista de banimentos.
pub enum AdminOutput {
    Done(String),
    Bans(Vec<BanEntry>),
}

/// Executa uma ação de administração no servidor.
pub async fn perform(api: &DiscordApi, guild_id: &str, action: AdminAction) -> Result<AdminOutput> {
    let done = |message: &str| Ok(AdminOutput::Done(message.to_owned()));
    match action {
        AdminAction::RenameGuild { name } => {
            api.request(Method::PATCH, &format!("/guilds/{guild_id}"), Some(json!({ "name": name })), None)
                .await?;
            done("Nome do servidor atualizado.")
        }
        AdminAction::CreateChannel { name, kind, parent_id } => {
            let body = json!({ "name": name, "type": kind, "parent_id": parent_id });
            api.request(Method::POST, &format!("/guilds/{guild_id}/channels"), Some(body), None).await?;
            done("Canal criado.")
        }
        AdminAction::EditChannel { channel_id, name, topic } => {
            let mut body = Map::new();
            if let Some(name) = name {
                body.insert("name".into(), json!(name));
            }
            if let Some(topic) = topic {
                body.insert("topic".into(), json!(topic));
            }
            api.request(Method::PATCH, &format!("/channels/{channel_id}"), Some(Value::Object(body)), None)
                .await?;
            done("Canal atualizado.")
        }
        AdminAction::DeleteChannel { channel_id } => {
            api.request(Method::DELETE, &format!("/channels/{channel_id}"), None, None).await?;
            done("Canal excluído.")
        }
        AdminAction::CreateRole { name } => {
            api.request(Method::POST, &format!("/guilds/{guild_id}/roles"), Some(json!({ "name": name })), None)
                .await?;
            done("Cargo criado.")
        }
        AdminAction::EditRole { role_id, name, color, hoist } => {
            let mut body = Map::new();
            if let Some(name) = name {
                body.insert("name".into(), json!(name));
            }
            if let Some(color) = color {
                body.insert("color".into(), json!(color));
            }
            if let Some(hoist) = hoist {
                body.insert("hoist".into(), json!(hoist));
            }
            let path = format!("/guilds/{guild_id}/roles/{role_id}");
            api.request(Method::PATCH, &path, Some(Value::Object(body)), None).await?;
            done("Cargo atualizado.")
        }
        AdminAction::DeleteRole { role_id } => {
            api.request(Method::DELETE, &format!("/guilds/{guild_id}/roles/{role_id}"), None, None).await?;
            done("Cargo excluído.")
        }
        AdminAction::SetMemberRoles { user_id, roles } => {
            let path = format!("/guilds/{guild_id}/members/{user_id}");
            api.request(Method::PATCH, &path, Some(json!({ "roles": roles })), None).await?;
            done("Cargos do membro atualizados.")
        }
        AdminAction::SetNickname { user_id, nick } => {
            let nick = nick.map(|nick| nick.trim().to_owned()).filter(|nick| !nick.is_empty());
            let path = format!("/guilds/{guild_id}/members/{user_id}");
            api.request(Method::PATCH, &path, Some(json!({ "nick": nick })), None).await?;
            done("Apelido atualizado.")
        }
        AdminAction::Timeout { user_id, minutes } => {
            let until = match minutes {
                Some(0) | None => Value::Null,
                Some(minutes) if minutes > MAX_TIMEOUT_MINUTES => {
                    return Err(anyhow!("o castigo pode durar no máximo 28 dias"));
                }
                Some(minutes) => json!(timeout_until(minutes)),
            };
            let path = format!("/guilds/{guild_id}/members/{user_id}");
            api.request(Method::PATCH, &path, Some(json!({ "communication_disabled_until": until })), None)
                .await?;
            done("Castigo atualizado.")
        }
        AdminAction::Kick { user_id, reason } => {
            let path = format!("/guilds/{guild_id}/members/{user_id}");
            api.request(Method::DELETE, &path, None, Some(&reason)).await?;
            done("Membro expulso.")
        }
        AdminAction::Ban { user_id, reason, delete_days } => {
            if delete_days > MAX_DELETE_DAYS {
                return Err(anyhow!("o Discord apaga no máximo 7 dias de mensagens"));
            }
            let body = json!({ "delete_message_seconds": u64::from(delete_days) * 86_400 });
            let path = format!("/guilds/{guild_id}/bans/{user_id}");
            api.request(Method::PUT, &path, Some(body), Some(&reason)).await?;
            done("Membro banido.")
        }
        AdminAction::LoadBans => {
            let response = api.request(Method::GET, &format!("/guilds/{guild_id}/bans"), None, None).await?;
            let bans = response
                .as_array()
                .map(|items| items.iter().map(ban_entry).collect())
                .unwrap_or_default();
            Ok(AdminOutput::Bans(bans))
        }
        AdminAction::Unban { user_id } => {
            api.request(Method::DELETE, &format!("/guilds/{guild_id}/bans/{user_id}"), None, None).await?;
            done("Banimento removido.")
        }
    }
}

fn ban_entry(item: &Value) -> BanEntry {
    let user = &item["user"];
    let name = user["global_name"]
        .as_str()
        .or_else(|| user["username"].as_str())
        .unwrap_or("usuário")
        .to_owned();
    BanEntry {
        user_id: user["id"].as_str().unwrap_or_default().to_owned(),
        name,
        reason: item["reason"].as_str().map(str::to_owned),
    }
}

/// Data limite do castigo (UTC, ISO 8601), `minutes` a partir de agora.
fn timeout_until(minutes: u64) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    format_utc(now as i64 + minutes as i64 * 60)
}

/// Formata um instante Unix como `AAAA-MM-DDTHH:MM:SSZ`.
fn format_utc(unix: i64) -> String {
    let days = unix.div_euclid(86_400);
    let rest = unix.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// Converte dias desde 1970-01-01 em (ano, mês, dia). Algoritmo de Howard Hinnant.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn role(id: &str, bits: u64) -> Role {
        Role { id: id.into(), permissions: bits.to_string(), ..Default::default() }
    }

    #[test]
    fn owner_and_administrators_get_every_permission() {
        assert_eq!(effective_permissions("1", "1", "g", &[], &[]), u64::MAX);
        let roles = [role("g", 0), role("admin", ADMINISTRATOR)];
        assert_eq!(effective_permissions("9", "1", "g", &roles, &["admin".into()]), u64::MAX);
    }

    #[test]
    fn everyone_and_member_roles_are_combined() {
        let roles = [role("g", MANAGE_CHANNELS), role("r1", MANAGE_ROLES), role("r2", KICK_MEMBERS)];
        let bits = effective_permissions("9", "1", "g", &roles, &["r1".into()]);
        let access = GuildAccess::from_bits(bits);
        assert!(access.manage_channels);
        assert!(access.manage_roles);
        assert!(!access.kick_members, "cargo que o bot não tem não conta");
        assert!(!access.administrator);
        assert!(!access.manage_guild);
    }

    #[test]
    fn utc_formatting_matches_known_instants() {
        assert_eq!(format_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_utc(1_700_000_000), "2023-11-14T22:13:20Z");
        assert_eq!(format_utc(1_709_164_800), "2024-02-29T00:00:00Z");
    }
}
