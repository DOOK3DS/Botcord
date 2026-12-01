//! Canal de voz: Voice Gateway v8, DAVE (criptografia ponta a ponta), UDP/RTP com
//! criptografia `aead_xchacha20_poly1305_rtpsize`, Opus e áudio do microfone/saída.
//!
//! Referências do protocolo: daveprotocol.com, a documentação de voz do Discord e as
//! implementações de referência `@discordjs/voice`, dysnomia e `davey` (Snazzah).
//!
//! Detalhes que o protocolo exige e que são fáceis de errar:
//! - No modo `rtpsize`, o AAD da criptografia de transporte é o cabeçalho RTP com os
//!   CSRCs e apenas o *preâmbulo* da extensão (4 bytes: perfil 0xBEDE + comprimento).
//!   Os *dados* da extensão ficam DENTRO da região cifrada e são descartados depois
//!   de descriptografar (SRTP, RFC 3711 §3.1).
//! - O nonce de transporte são os 4 bytes finais do pacote (contador big-endian
//!   incrementado), preenchidos com zeros à esquerda até 24 bytes.
//! - DAVE: depois de processar um commit (op 29) ou welcome (op 30) é obrigatório
//!   chamar `DaveSession::prepare_transition` — é isso que gera os ratchets e coloca
//!   a sessão em estado pronto. Sem isso o áudio sai sem E2EE e o SFU o descarta.
//! - Mensagens de texto do gateway v8 também carregam `seq` e precisam entrar no
//!   `seq_ack` do heartbeat.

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
use crate::audio_processing::{VoiceAudioProcessor, VoiceProcessingOptions};
use crate::events::UiEvent;

type WsStream = WebSocketStream<MaybeTlsStream<TcpStream>>;

const VOICE_WS_VERSION: u8 = 8;
const ENCRYPTION_MODE: &str = "aead_xchacha20_poly1305_rtpsize";
const OPUS_PAYLOAD_TYPE: u8 = 120;
/// Quadro Opus de silêncio (usado quando não há áudio para enviar).
const OPUS_SILENCE: [u8; 3] = [0xF8, 0xFF, 0xFE];
/// 20 ms a 48 kHz, por canal.
const FRAME_SAMPLES: usize = 960;
const CHANNELS: usize = 2;
/// Quadros de espera antes de começar a enviar, para absorver a variação de
/// relógio entre o microfone e o temporizador (60 ms de latência constante).
const PREBUFFER_FRAMES: usize = 3;
/// Máximo de atraso aceito na fila do microfone: 10 quadros = 200 ms. O que
/// passar disso é descartado (do começo, o mais antigo), para o áudio nunca
/// ficar atrasado em segundos.
const MAX_PENDING_FRAMES: usize = 10;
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
    pub noise_suppression: bool,
    pub noise_cancellation: bool,
    pub echo_cancellation: bool,
    pub auto_gain_control: bool,
    pub dynamic_compression: bool,
    pub echo_delay_ms: u16,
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
    /// Sessão rebaixada para criptografia só de transporte (protocolo versão 0).
    downgraded: bool,
    /// Transições preparadas: id da transição -> versão de protocolo.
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
            downgraded: false,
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
        self.session.as_ref().is_some_and(DaveSession::is_ready)
    }

    /// Pronto para enviar com E2EE (não estamos rebaixados e há ratchets válidos).
    fn send_ready(&self) -> bool {
        self.enabled() && !self.downgraded && self.ready()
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
        let Some(session) = self.session.as_mut() else { return };
        if let Err(error) = session.set_external_sender(data) {
            crate::config::log_line(&format!("voz: DAVE external sender recusado: {error:?}"));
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
        let processed = {
            let Some(session) = self.session.as_mut() else { return Ok(vec![]) };
            match session.process_commit(commit) {
                Ok(true) => true,
                Ok(false) => {
                    crate::config::log_line(&format!(
                        "voz: DAVE commit ignorado (transição {transition_id}, sem grupo/propostas)"
                    ));
                    return Ok(vec![]);
                }
                Err(error) => {
                    crate::config::log_line(&format!("voz: DAVE commit inválido: {error:?}"));
                    false
                }
            }
        };
        if !processed {
            return self.invalid_transition(transition_id);
        }
        // Obrigatório: prepara os novos ratchets (isso é o que torna a sessão pronta).
        self.prepare_transition(transition_id, self.version)?;
        Ok(self.after_prepared(transition_id))
    }

    /// Opcode 30: [30][transition_id u16][welcome]
    fn on_welcome(&mut self, transition_id: u16, welcome: &[u8]) -> Result<Vec<Outgoing>> {
        let accepted = {
            let Some(session) = self.session.as_mut() else { return Ok(vec![]) };
            let mut expected = self.recognized.clone();
            let result = loop {
                match session.process_welcome(welcome, Some(&expected)) {
                    Ok(()) => break true,
                    Err(error) => {
                        let text = format!("{error:?}");
                        match unexpected_user(&text) {
                            Some(user) if !expected.contains(&user) => {
                                crate::config::log_line("voz: DAVE reconheceu usuário antes do opcode 11");
                                expected.push(user);
                            }
                            _ => {
                                crate::config::log_line(&format!("voz: DAVE welcome recusado: {text}"));
                                break false;
                            }
                        }
                    }
                }
            };
            self.recognized = expected;
            result
        };
        if !accepted {
            return self.invalid_transition(transition_id);
        }
        // Obrigatório: prepara os ratchets de recepção e, com transição 0, já executa.
        self.prepare_transition(transition_id, self.version)?;
        Ok(self.after_prepared(transition_id))
    }

    /// Prepara uma transição na sessão e guarda a versão pendente.
    /// Com transição de id 0, o davey já aplica o novo contexto imediatamente.
    fn prepare_transition(&mut self, transition_id: u16, protocol_version: u16) -> Result<()> {
        self.pending.insert(transition_id, protocol_version);
        if let Some(session) = self.session.as_mut() {
            session
                .prepare_transition(transition_id, protocol_version)
                .map_err(|error| anyhow!("{error:?}"))?;
        }
        Ok(())
    }

    /// Depois de preparar uma transição: com id 0 ela já foi executada;
    /// com outro id, o servidor precisa receber o opcode 23 (ready for transition).
    fn after_prepared(&mut self, transition_id: u16) -> Vec<Outgoing> {
        if transition_id == 0 {
            self.finish_transition(transition_id);
            return vec![];
        }
        vec![Outgoing::Json(json!({
            "op": 23,
            "d": { "transition_id": transition_id }
        }))]
    }

    /// Reporta um commit/welcome impossível de processar (op 31) e reinicia a sessão.
    fn invalid_transition(&mut self, transition_id: u16) -> Result<Vec<Outgoing>> {
        crate::config::log_line(&format!(
            "voz: DAVE reinicializando (transição {transition_id} inválida)"
        ));
        let mut out = vec![Outgoing::Json(json!({
            "op": 31, "d": { "transition_id": transition_id }
        }))];
        out.extend(self.reinit()?);
        Ok(out)
    }

    /// Opcode 21: anuncia a troca de versão do protocolo.
    fn on_prepare_transition(
        &mut self,
        transition_id: u16,
        protocol_version: u16,
    ) -> Result<Vec<Outgoing>> {
        self.prepare_transition(transition_id, protocol_version)?;
        if transition_id == 0 {
            // Transição de (re)inicialização: executa imediatamente.
            self.finish_transition(transition_id);
            return Ok(vec![]);
        }
        if protocol_version == 0 {
            // Rebaixamento: aceitar quadros dos outros sem E2EE.
            if let Some(session) = self.session.as_mut() {
                session.set_passthrough_mode(true, None);
            }
        }
        Ok(vec![Outgoing::Json(json!({
            "op": 23,
            "d": { "transition_id": transition_id }
        }))])
    }

    /// Opcode 22: executa a transição preparada.
    fn on_execute_transition(&mut self, transition_id: u16) -> Vec<Outgoing> {
        if !self.pending.contains_key(&transition_id) {
            crate::config::log_line(&format!(
                "voz: DAVE transição {transition_id} desconhecida no momento da execução"
            ));
            return vec![];
        }
        if transition_id != 0 {
            if let Some(session) = self.session.as_mut() {
                if let Err(error) = session.execute_transition(transition_id) {
                    crate::config::log_line(&format!(
                        "voz: DAVE falha ao executar transição {transition_id}: {error:?}"
                    ));
                }
            }
        }
        self.finish_transition(transition_id);
        vec![]
    }

    /// Aplica o estado local da transição executada (versão e modo de transporte).
    fn finish_transition(&mut self, transition_id: u16) {
        let Some(new_version) = self.pending.remove(&transition_id) else { return };
        let old = self.version;
        self.version = new_version;
        if old != new_version {
            if new_version == 0 {
                self.downgraded = true;
            } else if self.downgraded {
                self.downgraded = false;
                if let Some(session) = self.session.as_mut() {
                    // Ao subir de versão, 10 s de passthrough para quadros em voo.
                    session.set_passthrough_mode(false, Some(10));
                }
            }
        }
        crate::config::log_line(&format!(
            "voz: DAVE transição {transition_id} executada versao {old} -> {new_version} pronto={} cifra={}",
            self.ready(),
            self.session.as_ref().is_some_and(DaveSession::can_encrypt),
        ));
    }

    /// Opcode 24: nova época. Época 1 (re)cria o grupo MLS desta chamada.
    fn on_prepare_epoch(&mut self, epoch: u64, protocol_version: u16) -> Result<Vec<Outgoing>> {
        if epoch == 1 {
            self.version = protocol_version;
            return self.reinit();
        }
        Ok(vec![])
    }

    /// Se o emissor ainda está em modo passthrough na sessão (quadros em voo).
    fn can_passthrough(&self, user_id: u64) -> bool {
        self.session.as_ref().is_some_and(|session| session.can_passthrough(user_id))
    }

    /// Criptografa um quadro Opus antes da camada de transporte.
    fn encrypt_opus(&mut self, opus: &[u8]) -> Result<Vec<u8>> {
        let session = self.session.as_mut().context("sessão DAVE ausente")?;
        let encrypted = session
            .encrypt_opus(opus)
            .map_err(|error| anyhow!("{error:?}"))?;
        Ok(encrypted.into_owned())
    }

    /// Descriptografa um quadro E2EE. O quadro entra completo, com o marcador 0xFAFA.
    fn decrypt(&mut self, user_id: u64, data: &[u8]) -> Option<Vec<u8>> {
        let session = self.session.as_mut()?;
        match session.decrypt(user_id, MediaType::AUDIO, data) {
            Ok(frame) => Some(frame),
            Err(error) => {
                if STAT_FAIL_DAVE.load(Ordering::Relaxed) < 2 {
                    crate::config::log_line(&format!(
                        "voz: falha DAVE usuário={user_id} erro={error:?}"
                    ));
                }
                None
            }
        }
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

    let mut dave = Dave::new(user_id, channel_id);
    let mut ssrc_users: HashMap<u32, u64> = HashMap::new();
    let mut seq_ack: i64 = -1;

    // 1. HELLO (op 8) com o intervalo de heartbeat.
    let hello = wait_for_op(&mut ws, 8, &mut dave, &mut ssrc_users, &mut seq_ack).await?;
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
    let ready = wait_for_op(&mut ws, 2, &mut dave, &mut ssrc_users, &mut seq_ack).await?;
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
    let description = wait_for_op(&mut ws, 4, &mut dave, &mut ssrc_users, &mut seq_ack).await?;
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

    dave.version = description["d"]["dave_protocol_version"].as_u64().unwrap_or(0) as u16;
    dave.downgraded = dave.version == 0;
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
        &mut ssrc_users,
        &mut seq_ack,
        audio.as_ref(),
        events,
        &self_state,
        heartbeat_ms,
        VoiceProcessingOptions {
            echo_cancellation: params.echo_cancellation,
            noise_suppression: params.noise_suppression,
            noise_cancellation: params.noise_cancellation,
            auto_gain_control: params.auto_gain_control,
            dynamic_compression: params.dynamic_compression,
            echo_delay_ms: params.echo_delay_ms,
        },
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
    ssrc_users: &mut HashMap<u32, u64>,
    seq_ack: &mut i64,
    audio: Option<&AudioEngine>,
    events: &Sender<UiEvent>,
    self_state: &SelfState,
    heartbeat_ms: u64,
    processing_options: VoiceProcessingOptions,
    cancel: &mut watch::Receiver<bool>,
) -> Result<()> {
    let mut heartbeat = interval(Duration::from_millis(heartbeat_ms));
    heartbeat.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut frame_clock = interval(Duration::from_millis(20));
    // CRÍTICO: usar Skip, não Delay. Com Delay, cada iteração lenta do loop
    // (WebSocket, DAVE, UDP, encode) empurra o próximo tick 20 ms para frente e
    // o envio fica mais lento que o tempo real: a fila do microfone cresce, o
    // áudio sai atrasado e, ao bater no limite, começa a falhar (som robótico).
    // Com Skip, o tick atrasado resolve imediatamente e o relógio volta ao
    // cronograma, mantendo o envio em tempo real.
    frame_clock.set_missed_tick_behavior(MissedTickBehavior::Skip);

    let mut encoder = OpusEncoder::new(audio::SAMPLE_RATE as i32, CHANNELS, Application::Voip)
        .map_err(|error| anyhow!("não foi possível criar o codificador Opus: {error}"))?;
    let mut decoders: HashMap<u32, OpusDecoder> = HashMap::new();
    let mut mic_pending: VecDeque<f32> = VecDeque::new();
    let mut prebuffering = true;
    let mut last_tick = Instant::now();
    let mut opus_out = vec![0u8; 1500];
    // O AEC consome um canal de referência limitado alimentado pelo callback de
    // saída CPAL. A referência e a captura são processadas no mesmo thread lógico;
    // o callback de áudio nunca espera pelo APM.
    let mut voice_processor = audio.map(|engine| {
        VoiceAudioProcessor::new(processing_options, engine.take_render_feed())
    });
    let mut pcm_out = vec![0.0f32; FRAME_SAMPLES * CHANNELS];
    let mut speaking = false;
    let mut last_stats = Instant::now();
    let mut env_no_ciclo = STAT_SENT.load(Ordering::Relaxed);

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
                send_json(ws, json!({ "op": 3, "d": { "t": now_millis(), "seq_ack": *seq_ack } })).await?;
            }
            _ = frame_clock.tick() => {
                // Diagnóstico: medi a distância entre dois ticks do relógio. Com
                // mais de 40 ms, o loop está demorando mais que o quadro de 20 ms.
                let tick_start = Instant::now();
                if last_tick.elapsed() > Duration::from_millis(40) {
                    let tardios = bump(&STAT_TICKS_LATE);
                    if tardios == 1 {
                        crate::config::log_line(
                            "voz: aviso: o loop está lento, o envio de quadros pode atrasar",
                        );
                    }
                }
                last_tick = tick_start;

                if last_stats.elapsed() >= Duration::from_secs(5) {
                    last_stats = Instant::now();
                    let enviados = STAT_SENT.load(Ordering::Relaxed);
                    let delta = enviados.saturating_sub(env_no_ciclo);
                    env_no_ciclo = enviados;
                    let processing = voice_processor.as_ref().map(|processor| processor.diagnostics()).unwrap_or_default();
                    // Ideal falando: ~50 pacotes por janela de 5 s (1 por 20 ms).
                    crate::config::log_line(&format!(
                        "voz: stats mic_amostras={} enviados={} env_5s={} fila_ms={} caidos={} tardios={} recebidos={} falha_transporte={} falha_dave={} decodificados={} mudo={} ensurdecido={} dave_versao={} dave_pronto={} dave_cifra={} rebaixado={} aec={} aec_delay_ms={} ns_webrtc={} rnnoise={} agc={} compressor={} rn_vad={:.3} mic_rms_dbfs={:.1} saida_rms_dbfs={:.1} reducao_rms_db={:.1} processamento_us={} aec_erle_db={:?} render_blocks={} render_queue_drops={}",
                        STAT_MIC_SAMPLES.load(Ordering::Relaxed),
                        enviados,
                        delta,
                        mic_pending.len() * 1000 / (audio::SAMPLE_RATE as usize * CHANNELS),
                        STAT_DROPPED.load(Ordering::Relaxed),
                        STAT_TICKS_LATE.load(Ordering::Relaxed),
                        STAT_RECV.load(Ordering::Relaxed),
                        STAT_FAIL_TRANSPORT.load(Ordering::Relaxed),
                        STAT_FAIL_DAVE.load(Ordering::Relaxed),
                        STAT_DECODED.load(Ordering::Relaxed),
                        self_state.muted.load(Ordering::Relaxed),
                        self_state.deafened.load(Ordering::Relaxed),
                        dave.version,
                        dave.ready(),
                        dave.session.as_ref().is_some_and(DaveSession::can_encrypt),
                        dave.downgraded,
                        processing_options.echo_cancellation && audio.is_some(),
                        processing_options.echo_delay_ms,
                        processing_options.noise_suppression && audio.is_some(),
                        processing_options.noise_cancellation && audio.is_some(),
                        processing_options.auto_gain_control && audio.is_some(),
                        processing_options.dynamic_compression && audio.is_some(),
                        processing.vad_probability,
                        processing.input_rms_dbfs,
                        processing.output_rms_dbfs,
                        processing.rms_reduction_db,
                        processing.last_processing_micros,
                        processing.echo_return_loss_enhancement_db,
                        processing.render_blocks,
                        processing.render_queue_drops,
                    ));
                    let _ = events.send(UiEvent::VoiceDiagnostics(crate::events::VoiceDiagnostics {
                        input_rms_dbfs: processing.input_rms_dbfs,
                        output_rms_dbfs: processing.output_rms_dbfs,
                        rms_reduction_db: processing.rms_reduction_db,
                        vad_probability: processing.vad_probability,
                        processing_micros: processing.last_processing_micros,
                        render_blocks: processing.render_blocks,
                        render_queue_drops: processing.render_queue_drops,
                        echo_return_loss_enhancement_db: processing.echo_return_loss_enhancement_db.map(|value| value as f32),
                    }));
                }
                let deafened = self_state.deafened.load(Ordering::Relaxed);
                let muted = self_state.muted.load(Ordering::Relaxed) || deafened;
                if let Some(engine) = audio {
                    if let Ok(mut playback) = engine.playback.lock() {
                        playback.muted = deafened;
                    }
                    while let Some(error) = engine.take_stream_error() {
                        crate::config::log_line(&format!("voz: erro CPAL: {error}"));
                        let _ = events.send(UiEvent::Error(format!("Dispositivo de áudio: {error}")));
                    }
                    while let Ok(chunk) = engine.mic.lock().map(|rx| rx.try_recv()).unwrap_or(Err(std::sync::mpsc::TryRecvError::Disconnected)) {
                        STAT_MIC_SAMPLES.fetch_add(chunk.len() as u64, Ordering::Relaxed);
                        mic_pending.extend(chunk);
                    }
                }

                let frame_len = FRAME_SAMPLES * CHANNELS;
                // Controle de atraso: mudo limpa a fila (nunca mandar áudio velho
                // acumulado); sem mudo, a fila fica limitada a 200 ms — o que
                // ultrapassar é descartado do lado mais antigo.
                if muted {
                    if !mic_pending.is_empty() {
                        mic_pending.clear();
                    }
                    // Mesmo com o microfone mudo, o AEC consome a referência dos
                    // alto-falantes para que o buffer não envelheça até o desmute.
                    if let Some(processor) = voice_processor.as_mut() {
                        processor.process_render_only()?;
                    }
                    prebuffering = true;
                } else if mic_pending.len() > MAX_PENDING_FRAMES * frame_len {
                    let excess = mic_pending.len() - MAX_PENDING_FRAMES * frame_len;
                    mic_pending.drain(..excess);
                    bump(&STAT_DROPPED);
                }

                // Pré-buffer: só começa a enviar depois de acumular alguns quadros
                // (e volta a esperar sempre que a fila esvazia), para o envio não
                // falhar por variação de relógio entre o microfone e o temporizador.
                let frame: Option<Vec<u8>> = if !muted {
                    if prebuffering && mic_pending.len() >= PREBUFFER_FRAMES * frame_len {
                        prebuffering = false;
                    }
                    if !prebuffering && mic_pending.len() >= frame_len {
                        let mut pcm: Vec<f32> = mic_pending.drain(..frame_len).collect();
                        if let Some(processor) = voice_processor.as_mut() {
                            processor.process_stereo_frame(&mut pcm)?;
                        }
                        let size = encoder
                            .encode(&pcm, FRAME_SAMPLES, &mut opus_out)
                            .map_err(|error| anyhow!("falha ao codificar Opus: {error}"))?;
                        Some(opus_out[..size].to_vec())
                    } else {
                        if mic_pending.len() < frame_len {
                            prebuffering = true;
                        }
                        None
                    }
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

                // DAVE: quando a sessão está pronta, cifra o quadro (exceto silêncio — o
                // próprio davey devolve o silêncio sem E2EE). Quadros de voz sem chave de
                // envio são descartados, para não vazar áudio sem E2EE para o SFU.
                let payload: Option<Vec<u8>> = match frame {
                    Some(opus) => {
                        if dave.send_ready() {
                            match dave.encrypt_opus(&opus) {
                                Ok(encrypted) => Some(encrypted),
                                Err(error) => {
                                    if STAT_FAIL_DAVE.load(Ordering::Relaxed) < 2 {
                                        crate::config::log_line(&format!("voz: falha ao cifrar quadro: {error}"));
                                    }
                                    bump(&STAT_FAIL_DAVE);
                                    None
                                }
                            }
                        } else {
                            // Antes da execução da transição, em rebaixamento ou com DAVE
                            // desativado, o áudio circula só com criptografia de transporte.
                            Some(opus)
                        }
                    }
                    None => None,
                };

                if let Some(payload) = payload {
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
            }
            incoming = ws.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        let value: Value = serde_json::from_str(text.as_str())
                            .context("o WebSocket de voz enviou JSON inválido")?;
                        note_seq(&value, seq_ack);
                        crate::config::log_line(&format!("voz: recebido op {}", value["op"]));
                        for message in handle_text(&value, dave, ssrc_users)? {
                            send_outgoing(ws, message).await?;
                        }
                    }
                    Some(Ok(Message::Binary(data))) => {
                        // Mensagens binárias do servidor vêm com [seq u16][opcode][payload].
                        if data.len() < 3 {
                            continue;
                        }
                        *seq_ack = u16::from_be_bytes([data[0], data[1]]) as i64;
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
                            ssrc_users,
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
            dave.on_prepare_transition(transition, version)?
        }
        Some(22) => dave.on_execute_transition(d["transition_id"].as_u64().unwrap_or(0) as u16),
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
    // 12 (cabeçalho) + 16 (tag) + 4 (nonce) é o mínimo plausível.
    if packet.len() < 12 + 20 || packet[0] >> 6 != 2 {
        return;
    }
    if packet[1] & 0x7F != OPUS_PAYLOAD_TYPE {
        return;
    }
    let has_extension = packet[0] & 0x10 != 0;
    let has_padding = packet[0] & 0x20 != 0;
    let csrc_count = (packet[0] & 0x0F) as usize;

    // No modo rtpsize, o AAD é o cabeçalho com CSRCs e apenas o preâmbulo da extensão
    // (4 bytes). Os dados da extensão ficam na região cifrada (SRTP, RFC 3711 §3.1).
    let mut header_len = 12 + csrc_count * 4;
    let mut ext_words = 0usize;
    if has_extension {
        if packet.len() < header_len + 4 {
            return;
        }
        ext_words = u16::from_be_bytes([packet[header_len + 2], packet[header_len + 3]]) as usize;
        header_len += 4;
    }
    if packet.len() <= header_len + 4 {
        return;
    }

    let ssrc = u32::from_be_bytes([packet[8], packet[9], packet[10], packet[11]]);
    let body_end = packet.len() - 4;

    let mut nonce = [0u8; 24];
    nonce[..4].copy_from_slice(&packet[body_end..]);
    bump(&STAT_RECV);
    let mut plain = match cipher.decrypt(
        XNonce::from_slice(&nonce),
        Payload {
            msg: &packet[header_len..body_end],
            aad: &packet[..header_len],
        },
    ) {
        Ok(plain) => plain,
        Err(_) => {
            if STAT_FAIL_TRANSPORT.load(Ordering::Relaxed) < 2 {
                crate::config::log_line(&format!("voz: falha transporte len={} cabecalho={} ext={} pt={} ssrc={}",
                    packet.len(), header_len, has_extension, packet[1] & 0x7F, ssrc));
            }
            bump(&STAT_FAIL_TRANSPORT);
            return;
        }
    };

    // Padding RTP fica dentro da região cifrada.
    if has_padding {
        if let Some(&pad) = plain.last() {
            if pad > 0 && (pad as usize) <= plain.len() {
                plain.truncate(plain.len() - pad as usize);
            }
        }
    }
    // Descarta os dados da extensão, que estavam dentro da região cifrada.
    let ext_bytes = ext_words * 4;
    if ext_bytes > 0 {
        if plain.len() >= ext_bytes {
            plain.drain(..ext_bytes);
        } else {
            plain.clear();
        }
    }
    if plain.is_empty() {
        return;
    }

    // Silêncio sintetizado: quadro de 3 bytes exatos, sempre sem E2EE.
    let is_silence = plain.len() == 3 && plain.as_slice() == OPUS_SILENCE;

    let mut drop = false;
    if dave.enabled() && !is_silence {
        let user = match ssrc_users.get(&ssrc).copied() {
            Some(user) => user,
            None => {
                if STAT_FAIL_DAVE.load(Ordering::Relaxed) < 2 {
                    crate::config::log_line(&format!("voz: pacote sem usuário mapeado ssrc={ssrc}"));
                }
                bump(&STAT_FAIL_DAVE);
                return;
            }
        };
        // Quadros em voo na transição podem passar direto quando o usuário ainda
        // está em modo passthrough (mesma regra das implementações de referência).
        let can_decrypt = dave.ready() && (dave.send_ready() || dave.can_passthrough(user));
        if can_decrypt {
            match dave.decrypt(user, &plain) {
                Some(frame) => plain = frame,
                None => {
                    bump(&STAT_FAIL_DAVE);
                    return;
                }
            }
        } else if is_dave_frame(&plain) {
            // Sessão ainda não pronta (ou rebaixada) e quadro com E2EE: não há como tocar.
            drop = true;
        }
        // Sem E2EE (quadro cru): decodifica como está.
    }
    if drop {
        return;
    }

    let decoder = match decoders.get_mut(&ssrc) {
        Some(decoder) => decoder,
        None => match OpusDecoder::new(audio::SAMPLE_RATE as i32, CHANNELS) {
            Ok(decoder) => decoders.entry(ssrc).or_insert(decoder),
            Err(_) => return,
        },
    };
    if let Ok(frames) = decoder.decode(&plain, FRAME_SAMPLES, pcm) {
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

/// Quadro E2EE do DAVE: termina com o marcador 0xFAFA.
fn is_dave_frame(packet: &[u8]) -> bool {
    packet.len() > 2 && packet[packet.len() - 2..] == DAVE_MAGIC_MARKER
}

/// IDs do Discord podem vir como texto ou número.
fn id_of(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
}

/// Anota no `seq_ack` o número de sequência de mensagens de texto do gateway v8.
fn note_seq(value: &Value, seq_ack: &mut i64) {
    if let Some(seq) = value["seq"].as_u64() {
        *seq_ack = seq as i64;
    }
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

/// Contadores de diagnóstico do áudio, escritos no voz.log a cada 5 segundos.
static STAT_MIC_SAMPLES: AtomicU64 = AtomicU64::new(0);
static STAT_SENT: AtomicU64 = AtomicU64::new(0);
static STAT_RECV: AtomicU64 = AtomicU64::new(0);
static STAT_FAIL_TRANSPORT: AtomicU64 = AtomicU64::new(0);
static STAT_FAIL_DAVE: AtomicU64 = AtomicU64::new(0);
static STAT_DECODED: AtomicU64 = AtomicU64::new(0);
/// Iterações do loop mais lentas que o relógio de quadros (indica sobrecarga).
static STAT_TICKS_LATE: AtomicU64 = AtomicU64::new(0);
/// Quadros do microfone descartados por atraso acumulado (fila cheia).
static STAT_DROPPED: AtomicU64 = AtomicU64::new(0);

fn bump(counter: &AtomicU64) -> u64 {
    counter.fetch_add(1, Ordering::Relaxed) + 1
}

/// Extrai o ID de `UnexpectedUser(id)` ou `UnrecognizedUser(id)` dos erros do davey.
fn unexpected_user(error_text: &str) -> Option<u64> {
    for marker in ["UnexpectedUser", "UnrecognizedUser"] {
        if let Some(rest) = error_text.split(marker).nth(1) {
            if let Some(part) = rest.split(|c: char| !c.is_ascii_digit()).find(|part| !part.is_empty()) {
                if let Ok(user) = part.parse() {
                    return Some(user);
                }
            }
        }
    }
    None
}

/// Lê mensagens até chegar ao `op` esperado, processando as que vierem antes
/// (speaking, clients connect, transições DAVE e mensagens binárias MLS).
async fn wait_for_op(
    ws: &mut WsStream,
    op: u64,
    dave: &mut Dave,
    ssrc_users: &mut HashMap<u32, u64>,
    seq_ack: &mut i64,
) -> Result<Value> {
    timeout(
        HANDSHAKE_TIMEOUT,
        wait_for_op_inner(ws, op, dave, ssrc_users, seq_ack),
    )
    .await
    .map_err(|_| anyhow!("o Discord não respondeu à etapa {op} do handshake de voz"))?
}

async fn wait_for_op_inner(
    ws: &mut WsStream,
    op: u64,
    dave: &mut Dave,
    ssrc_users: &mut HashMap<u32, u64>,
    seq_ack: &mut i64,
) -> Result<Value> {
    loop {
        match ws.next().await {
            Some(Ok(Message::Text(text))) => {
                let value: Value = serde_json::from_str(text.as_str())
                    .context("o WebSocket de voz enviou JSON inválido")?;
                note_seq(&value, seq_ack);
                crate::config::log_line(&format!("voz: recebido op {} (handshake)", value["op"]));
                if value["op"].as_u64() == Some(op) {
                    return Ok(value);
                }
                for message in handle_text(&value, dave, ssrc_users)? {
                    send_outgoing(ws, message).await?;
                }
            }
            Some(Ok(Message::Binary(data))) => {
                if data.len() < 3 {
                    continue;
                }
                *seq_ack = u16::from_be_bytes([data[0], data[1]]) as i64;
                crate::config::log_line(&format!(
                    "voz: recebido binário op {} seq {} (handshake)",
                    data[2], seq_ack
                ));
                for message in handle_binary(&data[2..], dave)? {
                    send_outgoing(ws, message).await?;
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


