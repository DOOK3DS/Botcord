use anyhow::{anyhow, Context, Result};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::time::{interval_at, Instant, MissedTickBehavior};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{
        client::IntoClientRequest,
        http::{header::USER_AGENT, HeaderValue},
        Error as WsError, Message,
    },
};

use crate::models::{DiscordMessage, Guild};
use crate::ui::UiEvent;

const BASE_INTENTS: u64 = (1 << 0) | (1 << 9); // GUILDS | GUILD_MESSAGES
const MESSAGE_CONTENT_INTENT: u64 = 1 << 15;
const RETRY_DELAY: Duration = Duration::from_secs(5);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const HANDSHAKE_HEADERS_TO_REPORT: &[&str] = &[
    "server",
    "content-type",
    "date",
    "retry-after",
    "via",
    "cf-ray",
    "x-ratelimit-global",
];

/// Estado do Gateway exibido na interface. Um único estado por vez, para o usuário
/// nunca ver “desconectado” e “conectando” ao mesmo tempo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GatewayPhase {
    #[default]
    Idle,
    Connecting,
    Authenticating,
    Online { message_content: bool },
    Reconnecting,
    Failed,
}

pub async fn run_gateway(
    token: String,
    url: String,
    events: std::sync::mpsc::Sender<UiEvent>,
    mut cancel: tokio::sync::watch::Receiver<bool>,
) {
    let mut message_content_enabled = true;
    let _ = events.send(UiEvent::GatewayPhase(GatewayPhase::Connecting));

    loop {
        if *cancel.borrow() {
            return;
        }

        let intents = BASE_INTENTS
            | if message_content_enabled { MESSAGE_CONTENT_INTENT } else { 0 };
        match connect_and_listen(&token, &url, intents, message_content_enabled, &events, cancel.clone()).await {
            Ok(()) => {
                if *cancel.borrow() {
                    return;
                }
                let message = "A conexão com o Gateway foi encerrada pelo Discord. Tentando reconectar…";
                let _ = events.send(UiEvent::GatewayOffline(message.to_owned()));
            }
            Err(error) => {
                let details = format!("{error:#}");

                // Se Message Content não estiver habilitado, o Discord fecha com 4014 depois
                // do IDENTIFY. Só nesse caso repetimos com intents padrão, para o bot ficar
                // online e listar os servidores. Nunca usar isso para HTTP 400 do handshake.
                if message_content_enabled && details.contains("código 4014") {
                    message_content_enabled = false;
                    let _ = events.send(UiEvent::GatewayStatus(
                        "Message Content Intent não autorizado; conectando em modo limitado…".to_owned(),
                    ));
                    continue;
                }

                // Estes códigos indicam token ou configuração que não se corrigem repetindo
                // a mesma tentativa. Evita um loop infinito de autenticação.
                if is_fatal_close_code(&details) {
                    let message = if details.contains("código 4004") {
                        "O Gateway rejeitou o token. Gere um novo token no Developer Portal e conecte novamente."
                    } else {
                        "O Discord recusou a configuração do Gateway. Confira os detalhes exibidos no aviso."
                    };
                    let _ = events.send(UiEvent::GatewayFailed {
                        message: message.to_owned(),
                        details,
                    });
                    return;
                }

                let _ = events.send(UiEvent::GatewayOffline(details));
            }
        }

        tokio::select! {
            _ = tokio::time::sleep(RETRY_DELAY) => {},
            changed = cancel.changed() => {
                if changed.is_err() || *cancel.borrow() {
                    return;
                }
            }
        }
    }
}

fn is_fatal_close_code(details: &str) -> bool {
    [4004, 4010, 4011, 4012, 4013, 4014]
        .iter()
        .any(|code| details.contains(&format!("código {code}")))
}

async fn connect_and_listen(
    token: &str,
    url: &str,
    intents: u64,
    message_content_enabled: bool,
    events: &std::sync::mpsc::Sender<UiEvent>,
    mut cancel: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
    let mut request = url
        .into_client_request()
        .context("o endereço do Gateway retornado pelo Discord é inválido")?;
    request.headers_mut().insert(
        USER_AGENT,
        HeaderValue::from_static("Botcord/0.2.0"),
    );

    // Handshake WebSocket: só depois de HTTP 101 o Discord envia HELLO.
    // O token NÃO vai no cabeçalho; ele segue no payload IDENTIFY.
    let connect = tokio::time::timeout(CONNECT_TIMEOUT, connect_async(request));
    let (mut socket, _) = tokio::select! {
        changed = cancel.changed() => {
            let _ = changed;
            return Ok(());
        }
        result = connect => {
            match result {
                Err(_) => return Err(anyhow!(
                    "tempo esgotado ao abrir o WebSocket do Discord após {} segundos (URL: {url})",
                    CONNECT_TIMEOUT.as_secs()
                )),
                Ok(Err(error)) => return Err(describe_connect_error(error, url)),
                Ok(Ok(connection)) => connection,
            }
        }
    };

    let hello = tokio::select! {
        changed = cancel.changed() => {
            let _ = changed;
            return Ok(());
        }
        result = tokio::time::timeout(Duration::from_secs(15), socket.next()) => {
            result
                .map_err(|_| anyhow!("o Discord abriu o WebSocket, mas não enviou o HELLO em 15 segundos"))?
                .ok_or_else(|| anyhow!("o Discord encerrou a conexão antes do HELLO"))??
        }
    };

    let hello_text = hello
        .to_text()
        .context("o HELLO do Gateway não veio em texto")?;
    let hello_json: Value = serde_json::from_str(hello_text)?;
    if hello_json["op"].as_u64() != Some(10) {
        return Err(anyhow!("resposta inesperada do Gateway; era esperado HELLO (opcode 10)"));
    }
    let heartbeat_ms = hello_json["d"]["heartbeat_interval"]
        .as_u64()
        .ok_or_else(|| anyhow!("o Gateway não informou o intervalo de heartbeat"))?;
    let heartbeat_interval = Duration::from_millis(heartbeat_ms.max(1));

    // O primeiro heartbeat usa um atraso com jitter, como recomendado pelo protocolo.
    let jitter_seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos() as u64;
    let first_delay_ms = jitter_seed % heartbeat_ms.max(1);
    let mut heartbeat = interval_at(
        Instant::now() + Duration::from_millis(first_delay_ms),
        heartbeat_interval,
    );
    heartbeat.set_missed_tick_behavior(MissedTickBehavior::Delay);

    let _ = events.send(UiEvent::GatewayPhase(GatewayPhase::Authenticating));

    let identify = json!({
        "op": 2,
        "d": {
            "token": token,
            "intents": intents,
            "properties": {
                "os": std::env::consts::OS,
                "browser": "Botcord",
                "device": "Botcord"
            },
            "large_threshold": 50
        }
    });
    socket
        .send(Message::Text(identify.to_string().into()))
        .await
        .context("não foi possível enviar IDENTIFY ao Gateway")?;

    let mut sequence: Value = Value::Null;
    let mut heartbeat_waiting_for_ack = false;

    loop {
        tokio::select! {
            changed = cancel.changed() => {
                if changed.is_err() || *cancel.borrow() {
                    let _ = socket.close(None).await;
                    return Ok(());
                }
            }
            _ = heartbeat.tick() => {
                if heartbeat_waiting_for_ack {
                    return Err(anyhow!("o Gateway não confirmou o heartbeat anterior (ACK ausente)"));
                }
                let payload = json!({ "op": 1, "d": sequence });
                socket.send(Message::Text(payload.to_string().into()))
                    .await.context("falha ao enviar heartbeat ao Gateway")?;
                heartbeat_waiting_for_ack = true;
            }
            incoming = socket.next() => {
                let Some(incoming) = incoming else {
                    return Err(anyhow!("o WebSocket do Gateway foi encerrado sem um quadro CLOSE"));
                };

                match incoming.context("falha ao receber dados do Gateway")? {
                    Message::Text(text) => {
                        let payload: Value = serde_json::from_str(text.as_str())
                            .context("o Gateway enviou um JSON inválido")?;
                        if !payload["s"].is_null() {
                            sequence = payload["s"].clone();
                        }

                        match payload["op"].as_u64().unwrap_or(0) {
                            0 => dispatch_event(&payload, message_content_enabled, events),
                            1 => {
                                let heartbeat_payload = json!({ "op": 1, "d": sequence });
                                socket.send(Message::Text(heartbeat_payload.to_string().into()))
                                    .await.context("falha ao responder ao heartbeat solicitado pelo Discord")?;
                                heartbeat_waiting_for_ack = true;
                            }
                            7 => return Err(anyhow!("o Discord solicitou uma nova conexão (opcode RECONNECT)")),
                            9 => return Err(anyhow!("o Discord invalidou a sessão do Gateway (opcode INVALID_SESSION)")),
                            10 => return Err(anyhow!("o Discord enviou HELLO novamente durante uma sessão ativa")),
                            11 => heartbeat_waiting_for_ack = false,
                            _ => {}
                        }
                    }
                    Message::Ping(data) => {
                        socket.send(Message::Pong(data)).await
                            .context("falha ao responder ao ping do WebSocket")?;
                    }
                    Message::Close(frame) => {
                        if let Some(frame) = frame {
                            let code = u16::from(frame.code);
                            let reason = frame.reason;
                            return Err(anyhow!("o Discord fechou o Gateway (código {code}): {reason}"));
                        }
                        return Err(anyhow!("o Discord fechou o Gateway sem informar um código"));
                    }
                    _ => {}
                }
            }
        }
    }
}

/// Converte o erro do `tungstenite` em um diagnóstico útil. Para a resposta HTTP
/// que não é 101, mostra status, cabeçalhos relevantes e o início do corpo.
/// Nenhum desses campos contém o token do bot.
fn describe_connect_error(error: WsError, url: &str) -> anyhow::Error {
    match error {
        WsError::Http(response) => {
            let status = response.status();
            let headers: Vec<String> = response
                .headers()
                .iter()
                .filter(|(name, _)| HANDSHAKE_HEADERS_TO_REPORT.contains(&name.as_str()))
                .map(|(name, value)| {
                    format!("{}: {}", name.as_str(), value.to_str().unwrap_or("<binário>"))
                })
                .collect();
            let body: String = response
                .body()
                .as_deref()
                .map(|bytes| String::from_utf8_lossy(bytes).chars().take(300).collect())
                .unwrap_or_default();

            let mut message = format!(
                "o Discord respondeu HTTP {status} ao handshake do WebSocket, em vez de HTTP 101 (URL: {url})"
            );
            if !headers.is_empty() {
                message.push_str(&format!(". Cabeçalhos: {}", headers.join("; ")));
            }
            if !body.trim().is_empty() {
                message.push_str(&format!(". Corpo: {}", body.trim()));
            }
            anyhow!(message)
        }
        WsError::Url(error) => anyhow!("URL do Gateway inválida ({url}): {error}"),
        WsError::Io(error) => anyhow!(
            "falha de rede ao conectar ao Gateway: {error}. Verifique internet, proxy, antivírus ou firewall (URL: {url})"
        ),
        WsError::Tls(error) => anyhow!(
            "falha TLS ao conectar ao Gateway: {error}. Verifique antivírus ou inspeção HTTPS (URL: {url})"
        ),
        other => anyhow!("não foi possível abrir o WebSocket do Discord: {other} (URL: {url})"),
    }
}

fn dispatch_event(
    payload: &Value,
    message_content_enabled: bool,
    events: &std::sync::mpsc::Sender<UiEvent>,
) {
    let name = payload["t"].as_str().unwrap_or_default();
    let data = &payload["d"];

    match name {
        "READY" | "RESUMED" => {
            // Só agora o bot é mostrado como online.
            let _ = events.send(UiEvent::GatewayPhase(GatewayPhase::Online {
                message_content: message_content_enabled,
            }));
            // READY lista as guilds como indisponíveis. Quando cada uma estiver pronta,
            // GUILD_CREATE chega com o nome e os dados completos.
            if let Some(guilds) = data["guilds"].as_array() {
                for value in guilds {
                    if value["name"].as_str().is_some() {
                        if let Ok(guild) = serde_json::from_value::<Guild>(value.clone()) {
                            let _ = events.send(UiEvent::GuildUpsert(guild));
                        }
                    }
                }
            }
        }
        "GUILD_CREATE" => {
            if let Ok(guild) = serde_json::from_value::<Guild>(data.clone()) {
                let _ = events.send(UiEvent::GuildUpsert(guild));
            }
        }
        "MESSAGE_CREATE" => {
            if let Ok(message) = serde_json::from_value::<DiscordMessage>(data.clone()) {
                let _ = events.send(UiEvent::MessageCreated(message));
            }
        }
        "GUILD_DELETE" => {
            // unavailable=true é uma indisponibilidade temporária, não a saída do servidor.
            if data["unavailable"].as_bool() != Some(true) {
                if let Some(id) = data["id"].as_str() {
                    let _ = events.send(UiEvent::GuildRemoved(id.to_owned()));
                }
            }
        }
        _ => {}
    }
}
