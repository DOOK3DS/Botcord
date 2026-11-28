//! Conexão com canal de voz (Voice Gateway v8 + UDP + RTP).
//!
//! O bot entra no canal, aparece na lista de voz e mantém a sessão ativa enviando
//! quadros de silêncio Opus. Não há captura nem reprodução de áudio nesta versão.

use std::{
    sync::mpsc::Sender,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{anyhow, bail, Context, Result};
use chacha20poly1305::{
    aead::{Aead, KeyInit, Payload},
    XChaCha20Poly1305, XNonce,
};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::{
    net::{TcpStream, UdpSocket},
    sync::watch,
    time::{interval, timeout, MissedTickBehavior},
};
use tokio_tungstenite::{connect_async, tungstenite::Message, MaybeTlsStream, WebSocketStream};

use crate::ui::UiEvent;

type WsStream = WebSocketStream<MaybeTlsStream<TcpStream>>;

const VOICE_WS_VERSION: u8 = 8;
const ENCRYPTION_MODE: &str = "aead_xchacha20_poly1305_rtpsize";
/// Quadro Opus de silêncio (padrão usado por bots de voz).
const OPUS_SILENCE: [u8; 3] = [0xF8, 0xFF, 0xFE];
/// 20 ms a 48 kHz.
const FRAME_SAMPLES: u32 = 960;
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);

/// Dados recebidos pelo Gateway principal (VOICE_STATE_UPDATE e VOICE_SERVER_UPDATE).
#[derive(Clone, Debug)]
pub struct VoiceSessionParams {
    pub guild_id: String,
    pub channel_id: String,
    pub user_id: String,
    pub session_id: String,
    pub token: String,
    pub endpoint: String,
}

/// Executa a sessão de voz até ser cancelada (quando `cancel` muda ou o remetente cai)
/// ou até um erro. Informa a interface pelos eventos `VoiceStatus`.
pub async fn run(params: VoiceSessionParams, events: Sender<UiEvent>, cancel: watch::Receiver<bool>) {
    let channel_id = params.channel_id.clone();
    let _ = events.send(UiEvent::VoiceStatus {
        channel_id: Some(channel_id.clone()),
        connected: false,
        text: "Conectando ao canal de voz…".to_owned(),
    });

    let text = match session(params, &events, cancel).await {
        Ok(()) => "Saiu do canal de voz".to_owned(),
        Err(error) => format!("Conexão de voz encerrada: {error:#}"),
    };
    let _ = events.send(UiEvent::VoiceStatus {
        channel_id: None,
        connected: false,
        text,
    });
}

async fn session(params: VoiceSessionParams, events: &Sender<UiEvent>, mut cancel: watch::Receiver<bool>) -> Result<()> {
    let url = format!("wss://{}/?v={VOICE_WS_VERSION}", params.endpoint);
    let (mut ws, _) = timeout(HANDSHAKE_TIMEOUT, connect_async(url.as_str()))
        .await
        .map_err(|_| anyhow!("tempo esgotado ao abrir o WebSocket de voz"))?
        .context("não foi possível abrir o WebSocket de voz")?;

    // 1. HELLO (op 8) traz o intervalo de heartbeat.
    let hello = read_until(&mut ws, 8).await?;
    let heartbeat_ms = hello["d"]["heartbeat_interval"]
        .as_f64()
        .unwrap_or(13_000.0)
        .max(1000.0) as u64;

    // 2. IDENTIFY (op 0) com o token e a sessão recebidos do Gateway principal.
    send_json(
        &mut ws,
        json!({
            "op": 0,
            "d": {
                "server_id": params.guild_id,
                "user_id": params.user_id,
                "session_id": params.session_id,
                "token": params.token,
            }
        }),
    )
    .await?;

    // 3. READY (op 2): SSRC, IP e porta UDP e modos de criptografia aceitos.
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

    // 4. Descoberta de IP por UDP: pacote de 74 bytes com o SSRC.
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

    // 5. SELECT_PROTOCOL (op 1) com o endereço público e o modo escolhido.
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

    // 6. SESSION_DESCRIPTION (op 4) entrega a chave de 32 bytes.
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
    let cipher = XChaCha20Poly1305::new(&key.into());

    let _ = events.send(UiEvent::VoiceStatus {
        channel_id: Some(params.channel_id.clone()),
        connected: true,
        text: "Conectado ao canal de voz".to_owned(),
    });

    // 7. Loop principal: heartbeat do WebSocket e silêncio Opus a cada 20 ms.
    let mut heartbeat = interval(Duration::from_millis(heartbeat_ms));
    heartbeat.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut audio = interval(Duration::from_millis(20));
    audio.set_missed_tick_behavior(MissedTickBehavior::Delay);

    let mut sequence: u16 = 0;
    let mut timestamp: u32 = 0;
    let mut nonce_counter: u32 = 0;
    let mut buffer = [0u8; 2048];

    loop {
        tokio::select! {
            changed = cancel.changed() => {
                if changed.is_err() || *cancel.borrow() {
                    let _ = ws.close(None).await;
                    return Ok(());
                }
            }
            _ = heartbeat.tick() => {
                send_json(&mut ws, json!({ "op": 3, "d": now_millis() })).await?;
            }
            _ = audio.tick() => {
                nonce_counter = nonce_counter.wrapping_add(1);
                let mut header = [0u8; 12];
                header[0] = 0x80;
                header[1] = 0x78; // payload type 120 (Opus)
                header[2..4].copy_from_slice(&sequence.to_be_bytes());
                header[4..8].copy_from_slice(&timestamp.to_be_bytes());
                header[8..12].copy_from_slice(&ssrc.to_be_bytes());
                let packet = seal(&cipher, &header, &OPUS_SILENCE, nonce_counter)?;
                udp.send(&packet).await.context("falha ao enviar pacote de voz")?;
                sequence = sequence.wrapping_add(1);
                timestamp = timestamp.wrapping_add(FRAME_SAMPLES);
            }
            incoming = ws.next() => {
                match incoming {
                    Some(Ok(Message::Close(frame))) => {
                        bail!("o Discord fechou a conexão de voz ({frame:?})");
                    }
                    Some(Ok(_)) => {}
                    Some(Err(error)) => return Err(anyhow!(error).context("falha no WebSocket de voz")),
                    None => bail!("a conexão de voz foi encerrada"),
                }
            }
            received = udp.recv(&mut buffer) => {
                received.context("falha ao receber dados UDP de voz")?;
            }
        }
    }
}

/// Monta o pacote RTP criptografado no modo `aead_xchacha20_poly1305_rtpsize`:
/// cabeçalho RTP (autenticado como AAD), áudio cifrado e contador de 4 bytes no fim.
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

async fn send_json(ws: &mut WsStream, value: Value) -> Result<()> {
    ws.send(Message::Text(value.to_string().into()))
        .await
        .context("falha ao enviar mensagem ao WebSocket de voz")
}

/// Lê mensagens até chegar a `op` esperado, com tempo limite para o handshake.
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
