use anyhow::{anyhow, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use image::ImageFormat;
use reqwest::{multipart, Client, Method, Response, StatusCode, Url};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    io::Cursor,
    path::Path,
    sync::OnceLock,
    time::{Duration, Instant},
};

use crate::models::{Channel, DiscordMessage, DiscordUser, DmChannel, Role};

const API_BASE: &str = "https://discord.com/api/v10";
const GATEWAY_VERSION: &str = "10";
static SHARED_HTTP_CLIENT: OnceLock<Client> = OnceLock::new();
static RATE_LIMIT_DEADLINES: OnceLock<tokio::sync::Mutex<HashMap<String, Instant>>> = OnceLock::new();

#[derive(Clone)]
pub struct DiscordApi {
    client: Client,
    token: String,
}

impl DiscordApi {
    pub fn new(token: impl Into<String>) -> Self {
        let client = SHARED_HTTP_CLIENT
            .get_or_init(|| {
                Client::builder()
                    .user_agent("Botcord/0.3.1 (Rust desktop client)")
                    .pool_max_idle_per_host(16)
                    .pool_idle_timeout(Duration::from_secs(90))
                    .tcp_keepalive(Duration::from_secs(30))
                    .build()
                    .expect("não foi possível criar o cliente HTTP")
            })
            .clone();
        Self {
            client,
            token: token.into(),
        }
    }

    fn auth(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        request.header("Authorization", format!("Bot {}", self.token))
    }

    async fn wait_for_rate_limit(&self, route: &str) {
        let limits = RATE_LIMIT_DEADLINES.get_or_init(|| tokio::sync::Mutex::new(HashMap::new()));
        loop {
            let wait = {
                let mut deadlines = limits.lock().await;
                let now = Instant::now();
                deadlines.retain(|_, deadline| *deadline > now);
                ["__global__", route]
                    .iter()
                    .filter_map(|key| deadlines.get(*key))
                    .map(|deadline| deadline.saturating_duration_since(now))
                    .max()
                    .unwrap_or(Duration::ZERO)
            };
            if wait.is_zero() {
                return;
            }
            tokio::time::sleep(wait).await;
        }
    }

    async fn record_rate_limit(&self, route: &str, response: &Response) {
        let remaining = response
            .headers()
            .get("x-ratelimit-remaining")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u32>().ok());
        if remaining != Some(0) {
            return;
        }
        let seconds = response
            .headers()
            .get("x-ratelimit-reset-after")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<f64>().ok())
            .unwrap_or(0.0);
        if !seconds.is_finite() || seconds <= 0.0 || seconds > 300.0 {
            return;
        }
        let limits = RATE_LIMIT_DEADLINES.get_or_init(|| tokio::sync::Mutex::new(HashMap::new()));
        limits.lock().await.insert(
            route.to_owned(),
            Instant::now() + Duration::from_secs_f64(seconds),
        );
    }

    async fn send_with_rate_limit(
        &self,
        path: &str,
        mut request: reqwest::RequestBuilder,
    ) -> Result<Response> {
        let route = rate_limit_route_key(path);
        for attempt in 0..=2 {
            self.wait_for_rate_limit(&route).await;
            // Mantém uma cópia do pedido antes do send para poder repetir apenas
            // quando o corpo for reproduzível (JSON/texto). Multipart não é clonado.
            let retry = request.try_clone();
            let response = request
                .send()
                .await
                .context("falha ao conectar à API do Discord")?;
            if response.status() != StatusCode::TOO_MANY_REQUESTS {
                self.record_rate_limit(&route, &response).await;
                return Ok(response);
            }

            let header_retry = response
                .headers()
                .get("retry-after")
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.parse::<f64>().ok());
            let global_header = response
                .headers()
                .get("x-ratelimit-global")
                .and_then(|value| value.to_str().ok())
                .is_some_and(|value| value.eq_ignore_ascii_case("true"));
            let body = response.text().await.unwrap_or_default();
            let body_json: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
            let seconds = header_retry
                .or_else(|| body_json["retry_after"].as_f64())
                .filter(|value| value.is_finite())
                .unwrap_or(1.0)
                .max(0.25);
            let global = global_header || body_json["global"].as_bool() == Some(true);
            let safe_seconds = seconds.min(300.0);
            let deadline = Instant::now() + Duration::from_secs_f64(safe_seconds);
            let limits = RATE_LIMIT_DEADLINES.get_or_init(|| tokio::sync::Mutex::new(HashMap::new()));
            {
                let mut deadlines = limits.lock().await;
                deadlines.insert(route.clone(), deadline);
                if global {
                    deadlines.insert("__global__".to_owned(), deadline);
                }
            }

            if seconds > 300.0 {
                return Err(anyhow!(
                    "O Discord aplicou um limite de requisições e pediu aguardar {seconds:.1} segundos. Tente novamente depois."
                ));
            }
            if attempt == 2 || retry.is_none() {
                return Err(anyhow!(
                    "O Discord aplicou limite de requisições (HTTP 429). Aguarde {seconds:.1} segundos e tente novamente."
                ));
            }
            request = retry.expect("a cópia do pedido foi verificada");
        }
        unreachable!("o loop de tentativas sempre retorna uma resposta ou erro")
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
        let request = self.auth(self.client.get(format!("{API_BASE}{path}")));
        let response = self.send_with_rate_limit(path, request).await?;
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
        let response = self.send_with_rate_limit(path, request).await?;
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
        let request = self
            .auth(self.client.post(format!("{API_BASE}/users/@me/channels")))
            .json(&json!({ "recipient_id": recipient_id }));
        let response = self.send_with_rate_limit("/users/@me/channels", request).await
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

    /// Figurinhas personalizadas disponíveis no servidor.
    pub async fn guild_stickers(&self, guild_id: &str) -> Result<Vec<Value>> {
        self.get(&format!("/guilds/{guild_id}/stickers")).await
    }

    /// Emojis personalizados disponíveis no servidor.
    pub async fn guild_emojis(&self, guild_id: &str) -> Result<Vec<Value>> {
        self.get(&format!("/guilds/{guild_id}/emojis")).await
    }

    /// Envia uma figurinha do servidor (`sticker_ids` no Create Message).
    pub async fn send_sticker(&self, channel_id: &str, sticker_id: &str, caption: &str) -> Result<DiscordMessage> {
        let path = format!("/channels/{channel_id}/messages");
        let request = self
            .auth(self.client.post(format!("{API_BASE}{path}")))
            .json(&json!({
                "sticker_ids": [sticker_id],
                "content": caption,
                "allowed_mentions": { "parse": [] }
            }));
        let response = self.send_with_rate_limit(&path, request).await
            .context("não foi possível enviar a figurinha")?;
        self.parse_response(response).await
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
        let path = format!("/channels/{channel_id}/messages");
        let request = self
            .auth(self.client.post(format!("{API_BASE}{path}")))
            .json(&json!({
                "content": content,
                "allowed_mentions": { "parse": [] }
            }));
        let response = self.send_with_rate_limit(&path, request).await
            .context("não foi possível enviar a mensagem")?;

        self.parse_response(response).await
    }

    /// Perfil completo de um usuário pelo id (`GET /users/{id}`): traz o nome
    /// global, o avatar e o banner mesmo sem o intent de membros.
    pub async fn user_profile(&self, user_id: &str) -> Result<DiscordUser> {
        self.get(&format!("/users/{user_id}")).await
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

        let path = format!("/channels/{channel_id}/messages");
        let request = self
            .auth(self.client.post(format!("{API_BASE}{path}")))
            .multipart(form);
        let response = self.send_with_rate_limit(&path, request).await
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

        let request = self
            .auth(self.client.request(Method::PATCH, format!("{API_BASE}/users/@me")))
            .json(&body);
        let response = self.send_with_rate_limit("/users/@me", request).await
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
        let request = self
            .auth(self.client.request(Method::PATCH, format!("{API_BASE}/users/@me")))
            .json(&json!({ "username": name }));
        let response = self.send_with_rate_limit("/users/@me", request).await
            .context("não foi possível trocar o nome do bot")?;
        self.parse_response(response).await
    }
}

/// Chave local de limite por rota: preserva IDs principais de canais/servidores
/// e normaliza IDs secundários, sem incluir token ou query string.
fn rate_limit_route_key(path: &str) -> String {
    let path = path.split('?').next().unwrap_or(path);
    let segments: Vec<&str> = path.trim_matches('/').split('/').collect();
    let mut normalized = Vec::with_capacity(segments.len());
    for (index, segment) in segments.iter().enumerate() {
        let numeric = !segment.is_empty() && segment.bytes().all(|byte| byte.is_ascii_digit());
        let major = index > 0 && matches!(segments[index - 1], "channels" | "guilds" | "webhooks");
        normalized.push(if numeric && !major { ":id" } else { *segment });
    }
    format!("/{}", normalized.join("/"))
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
/// Preserva host e caminho, garante `/` no caminho, substitui `v`, `encoding` e
/// `compress` sem duplicá-los. O Gateway é solicitado com transporte `zlib-stream`.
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
        .filter(|(key, _)| key != "v" && key != "encoding" && key != "compress")
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();

    url.set_query(None);
    {
        let mut pairs = url.query_pairs_mut();
        for (key, value) in &kept {
            pairs.append_pair(key, value);
        }
        pairs
            .append_pair("v", GATEWAY_VERSION)
            .append_pair("encoding", "json")
            .append_pair("compress", "zlib-stream");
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

#[cfg(test)]
mod tests {
    use super::{normalize_gateway_url, rate_limit_route_key};

    #[test]
    fn rate_limit_route_keys_preserve_major_parameters_only() {
        assert_eq!(
            rate_limit_route_key("/channels/123/messages/456?limit=100"),
            "/channels/123/messages/:id"
        );
        assert_eq!(rate_limit_route_key("/guilds/987/roles"), "/guilds/987/roles");
        assert_eq!(rate_limit_route_key("/users/555"), "/users/:id");
    }

    #[test]
    fn adds_slash_and_params_when_url_has_no_path() {
        assert_eq!(
            normalize_gateway_url("wss://gateway.discord.gg").unwrap(),
            "wss://gateway.discord.gg/?v=10&encoding=json&compress=zlib-stream"
        );
    }

    #[test]
    fn keeps_existing_slash_without_duplicating_params() {
        assert_eq!(
            normalize_gateway_url("wss://gateway.discord.gg/").unwrap(),
            "wss://gateway.discord.gg/?v=10&encoding=json&compress=zlib-stream"
        );
    }

    #[test]
    fn replaces_version_and_encoding_and_keeps_other_params() {
        assert_eq!(
            normalize_gateway_url("wss://gateway.discord.gg/?encoding=etf&v=9&compress=zlib-stream").unwrap(),
            "wss://gateway.discord.gg/?v=10&encoding=json&compress=zlib-stream"
        );
    }

    #[test]
    fn preserves_host_returned_by_discord() {
        assert_eq!(
            normalize_gateway_url("wss://gateway-us-east1-b.discord.gg").unwrap(),
            "wss://gateway-us-east1-b.discord.gg/?v=10&encoding=json&compress=zlib-stream"
        );
    }

    #[test]
    fn rejects_non_websocket_scheme() {
        assert!(normalize_gateway_url("https://gateway.discord.gg").is_err());
    }
}
