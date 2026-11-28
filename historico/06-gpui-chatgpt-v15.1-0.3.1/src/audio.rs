// Adapted for Botcord from the audio architecture in Project Phoenix.
// Modified: bot-token backend, CPAL integration, render-reference diagnostics and Botcord voice transport.
// Upstream: https://github.com/RoxasYTB/project-phoenix (MIT OR Apache-2.0); see LICENSES/ and THIRD-PARTY-NOTICES.md.
// Adapted areas: render-reference handoff and capture/output scheduling pattern.

//! Microfone e saída de som. Captura e reprodução rodam em uma thread própria, porque
//! os fluxos do `cpal` não podem ser movidos entre threads em todas as plataformas.

use std::{
    collections::{HashMap, VecDeque},
    sync::{mpsc, Arc, Mutex},
    thread,
};

use anyhow::{anyhow, bail, Context, Result};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    SampleFormat, SampleRate, Stream, SupportedStreamConfig,
};
use serde::Serialize;

use crate::audio_processing::{render_channel, RenderFeed, RenderTap};

pub const SAMPLE_RATE: u32 = 48_000;
/// Tamanho máximo de fila por emissor: 200 ms, para limitar a latência.
const MAX_QUEUE_SAMPLES: usize = (SAMPLE_RATE as usize * 2) / 5;

#[derive(Clone, Debug, Default, Serialize)]
pub struct DeviceList {
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
}

pub fn list_devices() -> DeviceList {
    let host = cpal::default_host();
    let inputs = host
        .input_devices()
        .map(|devices| devices.filter_map(|device| device.name().ok()).collect())
        .unwrap_or_default();
    let outputs = host
        .output_devices()
        .map(|devices| devices.filter_map(|device| device.name().ok()).collect())
        .unwrap_or_default();
    DeviceList { inputs, outputs }
}

/// Mistura estéreo de todos os emissores, lida pelo callback de saída.
#[derive(Default)]
pub struct Playback {
    queues: HashMap<u32, VecDeque<f32>>,
    pub muted: bool,
}

impl Playback {
    pub fn push(&mut self, ssrc: u32, samples: &[f32]) {
        let queue = self.queues.entry(ssrc).or_default();
        queue.extend(samples.iter().copied());
        if queue.len() > MAX_QUEUE_SAMPLES {
            let excess = queue.len() - MAX_QUEUE_SAMPLES;
            queue.drain(..excess);
        }
    }

    /// Maior quantidade de áudio ainda aguardando reprodução, estimada em ms.
    /// O AEC soma esse valor ao atraso fixo do dispositivo de captura.
    fn queued_ahead_ms(&self) -> u32 {
        let queued_stereo_samples = self.queues.values().map(VecDeque::len).max().unwrap_or(0);
        ((queued_stereo_samples / 2) as u64 * 1000 / SAMPLE_RATE as u64).min(500) as u32
    }

    fn next_frame(&mut self) -> [f32; 2] {
        let mut frame = [0.0f32; 2];
        for queue in self.queues.values_mut() {
            if queue.len() >= 2 {
                frame[0] += queue.pop_front().unwrap_or(0.0);
                frame[1] += queue.pop_front().unwrap_or(0.0);
            }
        }
        self.queues.retain(|_, queue| !queue.is_empty());
        [frame[0].clamp(-1.0, 1.0), frame[1].clamp(-1.0, 1.0)]
    }
}

/// Motor de áudio ativo. Ao ser descartado, os fluxos são fechados.
pub struct AudioEngine {
    stop: Option<mpsc::Sender<()>>,
    /// Blocos estéreo intercalados em 48 kHz vindos do microfone.
    pub mic: std::sync::Mutex<mpsc::Receiver<Vec<f32>>>,
    /// Erros assíncronos de dispositivo CPAL que antes eram descartados em silêncio.
    stream_errors: Mutex<mpsc::Receiver<String>>,
    pub playback: Arc<Mutex<Playback>>,
    render_feed: Mutex<Option<RenderFeed>>,
}

impl AudioEngine {
    /// Entrega o canal de referência ao processador de voz. Só pode ser retirado uma vez.
    pub fn take_render_feed(&self) -> Option<RenderFeed> {
        self.render_feed.lock().ok()?.take()
    }

    pub fn take_stream_error(&self) -> Option<String> {
        self.stream_errors.lock().ok()?.try_recv().ok()
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.stop.take();
    }
}

/// Abre o microfone e a saída escolhidos. `None` usa o dispositivo padrão do sistema.
pub fn start(input_name: Option<String>, output_name: Option<String>) -> Result<AudioEngine> {
    let (mic_tx, mic_rx) = mpsc::channel::<Vec<f32>>();
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    let (stream_error_tx, stream_error_rx) = mpsc::channel::<String>();
    let playback = Arc::new(Mutex::new(Playback::default()));
    let playback_for_thread = playback.clone();
    let (render_tap, render_feed) = render_channel();

    thread::spawn(move || {
        match build_streams(input_name, output_name, mic_tx, playback_for_thread, render_tap, stream_error_tx) {
            Ok((input, output)) => {
                let _ = ready_tx.send(Ok(()));
                // Mantém os fluxos vivos até o motor ser descartado.
                let _ = stop_rx.recv();
                drop(input);
                drop(output);
            }
            Err(error) => {
                let _ = ready_tx.send(Err(format!("{error:#}")));
            }
        }
    });

    ready_rx
        .recv()
        .context("a thread de áudio não iniciou")?
        .map_err(|error| anyhow!(error))?;

    Ok(AudioEngine {
        stop: Some(stop_tx),
        mic: std::sync::Mutex::new(mic_rx),
        stream_errors: Mutex::new(stream_error_rx),
        playback,
        render_feed: Mutex::new(Some(render_feed)),
    })
}

type Streams = (Option<Stream>, Option<Stream>);

fn build_streams(
    input_name: Option<String>,
    output_name: Option<String>,
    mic_tx: mpsc::Sender<Vec<f32>>,
    playback: Arc<Mutex<Playback>>,
    render_tap: RenderTap,
    stream_error_tx: mpsc::Sender<String>,
) -> Result<Streams> {
    let host = cpal::default_host();

    let input_device = match input_name {
        Some(name) => find_device(host.input_devices()?.collect(), &name)
            .or_else(|| host.default_input_device())
            .context("nenhum microfone disponível")?,
        None => host.default_input_device().context("nenhum microfone disponível")?,
    };
    let output_device = match output_name {
        Some(name) => find_device(host.output_devices()?.collect(), &name)
            .or_else(|| host.default_output_device())
            .context("nenhuma saída de som disponível")?,
        None => host.default_output_device().context("nenhuma saída de som disponível")?,
    };

    let input_config = pick_input_config(input_device.supported_input_configs()?.collect())
        .context("o microfone não possui configuração compatível (1–2 canais, 32–96 kHz, F32/I16)")?;
    // A saída continua em 48 kHz para manter a reprodução e a referência do AEC
    // no mesmo relógio do pipeline WebRTC. A captura aceita 44,1/48/96 kHz.
    let output_config = pick_output_config(output_device.supported_output_configs()?.collect())
        .context("a saída de som não suporta 48 kHz com 1 ou 2 canais")?;

    crate::config::log_line(&format!(
        "voz: dispositivos selecionados entrada={} Hz/{} canais/{:?} saída={} Hz/{} canais/{:?}",
        input_config.sample_rate().0,
        input_config.channels(),
        input_config.sample_format(),
        output_config.sample_rate().0,
        output_config.channels(),
        output_config.sample_format(),
    ));

    let input = build_input(&input_device, &input_config, mic_tx, stream_error_tx.clone())?;
    let output = build_output(&output_device, &output_config, playback, render_tap, stream_error_tx)?;
    Ok((Some(input), Some(output)))
}

fn find_device(devices: Vec<cpal::Device>, name: &str) -> Option<cpal::Device> {
    devices
        .into_iter()
        .find(|device| device.name().map(|n| n == name).unwrap_or(false))
}

/// Seleciona a melhor configuração de captura. Dispositivos de 44,1 kHz são
/// aceitos e reamostrados para 48 kHz antes do processador/Opus.
fn pick_input_config(ranges: Vec<cpal::SupportedStreamConfigRange>) -> Option<SupportedStreamConfig> {
    let mut candidates: Vec<_> = ranges
        .into_iter()
        .filter(|range| {
            (1..=2).contains(&range.channels())
                && range.max_sample_rate().0 >= 32_000
                && range.min_sample_rate().0 <= 96_000
                && matches!(range.sample_format(), SampleFormat::F32 | SampleFormat::I16)
        })
        .collect();
    candidates.sort_by_key(|range| (
        range.sample_format() != SampleFormat::F32,
        range.channels() != 1,
        if range.min_sample_rate().0 <= SAMPLE_RATE && range.max_sample_rate().0 >= SAMPLE_RATE { 0 } else { 1 },
    ));
    candidates.into_iter().next().and_then(|range| {
        let min = range.min_sample_rate().0;
        let max = range.max_sample_rate().0;
        let target = [SAMPLE_RATE, 44_100, 32_000, 96_000]
            .into_iter()
            .find(|rate| *rate >= min && *rate <= max)?;
        Some(range.with_sample_rate(SampleRate(target)))
    })
}

/// A saída é mantida a 48 kHz nesta revisão para sincronizar exatamente a
/// referência render do AEC com o áudio reproduzido pelo Botcord.
fn pick_output_config(ranges: Vec<cpal::SupportedStreamConfigRange>) -> Option<SupportedStreamConfig> {
    let mut candidates: Vec<_> = ranges
        .into_iter()
        .filter(|range| {
            (1..=2).contains(&range.channels())
                && range.min_sample_rate().0 <= SAMPLE_RATE
                && range.max_sample_rate().0 >= SAMPLE_RATE
                && matches!(range.sample_format(), SampleFormat::F32 | SampleFormat::I16)
        })
        .collect();
    candidates.sort_by_key(|range| (range.sample_format() != SampleFormat::F32, range.channels() != 2));
    candidates.into_iter().next().map(|range| range.with_sample_rate(SampleRate(SAMPLE_RATE)))
}

#[derive(Debug, Clone)]
struct LinearResampler {
    from: u32,
    to: u32,
    channels: usize,
    position: f64,
    last: Vec<f32>,
}

impl LinearResampler {
    fn new(from: u32, to: u32, channels: usize) -> Self {
        let channels = channels.max(1);
        Self { from, to, channels, position: 0.0, last: vec![0.0; channels] }
    }

    fn process(&mut self, input: &[f32], output: &mut Vec<f32>) {
        if self.from == self.to {
            output.extend_from_slice(input);
            return;
        }
        let frames = input.len() / self.channels;
        if frames == 0 { return; }
        let step = self.from as f64 / self.to as f64;
        while self.position < frames as f64 {
            let whole = self.position.floor();
            let fraction = (self.position - whole) as f32;
            let index = whole as usize;
            for channel in 0..self.channels {
                let a = if index == 0 { self.last[channel] } else { input[(index - 1) * self.channels + channel] };
                let b = input[index * self.channels + channel];
                output.push(a + (b - a) * fraction);
            }
            self.position += step;
        }
        self.position -= frames as f64;
        self.last.copy_from_slice(&input[(frames - 1) * self.channels..frames * self.channels]);
    }
}

fn build_input(
    device: &cpal::Device,
    supported: &SupportedStreamConfig,
    mic_tx: mpsc::Sender<Vec<f32>>,
    stream_error_tx: mpsc::Sender<String>,
) -> Result<Stream> {
    let config = supported.config();
    let channels = config.channels as usize;
    let input_rate = config.sample_rate.0;
    let err_tx = stream_error_tx.clone();
    let err_fn = move |error: cpal::StreamError| { let _ = err_tx.send(format!("microfone: {error}")); };
    let capacity = ((input_rate as usize / 50) + 4) * 2;
    let stream = match supported.sample_format() {
        SampleFormat::F32 => {
            let mut resampler = LinearResampler::new(input_rate, SAMPLE_RATE, 2);
            let mut converted = Vec::with_capacity(capacity);
            device.build_input_stream(
                &config,
                move |data: &[f32], _: &cpal::InputCallbackInfo| {
                    let stereo = to_stereo(data, channels);
                    converted.clear();
                    resampler.process(&stereo, &mut converted);
                    if !converted.is_empty() {
                        let chunk = std::mem::replace(&mut converted, Vec::with_capacity(capacity));
                        let _ = mic_tx.send(chunk);
                    }
                },
                err_fn,
                None,
            )?
        }
        SampleFormat::I16 => {
            let mut resampler = LinearResampler::new(input_rate, SAMPLE_RATE, 2);
            let mut converted = Vec::with_capacity(capacity);
            device.build_input_stream(
                &config,
                move |data: &[i16], _: &cpal::InputCallbackInfo| {
                    let float: Vec<f32> = data.iter().map(|sample| *sample as f32 / 32768.0).collect();
                    let stereo = to_stereo(&float, channels);
                    converted.clear();
                    resampler.process(&stereo, &mut converted);
                    if !converted.is_empty() {
                        let chunk = std::mem::replace(&mut converted, Vec::with_capacity(capacity));
                        let _ = mic_tx.send(chunk);
                    }
                },
                err_fn,
                None,
            )?
        }
        other => bail!("formato de microfone não suportado: {other:?}"),
    };
    stream.play().context("não foi possível iniciar o microfone")?;
    Ok(stream)
}

fn build_output(
    device: &cpal::Device,
    supported: &SupportedStreamConfig,
    playback: Arc<Mutex<Playback>>,
    render_tap: RenderTap,
    stream_error_tx: mpsc::Sender<String>,
) -> Result<Stream> {
    let config = supported.config();
    let channels = config.channels as usize;
    let err_fn = move |error: cpal::StreamError| { let _ = stream_error_tx.send(format!("saída de áudio: {error}")); };
    let stream = match supported.sample_format() {
        SampleFormat::F32 => device.build_output_stream(
            &config,
            move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                write_output(out, channels, &playback, &render_tap);
            },
            err_fn,
            None,
        )?,
        SampleFormat::I16 => device.build_output_stream(
            &config,
            move |out: &mut [i16], _: &cpal::OutputCallbackInfo| {
                let mut float = vec![0.0f32; out.len()];
                write_output(&mut float, channels, &playback, &render_tap);
                for (slot, value) in out.iter_mut().zip(float) {
                    *slot = (value * 32767.0) as i16;
                }
            },
            err_fn,
            None,
        )?,
        other => bail!("formato de saída não suportado: {other:?}"),
    };
    stream.play().context("não foi possível iniciar a saída de som")?;
    Ok(stream)
}

/// Converte blocos de 1 ou 2 canais para estéreo intercalado.
fn to_stereo(data: &[f32], channels: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(data.len() / channels.max(1) * 2);
    for frame in data.chunks_exact(channels.max(1)) {
        let left = frame[0];
        let right = if channels > 1 { frame[1] } else { frame[0] };
        out.push(left);
        out.push(right);
    }
    out
}

fn write_output(out: &mut [f32], channels: usize, playback: &Arc<Mutex<Playback>>, tap: &RenderTap) {
    let Ok(mut playback) = playback.lock() else {
        out.iter_mut().for_each(|sample| *sample = 0.0);
        tap.push(out, channels, 0);
        return;
    };
    let muted = playback.muted;
    let ahead_ms = playback.queued_ahead_ms();
    for frame in out.chunks_mut(channels.max(1)) {
        let [left, right] = playback.next_frame();
        let (left, right) = if muted { (0.0, 0.0) } else { (left, right) };
        let mono = ((left + right) * 0.5).clamp(-1.0, 1.0);
        for (index, slot) in frame.iter_mut().enumerate() {
            *slot = match (channels, index) {
                (1, _) => mono,
                (_, 0) => left,
                (_, 1) => right,
                _ => 0.0,
            };
        }
    }
    // A referência é enviada somente depois de determinar exatamente as amostras
    // que o callback de saída escreveu. O canal é limitado e nunca bloqueia o CPAL.
    drop(playback);
    tap.push(out, channels, ahead_ms);
}

#[cfg(test)]
mod tests {
    use super::{write_output, Playback};
    use crate::audio_processing::render_channel;
    use std::sync::{Arc, Mutex};

    #[test]
    fn render_tap_receives_the_mono_signal_written_to_output() {
        let mut playback = Playback::default();
        playback.push(42, &[0.2, 0.4, -0.4, -0.2]);
        let playback = Arc::new(Mutex::new(playback));
        let mut output = [0.0f32; 4];
        let (tap, mut feed) = render_channel();
        write_output(&mut output, 2, &playback, &tap);

        let reference = feed.rx.try_recv().expect("referência render deve chegar ao AEC");
        assert_eq!(output, [0.2, 0.4, -0.4, -0.2]);
        assert_eq!(reference.mono, vec![0.3, -0.3]);
    }

    #[test]
    fn render_reference_is_silence_when_playback_is_deafened() {
        let mut playback = Playback::default();
        playback.push(42, &[0.8, 0.8, 0.8, 0.8]);
        playback.muted = true;
        let playback = Arc::new(Mutex::new(playback));
        let mut output = [1.0f32; 4];
        let (tap, mut feed) = render_channel();
        write_output(&mut output, 2, &playback, &tap);
        let reference = feed.rx.try_recv().expect("silêncio também deve sincronizar o AEC");
        assert_eq!(output, [0.0; 4]);
        assert_eq!(reference.mono, vec![0.0, 0.0]);
    }

    #[test]
    fn input_resampler_converts_44100_to_48000_without_pitch_drift() {
        let mut resampler = super::LinearResampler::new(44_100, 48_000, 2);
        let input = vec![0.25f32; 441 * 2];
        let mut output = Vec::new();
        for _ in 0..10 {
            resampler.process(&input, &mut output);
        }
        assert!((output.len() as i32 - 10 * 480 * 2).abs() <= 4);
        assert!(output[10..].iter().all(|sample| (*sample - 0.25).abs() < 1.0e-6));
    }

}
