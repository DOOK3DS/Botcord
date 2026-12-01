use anyhow::{anyhow, bail, Context, Result};
use flate2::{Decompress, FlushDecompress, Status};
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
use crate::discord::normalize_gateway_url;
use crate::events::UiEvent;
use crate::voice::{self, SelfState, VoiceSessionParams};

const GUILDS_INTENT: u64 = 1 << 0;
const GUILD_MEMBERS_INTENT: u64 = 1 << 1;
const GUILD_VOICE_STATES_INTENT: u64 = 1 << 7;
const GUILD_PRESENCES_INTENT: u64 = 1 << 8;
const GUILD_MESSAGES_INTENT: u64 = 1 << 9;
const MESSAGE_CONTENT_INTENT: u64 = 1 << 15;
const BASE_RETRY_DELAY: Duration = Duration::from_secs(2);
const MAX_RETRY_DELAY: Duration = Duration::from_secs(60);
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

const ZLIB_STREAM_SUFFIX: [u8; 4] = [0x00, 0x00, 0xff, 0xff];
const MAX_GATEWAY_COMPRESSED_BYTES: usize = 1 * 1024 * 1024;
const MAX_GATEWAY_DECOMPRESSED_BYTES: usize = 8 * 1024 * 1024;

/// Decodificador incremental do transporte zlib-stream do Discord.
/// A instância é criada por conexão WebSocket e preserva o estado DEFLATE entre
/// mensagens; o sufixo de flush delimita cada JSON, não um novo fluxo zlib.
struct GatewayInflater {
    decompressor: Decompress,
    pending: Vec<u8>,
}

impl Default for GatewayInflater {
    fn default() -> Self {
        Self {
            decompressor: Decompress::new(true),
            pending: Vec::with_capacity(16 * 1024),
        }
    }
}

impl GatewayInflater {
    fn push(&mut self, chunk: &[u8]) -> Result<Option<Vec<u8>>> {
        if self.pending.len().saturating_add(chunk.len()) > MAX_GATEWAY_COMPRESSED_BYTES {
            bail!("quadro comprimido do Gateway excedeu o limite de segurança");
        }
        self.pending.extend_from_slice(chunk);
        if !self.pending.ends_with(&ZLIB_STREAM_SUFFIX) {
            return Ok(None);
        }

        let mut output = Vec::with_capacity(64 * 1024);
        let mut input_offset = 0usize;
        loop {
            if output.len() >= MAX_GATEWAY_DECOMPRESSED_BYTES {
                bail!("JSON descomprimido do Gateway excedeu o limite de segurança");
            }
            if output.capacity().saturating_sub(output.len()) < 16 * 1024 {
                output.reserve(64 * 1024);
            }

            let input_before = self.decompressor.total_in();
            let output_before = self.decompressor.total_out();
            let status = self
                .decompressor
                .decompress_vec(
                    &self.pending[input_offset..],
                    &mut output,
                    FlushDecompress::Sync,
                )
                .context("não foi possível descomprimir o fluxo zlib do Gateway")?;
            let consumed = (self.decompressor.total_in() - input_before) as usize;
            let produced = (self.decompressor.total_out() - output_before) as usize;
            input_offset = input_offset.saturating_add(consumed);

            if output.len() > MAX_GATEWAY_DECOMPRESSED_BYTES {
                bail!("JSON descomprimido do Gateway excedeu o limite de segurança");
            }
            if status == Status::StreamEnd {
                bail!("o fluxo zlib-stream do Gateway terminou inesperadamente");
            }
            if status == Status::BufError {
                if consumed == 0 && produced == 0 {
                    // Sem bytes restantes e sem saída pendente, a chamada adicional
                    // não pode avançar. Com entrada restante, aumentamos a saída e
                    // tentamos novamente para evitar truncar quadros grandes.
                    if input_offset >= self.pending.len() {
                        break;
                    }
                    output.reserve(64 * 1024);
                }
                continue;
            }
            if input_offset >= self.pending.len() {
                break;
            }
            if consumed == 0 && produced == 0 {
                bail!("o decodificador zlib do Gateway não avançou");
            }
        }

        if input_offset != self.pending.len() {
            bail!("o decodificador zlib não consumiu todo o quadro do Gateway");
        }
        self.pending.clear();
        Ok(Some(output))
    }
}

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

/// Estado de sessão do Gateway oficial do bot. Mantido apenas em memória:
/// o token e o identificador de sessão nunca são gravados em config ou logs.
#[derive(Clone, Debug)]
struct GatewayResumeState {
    session_id: String,
    resume_gateway_url: String,
    sequence: Value,
}

/// Pedidos da interface que passam pelo Gateway principal.
#[derive(Debug)]
pub enum GatewayCommand {
    VoiceJoin {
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
    VoiceLeave {
        guild_id: String,
    },
    SetSelfState {
        muted: bool,
        deafened: bool,
    },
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
    let mut resume_state: Option<GatewayResumeState> = None;
    let mut reconnect_attempt = 0u32;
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
            &mut resume_state,
            &mut reconnect_attempt,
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
                    resume_state = None;
                    if let Some(next) = level.next() {
                        level = next;
                        reconnect_attempt = 0;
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

        let delay = reconnect_delay(&mut reconnect_attempt);
        let _ = events.send(UiEvent::GatewayPhase(GatewayPhase::Reconnecting));
        tokio::select! {
            _ = tokio::time::sleep(delay) => {},
            changed = cancel.changed() => {
                if changed.is_err() || *cancel.borrow() {
                    return;
                }
            }
        }
    }
}

fn reconnect_delay(attempt: &mut u32) -> Duration {
    *attempt = attempt.saturating_add(1);
    let exponent = (*attempt).min(6);
    let base_ms = BASE_RETRY_DELAY.as_millis() as u64 * (1u64 << exponent.saturating_sub(1));
    let capped_ms = base_ms.min(MAX_RETRY_DELAY.as_millis() as u64);
    let jitter_seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos() as u64;
    let jitter_percent = 80 + (jitter_seed % 41); // 80–120%, evita reconexões sincronizadas.
    let jittered_ms = capped_ms.saturating_mul(jitter_percent) / 100;
    Duration::from_millis(jittered_ms.min(MAX_RETRY_DELAY.as_millis() as u64))
}

fn invalid_session_delay() -> Duration {
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos() as u64;
    Duration::from_millis(1_000 + seed % 4_000)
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
    noise_suppression: bool,
    noise_cancellation: bool,
    echo_cancellation: bool,
    auto_gain_control: bool,
    dynamic_compression: bool,
    echo_delay_ms: u16,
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
            noise_suppression: self.noise_suppression,
            noise_cancellation: self.noise_cancellation,
            echo_cancellation: self.echo_cancellation,
            auto_gain_control: self.auto_gain_control,
            dynamic_compression: self.dynamic_compression,
            echo_delay_ms: self.echo_delay_ms,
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
    resume_state: &mut Option<GatewayResumeState>,
    reconnect_attempt: &mut u32,
) -> Result<()> {
    let resume_url = resume_state.as_ref().map(|state| state.resume_gateway_url.clone());
    let connect_url = match resume_url {
        Some(raw) => match normalize_gateway_url(&raw) {
            Ok(normalized) => normalized,
            Err(_) => {
                *resume_state = None;
                url.to_owned()
            }
        },
        None => url.to_owned(),
    };
    // `into_client_request` consome o valor. Mantemos `connect_url` disponível
    // para montar mensagens de diagnóstico caso o handshake falhe ou expire.
    let mut request = connect_url
        .clone()
        .into_client_request()
        .context("o endereço do Gateway retornado pelo Discord é inválido")?;
    request.headers_mut().insert(
        USER_AGENT,
        HeaderValue::from_static("Botcord/0.3.2"),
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
                    "tempo esgotado ao abrir o WebSocket do Discord após {} segundos (URL: {connect_url})",
                    CONNECT_TIMEOUT.as_secs()
                )),
                Ok(Err(error)) => return Err(describe_connect_error(error, &connect_url)),
                Ok(Ok(connection)) => connection,
            }
        }
    };

    let mut inflater = GatewayInflater::default();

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

    let hello_json: Value = match hello {
        Message::Text(text) => serde_json::from_str(text.as_str())
            .context("o HELLO do Gateway continha JSON inválido")?,
        Message::Binary(bytes) => {
            let decoded = inflater
                .push(bytes.as_ref())?
                .context("o HELLO comprimido do Gateway veio incompleto")?;
            serde_json::from_slice(&decoded)
                .context("o HELLO descomprimido do Gateway continha JSON inválido")?
        }
        other => return Err(anyhow!("o primeiro quadro do Gateway não era HELLO: {other:?}")),
    };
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

    let authentication = if let Some(state) = resume_state.as_ref() {
        json!({
            "op": 6,
            "d": {
                "token": token,
                "session_id": state.session_id,
                "seq": state.sequence
            }
        })
    } else {
        json!({
            "op": 2,
            "d": {
                "token": token,
                "intents": level.intents(),
                "properties": {
                    "os": std::env::consts::OS,
                    "browser": "Botcord",
                    "device": "Botcord"
                },
                "large_threshold": 50
            }
        })
    };
    let auth_context = if resume_state.is_some() {
        "não foi possível enviar RESUME ao Gateway"
    } else {
        "não foi possível enviar IDENTIFY ao Gateway"
    };
    socket
        .send(Message::Text(authentication.to_string().into()))
        .await
        .context(auth_context)?;

    let mut sequence: Value = resume_state
        .as_ref()
        .map(|state| state.sequence.clone())
        .unwrap_or(Value::Null);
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
                    Some(GatewayCommand::VoiceJoin {
                        guild_id, channel_id, input_device, output_device, noise_suppression, noise_cancellation,
                        echo_cancellation, auto_gain_control, dynamic_compression, echo_delay_ms,
                    }) => {
                        voice.reset();
                        voice.guild_id = Some(guild_id.clone());
                        voice.channel_id = Some(channel_id.clone());
                        voice.input_device = input_device;
                        voice.output_device = output_device;
                        voice.noise_suppression = noise_suppression;
                        voice.noise_cancellation = noise_cancellation;
                        voice.echo_cancellation = echo_cancellation;
                        voice.auto_gain_control = auto_gain_control;
                        voice.dynamic_compression = dynamic_compression;
                        voice.echo_delay_ms = echo_delay_ms.clamp(0, 250);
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

                let message = incoming.context("falha ao receber dados do Gateway")?;
                let decoded_payloads: Vec<Vec<u8>> = match message {
                    Message::Text(text) => vec![text.as_bytes().to_vec()],
                    Message::Binary(bytes) => match inflater.push(bytes.as_ref())? {
                        Some(decoded) => vec![decoded],
                        None => Vec::new(),
                    },
                    Message::Ping(data) => {
                        socket.send(Message::Pong(data)).await
                            .context("falha ao responder ao ping do WebSocket")?;
                        Vec::new()
                    }
                    Message::Close(frame) => {
                        if let Some(frame) = frame {
                            let code = u16::from(frame.code);
                            let reason = frame.reason;
                            if matches!(code, 4007 | 4009) {
                                *resume_state = None;
                            }
                            return Err(anyhow!("o Discord fechou o Gateway (código {code}): {reason}"));
                        }
                        return Err(anyhow!("o Discord fechou o Gateway sem informar um código"));
                    }
                    _ => Vec::new(),
                };

                // Uma moldura zlib pode conter mais de um objeto JSON concatenado.
                for decoded in decoded_payloads {
                    let stream = serde_json::Deserializer::from_slice(&decoded).into_iter::<Value>();
                    for payload in stream {
                        let payload = payload.context("o Gateway enviou um JSON inválido")?;
                        if !payload["s"].is_null() {
                            sequence = payload["s"].clone();
                            if let Some(state) = resume_state.as_mut() {
                                state.sequence = sequence.clone();
                            }
                        }

                        match payload["op"].as_u64().unwrap_or(0) {
                            0 => {
                                let name = payload["t"].as_str().unwrap_or_default();
                                if name == "READY" {
                                    if let (Some(session_id), Some(resume_gateway_url)) = (
                                        payload["d"]["session_id"].as_str(),
                                        payload["d"]["resume_gateway_url"].as_str(),
                                    ) {
                                        *resume_state = Some(GatewayResumeState {
                                            session_id: session_id.to_owned(),
                                            resume_gateway_url: resume_gateway_url.to_owned(),
                                            sequence: sequence.clone(),
                                        });
                                    }
                                    *reconnect_attempt = 0;
                                } else if name == "RESUMED" {
                                    if let Some(state) = resume_state.as_mut() {
                                        state.sequence = sequence.clone();
                                    }
                                    *reconnect_attempt = 0;
                                }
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
                            9 => {
                                let resumable = payload["d"].as_bool().unwrap_or(false);
                                if !resumable {
                                    *resume_state = None;
                                }
                                tokio::select! {
                                    _ = tokio::time::sleep(invalid_session_delay()) => {},
                                    changed = cancel.changed() => {
                                        let _ = changed;
                                        return Ok(());
                                    }
                                }
                                return Err(anyhow!(if resumable {
                                    "o Discord pediu uma nova tentativa de retomada da sessão (INVALID_SESSION retomável)"
                                } else {
                                    "o Discord invalidou a sessão; será necessário enviar IDENTIFY novamente"
                                }));
                            }
                            10 => return Err(anyhow!("o Discord enviou HELLO novamente durante uma sessão ativa")),
                            11 => heartbeat_waiting_for_ack = false,
                            _ => {}
                        }
                    }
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

#[cfg(test)]
mod zlib_stream_tests {
    use super::GatewayInflater;

    #[test]
    fn inflater_waits_for_sync_flush_suffix_and_decodes_json() {
        let compressed = [
            0x78, 0x9c, 0xaa, 0x56, 0xca, 0x2f, 0x50, 0xb2, 0x32, 0xd4, 0x51,
            0x4a, 0x51, 0xb2, 0x32, 0xaa, 0x05, 0x00, 0x00, 0x00, 0xff, 0xff,
        ];
        let mut inflater = GatewayInflater::default();
        assert!(inflater.push(&compressed[..19]).expect("parcial válido").is_none());
        let decoded = inflater.push(&compressed[19..]).expect("fluxo válido").expect("flush completo");
        assert_eq!(decoded, br#"{"op":1,"d":2}"#);
    }

    #[test]
    fn inflater_keeps_context_between_gateway_payloads() {
        let first = [
            0x78, 0x9c, 0xaa, 0x56, 0xca, 0x2f, 0x50, 0xb2, 0x32, 0xd4, 0x51,
            0x4a, 0x51, 0xb2, 0x32, 0xaa, 0x05, 0x00, 0x00, 0x00, 0xff, 0xff,
        ];
        let second = [
            0xaa, 0x86, 0xf0, 0x20, 0xdc, 0xbc, 0xd2, 0x9c, 0x9c, 0x5a,
            0x00, 0x00, 0x00, 0x00, 0xff, 0xff,
        ];
        let mut inflater = GatewayInflater::default();
        assert_eq!(inflater.push(&first).unwrap().unwrap(), br#"{"op":1,"d":2}"#);
        assert_eq!(inflater.push(&second).unwrap().unwrap(), br#"{"op":11,"d":null}"#);
    }
}

#[cfg(test)]
mod resume_tests {
    use super::{reconnect_delay, GatewayResumeState};
    use serde_json::json;
    use std::time::Duration;

    #[test]
    fn reconnect_backoff_is_bounded_and_progressive() {
        let mut attempt = 0;
        let first = reconnect_delay(&mut attempt);
        let second = reconnect_delay(&mut attempt);
        let final_delay = (0..10).fold(Duration::ZERO, |_, _| reconnect_delay(&mut attempt));
        assert!(first >= Duration::from_millis(1_600));
        assert!(second >= Duration::from_millis(3_200));
        assert!(final_delay <= Duration::from_secs(60));
    }

    #[test]
    fn resume_state_contains_only_gateway_session_fields() {
        let state = GatewayResumeState {
            session_id: "session".into(),
            resume_gateway_url: "wss://gateway.example".into(),
            sequence: json!(42),
        };
        assert_eq!(state.session_id, "session");
        assert_eq!(state.sequence, 42);
        assert!(!format!("{state:?}").contains("token"));
    }
}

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
                crate::config::log_line(&format!("gateway: {} recebeu {} servidor(es) no pacote inicial", name, guilds.len()));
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
            crate::config::log_line(&format!("gateway: GUILD_CREATE servidor={}", data["id"].as_str().unwrap_or("?")));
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
                let _ = events.send(UiEvent::PresenceUpdate { guild_id, user_id, status });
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
    })
}

fn parse_presence(value: &Value) -> Option<(String, String)> {
    let user_id = value["user"]["id"].as_str()?.to_owned();
    let status = value["status"].as_str().unwrap_or("offline").to_owned();
    Some((user_id, status))
}
