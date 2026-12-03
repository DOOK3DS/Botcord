use anyhow::{anyhow, Context, Result};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::sync::{atomic::Ordering, mpsc::Sender, Arc};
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

use crate::models::{DiscordMessage, Guild, Member};
use crate::events::UiEvent;
use crate::voice::{self, SelfState, VoiceSessionParams};

const GUILDS_INTENT: u64 = 1 << 0;
const GUILD_MEMBERS_INTENT: u64 = 1 << 1;
const GUILD_VOICE_STATES_INTENT: u64 = 1 << 7;
const GUILD_PRESENCES_INTENT: u64 = 1 << 8;
const GUILD_MESSAGES_INTENT: u64 = 1 << 9;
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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum GatewayPhase {
    #[default]
    Idle,
    Connecting,
    Authenticating,
    Online { message_content: bool },
    #[allow(dead_code)]
    Reconnecting,
    #[allow(dead_code)]
    Failed,
}

/// Pedidos da interface que passam pelo Gateway principal.
#[derive(Debug)]
pub enum GatewayCommand {
    VoiceJoin {
        guild_id: String,
        channel_id: String,
        input_device: Option<String>,
        output_device: Option<String>,
    },
    VoiceLeave {
        guild_id: String,
    },
    SetSelfState {
        muted: bool,
        deafened: bool,
    },
    SetPresence {
        status: String,
    },
}

/// Status aceitos pelo Discord para o próprio bot.
pub const PRESENCE_STATUSES: [&str; 4] = ["online", "idle", "dnd", "invisible"];

/// Status atual guardado no estado compartilhado; vazio equivale a online.
fn current_presence(self_state: &SelfState) -> String {
    match self_state.presence.lock() {
        Ok(value) if !value.is_empty() => value.clone(),
        _ => "online".to_owned(),
    }
}

/// Corpo de presença usado no IDENTIFY (op 2) e na atualização (op 3).
fn presence_body(status: &str) -> Value {
    json!({ "since": Value::Null, "activities": [], "status": status, "afk": status == "idle" })
}

/// Intents privilegiados são opcionais. Se o Discord recusar com 4014, o app desce
/// um nível: primeiro tira membros e presença, depois o conteúdo das mensagens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IntentLevel {
    Full,
    WithoutMembers,
    Minimal,
}

impl IntentLevel {
    fn intents(self) -> u64 {
        let base = GUILDS_INTENT | GUILD_VOICE_STATES_INTENT | GUILD_MESSAGES_INTENT;
        match self {
            IntentLevel::Full => base | GUILD_MEMBERS_INTENT | GUILD_PRESENCES_INTENT | MESSAGE_CONTENT_INTENT,
            IntentLevel::WithoutMembers => base | MESSAGE_CONTENT_INTENT,
            IntentLevel::Minimal => base,
        }
    }

    fn members(self) -> bool {
        self == IntentLevel::Full
    }

    fn message_content(self) -> bool {
        self != IntentLevel::Minimal
    }

    fn next(self) -> Option<Self> {
        match self {
            IntentLevel::Full => Some(IntentLevel::WithoutMembers),
            IntentLevel::WithoutMembers => Some(IntentLevel::Minimal),
            IntentLevel::Minimal => None,
        }
    }
}

pub async fn run_gateway(
    token: String,
    url: String,
    events: Sender<UiEvent>,
    mut cancel: watch::Receiver<bool>,
    mut commands: tokio_mpsc::UnboundedReceiver<GatewayCommand>,
    self_state: Arc<SelfState>,
) {
    let mut level = IntentLevel::Full;
    let _ = events.send(UiEvent::GatewayPhase(GatewayPhase::Connecting));

    loop {
        if *cancel.borrow() {
            return;
        }

        match connect_and_listen(
            &token,
            &url,
            level,
            &events,
            cancel.clone(),
            &mut commands,
            &self_state,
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

                // 4014 depois do IDENTIFY: algum intent privilegiado não está habilitado.
                // Só então reduzimos o nível. Nunca usar isso para HTTP 400 do handshake.
                if details.contains("código 4014") {
                    if let Some(next) = level.next() {
                        level = next;
                        let _ = events.send(UiEvent::GatewayStatus(format!(
                            "Intent privilegiado não habilitado no Developer Portal; conectando em modo reduzido ({})…",
                            describe_level(level)
                        )));
                        continue;
                    }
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

fn describe_level(level: IntentLevel) -> &'static str {
    match level {
        IntentLevel::Full => "completo",
        IntentLevel::WithoutMembers => "sem membros e presença",
        IntentLevel::Minimal => "mínimo",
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
    input_device: Option<String>,
    output_device: Option<String>,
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

    /// Inicia a sessão de voz assim que houver todos os dados do Gateway.
    fn try_start(&mut self, events: &Sender<UiEvent>, self_state: &Arc<SelfState>) {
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
            input_device: self.input_device.clone(),
            output_device: self.output_device.clone(),
        };
        let (cancel_tx, cancel_rx) = watch::channel(false);
        self.cancel = Some(cancel_tx);
        tokio::spawn(voice::run(params, events.clone(), cancel_rx, self_state.clone()));
    }
}

/// Payload do opcode 4 (Voice State Update). Sem canal, o bot sai da voz.
fn voice_state_payload(guild_id: &str, channel_id: Option<&str>, self_state: &SelfState) -> Value {
    let deafened = self_state.deafened.load(Ordering::Relaxed);
    let muted = self_state.muted.load(Ordering::Relaxed) || deafened;
    json!({
        "op": 4,
        "d": {
            "guild_id": guild_id,
            "channel_id": channel_id,
            "self_mute": muted,
            "self_deaf": deafened
        }
    })
}

async fn connect_and_listen(
    token: &str,
    url: &str,
    level: IntentLevel,
    events: &Sender<UiEvent>,
    mut cancel: watch::Receiver<bool>,
    commands: &mut tokio_mpsc::UnboundedReceiver<GatewayCommand>,
    self_state: &Arc<SelfState>,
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
            "intents": level.intents(),
            "properties": {
                "os": std::env::consts::OS,
                "browser": "Botcord",
                "device": "Botcord"
            },
            "large_threshold": 50,
            "presence": presence_body(&current_presence(self_state))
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
                    Some(GatewayCommand::VoiceJoin { guild_id, channel_id, input_device, output_device }) => {
                        voice.reset();
                        voice.guild_id = Some(guild_id.clone());
                        voice.channel_id = Some(channel_id.clone());
                        voice.input_device = input_device;
                        voice.output_device = output_device;
                        let payload = voice_state_payload(&guild_id, Some(&channel_id), self_state);
                        socket.send(Message::Text(payload.to_string().into())).await
                            .context("não foi possível pedir entrada no canal de voz")?;
                        let _ = events.send(UiEvent::VoiceStatus {
                            channel_id: Some(channel_id),
                            connected: false,
                            text: "Entrando no canal de voz…".to_owned(),
                        });
                    }
                    Some(GatewayCommand::VoiceLeave { guild_id }) => {
                        let payload = voice_state_payload(&guild_id, None, self_state);
                        socket.send(Message::Text(payload.to_string().into())).await
                            .context("não foi possível pedir saída do canal de voz")?;
                        voice.reset();
                        let _ = events.send(UiEvent::VoiceStatus {
                            channel_id: None,
                            connected: false,
                            text: "Saindo do canal de voz…".to_owned(),
                        });
                    }
                    Some(GatewayCommand::SetPresence { status }) => {
                        if PRESENCE_STATUSES.contains(&status.as_str()) {
                            if let Ok(mut stored) = self_state.presence.lock() {
                                *stored = status.clone();
                            }
                            let payload = json!({ "op": 3, "d": presence_body(&status) });
                            socket.send(Message::Text(payload.to_string().into())).await
                                .context("não foi possível atualizar o status do bot")?;
                            let _ = events.send(UiEvent::PresenceChanged { status });
                        }
                    }
                    Some(GatewayCommand::SetSelfState { muted, deafened }) => {
                        self_state.muted.store(muted, Ordering::Relaxed);
                        self_state.deafened.store(deafened, Ordering::Relaxed);
                        if let (Some(guild_id), Some(channel_id)) = (voice.guild_id.clone(), voice.channel_id.clone()) {
                            let payload = voice_state_payload(&guild_id, Some(&channel_id), self_state);
                            socket.send(Message::Text(payload.to_string().into())).await
                                .context("não foi possível atualizar o estado de voz")?;
                        }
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
                                handle_voice_dispatch(name, &payload["d"], &mut voice, events, self_state);
                                for outgoing in dispatch_event(&payload, level, events) {
                                    socket.send(Message::Text(outgoing.to_string().into())).await
                                        .context("falha ao pedir dados ao Gateway")?;
                                }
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

/// Lê os eventos de voz relacionados ao próprio bot e inicia a sessão quando possível.
fn handle_voice_dispatch(
    name: &str,
    data: &Value,
    voice: &mut VoiceSignal,
    events: &Sender<UiEvent>,
    self_state: &Arc<SelfState>,
) {
    match name {
        "READY" => {
            voice.bot_id = data["user"]["id"].as_str().map(str::to_owned);
        }
        "VOICE_STATE_UPDATE" => {
            if data["user_id"].as_str() != voice.bot_id.as_deref() {
                return;
            }
            crate::config::log_line(&format!("gateway: VOICE_STATE_UPDATE canal={} tam_session={}", data["channel_id"].as_str().unwrap_or("nenhum"), data["session_id"].as_str().map(str::len).unwrap_or(0)));
            voice.session_id = data["session_id"].as_str().map(str::to_owned);
            match data["channel_id"].as_str() {
                Some(channel) => {
                    voice.channel_id = Some(channel.to_owned());
                    voice.guild_id = data["guild_id"].as_str().map(str::to_owned);
                }
                None => {
                    voice.reset();
                    let _ = events.send(UiEvent::VoiceStatus {
                        channel_id: None,
                        connected: false,
                        text: "Saiu do canal de voz".to_owned(),
                    });
                    return;
                }
            }
            voice.try_start(events, self_state);
        }
        "VOICE_SERVER_UPDATE" => {
            let (Some(token), Some(guild_id), Some(endpoint)) = (
                data["token"].as_str(),
                data["guild_id"].as_str(),
                data["endpoint"].as_str(),
            ) else {
                return;
            };
            crate::config::log_line(&format!("gateway: VOICE_SERVER_UPDATE endpoint={endpoint}"));
            voice.server = Some(VoiceServer {
                guild_id: guild_id.to_owned(),
                token: token.to_owned(),
                endpoint: endpoint.to_owned(),
            });
            voice.try_start(events, self_state);
        }
        _ => {}
    }
}

/// Converte o erro do `tungstenite` em um diagnóstico útil. Para respostas HTTP que
/// não são 101, mostra status, cabeçalhos relevantes e o início do corpo.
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

/// Trata os eventos gerais do Gateway. Retorna mensagens que precisam ser enviadas ao
/// Discord em resposta (por exemplo, pedido de membros depois de GUILD_CREATE).
fn dispatch_event(payload: &Value, level: IntentLevel, events: &Sender<UiEvent>) -> Vec<Value> {
    let name = payload["t"].as_str().unwrap_or_default();
    let data = &payload["d"];
    let mut outgoing = Vec::new();

    match name {
        "READY" | "RESUMED" => {
            let _ = events.send(UiEvent::GatewayPhase(GatewayPhase::Online {
                message_content: level.message_content(),
            }));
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
            if let Some(states) = data["voice_states"].as_array() {
                for state in states {
                    send_voice_state(state, events);
                }
            }
            // Pede todos os membros com presença. Precisa dos intents de membros e presença.
            if level.members() {
                if let Some(guild_id) = data["id"].as_str() {
                    outgoing.push(json!({
                        "op": 8,
                        "d": { "guild_id": guild_id, "query": "", "limit": 0, "presences": true }
                    }));
                }
            }
        }
        "GUILD_MEMBERS_CHUNK" => {
            let guild_id = data["guild_id"].as_str().unwrap_or_default().to_owned();
            let members: Vec<Member> = data["members"]
                .as_array()
                .map(|items| items.iter().filter_map(parse_member).collect())
                .unwrap_or_default();
            let presences: Vec<(String, String)> = data["presences"]
                .as_array()
                .map(|items| items.iter().filter_map(parse_presence).collect())
                .unwrap_or_default();
            // Aproveita a mesma carga para os status personalizados que já vierem.
            if let Some(items) = data["presences"].as_array() {
                for presence in items {
                    let Some((user_id, _)) = parse_presence(presence) else { continue };
                    if let Some(text) = parse_custom_status(presence) {
                        let _ = events.send(UiEvent::CustomStatusChanged {
                            guild_id: guild_id.clone(),
                            user_id,
                            text: Some(text),
                        });
                    }
                }
            }
            let _ = events.send(UiEvent::MembersChunk { guild_id, members, presences });
        }
        "GUILD_MEMBER_ADD" | "GUILD_MEMBER_UPDATE" => {
            let guild_id = data["guild_id"].as_str().unwrap_or_default().to_owned();
            if let Some(member) = parse_member(data) {
                let _ = events.send(UiEvent::MemberUpsert { guild_id, member });
            }
        }
        "GUILD_MEMBER_REMOVE" => {
            let guild_id = data["guild_id"].as_str().unwrap_or_default().to_owned();
            if let Some(user_id) = data["user"]["id"].as_str() {
                let _ = events.send(UiEvent::MemberRemoved {
                    guild_id,
                    user_id: user_id.to_owned(),
                });
            }
        }
        "PRESENCE_UPDATE" => {
            let guild_id = data["guild_id"].as_str().unwrap_or_default().to_owned();
            if let Some((user_id, status)) = parse_presence(data) {
                let _ = events.send(UiEvent::PresenceUpdate {
                    guild_id: guild_id.clone(),
                    user_id: user_id.clone(),
                    status,
                });
                // O status personalizado vem na mesma presença; pode ser removido,
                // por isso mandamos `None` para limpar o texto antigo.
                let text = parse_custom_status(data);
                let _ = events.send(UiEvent::CustomStatusChanged { guild_id, user_id, text });
            }
        }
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
        "VOICE_STATE_UPDATE" => send_voice_state(data, events),
        _ => {}
    }
    outgoing
}

fn send_voice_state(state: &Value, events: &Sender<UiEvent>) {
    let Some(user_id) = state["user_id"].as_str() else { return };
    // O nome vem embutido no evento (`member`), então o canal de voz mostra
    // quem está dentro mesmo sem o intent de membros habilitado.
    let name = state["member"]["nick"]
        .as_str()
        .filter(|name| !name.is_empty())
        .or_else(|| state["member"]["user"]["global_name"].as_str().filter(|name| !name.is_empty()))
        .or_else(|| state["member"]["user"]["username"].as_str())
        .map(str::to_owned);
    let _ = events.send(UiEvent::VoiceStateChanged {
        user_id: user_id.to_owned(),
        channel_id: state["channel_id"].as_str().map(str::to_owned),
        name,
    });
}

/// O Discord manda moldura e placa no próprio objeto do membro (o que vale
/// naquele servidor); o objeto `user` só traz o dado global às vezes. Lemos os
/// dois níveis, dando preferência ao do membro.
fn cosmetic(value: &Value, user: &Value, key: &str) -> Option<serde_json::Value> {
    value
        .get(key)
        .filter(|item| !item.is_null())
        .or_else(|| user.get(key).filter(|item| !item.is_null()))
        .cloned()
}

fn profile_effect(value: &Value, user: &Value) -> Option<serde_json::Value> {
    cosmetic(value, user, "profile_effect")
        .or_else(|| cosmetic(value, user, "profileEffect"))
        .or_else(|| {
            let col = value.get("collectibles").filter(|v| !v.is_null())
                .or_else(|| user.get("collectibles").filter(|v| !v.is_null()));
            col.and_then(|c| c.get("profile_effect").filter(|v| !v.is_null()).cloned())
                .or_else(|| col.and_then(|c| c.get("profileEffect").filter(|v| !v.is_null()).cloned()))
        })
        .or_else(|| {
            // O membro também pode trazer apenas o id do efeito equipado.
            value["profile_effect_id"]
                .as_str()
                .filter(|id| !id.is_empty())
                .map(|id| serde_json::json!({ "id": id }))
        })
}

/// Bio do membro. O Discord manda uma bio específica do servidor; ela é a
/// única disponível para bots (o perfil global exige conta de usuário).
fn member_bio(value: &Value, user: &Value) -> Option<String> {
    value["bio"]
        .as_str()
        .or_else(|| user["bio"].as_str())
        .map(str::trim)
        .filter(|bio| !bio.is_empty())
        .map(str::to_owned)
}

fn parse_member(value: &Value) -> Option<Member> {
    let user = &value["user"];
    let user_id = user["id"].as_str()?.to_owned();
    let name = value["nick"]
        .as_str()
        .filter(|name| !name.is_empty())
        .or_else(|| user["global_name"].as_str().filter(|name| !name.is_empty()))
        .or_else(|| user["username"].as_str())
        .unwrap_or("?")
        .to_owned();
    let roles = value["roles"]
        .as_array()
        .map(|items| items.iter().filter_map(|role| role.as_str().map(str::to_owned)).collect())
        .unwrap_or_default();
    Some(Member {
        user_id,
        name,
        avatar: user["avatar"].as_str().map(str::to_owned),
        roles,
        bot: user["bot"].as_bool().unwrap_or(false),
        status: "offline".to_owned(),
        avatar_decoration_data: cosmetic(value, user, "avatar_decoration_data"),
        collectibles: cosmetic(value, user, "collectibles"),
        profile_effect: profile_effect(value, user),
        bio: member_bio(value, user),
    })
}

fn parse_presence(value: &Value) -> Option<(String, String)> {
    let user_id = value["user"]["id"].as_str()?.to_owned();
    let status = value["status"].as_str().unwrap_or("offline").to_owned();
    Some((user_id, status))
}

/// Texto do status personalizado (atividade do tipo 4). O Discord manda o que
/// a pessoa escreveu em `state`; quando só há emoji, não existe texto.
fn parse_custom_status(value: &Value) -> Option<String> {
    value["activities"]
        .as_array()?
        .iter()
        .find(|activity| activity["type"].as_u64() == Some(4))
        .and_then(|activity| activity["state"].as_str())
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::{parse_custom_status, parse_member};
    use serde_json::json;

    #[test]
    fn le_status_personalizado_da_atividade_tipo_4() {
        let value = json!({
            "user": { "id": "1" },
            "status": "online",
            "activities": [
                { "type": 0, "name": "Jogando" },
                { "type": 4, "state": "  tomando café  ", "emoji": { "name": "☕" } }
            ]
        });
        assert_eq!(parse_custom_status(&value).as_deref(), Some("tomando café"));
    }

    #[test]
    fn status_personalizado_vazio_ou_so_emoji_vira_none() {
        let value = json!({
            "activities": [
                { "type": 4, "state": "   ", "emoji": { "name": "☕" } },
                { "type": 4, "emoji": { "name": "🎮" } }
            ]
        });
        assert_eq!(parse_custom_status(&value), None);
    }

    #[test]
    fn parse_member_le_moldura_e_placa_do_nivel_do_membro() {
        let value = json!({
            "user": { "id": "1", "username": "ana", "avatar": "abc" },
            "roles": [],
            "avatar_decoration_data": { "asset": "a_1", "sku_id": "22" },
            "collectibles": { "nameplate": { "asset": "nameplates/x/", "sku_id": "3" } },
            "profile_effect": { "id": "fx1" }
        });
        let member = parse_member(&value).expect("membro válido");
        assert_eq!(member.avatar_decoration_data.expect("moldura")["asset"], "a_1");
        assert_eq!(member.collectibles.expect("placa")["nameplate"]["sku_id"], "3");
        assert_eq!(member.profile_effect.expect("efeito")["id"], "fx1");
    }

    #[test]
    fn parse_member_le_efeito_de_collectibles() {
        let value = json!({
            "user": { "id": "3", "username": "ca", "collectibles": { "profile_effect": { "sku_id": "99" } } },
            "roles": []
        });
        let member = parse_member(&value).expect("membro válido");
        assert_eq!(member.profile_effect.expect("efeito")["sku_id"], "99");
    }

    #[test]
    fn parse_member_le_bio_e_id_do_efeito() {
        let value = json!({
            "user": { "id": "4", "username": "duda" },
            "roles": [],
            "bio": "  texto do servidor  ",
            "profile_effect_id": "555"
        });
        let member = parse_member(&value).expect("membro válido");
        assert_eq!(member.bio.as_deref(), Some("texto do servidor"));
        assert_eq!(member.profile_effect.expect("efeito")["id"], "555");
    }

    #[test]
    fn parse_member_usa_o_objeto_do_usuario_como_alternativa() {
        let value = json!({
            "user": {
                "id": "2",
                "username": "bia",
                "avatar": null,
                "avatar_decoration_data": { "asset": "b_2" }
            },
            "avatar_decoration_data": null,
            "collectibles": null
        });
        let member = parse_member(&value).expect("membro válido");
        assert_eq!(member.avatar_decoration_data.expect("moldura")["asset"], "b_2");
        assert!(member.collectibles.is_none());
    }
}
