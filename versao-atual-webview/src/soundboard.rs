//! Sons públicos do Myinstants (myinstants.com) tocados "pelo microfone" da call.
//!
//! O site não tem API aberta para listar sons, então o painel lê o HTML das
//! páginas de categoria (`/pt/categories/...`) e de busca (`/pt/search/?name=`).
//! Cada resposta fica guardada em memória para não repetir requisição. O MP3 é
//! decodificado com `symphonia` e convertido para 48 kHz estéreo — o mesmo
//! formato do microfone — para ser misturado no fluxo de voz em `voice.rs`.
//!
//! Os termos do Myinstants pedem a atribuição "Powered by Myinstants" na
//! interface; ela fica no rodapé do painel (ui/web/app.js).

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use serde::Serialize;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_MP3};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use crate::audio;
use crate::voice::SelfState;

/// Endereço base do site.
const BASE: &str = "https://www.myinstants.com";
/// O site recusa requisições sem cabeçalho de navegador.
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
/// O fluxo de voz é estéreo intercalado, igual ao microfone.
const CHANNELS: usize = 2;
/// Teto da fila de sons: 20 segundos. O que passar disso descarta o começo.
const MAX_QUEUE_SAMPLES: usize = 48_000 * CHANNELS * 20;
/// Sons decodificados guardados em memória (cada um custa ~100 KB a 1 MB).
const MAX_CACHED_SOUNDS: usize = 48;
/// Só aceitamos endereço de som vindo do próprio site.
const SOUNDS_PREFIX: &str = "/media/sounds/";

/// Categoria de sons do painel.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundCategory {
    /// Nome exibido (já com HTML e percent-encoding resolvidos).
    pub name: String,
    /// Trecho do endereço, escrito como o site o escreve (ex.: `games`).
    pub slug: String,
}

/// Um som tocável de uma categoria ou de uma busca.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundboardSound {
    pub name: String,
    /// Endereço do MP3 no CDN do Myinstants.
    pub url: String,
}

/// Trava o mutex mesmo se outro fio paniqueou: cache não pode derrubar o app.
fn guard<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(25))
            .connect_timeout(Duration::from_secs(10))
            .build()
            .expect("não foi possível criar o cliente HTTP do Myinstants")
    })
}

fn categories_cache() -> &'static Mutex<Option<Vec<SoundCategory>>> {
    static CACHE: OnceLock<Mutex<Option<Vec<SoundCategory>>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

fn lists_cache() -> &'static Mutex<HashMap<String, Vec<SoundboardSound>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Vec<SoundboardSound>>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

fn pcm_cache() -> &'static Mutex<HashMap<String, Arc<Vec<f32>>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<Vec<f32>>>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// Baixa uma página de texto do site.
async fn get_text(url: &str) -> Result<String> {
    let response = client()
        .get(url)
        .send()
        .await
        .with_context(|| format!("não foi possível acessar o Myinstants ({url})"))?
        .error_for_status()
        .with_context(|| format!("o Myinstants respondeu com erro em {url}"))?;
    response
        .text()
        .await
        .with_context(|| format!("não foi possível ler a resposta do Myinstants ({url})"))
}

/// Trecho entre `start` e `end`, começando no primeiro `start`.
fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let rest = text.split_once(start)?.1;
    Some(rest.split_once(end)?.0)
}

/// Resolve as entidades HTML mais comuns dos nomes do site.
fn html_unescape(text: &str) -> String {
    text.replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        // `&amp;` por último: `&amp;lt;` vira `&lt;`, como em uma passada só.
        .replace("&amp;", "&")
}

/// Converte `%20` etc. de volta para o caractere (UTF-8).
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex(bytes[index + 1]), hex(bytes[index + 2])) {
                out.push(hi * 16 + lo);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Percent-encoding de um valor de consulta (`?name=...`).
fn encode_query(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Categorias em `/pt/categories/`: cada item é um `<a href="/pt/categories/x/">`.
fn parse_categories(html: &str) -> Vec<SoundCategory> {
    const PREFIX: &str = "href=\"/pt/categories/";
    let mut out: Vec<SoundCategory> = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find(PREFIX) {
        rest = &rest[at + PREFIX.len()..];
        let Some(close) = rest.find('"') else { break };
        let inner = &rest[..close];
        let tail = &rest[close..];
        rest = tail;
        // O trecho entre aspas é o slug com a barra final; sem barra final não
        // é uma categoria (ex.: o próprio `/pt/categories/` da navegação).
        let Some(raw) = inner.strip_suffix('/') else { continue };
        let slug = html_unescape(raw);
        if slug.is_empty() || out.iter().any(|item| item.slug == slug) {
            continue;
        }
        let name = between(tail, ">", "<")
            .map(|text| html_unescape(text).trim().to_owned())
            .unwrap_or_default();
        let name = if name.is_empty() { percent_decode(&slug) } else { name };
        out.push(SoundCategory { name, slug });
    }
    out
}

/// Sons de uma página: cada bloco tem o `play('...mp3')` e o link do nome.
fn parse_sounds(html: &str) -> Vec<SoundboardSound> {
    const BLOCK: &str = "<div class=\"instant\">";
    let mut out: Vec<SoundboardSound> = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find(BLOCK) {
        rest = &rest[at + BLOCK.len()..];
        let end = rest.find(BLOCK).unwrap_or(rest.len());
        let block = &rest[..end];
        rest = &rest[end..];
        let Some(path) = between(block, "onclick=\"play('", "', '") else { continue };
        let Some(name) = between(block, "class=\"instant-link link-secondary\">", "</a>") else {
            continue;
        };
        let name = html_unescape(name).trim().to_owned();
        if name.is_empty() || !path.ends_with(".mp3") {
            continue;
        }
        if out.iter().any(|item| item.url == path) {
            continue;
        }
        out.push(SoundboardSound { name, url: format!("{BASE}{path}") });
    }
    out
}

/// Lista de categorias (uma vez por sessão).
pub async fn categories() -> Result<Vec<SoundCategory>> {
    let cached = guard(&categories_cache()).clone();
    if let Some(list) = cached {
        return Ok(list);
    }
    let html = get_text(&format!("{BASE}/pt/categories/"))
        .await
        .context("não foi possível abrir a lista de categorias do Myinstants")?;
    let list = parse_categories(&html);
    if list.is_empty() {
        bail!("O Myinstants não devolveu nenhuma categoria (a página pode ter mudado).");
    }
    *guard(&categories_cache()) = Some(list.clone());
    Ok(list)
}

/// Sons de uma categoria. `slug` é o trecho do endereço vindo de [`SoundCategory`].
pub async fn sounds(slug: &str) -> Result<Vec<SoundboardSound>> {
    let slug = slug.trim();
    if slug.is_empty() {
        bail!("Escolha uma categoria.");
    }
    let key = format!("cat:{slug}");
    if let Some(list) = guard(&lists_cache()).get(&key).cloned() {
        return Ok(list);
    }
    let html = get_text(&format!("{BASE}/pt/categories/{slug}/"))
        .await
        .context("não foi possível abrir a categoria no Myinstants")?;
    let list = parse_sounds(&html);
    if list.is_empty() {
        bail!("Esta categoria não tem sons disponíveis agora.");
    }
    let mut cache = guard(&lists_cache());
    cache.insert(key, list.clone());
    Ok(list)
}

/// Sons de uma busca. Sem resultado não é erro: devolve lista vazia.
pub async fn search(query: &str) -> Result<Vec<SoundboardSound>> {
    let query = query.trim();
    if query.is_empty() {
        bail!("Digite o que você quer buscar.");
    }
    let key = format!("busca:{query}");
    if let Some(list) = guard(&lists_cache()).get(&key).cloned() {
        return Ok(list);
    }
    let html = get_text(&format!("{BASE}/pt/search/?name={}", encode_query(query)))
        .await
        .context("não foi possível buscar no Myinstants")?;
    let list = parse_sounds(&html);
    if !list.is_empty() {
        guard(&lists_cache()).insert(key, list.clone());
    }
    Ok(list)
}

/// Baixa o MP3, decodifica e devolve PCM 48 kHz estéreo (com cache).
async fn load_pcm(url: &str) -> Result<Arc<Vec<f32>>> {
    if let Some(cached) = guard(&pcm_cache()).get(url).cloned() {
        return Ok(cached);
    }
    let bytes = client()
        .get(url)
        .send()
        .await
        .with_context(|| format!("não foi possível baixar o som ({url})"))?
        .error_for_status()
        .with_context(|| format!("o Myinstants recusou o arquivo ({url})"))?
        .bytes()
        .await
        .with_context(|| format!("não foi possível ler o arquivo de som ({url})"))?;
    if bytes.is_empty() {
        bail!("O Myinstants devolveu um arquivo de som vazio.");
    }
    let pcm = tokio::task::spawn_blocking(move || decode_mp3(bytes.to_vec()))
        .await
        .map_err(|error| anyhow!("falha ao decodificar o som: {error}"))?
        .context("não foi possível ler o áudio deste som")?;
    if pcm.is_empty() {
        bail!("Este som não pôde ser decodificado.");
    }
    let pcm = Arc::new(pcm);
    let mut cache = guard(&pcm_cache());
    if cache.len() >= MAX_CACHED_SOUNDS {
        if let Some(key) = cache.keys().next().cloned() {
            cache.remove(&key);
        }
    }
    cache.insert(url.to_owned(), pcm.clone());
    Ok(pcm)
}

/// Toca um som: baixa, decodifica e enfileira no microfone da call.
/// Devolve a duração em segundos, para o aviso da interface.
pub async fn play(url: &str, state: &SelfState) -> Result<f32> {
    if !url.starts_with(BASE) || !url.contains(SOUNDS_PREFIX) {
        bail!("Endereço de som inválido.");
    }
    let pcm = load_pcm(url).await?;
    let seconds = pcm.len() as f32 / (audio::SAMPLE_RATE as f32 * CHANNELS as f32);
    enqueue(state, &pcm);
    Ok(seconds)
}

/// Descarta sons enfileirados (chamado ao entrar e ao sair da call).
pub fn clear_queue(state: &SelfState) {
    if let Ok(mut queue) = state.sound_queue.lock() {
        queue.clear();
    }
}

/// Junta o PCM na fila que `voice.rs` mistura a cada quadro de 20 ms.
fn enqueue(state: &SelfState, pcm: &[f32]) {
    let Ok(mut queue) = state.sound_queue.lock() else { return };
    let total = queue.len() + pcm.len();
    if total > MAX_QUEUE_SAMPLES {
        // Sempre descarta o começo (o mais antigo) para o som novo tocar inteiro.
        let excess = total - MAX_QUEUE_SAMPLES;
        if excess < queue.len() {
            queue.drain(..excess);
        } else {
            queue.clear();
        }
    }
    queue.extend(pcm);
}

/// Remove a tag ID3v2 do início, quando existe (o decodificador não precisa).
fn strip_id3(mut bytes: Vec<u8>) -> Vec<u8> {
    if bytes.len() > 10 && &bytes[0..3] == b"ID3" {
        let size = ((bytes[6] as usize & 0x7f) << 21)
            | ((bytes[7] as usize & 0x7f) << 14)
            | ((bytes[8] as usize & 0x7f) << 7)
            | (bytes[9] as usize & 0x7f);
        let offset = 10 + size + if bytes[5] & 0x10 != 0 { 10 } else { 0 };
        if offset < bytes.len() {
            return bytes.split_off(offset);
        }
    }
    bytes
}

/// Decodifica o MP3 inteiro em PCM 48 kHz estéreo intercalado.
fn decode_mp3(bytes: Vec<u8>) -> Result<Vec<f32>> {
    let source = MediaSourceStream::new(Box::new(Cursor::new(strip_id3(bytes))), Default::default());
    let probed = symphonia::default::get_probe()
        .format(&Hint::new(), source, &FormatOptions::default(), &MetadataOptions::default())
        .context("o arquivo baixado não é um áudio reconhecido")?;
    let mut format = probed.format;

    let (track_id, mut decoder) = {
        let track = format
            .tracks()
            .iter()
            .find(|track| track.codec_params.codec == CODEC_TYPE_MP3)
            .or_else(|| format.tracks().iter().find(|track| track.codec_params.channels.is_some()))
            .context("o arquivo não tem uma faixa de áudio reconhecida")?;
        let decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())
            .context("não foi possível abrir o codificador do áudio")?;
        (track.id, decoder)
    };

    // O MP3 mantém a taxa fixa em todo o arquivo; o resample sai no final, de
    // uma vez só, para não acumular erro de arredondamento entre os quadros.
    let mut rate: u32 = 0;
    let mut out: Vec<f32> = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(SymphoniaError::IoError(error))
                if error.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break
            }
            Err(SymphoniaError::ResetRequired) => break,
            Err(error) => return Err(error).context("falha ao ler o áudio"),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(audio) => audio,
            // Quadro corrompido: pula em vez de derrubar o som inteiro.
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(SymphoniaError::IoError(error))
                if error.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break
            }
            Err(error) => return Err(error).context("falha ao decodificar o áudio"),
        };
        let spec = *decoded.spec();
        let channels = spec.channels.count();
        if channels == 0 {
            continue;
        }
        if rate == 0 {
            rate = spec.rate;
        }
        let mut buffer = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        buffer.copy_interleaved_ref(decoded);
        push_stereo(&mut out, buffer.samples(), channels);
    }

    if out.is_empty() {
        bail!("o áudio não tem quadros decodificáveis");
    }
    if rate == 0 || rate == audio::SAMPLE_RATE {
        Ok(out)
    } else {
        Ok(resample_stereo(&out, rate, audio::SAMPLE_RATE))
    }
}

/// Qualquer canal vira estéreo: mono duplica, mais de dois usa os dois primeiros.
fn push_stereo(out: &mut Vec<f32>, samples: &[f32], channels: usize) {
    match channels {
        1 => out.extend(samples.iter().flat_map(|&sample| [sample, sample])),
        2 => out.extend_from_slice(samples),
        many => {
            for frame in samples.chunks(many) {
                out.push(frame[0]);
                out.push(frame.get(1).copied().unwrap_or(0.0));
            }
        }
    }
}

/// Reamostragem linear (Chebyshev de grau 1) entre taxas diferentes.
fn resample_stereo(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    let frames = input.len() / 2;
    if frames == 0 || from == 0 || to == 0 {
        return input.to_vec();
    }
    if from == to {
        return input.to_vec();
    }
    let out_frames = ((frames as u64 * to as u64) / from as u64) as usize;
    let mut out = Vec::with_capacity(out_frames * 2);
    for index in 0..out_frames {
        let position = index as f64 * from as f64 / to as f64;
        let first = (position as usize).min(frames - 1);
        let second = (first + 1).min(frames - 1);
        let fraction = (position - first as f64) as f32;
        for channel in 0..2 {
            let a = input[first * 2 + channel];
            let b = input[second * 2 + channel];
            out.push(a + (b - a) * fraction);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r#"
        <li><h3><a href="/pt/categories/anime%20&amp;%20manga/">Anime &amp; Manga</a></h3></li>
        <li><h3><a href="/pt/categories/anime%20&amp;%20manga/">Anime &amp; Manga</a></h3></li>
        <li><h3><a href="/pt/categories/games/">Games</a></h3></li>
        <li><a class="link-light" href="/pt/categories/">Categorias</a></li>
    "#;

    const SOUNDS: &str = r#"
        <div class="instant">
          <button class="small-button" onclick="play('/media/sounds/risada.mp3', 'loader-1', 'risada-2')" type="button"></button>
          <a href="/pt/instant/risada-2/" class="instant-link link-secondary">Risada &lt;forte&gt;</a>
        </div>
        <div class="instant">
          <button class="small-button" onclick="play('/media/sounds/bom-dia.mp3', 'loader-2', 'bom-dia-3')" type="button"></button>
          <a href="/pt/instant/bom-dia-3/" class="instant-link link-secondary">Bom dia</a>
        </div>
    "#;

    #[test]
    fn reads_categories_without_duplicates() {
        let list = parse_categories(PAGE);
        assert_eq!(list.len(), 2, "deduplica e ignora o link da navegação: {list:?}");
        assert_eq!(list[0].name, "Anime & Manga");
        assert_eq!(list[0].slug, "anime%20&%20manga");
        assert_eq!(list[1].slug, "games");
    }

    #[test]
    fn reads_sounds_from_the_instant_blocks() {
        let list = parse_sounds(SOUNDS);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "Risada <forte>");
        assert_eq!(list[0].url, "https://www.myinstants.com/media/sounds/risada.mp3");
    }

    #[test]
    fn query_is_percent_encoded() {
        assert_eq!(encode_query("risada boa"), "risada%20boa");
        assert_eq!(encode_query("a+b"), "a%2Bb");
    }

    #[test]
    fn id3_tag_is_removed() {
        let mut bytes = vec![b'I', b'D', b'3', 3, 0, 0, 0, 0, 0, 10];
        bytes.extend_from_slice(&[0u8; 10]);
        bytes.extend_from_slice(b"mp3");
        let stripped = strip_id3(bytes);
        assert_eq!(stripped, b"mp3");
    }

    #[test]
    fn resamples_stereo_to_the_voice_rate() {
        // 1 quadro de 44,1 kHz vira 48 kHz: 1058 -> 1152 amostras por canal.
        let input = vec![0.5f32; 4 * 2];
        let out = resample_stereo(&input, 44_100, 48_000);
        assert_eq!(out.len() % 2, 0);
        assert!((out.len() / 2) >= 4);
        assert!(out.iter().all(|sample| (0.0..=1.0).contains(sample)));
    }
}
