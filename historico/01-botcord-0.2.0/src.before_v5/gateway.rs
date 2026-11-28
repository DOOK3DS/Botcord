use anyhow::{anyhow, Context, Result};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::sync::mpsc::Sender;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::{mpsc as tokio_mpsc, watch};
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
use crate::voice::{self, VoiceSessionParams};

const GUILDS_INTENT: u64 = 1 << 0;
const GUILD_VOICE_STATES_INTENT: u64 = 1 << 7;
const GUILD_MESSAGES_INTENT: u64 = 1 << 9;
const BASE_INTENTS: u64 = GUILDS_INTENT | GUILD_VOICE_STATES_INTENT | GUILD_MESSAGES_INTENT;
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

/// Estado do Gateway exibido na interface. Um único estado por vez.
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

/// Pedidos da interface que precisam passar pelo Gateway principal.
#[derive(Debug)]
pub enum GatewayCommand {
    VoiceJoin { guild_id: String, channel_id: String },
    VoiceLeave { guild_id: String },
}

pub async fn run_gateway(
    token: String,
    url: String,
    events: Sender<UiEvent>,
    mut cancel: watch::Receiver<bool>,
    mut commands: tokio_mpsc::UnboundedReceiver<GatewayCommand>,
) {
    let mut message_content_enabled = true;
    let _ = events.send(UiEvent::GatewayPhase(GatewayPhase::Connecting));

    loop {
        if *cancel.borrow() {
            return;
        }

        let intents = BASE_INTENTS
            | if message_content_enabled { MESSAGE_CONTENT_INTENT } else { 0 };
        match connect_and_listen(
            &token,
            &url,
            intents,
            message_content_enabled,
            &events,
            cancel.clone(),
            &mut commands,
        )
        .await
        {
            Ok(()) => {
                if *cancel.borrow() {
                    return;
                }
                let message = "A conexão com o Gateway foi encerrada pelo Discord. Tentando reconectar…";
                let _ = events.send(UiEvent::GatewayOffline(message.to_owned()));
            }
            Err(error) => {
                let details = format!("{error:#}");

                // Só com 4014 depois do IDENTIFY repetimos sem Message Content.
                // Nunca usar isso para HTTP 400 do handshake.
                if message_content_enabled && details.contains("código 4014") {
                    message_content_enabled = false;
                    let _ = events.send(UiEvent::GatewayStatus(
                        "Message Content Intent não autorizado; conectando em modo limitado…".to_owned(),
                    ));
                    continue;
                }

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

/// Estado da entrada em canal de voz, mantido enquanto o Gateway estiver conectado.
#[derive(Default)]
struct VoiceSignal {
    bot_id: Option<String>,
    guild_id: Option<String>,
    channel_id: Option<String>,
    session_id: Option<String>,
    server: Option<VoiceServer>,
    /// Ao ser descartado (ou enviado `true`), a sessão de voz é encerrada.
    cancel: Option<watch::Sender<bool>>,
}

struct VoiceServer {
    guild_id: String,
    token: String,
    endpoint: String,
}

impl VoiceSignal {
    fn reset(&mut self) {
        self.guild_id = None;
        self.channel_id = None;
        self.session_id = None;
        self.server = None;
        self.cancel = None;
    }

    /// Inicia a sessão de voz assim que tiver todos os dados do Gateway.
    fn try_start(&mut self, events: &Sender<UiEvent>) {
        if self.cancel.is_some() {
            return;
        }
        let (Some(user_id), Some(session_id), Some(server), Some(channel_id), Some(guild_id)) = (
            self.bot_id.clone(),
            self.session_id.clone(),
            self.server.as_ref(),
            self.channel_id.clone(),
            self.guild_id.clone(),
        ) else {
            return;
        };
        if server.guild_id != guild_id {
            return;
        }
        let params = VoiceSessionParams {
            guild_id,
            channel_id,
            user_id,
            session_id,
            token: server.token.clone(),
            endpoint: server.endpoint.clone(),
        };
        let (cancel_tx, cancel_rx) = watch::channel(false);
        self.cancel = Some(cancel_tx);
        tokio::spawn(voice::run(params, events.clone(), cancel_rx));
    }
}

async fn connect_and_listen(
    token: &str,
    url: &str,
    intents: u64,
    message_content_enabled: bool,
    events: &Sender<UiEvent>,
    mut cancel: watch::Receiver<bool>,
    commands: &mut tokio_mpsc::UnboundedReceiver<GatewayCommand>,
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
    let mut voice = VoiceSignal::default();
    let mut commands_open = true;

    loop {
        tokio::select! {
            changed = cancel.changed() => {
                if changed.is_err() || *cancel.borrow() {
                    let _ = socket.close(None).await;
                    return Ok(());
                }
            }
            command = commands.recv(), if commands_open => {
                match command {
                    Some(GatewayCommand::VoiceJoin { guild_id, channel_id }) => {
                        voice.reset();
                        voice.guild_id = Some(guild_id.clone());
                        voice.channel_id = Some(channel_id.clone());
                        // Opcode 4: Voice State Update. Bot entra mudo e ensurdecido.
                        let payload = json!({
                            "op": 4,
                            "d": { "guild_id": guild_id, "channel_id": channel_id, "self_mute": true, "self_deaf": true }
                        });
                        socket.send(Message::Text(payload.to_string().into())).await
                            .context("não foi possível pedir entrada no canal de voz")?;
                        let _ = events.send(UiEvent::VoiceStatus {
                            channel_id: Some(channel_id),
                            connected: false,
                            text: "Entrando no canal de voz…".to_owned(),
                        });
                    }
                    Some(GatewayCommand::VoiceLeave { guild_id }) => {
                        let payload = json!({
                            "op": 4,
                            "d": { "guild_id": guild_id, "channel_id": null, "self_mute": false, "self_deaf": false }
                        });
                        socket.send(Message::Text(payload.to_string().into())).await
                            .context("não foi possível pedir saída do canal de voz")?;
                        voice.reset();
                        let _ = events.send(UiEvent::VoiceStatus {
                            channel_id: None,
                            connected: false,
                            text: "Saindo do canal de voz…".to_owned(),
                        });
                    }
                    None => commands_open = false,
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
                            0 => {
                                let name = payload["t"].as_str().unwrap_or_default();
                                handle_voice_dispatch(name, &payload["d"], &mut voice, events);
                                dispatch_event(&payload, message_content_enabled, events);
                            }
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

/// Lê os eventos de voz que se referem ao próprio bot e atualiza a sessão de voz.
fn handle_voice_dispatch(name: &str, data: &Value, voice: &mut VoiceSignal, events: &Sender<UiEvent>) {
    match name {
        "READY" => {
            voice.bot_id = data["user"]["id"].as_str().map(str::to_owned);
        }
        "VOICE_STATE_UPDATE" => {
            if data["user_id"].as_str() != voice.bot_id.as_deref() {
                return;
            }
            voice.session_id = data["session_id"].as_str().map(str::to_owned);
            match data["channel_id"].as_str() {
                Some(channel) => {
                    voice.channel_id = Some(channel.to_owned());
                    voice.guild_id = data["guild_id"].as_str().map(str::to_owned);
                }
                None => {
                    // O bot saiu do canal (ou foi desconectado pelo Discord).
                    voice.reset();
                    let _ = events.send(UiEvent::VoiceStatus {
                        channel_id: None,
                        connected: false,
                        text: "Saiu do canal de voz".to_owned(),
                    });
                    return;
                }
            }
            voice.try_start(events);
        }
        "VOICE_SERVER_UPDATE" => {
            let (Some(token), Some(guild_id), Some(endpoint)) = (
                data["token"].as_str(),
                data["guild_id"].as_str(),
                data["endpoint"].as_str(),
            ) else {
                return;
            };
            voice.server = Some(VoiceServer {
                guild_id: guild_id.to_owned(),
                token: token.to_owned(),
                endpoint: endpoint.to_owned(),
            });
            voice.try_start(events);
        }
        _ => {}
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
    events: &Sender<UiEvent>,
) {
    let name = payload["t"].as_str().unwrap_or_default();
    let data = &payload["d"];

    match name {
        "READY" | "RESUMED" => {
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
            // Quem já está em canais de voz do servidor.
            if let Some(states) = data["voice_states"].as_array() {
                for state in states {
                    send_voice_state(state, events);
                }
            }
        }
        "VOICE_STATE_UPDATE" => send_voice_state(data, events),
        "MESSAGE_CREATE" => {
            if let Ok(message) = serde_json::from_value::<DiscordMessage>(data.clone()) {
                let _ = events.send(UiEvent::MessageCreated(message));
            }
        }
        "GUILD_DELETE" => {
            // unavailable=true é indisponibilidade temporária, não a saída do servidor.
            if data["unavailable"].as_bool() != Some(true) {
                if let Some(id) = data["id"].as_str() {
                    let _ = events.send(UiEvent::GuildRemoved(id.to_owned()));
                }
            }
        }
        _ => {}
    }
}

fn send_voice_state(state: &Value, events: &Sender<UiEvent>) {
    let Some(user_id) = state["user_id"].as_str() else { return };
    let _ = events.send(UiEvent::VoiceStateChanged {
        user_id: user_id.to_owned(),
        channel_id: state["channel_id"].as_str().map(str::to_owned),
    });
}
