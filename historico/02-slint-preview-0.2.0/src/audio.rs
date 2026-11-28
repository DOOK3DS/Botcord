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
    pub playback: Arc<Mutex<Playback>>,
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
    let playback = Arc::new(Mutex::new(Playback::default()));
    let playback_for_thread = playback.clone();

    thread::spawn(move || {
        match build_streams(input_name, output_name, mic_tx, playback_for_thread) {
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
        playback,
    })
}

type Streams = (Option<Stream>, Option<Stream>);

fn build_streams(
    input_name: Option<String>,
    output_name: Option<String>,
    mic_tx: mpsc::Sender<Vec<f32>>,
    playback: Arc<Mutex<Playback>>,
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

    let input_config = pick_config(input_device.supported_input_configs()?.collect())
        .context("o microfone não suporta 48 kHz com 1 ou 2 canais")?;
    let output_config = pick_config(output_device.supported_output_configs()?.collect())
        .context("a saída de som não suporta 48 kHz com 1 ou 2 canais")?;

    let input = build_input(&input_device, &input_config, mic_tx)?;
    let output = build_output(&output_device, &output_config, playback)?;
    Ok((Some(input), Some(output)))
}

fn find_device(devices: Vec<cpal::Device>, name: &str) -> Option<cpal::Device> {
    devices
        .into_iter()
        .find(|device| device.name().map(|n| n == name).unwrap_or(false))
}

/// Escolhe uma configuração de 48 kHz com 1 ou 2 canais, preferindo f32.
fn pick_config(ranges: Vec<cpal::SupportedStreamConfigRange>) -> Option<SupportedStreamConfig> {
    let mut candidates: Vec<_> = ranges
        .into_iter()
        .filter(|range| {
            (1..=2).contains(&range.channels())
                && range.min_sample_rate().0 <= SAMPLE_RATE
                && range.max_sample_rate().0 >= SAMPLE_RATE
                && matches!(range.sample_format(), SampleFormat::F32 | SampleFormat::I16)
        })
        .collect();
    candidates.sort_by_key(|range| (range.sample_format() != SampleFormat::F32, range.channels()));
    candidates
        .into_iter()
        .next()
        .map(|range| range.with_sample_rate(SampleRate(SAMPLE_RATE)))
}

fn build_input(
    device: &cpal::Device,
    supported: &SupportedStreamConfig,
    mic_tx: mpsc::Sender<Vec<f32>>,
) -> Result<Stream> {
    let config = supported.config();
    let channels = config.channels as usize;
    let err_fn = |_error: cpal::StreamError| {};
    let stream = match supported.sample_format() {
        SampleFormat::F32 => device.build_input_stream(
            &config,
            move |data: &[f32], _: &cpal::InputCallbackInfo| {
                let _ = mic_tx.send(to_stereo(data, channels));
            },
            err_fn,
            None,
        )?,
        SampleFormat::I16 => device.build_input_stream(
            &config,
            move |data: &[i16], _: &cpal::InputCallbackInfo| {
                let float: Vec<f32> = data.iter().map(|s| *s as f32 / 32768.0).collect();
                let _ = mic_tx.send(to_stereo(&float, channels));
            },
            err_fn,
            None,
        )?,
        other => bail!("formato de microfone não suportado: {other:?}"),
    };
    stream.play().context("não foi possível iniciar o microfone")?;
    Ok(stream)
}

fn build_output(
    device: &cpal::Device,
    supported: &SupportedStreamConfig,
    playback: Arc<Mutex<Playback>>,
) -> Result<Stream> {
    let config = supported.config();
    let channels = config.channels as usize;
    let err_fn = |_error: cpal::StreamError| {};
    let stream = match supported.sample_format() {
        SampleFormat::F32 => device.build_output_stream(
            &config,
            move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                write_output(out, channels, &playback);
            },
            err_fn,
            None,
        )?,
        SampleFormat::I16 => device.build_output_stream(
            &config,
            move |out: &mut [i16], _: &cpal::OutputCallbackInfo| {
                let mut float = vec![0.0f32; out.len()];
                write_output(&mut float, channels, &playback);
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

fn write_output(out: &mut [f32], channels: usize, playback: &Arc<Mutex<Playback>>) {
    let Ok(mut playback) = playback.lock() else {
        out.iter_mut().for_each(|sample| *sample = 0.0);
        return;
    };
    let muted = playback.muted;
    for frame in out.chunks_mut(channels.max(1)) {
        let [left, right] = playback.next_frame();
        let (left, right) = if muted { (0.0, 0.0) } else { (left, right) };
        for (index, slot) in frame.iter_mut().enumerate() {
            *slot = match (channels, index) {
                (1, _) => (left + right) / 2.0,
                (_, 0) => left,
                (_, 1) => right,
                _ => 0.0,
            };
        }
    }
}
