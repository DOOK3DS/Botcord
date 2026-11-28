//! Canal de voz: Voice Gateway v8, DAVE (criptografia ponta a ponta), UDP/RTP com
//! criptografia `aead_xchacha20_poly1305_rtpsize`, Opus e áudio do microfone/saída.
//!
//! Referência do protocolo: daveprotocol.com e a implementação do songbird.

use std::{
    collections::{HashMap, VecDeque},
    num::NonZeroU16,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::Sender,
        Arc,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{anyhow, bail, Context, Result};
use chacha20poly1305::{
    aead::{Aead, KeyInit, Payload},
    XChaCha20Poly1305, XNonce,
};
use davey::{DaveSession, MediaType, ProposalsOperationType};
use futures_util::{SinkExt, StreamExt};
use opus_rs::{Application, OpusDecoder, OpusEncoder};
use serde_json::{json, Value};
use tokio::{
    net::{TcpStream, UdpSocket},
    sync::watch,
    time::{interval, timeout, MissedTickBehavior},
};
use tokio_tungstenite::{connect_async, tungstenite::Message, MaybeTlsStream, WebSocketStream};

use crate::audio::{self, AudioEngine};
use crate::ui::UiEvent;

type WsStream = WebSocketStream<MaybeTlsStream<TcpStream>>;

const VOICE_WS_VERSION: u8 = 8;
const ENCRYPTION_MODE: &str = "aead_xchacha20_poly1305_rtpsize";
const OPUS_PAYLOAD_TYPE: u8 = 120;
/// Quadro Opus de silêncio (usado quando não há áudio para enviar).
const OPUS_SILENCE: [u8; 3] = [0xF8, 0xFF, 0xFE];
/// 20 ms a 48 kHz, por canal.
const FRAME_SAMPLES: usize = 960;
const CHANNELS: usize = 2;
const DAVE_MAGIC_MARKER: [u8; 2] = [0xFA, 0xFA];
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);

/// Estado de mudo e ensurdecido do próprio bot. Compartilhado com o Gateway principal.
#[derive(Default)]
pub struct SelfState {
    pub muted: AtomicBool,
    pub deafened: AtomicBool,
}

/// Dados recebidos pelo Gateway principal e as escolhas de áudio.
#[derive(Clone, Debug)]
pub struct VoiceSessionParams {
    pub guild_id: String,
    pub channel_id: String,
    pub user_id: String,
    pub session_id: String,
    pub token: String,
    pub endpoint: String,
    pub input_device: Option<String>,
    pub output_device: Option<String>,
}

/// Executa a sessão de voz até ser cancelada ou falhar.
pub async fn run(
    params: VoiceSessionParams,
    events: Sender<UiEvent>,
    cancel: watch::Receiver<bool>,
    self_state: Arc<SelfState>,
) {
    let channel_id = params.channel_id.clone();
    let _ = events.send(UiEvent::VoiceStatus {
        channel_id: Some(channel_id),
        connected: false,
        text: "Conectando ao canal de voz…".to_owned(),
    });

    let outcome = session(params, &events, cancel, self_state).await;
    let text = match &outcome {
        Ok(()) => "Saiu do canal de voz".to_owned(),
        Err(error) => format!("Conexão de voz encerrada: {error:#}"),
    };
    crate::config::log_line(&format!("voz: sessão terminou: {text}"));
    let _ = events.send(UiEvent::VoiceStatus {
        channel_id: None,
        connected: false,
        text,
    });
}

/// Mensagens que a sessão precisa enviar ao servidor de voz.
enum Outgoing {
    Json(Value),
    Binary(Vec<u8>),
}

/// Estado do protocolo DAVE (criptografia de ponta a ponta do áudio).
struct Dave {
    session: Option<DaveSession>,
    /// Versão de protocolo em uso. 0 = DAVE desligado.
    version: u16,
    pending: HashMap<u16, u16>,
    user_id: u64,
    channel_id: u64,
    recognized: Vec<u64>,
}

impl Dave {
    fn new(user_id: u64, channel_id: u64) -> Self {
        Self {
            session: None,
            version: 0,
            pending: HashMap::new(),
            user_id,
            channel_id,
            recognized: vec![user_id],
        }
    }

    fn enabled(&self) -> bool {
        self.version != 0
    }

    fn ready(&self) -> bool {
        self.session.as_ref().is_some_and(|session| session.is_ready())
    }

    /// Cria ou reinicia a sessão MLS e devolve a chave pública (opcode 26).
    fn reinit(&mut self) -> Result<Vec<Outgoing>> {
        let Some(version) = NonZeroU16::new(self.version) else {
            if let Some(session) = self.session.as_mut() {
                let _ = session.reset();
                session.set_passthrough_mode(true, Some(10));
            }
            return Ok(vec![]);
        };
        match self.session.as_mut() {
            Some(session) => session
                .reinit(version, self.user_id, self.channel_id, None)
                .map_err(|error| anyhow!("{error:?}"))?,
            None => {
                self.session = Some(
                    DaveSession::new(version, self.user_id, self.channel_id, None)
                        .map_err(|error| anyhow!("{error:?}"))?,
                );
            }
        }
        let session = self.session.as_mut().context("sessão DAVE ausente")?;
        let key_package = session
            .create_key_package()
            .map_err(|error| anyhow!("{error:?}"))?;
        let mut message = vec![26u8];
        message.extend_from_slice(&key_package);
        Ok(vec![Outgoing::Binary(message)])
    }

    fn on_external_sender(&mut self, data: &[u8]) {
        if let Some(session) = self.session.as_mut() {
            let _ = session.set_external_sender(data);
        }
    }

    /// Opcode 27: [27][tipo: 0 append | 1 revoke][propostas...]
    fn on_proposals(&mut self, data: &[u8]) -> Result<Vec<Outgoing>> {
        let Some(session) = self.session.as_mut() else { return Ok(vec![]) };
        let operation = match data.get(1) {
            Some(0) => ProposalsOperationType::APPEND,
            Some(1) => ProposalsOperationType::REVOKE,
            _ => bail!("operação de propostas MLS desconhecida"),
        };
        // O servidor pode citar um usuário antes de enviar o opcode 11 (clients connect).
        // Nesse caso, o ID vem no erro `UnexpectedUser(id)`: reconhecemos e tentamos de novo.
        // A assinatura MLS continua sendo verificada pelo davey.
        let mut expected = self.recognized.clone();
        let result = loop {
            match session.process_proposals(operation, &data[2..], Some(&expected)) {
                Ok(result) => break result,
                Err(error) => {
                    let text = format!("{error:?}");
                    match unexpected_user(&text) {
                        Some(user) if !expected.contains(&user) => {
                            crate::config::log_line("voz: DAVE reconheceu usuário antes do opcode 11");
                            expected.push(user);
                        }
                        _ => return Err(anyhow!(text)),
                    }
                }
            }
        };
        self.recognized = expected;
        // Opcode 28: [28][commit][welcome opcional]
        Ok(match result {
            Some(commit_welcome) => {
                let mut message = vec![28u8];
                message.extend_from_slice(&commit_welcome.commit);
                if let Some(welcome) = commit_welcome.welcome {
                    message.extend_from_slice(&welcome);
                }
                vec![Outgoing::Binary(message)]
            }
            None => vec![],
        })
    }

    /// Opcode 29: [29][transition_id u16][commit]
    fn on_commit(&mut self, transition_id: u16, commit: &[u8]) -> Result<Vec<Outgoing>> {
        let Some(session) = self.session.as_mut() else { return Ok(vec![]) };
        match session.process_commit(commit) {
            Ok(_) => Ok(self.ready_for_transition(transition_id)),
            Err(error) => {
                let mut out = vec![Outgoing::Json(json!({
                    "op": 31, "d": { "transition_id": transition_id }
                }))];
                out.extend(self.reinit()?);
                eprintln!("commit MLS inválido: {error:?}");
                Ok(out)
            }
        }
    }

    /// Opcode 30: [30][transition_id u16][welcome]
    fn on_welcome(&mut self, transition_id: u16, welcome: &[u8]) -> Result<Vec<Outgoing>> {
        let Some(session) = self.session.as_mut() else { return Ok(vec![]) };
        match session.process_welcome(welcome, None) {
            Ok(()) => {
                crate::config::log_line(&format!("voz: DAVE welcome aceito, pronto={}", self.ready()));
                Ok(self.ready_for_transition(transition_id))
            }
            Err(error) => {
                crate::config::log_line(&format!("voz: DAVE welcome recusado: {error:?}"));
                let mut out = vec![Outgoing::Json(json!({
                    "op": 31, "d": { "transition_id": transition_id }
                }))];
                out.extend(self.reinit()?);
                eprintln!("welcome MLS inválido: {error:?}");
                Ok(out)
            }
        }
    }

    fn ready_for_transition(&mut self, transition_id: u16) -> Vec<Outgoing> {
        // A documentação exige o op 23 depois de entrar no grupo do welcome; vale também para transition_id 0.
        self.pending.insert(transition_id, self.version);
        vec![Outgoing::Json(json!({
            "op": 23,
            "d": { "transition_id": transition_id, "protocol_version": self.version }
        }))]
    }

    /// Opcode 21: anuncia a troca de versão do protocolo.
    fn on_prepare_transition(&mut self, transition_id: u16, protocol_version: u16) -> Vec<Outgoing> {
        self.pending.insert(transition_id, protocol_version);
        if transition_id == 0 {
            return self.execute_transition(0);
        }
        if protocol_version == 0 {
            if let Some(session) = self.session.as_mut() {
                session.set_passthrough_mode(true, Some(120));
            }
            return vec![Outgoing::Json(json!({
                "op": 23,
                "d": { "transition_id": transition_id, "protocol_version": protocol_version }
            }))];
        }
        vec![]
    }

    /// Opcode 22: executa a troca de versão preparada.
    fn execute_transition(&mut self, transition_id: u16) -> Vec<Outgoing> {
        let Some(new_version) = self.pending.remove(&transition_id) else { return vec![] };
        self.version = new_version;
        crate::config::log_line(&format!("voz: DAVE executa transição {transition_id} versao={new_version} pronto={}", self.ready()));
        if new_version == 0 {
            if let Some(session) = self.session.as_mut() {
                session.set_passthrough_mode(true, Some(10));
            }
        }
        vec![]
    }

    /// Opcode 24: nova época. Época 1 cria o grupo MLS desta chamada.
    fn on_prepare_epoch(&mut self, epoch: u64, protocol_version: u16) -> Result<Vec<Outgoing>> {
        if epoch == 1 {
            self.version = protocol_version;
            return self.reinit();
        }
        Ok(vec![])
    }

    /// Criptografa um quadro Opus antes da camada de transporte.
    fn encrypt(&mut self, opus: &[u8]) -> Result<Vec<u8>> {
        if self.enabled() && self.ready() {
            let session = self.session.as_mut().context("sessão DAVE ausente")?;
            let encrypted = session
                .encrypt_opus(opus)
                .map_err(|error| anyhow!("{error:?}"))?;
            return Ok(encrypted.into_owned());
        }
        Ok(opus.to_vec())
    }

    fn decrypt(&mut self, user_id: u64, data: &[u8]) -> Option<Vec<u8>> {
        let session = self.session.as_mut()?;
        session.decrypt(user_id, MediaType::AUDIO, data).ok()
    }
}

async fn session(
    params: VoiceSessionParams,
    events: &Sender<UiEvent>,
    mut cancel: watch::Receiver<bool>,
    self_state: Arc<SelfState>,
) -> Result<()> {
    let user_id: u64 = params.user_id.parse().context("id do bot inválido")?;
    let channel_id: u64 = params.channel_id.parse().context("id do canal inválido")?;

    crate::config::log_line(&format!("voz: conectando endpoint={} canal={}", params.endpoint, params.channel_id));
    let url = format!("wss://{}/?v={VOICE_WS_VERSION}", params.endpoint);
    let (mut ws, _) = timeout(HANDSHAKE_TIMEOUT, connect_async(url.as_str()))
        .await
        .map_err(|_| anyhow!("tempo esgotado ao abrir o WebSocket de voz"))?
        .context("não foi possível abrir o WebSocket de voz")?;

    // 1. HELLO (op 8) com o intervalo de heartbeat.
    let hello = read_until(&mut ws, 8).await?;
    let heartbeat_ms = hello["d"]["heartbeat_interval"]
        .as_f64()
        .unwrap_or(13_000.0)
        .max(1000.0) as u64;

    // 2. IDENTIFY (op 0). `max_dave_protocol_version` informa que o bot suporta DAVE.
    send_json(
        &mut ws,
        json!({
            "op": 0,
            "d": {
                "server_id": params.guild_id,
                "user_id": params.user_id,
                "session_id": params.session_id,
                "token": params.token,
                "max_dave_protocol_version": 1
            }
        }),
    )
    .await?;

    // 3. READY (op 2): SSRC, IP, porta UDP e modos de criptografia.
    let ready = read_until(&mut ws, 2).await?;
    let data = &ready["d"];
    let ssrc = data["ssrc"].as_u64().context("READY de voz sem SSRC")? as u32;
    let ip = data["ip"].as_str().context("READY de voz sem IP")?.to_owned();
    let port = data["port"].as_u64().context("READY de voz sem porta")? as u16;
    let modes: Vec<&str> = data["modes"]
        .as_array()
        .map(|items| items.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if !modes.contains(&ENCRYPTION_MODE) {
        bail!("o Discord não ofereceu o modo de criptografia {ENCRYPTION_MODE}");
    }

    // 4. Descoberta de IP por UDP.
    let udp = UdpSocket::bind("0.0.0.0:0").await.context("não foi possível abrir a porta UDP")?;
    udp.connect((ip.as_str(), port))
        .await
        .context("não foi possível conectar ao servidor UDP de voz")?;
    let mut discovery = [0u8; 74];
    discovery[0..2].copy_from_slice(&1u16.to_be_bytes());
    discovery[2..4].copy_from_slice(&70u16.to_be_bytes());
    discovery[4..8].copy_from_slice(&ssrc.to_be_bytes());
    udp.send(&discovery).await.context("falha ao enviar a descoberta de IP")?;

    let mut reply = [0u8; 74];
    let received = timeout(HANDSHAKE_TIMEOUT, udp.recv(&mut reply))
        .await
        .map_err(|_| anyhow!("o servidor de voz não respondeu à descoberta de IP (UDP bloqueado?)"))?
        .context("falha ao receber a descoberta de IP")?;
    if received < 74 {
        bail!("resposta de descoberta de IP incompleta");
    }
    let end = reply[8..72].iter().position(|&byte| byte == 0).unwrap_or(64);
    let external_ip = String::from_utf8_lossy(&reply[8..8 + end]).into_owned();
    let external_port = u16::from_be_bytes([reply[72], reply[73]]);

    // 5. SELECT_PROTOCOL (op 1).
    send_json(
        &mut ws,
        json!({
            "op": 1,
            "d": {
                "protocol": "udp",
                "data": { "address": external_ip, "port": external_port, "mode": ENCRYPTION_MODE }
            }
        }),
    )
    .await?;

    // 6. SESSION_DESCRIPTION (op 4): chave de 32 bytes e versão do DAVE.
    let description = read_until(&mut ws, 4).await?;
    let key_values = description["d"]["secret_key"]
        .as_array()
        .context("o Discord não enviou a chave de criptografia")?;
    if key_values.len() != 32 {
        bail!("chave de criptografia de voz com tamanho inesperado");
    }
    let mut key = [0u8; 32];
    for (slot, value) in key.iter_mut().zip(key_values) {
        *slot = value.as_u64().unwrap_or(0) as u8;
    }
    crate::config::log_line(&format!(
        "voz: SESSION_DESCRIPTION modo={} dave_versao={}",
        description["d"]["mode"], description["d"]["dave_protocol_version"]
    ));
    let cipher = XChaCha20Poly1305::new(&key.into());

    let mut dave = Dave::new(user_id, channel_id);
    dave.version = description["d"]["dave_protocol_version"].as_u64().unwrap_or(0) as u16;
    for message in dave.reinit()? {
        send_outgoing(&mut ws, message).await?;
    }

    // 7. Áudio local. Sem microfone ou saída, o bot entra mesmo assim, enviando silêncio.
    let (audio, audio_error) = match audio::start(params.input_device.clone(), params.output_device.clone()) {
        Ok(engine) => (Some(engine), None),
        Err(error) => (None, Some(format!("{error:#}"))),
    };
    let connected_text = match &audio_error {
        None => "Conectado ao canal de voz".to_owned(),
        Some(error) => format!("Conectado sem áudio: {error}"),
    };
    let _ = events.send(UiEvent::VoiceStatus {
        channel_id: Some(params.channel_id.clone()),
        connected: true,
        text: connected_text,
    });

    run_loop(
        &mut ws,
        &udp,
        ssrc,
        &cipher,
        &mut dave,
        audio.as_ref(),
        &self_state,
        heartbeat_ms,
        &mut cancel,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn run_loop(
    ws: &mut WsStream,
    udp: &UdpSocket,
    ssrc: u32,
    cipher: &XChaCha20Poly1305,
    dave: &mut Dave,
    audio: Option<&AudioEngine>,
    self_state: &SelfState,
    heartbeat_ms: u64,
    cancel: &mut watch::Receiver<bool>,
) -> Result<()> {
    let mut heartbeat = interval(Duration::from_millis(heartbeat_ms));
    heartbeat.set_missed_tick_behavior(MissedTickBehavior::Delay);
    // Último número de sequência recebido em mensagens binárias (-1 = nenhum).
    let mut seq_ack: i64 = -1;
    let mut frame_clock = interval(Duration::from_millis(20));
    frame_clock.set_missed_tick_behavior(MissedTickBehavior::Delay);

    let mut encoder = OpusEncoder::new(audio::SAMPLE_RATE as i32, CHANNELS, Application::Voip)
        .map_err(|error| anyhow!("não foi possível criar o codificador Opus: {error}"))?;
    let mut decoders: HashMap<u32, OpusDecoder> = HashMap::new();
    let mut ssrc_users: HashMap<u32, u64> = HashMap::new();
    let mut mic_pending: VecDeque<f32> = VecDeque::new();
    let mut opus_out = vec![0u8; 1500];
    let mut pcm_out = vec![0.0f32; FRAME_SAMPLES * CHANNELS];
    let mut speaking = false;
    let mut last_stats = Instant::now();

    let mut sequence: u16 = 0;
    let mut timestamp: u32 = 0;
    let mut nonce_counter: u32 = 0;
    let mut buffer = [0u8; 4096];

    loop {
        tokio::select! {
            changed = cancel.changed() => {
                if changed.is_err() || *cancel.borrow() {
                    let _ = ws.close(None).await;
                    return Ok(());
                }
            }
            _ = heartbeat.tick() => {
                send_json(ws, json!({ "op": 3, "d": { "t": now_millis(), "seq_ack": seq_ack } })).await?;
            }
            _ = frame_clock.tick() => {
                if last_stats.elapsed() >= Duration::from_secs(5) {
                    last_stats = Instant::now();
                    crate::config::log_line(&format!(
                        "voz: stats mic_amostras={} enviados={} recebidos={} falha_transporte={} falha_dave={} decodificados={} mudo={} ensurdecido={} dave_pronto={}",
                        STAT_MIC_SAMPLES.load(Ordering::Relaxed),
                        STAT_SENT.load(Ordering::Relaxed),
                        STAT_RECV.load(Ordering::Relaxed),
                        STAT_FAIL_TRANSPORT.load(Ordering::Relaxed),
                        STAT_FAIL_DAVE.load(Ordering::Relaxed),
                        STAT_DECODED.load(Ordering::Relaxed),
                        self_state.muted.load(Ordering::Relaxed),
                        self_state.deafened.load(Ordering::Relaxed),
                        dave.ready(),
                    ));
                }
                let deafened = self_state.deafened.load(Ordering::Relaxed);
                let muted = self_state.muted.load(Ordering::Relaxed) || deafened;
                if let Some(engine) = audio {
                    if let Ok(mut playback) = engine.playback.lock() {
                        playback.muted = deafened;
                    }
                    while let Ok(chunk) = engine.mic.lock().map(|rx| rx.try_recv()).unwrap_or(Err(std::sync::mpsc::TryRecvError::Disconnected)) {
                        STAT_MIC_SAMPLES.fetch_add(chunk.len() as u64, Ordering::Relaxed);
                        mic_pending.extend(chunk);
                    }
                    // Limita o atraso acumulado do microfone a 1 segundo.
                    let cap = audio::SAMPLE_RATE as usize * CHANNELS;
                    if mic_pending.len() > cap {
                        let excess = mic_pending.len() - cap;
                        mic_pending.drain(..excess);
                    }
                }

                let frame_len = FRAME_SAMPLES * CHANNELS;
                let frame: Option<Vec<u8>> = if !muted && mic_pending.len() >= frame_len {
                    let pcm: Vec<f32> = mic_pending.drain(..frame_len).collect();
                    let size = encoder
                        .encode(&pcm, FRAME_SAMPLES, &mut opus_out)
                        .map_err(|error| anyhow!("falha ao codificar Opus: {error}"))?;
                    Some(opus_out[..size].to_vec())
                } else {
                    None
                };

                let is_speaking = frame.is_some();
                if is_speaking != speaking {
                    speaking = is_speaking;
                    send_json(ws, json!({
                        "op": 5,
                        "d": { "speaking": if speaking { 1 } else { 0 }, "delay": 0, "ssrc": ssrc }
                    })).await?;
                }

                let payload = dave.encrypt(frame.as_deref().unwrap_or(&OPUS_SILENCE))?;
                let mut header = [0u8; 12];
                header[0] = 0x80;
                header[1] = OPUS_PAYLOAD_TYPE;
                header[2..4].copy_from_slice(&sequence.to_be_bytes());
                header[4..8].copy_from_slice(&timestamp.to_be_bytes());
                header[8..12].copy_from_slice(&ssrc.to_be_bytes());

                nonce_counter = nonce_counter.wrapping_add(1);
                let packet = seal(cipher, &header, &payload, nonce_counter)?;
                udp.send(&packet).await.context("falha ao enviar pacote de voz")?;
                bump(&STAT_SENT);

                sequence = sequence.wrapping_add(1);
                timestamp = timestamp.wrapping_add(FRAME_SAMPLES as u32);
            }
            incoming = ws.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        let value: Value = serde_json::from_str(text.as_str())
                            .context("o WebSocket de voz enviou JSON inválido")?;
                        crate::config::log_line(&format!("voz: recebido op {}", value["op"]));
                        for message in handle_text(&value, dave, &mut ssrc_users)? {
                            send_outgoing(ws, message).await?;
                        }
                    }
                    Some(Ok(Message::Binary(data))) => {
                        // Mensagens binárias do servidor vêm com [seq u16][opcode][payload].
                        if data.len() < 3 {
                            continue;
                        }
                        seq_ack = u16::from_be_bytes([data[0], data[1]]) as i64;
                        crate::config::log_line(&format!("voz: recebido binário op {} seq {}", data[2], seq_ack));
                        for message in handle_binary(&data[2..], dave)? {
                            send_outgoing(ws, message).await?;
                        }
                    }
                    Some(Ok(Message::Close(frame))) => {
                        crate::config::log_line(&format!("voz: WebSocket fechou: {frame:?}"));
                        bail!("o Discord fechou a conexão de voz ({frame:?})");
                    }
                    Some(Ok(_)) => {}
                    Some(Err(error)) => return Err(anyhow!(error).context("falha no WebSocket de voz")),
                    None => bail!("a conexão de voz foi encerrada"),
                }
            }
            received = udp.recv(&mut buffer) => {
                let size = received.context("falha ao receber dados UDP de voz")?;
                if let Some(engine) = audio {
                    if !self_state.deafened.load(Ordering::Relaxed) {
                        receive_packet(
                            &buffer[..size],
                            cipher,
                            dave,
                            &ssrc_users,
                            &mut decoders,
                            &mut pcm_out,
                            engine,
                        );
                    }
                }
            }
        }
    }
}

/// Processa mensagens de texto do servidor de voz (ops de sessão e DAVE).
fn handle_text(value: &Value, dave: &mut Dave, ssrc_users: &mut HashMap<u32, u64>) -> Result<Vec<Outgoing>> {
    let d = &value["d"];
    Ok(match value["op"].as_u64() {
        // Speaking: associa SSRC ao usuário.
        Some(5) => {
            if let (Some(ssrc), Some(user)) = (d["ssrc"].as_u64(), id_of(&d["user_id"])) {
                ssrc_users.insert(ssrc as u32, user);
            }
            vec![]
        }
        Some(11) => {
            if let Some(users) = d["user_ids"].as_array() {
                dave.recognized.extend(users.iter().filter_map(id_of));
            }
            vec![]
        }
        Some(12) => {
            if let Some(user) = id_of(&d["user_id"]) {
                dave.recognized.push(user);
            }
            vec![]
        }
        Some(13) => {
            if let Some(user) = id_of(&d["user_id"]) {
                ssrc_users.retain(|_, owner| *owner != user);
                dave.recognized.retain(|id| *id != user);
            }
            vec![]
        }
        Some(21) => {
            let transition = d["transition_id"].as_u64().unwrap_or(0) as u16;
            let version = d["protocol_version"].as_u64().unwrap_or(0) as u16;
            dave.on_prepare_transition(transition, version)
        }
        Some(22) => dave.execute_transition(d["transition_id"].as_u64().unwrap_or(0) as u16),
        Some(24) => dave.on_prepare_epoch(
            d["epoch"].as_u64().unwrap_or(0),
            d["protocol_version"].as_u64().unwrap_or(0) as u16,
        )?,
        _ => vec![],
    })
}

/// Processa mensagens binárias MLS (opcodes 25, 27, 29 e 30 do servidor).
fn handle_binary(data: &[u8], dave: &mut Dave) -> Result<Vec<Outgoing>> {
    Ok(match data.first() {
        Some(25) => {
            dave.on_external_sender(&data[1..]);
            vec![]
        }
        Some(27) => dave.on_proposals(data)?,
        Some(29) if data.len() >= 3 => {
            let transition = u16::from_be_bytes([data[1], data[2]]);
            dave.on_commit(transition, &data[3..])?
        }
        Some(30) if data.len() >= 3 => {
            let transition = u16::from_be_bytes([data[1], data[2]]);
            dave.on_welcome(transition, &data[3..])?
        }
        _ => vec![],
    })
}

/// Decodifica um pacote RTP recebido: decriptografa o transporte, depois o DAVE, e toca o Opus.
fn receive_packet(
    packet: &[u8],
    cipher: &XChaCha20Poly1305,
    dave: &mut Dave,
    ssrc_users: &HashMap<u32, u64>,
    decoders: &mut HashMap<u32, OpusDecoder>,
    pcm: &mut [f32],
    engine: &AudioEngine,
) {
    if packet.len() < 12 + 4 + 16 || packet[0] >> 6 != 2 {
        return;
    }
    if packet[1] & 0x7F != OPUS_PAYLOAD_TYPE {
        return;
    }
    let csrc_count = (packet[0] & 0x0F) as usize;
    let mut header_len = 12 + csrc_count * 4;
    if packet[0] & 0x10 != 0 {
        if packet.len() < header_len + 4 {
            return;
        }
        let extension_words = u16::from_be_bytes([packet[header_len + 2], packet[header_len + 3]]) as usize;
        header_len += 4 + extension_words * 4;
    }
    if packet.len() <= header_len + 4 {
        return;
    }
    let ssrc = u32::from_be_bytes([packet[8], packet[9], packet[10], packet[11]]);
    let body_end = packet.len() - 4;

    let mut nonce = [0u8; 24];
    nonce[..4].copy_from_slice(&packet[body_end..]);
    bump(&STAT_RECV);

    // Variantes de AAD/corpo para o modo rtpsize (cabeçalho com ou sem extensão).
    // A primeira que autentica vence; o log mostra qual foi.
    let base = 12 + csrc_count * 4;
    let preamble_end = if packet[0] & 0x10 != 0 { base + 4 } else { base };
    let variants: [(usize, usize); 7] = [
        (header_len, header_len),
        (preamble_end, header_len),
        (base, base),
        (preamble_end, preamble_end),
        (12, header_len),
        (12, 12),
        (base, header_len),
    ];
    let mut opened: Option<(usize, Vec<u8>)> = None;
    for (index, &(aad_end, body_start)) in variants.iter().enumerate() {
        if body_start > body_end || aad_end > packet.len() {
            continue;
        }
        if let Ok(plain) = cipher.decrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: &packet[body_start..body_end],
                aad: &packet[..aad_end],
            },
        ) {
            opened = Some((index, plain));
            break;
        }
    }
    let Some((variant, mut plain)) = opened else {
        if STAT_FAIL_TRANSPORT.load(Ordering::Relaxed) < 2 {
            crate::config::log_line(&format!(
                "voz: falha transporte len={} cabecalho={} ext={} pt={} ssrc={}",
                packet.len(),
                header_len,
                packet[0] & 0x10 != 0,
                packet[1] & 0x7F,
                ssrc
            ));
        }
        bump(&STAT_FAIL_TRANSPORT);
        return;
    };
    if !VARIANT_LOGGED.swap(true, Ordering::Relaxed) {
        crate::config::log_line(&format!("voz: transporte decifrou com variante {variant}"));
    }
    // Variante 3 (AAD = preâmbulo da extensão, como o songbird): o corpo da extensão também
    // veio cifrado e precisa ser descartado antes do áudio (DAVE/Opus).
    if variant == 3 && packet[0] & 0x10 != 0 {
        let ext_body_len = u16::from_be_bytes([packet[base + 2], packet[base + 3]]) as usize * 4;
        if plain.len() < ext_body_len {
            return;
        }
        plain.drain(..ext_body_len);
    }

    let opus = if dave.enabled() && plain.len() >= 2 && plain[plain.len() - 2..] == DAVE_MAGIC_MARKER {
        let Some(user) = ssrc_users.get(&ssrc) else { return };
        match dave.decrypt(*user, &plain[..plain.len() - 2]) {
            Some(decrypted) => decrypted,
            None => {
                bump(&STAT_FAIL_DAVE);
                return;
            }
        }
    } else {
        plain
    };

    let decoder = match decoders.get_mut(&ssrc) {
        Some(decoder) => decoder,
        None => match OpusDecoder::new(audio::SAMPLE_RATE as i32, CHANNELS) {
            Ok(decoder) => decoders.entry(ssrc).or_insert(decoder),
            Err(_) => return,
        },
    };
    if let Ok(frames) = decoder.decode(&opus, FRAME_SAMPLES, pcm) {
        if let Ok(mut playback) = engine.playback.lock() {
            playback.push(ssrc, &pcm[..frames * CHANNELS]);
            bump(&STAT_DECODED);
        }
    }
}

/// Monta o pacote RTP criptografado: cabeçalho (AAD), áudio cifrado e contador de 4 bytes.
fn seal(cipher: &XChaCha20Poly1305, header: &[u8; 12], payload: &[u8], counter: u32) -> Result<Vec<u8>> {
    let mut nonce = [0u8; 24];
    nonce[..4].copy_from_slice(&counter.to_be_bytes());
    let ciphertext = cipher
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: payload, aad: header })
        .map_err(|_| anyhow!("falha ao criptografar o pacote de voz"))?;

    let mut packet = Vec::with_capacity(header.len() + ciphertext.len() + 4);
    packet.extend_from_slice(header);
    packet.extend_from_slice(&ciphertext);
    packet.extend_from_slice(&nonce[..4]);
    Ok(packet)
}

/// IDs do Discord podem vir como texto ou número.
fn id_of(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
}

async fn send_outgoing(ws: &mut WsStream, message: Outgoing) -> Result<()> {
    match message {
        Outgoing::Json(value) => send_json(ws, value).await,
        Outgoing::Binary(bytes) => {
            crate::config::log_line(&format!("voz: enviado binário op {}", bytes.first().copied().unwrap_or(0)));
            ws.send(Message::Binary(bytes.into()))
                .await
                .context("falha ao enviar mensagem binária ao WebSocket de voz")
        }
    }
}

async fn send_json(ws: &mut WsStream, value: Value) -> Result<()> {
    crate::config::log_line(&format!("voz: enviado op {}", value["op"]));
    ws.send(Message::Text(value.to_string().into()))
        .await
        .context("falha ao enviar mensagem ao WebSocket de voz")
}

/// Extrai o ID de `UnexpectedUser(id)` do erro do davey.
/// Contadores de diagnóstico do áudio, escritos no voz.log a cada 5 segundos.
static STAT_MIC_SAMPLES: AtomicU64 = AtomicU64::new(0);
static STAT_SENT: AtomicU64 = AtomicU64::new(0);
static STAT_RECV: AtomicU64 = AtomicU64::new(0);
static STAT_FAIL_TRANSPORT: AtomicU64 = AtomicU64::new(0);
static STAT_FAIL_DAVE: AtomicU64 = AtomicU64::new(0);
static STAT_DECODED: AtomicU64 = AtomicU64::new(0);
static VARIANT_LOGGED: AtomicBool = AtomicBool::new(false);

fn bump(counter: &AtomicU64) {
    counter.fetch_add(1, Ordering::Relaxed);
}

fn unexpected_user(error_text: &str) -> Option<u64> {
    let rest = error_text.split("UnexpectedUser").nth(1)?;
    rest.split(|c: char| !c.is_ascii_digit())
        .find(|part| !part.is_empty())?
        .parse()
        .ok()
}

/// Lê mensagens de texto até chegar ao `op` esperado, com tempo limite.
async fn read_until(ws: &mut WsStream, op: u64) -> Result<Value> {
    timeout(HANDSHAKE_TIMEOUT, read_until_inner(ws, op))
        .await
        .map_err(|_| anyhow!("o Discord não respondeu à etapa {op} do handshake de voz"))?
}

async fn read_until_inner(ws: &mut WsStream, op: u64) -> Result<Value> {
    loop {
        match ws.next().await {
            Some(Ok(Message::Text(text))) => {
                let value: Value = serde_json::from_str(text.as_str())
                    .context("o WebSocket de voz enviou JSON inválido")?;
                crate::config::log_line(&format!("voz: recebido op {} (handshake)", value["op"]));
                if value["op"].as_u64() == Some(op) {
                    return Ok(value);
                }
            }
            Some(Ok(Message::Close(frame))) => {
                bail!("o Discord fechou a conexão de voz durante o handshake ({frame:?})");
            }
            Some(Ok(_)) => {}
            Some(Err(error)) => return Err(anyhow!(error).context("falha no WebSocket de voz")),
            None => bail!("a conexão de voz foi encerrada durante o handshake"),
        }
    }
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}
