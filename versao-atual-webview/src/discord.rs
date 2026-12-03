use anyhow::{anyhow, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use image::ImageFormat;
use reqwest::{multipart, Client, Method, Response, StatusCode, Url};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::{io::Cursor, path::Path};

use crate::models::{Channel, DiscordMessage, DiscordUser, DmChannel, GifResult, GuildEmoji, Role, StickerItem, StickerPack};

const API_BASE: &str = "https://discord.com/api/v10";
const GATEWAY_VERSION: &str = "10";

#[derive(Clone)]
pub struct DiscordApi {
    client: Client,
    token: String,
}

impl DiscordApi {
    pub fn new(token: impl Into<String>) -> Self {
        Self {
            client: Client::builder()
                .user_agent("Botcord/0.2.0 (Rust desktop client)")
                .build()
                .expect("não foi possível criar o cliente HTTP"),
            token: token.into(),
        }
    }

    fn auth(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        request.header("Authorization", format!("Bot {}", self.token))
    }

    async fn parse_response<T: DeserializeOwned>(&self, response: Response) -> Result<T> {
        let status = response.status();
        let retry_after = response
            .headers()
            .get("retry-after")
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let body = response.text().await.unwrap_or_default();

        if !status.is_success() {
            let mut detail = format!("Discord respondeu com HTTP {status}: {body}");
            if status == StatusCode::TOO_MANY_REQUESTS {
                if let Some(seconds) = retry_after {
                    detail.push_str(&format!(". Aguarde {seconds} segundos antes de tentar novamente."));
                }
            }
            return Err(anyhow!(detail));
        }

        serde_json::from_str(&body).context("a API retornou uma resposta JSON inválida")
    }

    pub async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        let response = self
            .auth(self.client.get(format!("{API_BASE}{path}")))
            .send()
            .await
            .context("falha ao conectar à API do Discord")?;
        self.parse_response(response).await
    }

    /// Requisição genérica com o token do bot. `reason` vai no cabeçalho
    /// `X-Audit-Log-Reason` (registro de auditoria do servidor). Respostas 204 viram `Null`.
    pub async fn request(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
        reason: Option<&str>,
    ) -> Result<Value> {
        let mut request = self.auth(self.client.request(method, format!("{API_BASE}{path}")));
        if let Some(reason) = reason.map(str::trim).filter(|reason| !reason.is_empty()) {
            request = request.header("X-Audit-Log-Reason", encode_header_value(reason));
        }
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request
            .send()
            .await
            .context("falha ao conectar à API do Discord")?;
        if response.status() == StatusCode::NO_CONTENT {
            return Ok(Value::Null);
        }
        self.parse_response(response).await
    }

    pub async fn current_user(&self) -> Result<DiscordUser> {
        self.get("/users/@me").await
    }

    /// Lista os canais de mensagem direta do bot (`GET /users/@me/channels`).
    pub async fn dm_channels(&self) -> Result<Vec<DmChannel>> {
        self.get("/users/@me/channels").await
    }

    /// Abre (ou reabre) o canal de mensagem direta com um usuário
    /// (`POST /users/@me/channels`). A mesma conversa volta a cada chamada.
    pub async fn open_dm(&self, recipient_id: &str) -> Result<DmChannel> {
        let response = self
            .auth(self.client.post(format!("{API_BASE}/users/@me/channels")))
            .json(&json!({ "recipient_id": recipient_id }))
            .send()
            .await
            .context("não foi possível abrir a conversa privada")?;
        self.parse_response(response).await
    }

    /// Consulta `GET /gateway/bot` e devolve a URL do Gateway pronta para o handshake
    /// WebSocket, com `v=10` e `encoding=json`.
    pub async fn gateway_url(&self) -> Result<String> {
        let response: Value = self.get("/gateway/bot").await?;
        let raw = response["url"]
            .as_str()
            .ok_or_else(|| anyhow!("a API não retornou o endereço do Gateway"))?;
        normalize_gateway_url(raw)
    }

    pub async fn guild_channels(&self, guild_id: &str) -> Result<Vec<Channel>> {
        let path = format!("/guilds/{guild_id}/channels");
        let mut channels: Vec<Channel> = self.get(&path).await?;
        // A ordem é definida por `position` e `parent_id` em `build_sections`.
        channels.retain(|channel| channel.is_category() || channel.is_displayable());
        Ok(channels)
    }

    pub async fn guild_roles(&self, guild_id: &str) -> Result<Vec<Role>> {
        let mut roles: Vec<Role> = self.get(&format!("/guilds/{guild_id}/roles")).await?;
        roles.sort_by(|a, b| b.position.cmp(&a.position));
        Ok(roles)
    }

    pub async fn channel_messages(&self, channel_id: &str, before: Option<&str>) -> Result<Vec<DiscordMessage>> {
        let path = match before {
            Some(anchor) => format!("/channels/{channel_id}/messages?limit=100&before={anchor}"),
            None => format!("/channels/{channel_id}/messages?limit=100"),
        };
        let mut messages: Vec<DiscordMessage> = self.get(&path).await?;
        messages.reverse(); // a API entrega as mensagens da mais nova para a mais antiga.
        Ok(messages)
    }

    pub async fn send_message(&self, channel_id: &str, content: &str) -> Result<DiscordMessage> {
        self.send_message_with_extras(channel_id, content, &[]).await
    }

    /// Envia mensagem com figurinhas opcionais (sticker_ids do Discord, mǭx. 3).
    pub async fn send_message_with_extras(
        &self,
        channel_id: &str,
        content: &str,
        sticker_ids: &[String],
    ) -> Result<DiscordMessage> {
        let mut body = json!({
            "allowed_mentions": { "parse": [] }
        });
        if !content.is_empty() {
            body["content"] = json!(content);
        }
        if !sticker_ids.is_empty() {
            body["sticker_ids"] = json!(sticker_ids);
        }
        let response = self
            .auth(
                self.client
                    .post(format!("{API_BASE}/channels/{channel_id}/messages")),
            )
            .json(&body)
            .send()
            .await
            .context("nǜo foi poss��vel enviar a mensagem")?;

        self.parse_response(response).await
    }

    /// Emojis personalizados do servidor.
    pub async fn guild_emojis(&self, guild_id: &str) -> Result<Vec<GuildEmoji>> {
        self.get(&format!("/guilds/{guild_id}/emojis")).await
    }

    /// Perfil completo de um usuário pelo id (`GET /users/{id}`): traz o nome
    /// global, o avatar e o banner mesmo sem o intent de membros.
    pub async fn user_profile(&self, user_id: &str) -> Result<DiscordUser> {
        self.get(&format!("/users/{user_id}")).await
    }

    /// Perfil de usuário como o cliente Discord usa (`/users/{id}/profile`).
    /// Pode conter `profile_effect` e cosméticos completos. Para bots, pode
    /// retornar 403/20001; o chamador deve tratar como opcional.
    pub async fn user_profile_full(&self, user_id: &str, guild_id: Option<&str>) -> Result<Value> {
        let path = if let Some(gid) = guild_id.filter(|g| !g.is_empty()) {
            format!("/users/{user_id}/profile?with_mutual_guilds=true&with_mutual_friends_count=false&guild_id={gid}")
        } else {
            format!("/users/{user_id}/profile?with_mutual_guilds=true&with_mutual_friends_count=false")
        };
        self.get(&path).await
    }

    /// Produto colecionável (`/collectibles-products/{sku}`). Usado para obter
    /// camadas/asset de efeito de perfil quando só temos o sku_id. Opcional.
    pub async fn collectible_product(&self, sku_id: &str) -> Result<Value> {
        self.get(&format!("/collectibles-products/{sku_id}")).await
    }

    /// Membro de um servidor (`GET /guilds/{guild}/members/{user}`). É aqui que
    /// o Discord manda `avatar_decoration_data` e `collectibles` do membro, que
    /// valem naquele servidor e muitas vezes não vêm no objeto global do usuário.
    pub async fn guild_member(&self, guild_id: &str, user_id: &str) -> Result<Value> {
        self.get(&format!("/guilds/{guild_id}/members/{user_id}")).await
    }

    pub async fn upload_file(&self, channel_id: &str, path: &Path, caption: &str) -> Result<DiscordMessage> {
        let bytes = tokio::fs::read(path)
            .await
            .with_context(|| format!("não foi possível ler o arquivo {}", path.display()))?;
        let filename = path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("arquivo.bin")
            .to_owned();

        let part = multipart::Part::bytes(bytes).file_name(filename.clone());
        let payload = json!({
            "content": caption,
            "allowed_mentions": { "parse": [] },
            "attachments": [{ "id": 0, "filename": filename }]
        });
        let form = multipart::Form::new()
            .text("payload_json", payload.to_string())
            .part("files[0]", part);

        let response = self
            .auth(
                self.client
                    .post(format!("{API_BASE}/channels/{channel_id}/messages")),
            )
            .multipart(form)
            .send()
            .await
            .context("falha durante o envio do anexo")?;

        self.parse_response(response).await
    }

    pub async fn update_profile_image(&self, path: &Path, is_banner: bool) -> Result<DiscordUser> {
        let data_uri = image_as_png_data_uri(path).await?;
        let body = if is_banner {
            json!({ "banner": data_uri })
        } else {
            json!({ "avatar": data_uri })
        };

        let response = self
            .auth(
                self.client
                    .request(Method::PATCH, format!("{API_BASE}/users/@me")),
            )
            .json(&body)
            .send()
            .await
            .context("não foi possível atualizar o perfil do bot")?;

        self.parse_response(response).await
    }

    /// Troca o ícone do servidor (`PATCH /guilds/{id}` com a imagem em data URI PNG).
    pub async fn update_guild_icon(&self, guild_id: &str, path: &Path) -> Result<Value> {
        let data_uri = image_as_png_data_uri(path).await?;
        self.request(Method::PATCH, &format!("/guilds/{guild_id}"), Some(json!({ "icon": data_uri })), None)
            .await
    }

    /// Troca o nome de usuário do bot (`PATCH /users/@me`). O Discord limita a frequência.
    pub async fn update_bot_name(&self, name: &str) -> Result<DiscordUser> {
        let response = self
            .auth(self.client.request(Method::PATCH, format!("{API_BASE}/users/@me")))
            .json(&json!({ "username": name }))
            .send()
            .await
            .context("não foi possível trocar o nome do bot")?;
        self.parse_response(response).await
    }
}

/// O Discord exige o motivo de auditoria codificado em percentual (UTF-8).
fn encode_header_value(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Monta a URL final do Gateway a partir do valor de `GET /gateway/bot`.
///
/// Usa um parser de URL em vez de `trim_end_matches('/')` + `contains()`: o Discord
/// costuma devolver `wss://gateway.discord.gg` (sem barra). Concatenar a query direto
/// nesse texto gerava `wss://gateway.discord.gg?v=10...`, cuja linha de requisição
/// HTTP do upgrade fica sem caminho `/`, e o Discord respondia HTTP 400.
///
/// Preserva host e caminho, garante `/` no caminho, substitui `v` e `encoding`
/// sem duplicá-los e mantém os demais parâmetros.
pub fn normalize_gateway_url(raw: &str) -> Result<String> {
    let mut url = Url::parse(raw.trim())
        .with_context(|| format!("endereço do Gateway inválido: {raw}"))?;

    if url.scheme() != "wss" && url.scheme() != "ws" {
        return Err(anyhow!(
            "o endereço do Gateway deveria usar wss://, mas veio com o esquema \"{}\"",
            url.scheme()
        ));
    }
    if url.host_str().is_none() {
        return Err(anyhow!("o endereço do Gateway não tem host"));
    }
    if url.path().is_empty() {
        url.set_path("/");
    }

    let kept: Vec<(String, String)> = url
        .query_pairs()
        .filter(|(key, _)| key != "v" && key != "encoding")
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();

    url.set_query(None);
    {
        let mut pairs = url.query_pairs_mut();
        for (key, value) in &kept {
            pairs.append_pair(key, value);
        }
        pairs.append_pair("v", GATEWAY_VERSION).append_pair("encoding", "json");
    }

    Ok(url.to_string())
}

/// Baixa uma imagem pública (ícone de servidor, anexo) e devolve os pixels RGBA.
/// Imagens grandes são reduzidas para economizar memória de textura.
async fn image_as_png_data_uri(path: &Path) -> Result<String> {
    let bytes = tokio::fs::read(path)
        .await
        .with_context(|| format!("não foi possível ler a imagem {}", path.display()))?;
    let image = image::load_from_memory(&bytes).context("o arquivo selecionado não é uma imagem compatível")?;
    let mut cursor = Cursor::new(Vec::new());
    image
        .write_to(&mut cursor, ImageFormat::Png)
        .context("não foi possível converter a imagem para PNG")?;
    Ok(format!("data:image/png;base64,{}", STANDARD.encode(cursor.into_inner())))
}

impl DiscordApi {
    pub async fn sticker_packs(&self) -> Result<Vec<StickerPack>> {
        #[derive(serde::Deserialize)]
        struct Packs { #[serde(default)] sticker_packs: Vec<StickerPack> }
        let packs: Packs = self.get("/sticker-packs").await?;
        Ok(packs.sticker_packs)
    }

    pub async fn guild_stickers(&self, guild_id: &str) -> Result<Vec<StickerItem>> {
        self.get(&format!("/guilds/{guild_id}/stickers")).await
    }

    pub async fn search_gifs(&self, query: &str, limit: u32) -> Result<Vec<GifResult>> {
        let q = percent_encode_query(query);
        let lim = limit.clamp(1, 50);
        let mut all = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for provider in ["tenor", "klipy"] {
            let path = format!("/gifs/search?q={q}&media_format=mp4&provider={provider}&locale=pt-BR&limit={lim}");
            let raw: Vec<serde_json::Value> = match self.get(&path).await {
                Ok(v) => v,
                Err(_) => continue,
            };
            for item in raw {
                let url = item.get("url").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                if url.is_empty() || !seen.insert(url.clone()) { continue; }
                // O cliente oficial devolve `url` (página) e a mídia em `gif_src`
                // (ou `src`/`preview` conforme o formato pedido). A mídia vai em `src`.
                let src = ["gif_src", "src", "preview"]
                    .iter()
                    .find_map(|key| item.get(*key).and_then(|v| v.as_str()))
                    .unwrap_or(url.as_str())
                    .to_string();
                all.push(GifResult {
                    url,
                    src,
                    width: item.get("width").and_then(|v| v.as_u64()).unwrap_or(0),
                    height: item.get("height").and_then(|v| v.as_u64()).unwrap_or(0),
                });
                if all.len() >= lim as usize { break; }
            }
            if all.len() >= lim as usize { break; }
        }
        Ok(all)
    }

    pub async fn trending_gifs(&self, limit: u32) -> Result<Vec<GifResult>> {
        let lim = limit.clamp(1, 50);
        let mut all = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for provider in ["tenor", "klipy"] {
            let path = format!("/gifs/trending?media_format=mp4&provider={provider}&locale=pt-BR&limit={lim}");
            let raw: Vec<serde_json::Value> = match self.get(&path).await {
                Ok(v) => v,
                Err(_) => continue,
            };
            for item in raw {
                let url = item.get("url").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                if url.is_empty() || !seen.insert(url.clone()) { continue; }
                // O cliente oficial devolve `url` (página) e a mídia em `gif_src`
                // (ou `src`/`preview` conforme o formato pedido). A mídia vai em `src`.
                let src = ["gif_src", "src", "preview"]
                    .iter()
                    .find_map(|key| item.get(*key).and_then(|v| v.as_str()))
                    .unwrap_or(url.as_str())
                    .to_string();
                all.push(GifResult {
                    url,
                    src,
                    width: item.get("width").and_then(|v| v.as_u64()).unwrap_or(0),
                    height: item.get("height").and_then(|v| v.as_u64()).unwrap_or(0),
                });
                if all.len() >= lim as usize { break; }
            }
            if all.len() >= lim as usize { break; }
        }
        Ok(all)
    }

    pub async fn send_sticker(&self, channel_id: &str, sticker_id: &str) -> Result<DiscordMessage> {
        self.send_message_with_extras(channel_id, "", &[sticker_id.to_string()]).await
    }

    pub async fn send_gif(&self, channel_id: &str, gif_url: &str) -> Result<DiscordMessage> {
        self.send_message(channel_id, gif_url).await
    }

}


#[cfg(test)]
mod tests {
    use super::normalize_gateway_url;

    #[test]
    fn adds_slash_and_params_when_url_has_no_path() {
        assert_eq!(
            normalize_gateway_url("wss://gateway.discord.gg").unwrap(),
            "wss://gateway.discord.gg/?v=10&encoding=json"
        );
    }

    #[test]
    fn keeps_existing_slash_without_duplicating_params() {
        assert_eq!(
            normalize_gateway_url("wss://gateway.discord.gg/").unwrap(),
            "wss://gateway.discord.gg/?v=10&encoding=json"
        );
    }

    #[test]
    fn replaces_version_and_encoding_and_keeps_other_params() {
        assert_eq!(
            normalize_gateway_url("wss://gateway.discord.gg/?encoding=etf&v=9&compress=zlib-stream").unwrap(),
            "wss://gateway.discord.gg/?compress=zlib-stream&v=10&encoding=json"
        );
    }

    #[test]
    fn preserves_host_returned_by_discord() {
        assert_eq!(
            normalize_gateway_url("wss://gateway-us-east1-b.discord.gg").unwrap(),
            "wss://gateway-us-east1-b.discord.gg/?v=10&encoding=json"
        );
    }

    #[test]
    fn rejects_non_websocket_scheme() {
        assert!(normalize_gateway_url("https://gateway.discord.gg").is_err());
    }
}

fn percent_encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}
