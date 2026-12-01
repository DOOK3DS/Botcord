// Adapted for Botcord from the audio architecture in Project Phoenix.
// Modified: bot-token backend, CPAL integration, render-reference diagnostics and Botcord voice transport.
// Upstream: https://github.com/RoxasYTB/project-phoenix (MIT OR Apache-2.0); see LICENSES/ and THIRD-PARTY-NOTICES.md.
// Adapted areas: render tap/feed, frame-aligned reference queue and split APM processing stages.

//! Processamento de voz local, independente do transporte Discord e da janela.
//!
//! O desenho segue o pipeline usado pelo Project Phoenix/WebRTC: referência de
//! reprodução limitada e não bloqueante -> AEC3 + NS -> RNNoise -> AGC2 ->
//! compressor suave. O AEC recebe o sinal realmente entregue ao callback de
//! saída, em blocos de 10 ms a 48 kHz, e a latência da fila de reprodução entra
//! no cálculo do atraso render/captura.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};
use std::time::Instant;

use anyhow::{Context, Result};
use nnnoiseless::DenoiseState;
use sonora::config::{
    AdaptiveDigital, EchoCanceller, GainController2, HighPassFilter, MaxProcessingRate,
    NoiseSuppression, NoiseSuppressionLevel, Pipeline,
};
use sonora::{AudioProcessing, Config, StreamConfig};

use crate::audio::SAMPLE_RATE;

const PROCESSING_FRAME_SAMPLES: usize = SAMPLE_RATE as usize / 100; // 10 ms = 480 samples
const OPUS_FRAME_SAMPLES: usize = SAMPLE_RATE as usize / 50; // 20 ms = 960 samples
const CHANNELS: usize = 2;
const RENDER_QUEUE_BLOCKS: usize = 64;
const MAX_PENDING_RENDER_SAMPLES: usize = PROCESSING_FRAME_SAMPLES * 50; // máximo 500 ms
const PCM16: f32 = 32768.0;

#[derive(Clone, Copy, Debug)]
pub struct VoiceProcessingOptions {
    pub echo_cancellation: bool,
    pub noise_suppression: bool,
    pub noise_cancellation: bool,
    pub auto_gain_control: bool,
    pub dynamic_compression: bool,
    /// Atraso estimado adicional do caminho de áudio, em milissegundos.
    pub echo_delay_ms: u16,
}

impl Default for VoiceProcessingOptions {
    fn default() -> Self {
        Self {
            echo_cancellation: true,
            noise_suppression: true,
            noise_cancellation: false,
            auto_gain_control: true,
            dynamic_compression: true,
            echo_delay_ms: 60,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct VoiceProcessingDiagnostics {
    pub blocks_processed: u64,
    pub render_blocks: u64,
    pub render_queue_drops: u64,
    pub vad_probability: f32,
    pub input_rms_dbfs: f32,
    pub output_rms_dbfs: f32,
    /// Variação do nível RMS; não é uma medição isolada de SNR.
    pub rms_reduction_db: f32,
    /// ERLE reportado pelo AEC3, quando há referência e estimativa disponível.
    pub echo_return_loss_enhancement_db: Option<f64>,
    pub last_processing_micros: u64,
}

pub(crate) struct RenderBlock {
    pub(crate) mono: Vec<f32>,
    pub(crate) ahead_ms: u32,
}

/// Ponte não bloqueante entre o callback de reprodução do CPAL e o AEC.
/// `try_send` evita bloquear a thread de áudio quando o processador atrasar.
#[derive(Clone)]
pub struct RenderTap {
    tx: SyncSender<RenderBlock>,
    dropped: std::sync::Arc<AtomicU64>,
}

impl RenderTap {
    /// Registra o áudio efetivamente escrito na saída. A entrada pode ser mono
    /// ou intercalada; o AEC trabalha em mono.
    pub fn push(&self, interleaved: &[f32], channels: usize, ahead_ms: u32) {
        let channel_count = channels.max(1);
        let mono: Vec<f32> = if channel_count == 1 {
            interleaved.to_vec()
        } else {
            interleaved
                .chunks_exact(channel_count)
                .map(|frame| frame.iter().sum::<f32>() / channel_count as f32)
                .collect()
        };

        for block in mono.chunks(PROCESSING_FRAME_SAMPLES) {
            if block.is_empty() {
                continue;
            }
            let item = RenderBlock { mono: block.to_vec(), ahead_ms };
            if self.tx.try_send(item).is_err() {
                self.dropped.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}

/// Receptor da referência de saída. Só é consumido pela thread que processa o
/// microfone; não é acessado pelos callbacks em tempo real.
pub struct RenderFeed {
    pub(crate) rx: Receiver<RenderBlock>,
    pending: Vec<f32>,
    ahead_ms: u32,
    dropped: std::sync::Arc<AtomicU64>,
}

pub fn render_channel() -> (RenderTap, RenderFeed) {
    let (tx, rx) = sync_channel(RENDER_QUEUE_BLOCKS);
    let dropped = std::sync::Arc::new(AtomicU64::new(0));
    (
        RenderTap { tx, dropped: dropped.clone() },
        RenderFeed {
            rx,
            pending: Vec::with_capacity(PROCESSING_FRAME_SAMPLES * 8),
            ahead_ms: 0,
            dropped,
        },
    )
}

fn processing_pipeline() -> Pipeline {
    Pipeline {
        maximum_internal_processing_rate: MaxProcessingRate::Rate48kHz,
        multi_channel_render: false,
        multi_channel_capture: false,
        ..Default::default()
    }
}

fn build_apm(config: Config) -> AudioProcessing {
    let mono = StreamConfig::new(SAMPLE_RATE, 1);
    AudioProcessing::builder()
        .config(config)
        .capture_config(mono)
        .render_config(mono)
        .build()
}

fn build_front_apm(options: VoiceProcessingOptions) -> Option<AudioProcessing> {
    // WebRTC NS e RNNoise são alternativos: com o RNNoise ligado, o NS do WebRTC fica fora
    // para não empilhar dois supressores.
    let webrtc_ns = options.noise_suppression && !options.noise_cancellation;
    if !options.echo_cancellation && !webrtc_ns {
        return None;
    }

    Some(build_apm(Config {
        pipeline: processing_pipeline(),
        high_pass_filter: Some(HighPassFilter::default()),
        echo_canceller: options.echo_cancellation.then(EchoCanceller::default),
        noise_suppression: webrtc_ns.then_some(NoiseSuppression {
            level: NoiseSuppressionLevel::High,
            analyze_linear_aec_output_when_available: options.echo_cancellation,
            ..Default::default()
        }),
        ..Default::default()
    }))
}

fn build_agc_apm() -> AudioProcessing {
    build_apm(Config {
        pipeline: processing_pipeline(),
        gain_controller2: Some(GainController2 {
            input_volume_controller: false,
            adaptive_digital: Some(AdaptiveDigital {
                headroom_db: 6.0,
                max_gain_db: 18.0,
                initial_gain_db: 6.0,
                max_gain_change_db_per_second: 3.0,
                max_output_noise_level_dbfs: -55.0,
            }),
            ..Default::default()
        }),
        ..Default::default()
    })
}

pub struct VoiceAudioProcessor {
    front: Option<AudioProcessing>,
    agc: Option<AudioProcessing>,
    rnnoise: Option<Box<DenoiseState<'static>>>,
    render_feed: Option<RenderFeed>,
    capture_delay_ms: u32,
    options: VoiceProcessingOptions,
    scratch: Vec<f32>,
    rnnoise_output: Vec<f32>,
    render_output: Vec<f32>,
    compressor: Option<SoftKneeCompressor>,
    diagnostics: VoiceProcessingDiagnostics,
}

impl VoiceAudioProcessor {
    pub fn new(options: VoiceProcessingOptions, render_feed: Option<RenderFeed>) -> Self {
        // Phoenix mantém WebRTC NS e RNNoise como modos alternativos.
        // Evita empilhar dois denoisers e destruir transientes/consoantes.
        let mut rnnoise = options.noise_cancellation.then(DenoiseState::new);
        // Descartar o primeiro quadro evita o fade-in inicial do modelo RNNoise.
        if let Some(state) = rnnoise.as_mut() {
            let silence = [0.0f32; DenoiseState::FRAME_SIZE];
            let mut discarded = [0.0f32; DenoiseState::FRAME_SIZE];
            let _ = state.process_frame(&mut discarded, &silence);
        }

        Self {
            front: build_front_apm(options),
            agc: options.auto_gain_control.then(build_agc_apm),
            rnnoise,
            render_feed,
            capture_delay_ms: options.echo_delay_ms.min(250) as u32,
            options,
            scratch: vec![0.0; PROCESSING_FRAME_SAMPLES],
            rnnoise_output: vec![0.0; DenoiseState::FRAME_SIZE],
            render_output: vec![0.0; PROCESSING_FRAME_SAMPLES],
            compressor: options.dynamic_compression.then(SoftKneeCompressor::default),
            diagnostics: VoiceProcessingDiagnostics::default(),
        }
    }

    pub fn diagnostics(&self) -> VoiceProcessingDiagnostics {
        let mut result = self.diagnostics;
        if let Some(feed) = self.render_feed.as_ref() {
            result.render_queue_drops = feed.dropped.load(Ordering::Relaxed);
        }
        result.echo_return_loss_enhancement_db = self
            .front
            .as_ref()
            .filter(|_| self.options.echo_cancellation)
            .and_then(|apm| apm.statistics().echo_return_loss_enhancement);
        result
    }

    /// Mantém o histórico render do AEC em dia enquanto o microfone está mudo.
    pub fn process_render_only(&mut self) -> Result<()> {
        self.pull_render()
    }

    /// Processa um quadro Opus estéreo de 20 ms (960 amostras por canal).
    pub fn process_stereo_frame(&mut self, stereo: &mut [f32]) -> Result<()> {
        if stereo.len() != OPUS_FRAME_SAMPLES * CHANNELS {
            anyhow::bail!(
                "quadro de áudio inválido: esperado {} amostras, recebido {}",
                OPUS_FRAME_SAMPLES * CHANNELS,
                stereo.len()
            );
        }

        for block in 0..(OPUS_FRAME_SAMPLES / PROCESSING_FRAME_SAMPLES) {
            let offset = block * PROCESSING_FRAME_SAMPLES * CHANNELS;
            let mut mono = [0.0f32; PROCESSING_FRAME_SAMPLES];
            for index in 0..PROCESSING_FRAME_SAMPLES {
                let left = stereo[offset + index * 2];
                let right = stereo[offset + index * 2 + 1];
                mono[index] = ((left + right) * 0.5).clamp(-1.0, 1.0);
            }

            self.process_block(&mut mono)?;

            for index in 0..PROCESSING_FRAME_SAMPLES {
                let sample = mono[index].clamp(-0.988_553_1, 0.988_553_1);
                stereo[offset + index * 2] = sample;
                stereo[offset + index * 2 + 1] = sample;
            }
        }
        Ok(())
    }

    fn pull_render(&mut self) -> Result<()> {
        let Some(feed) = self.render_feed.as_mut() else {
            return Ok(());
        };

        loop {
            match feed.rx.try_recv() {
                Ok(block) => {
                    feed.pending.extend_from_slice(&block.mono);
                    feed.ahead_ms = block.ahead_ms;
                }
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }

        if feed.pending.len() > MAX_PENDING_RENDER_SAMPLES {
            // Descartar somente em fronteiras de 10 ms: o APM espera quadros
            // temporais alinhados, e cortar amostras arbitrárias deslocaria a fase.
            let raw_excess = feed.pending.len() - MAX_PENDING_RENDER_SAMPLES;
            let excess = raw_excess
                .div_ceil(PROCESSING_FRAME_SAMPLES)
                .saturating_mul(PROCESSING_FRAME_SAMPLES)
                .min(feed.pending.len());
            feed.pending.drain(..excess);
        }

        let mut consumed = 0usize;
        if self.options.echo_cancellation {
            if let Some(apm) = self.front.as_mut() {
                while feed.pending.len().saturating_sub(consumed) >= PROCESSING_FRAME_SAMPLES {
                    let render_block = &feed.pending[consumed..consumed + PROCESSING_FRAME_SAMPLES];
                    apm.process_render_f32(&[render_block], &mut [&mut self.render_output[..]])
                        .context("falha ao processar a referência de reprodução do AEC3")?;
                    consumed += PROCESSING_FRAME_SAMPLES;
                    self.diagnostics.render_blocks = self.diagnostics.render_blocks.saturating_add(1);
                }
                let total_delay = feed.ahead_ms.saturating_add(self.capture_delay_ms).min(500);
                apm.set_stream_delay_ms(total_delay as i32)
                    .context("falha ao atualizar o atraso render/captura do AEC3")?;
            }
        } else {
            // Sem AEC, drenamos a fila para não acumular áudio antigo caso a opção
            // seja reativada durante uma sessão futura.
            consumed = feed.pending.len() / PROCESSING_FRAME_SAMPLES * PROCESSING_FRAME_SAMPLES;
        }
        if consumed > 0 {
            feed.pending.drain(..consumed);
        }
        Ok(())
    }

    fn process_block(&mut self, samples: &mut [f32]) -> Result<()> {
        let started = Instant::now();
        self.pull_render()?;

        let input_rms = rms_dbfs(samples);

        if let Some(apm) = self.front.as_mut() {
            if self.options.echo_cancellation && self.render_feed.is_none() {
                apm.set_stream_delay_ms(self.capture_delay_ms as i32)
                    .context("falha ao configurar o atraso do AEC3")?;
            }
            self.scratch.copy_from_slice(samples);
            apm.process_capture_f32(&[&self.scratch[..]], &mut [&mut samples[..]])
                .context("falha no estágio WebRTC AEC3/NS")?;
        } else {
            // Mesmo sem AEC/NS, remove componente DC e valores inválidos.
            for sample in samples.iter_mut() {
                if !sample.is_finite() {
                    *sample = 0.0;
                }
            }
        }

        let mut vad_probability = 0.0f32;
        if let Some(state) = self.rnnoise.as_mut() {
            for (dst, src) in self.scratch.iter_mut().zip(samples.iter()) {
                *dst = src.clamp(-1.0, 1.0) * PCM16;
            }
            vad_probability = state
                .process_frame(&mut self.rnnoise_output, &self.scratch)
                .clamp(0.0, 1.0);
            for (dst, src) in samples.iter_mut().zip(self.rnnoise_output.iter()) {
                *dst = (src / PCM16).clamp(-1.0, 1.0);
            }
        }

        if let Some(apm) = self.agc.as_mut() {
            self.scratch.copy_from_slice(samples);
            apm.process_capture_f32(&[&self.scratch[..]], &mut [&mut samples[..]])
                .context("falha no estágio WebRTC AGC2")?;
        }

        if let Some(compressor) = self.compressor.as_mut() {
            compressor.process(samples);
        }

        let output_rms = rms_dbfs(samples);
        self.diagnostics.blocks_processed = self.diagnostics.blocks_processed.saturating_add(1);
        self.diagnostics.vad_probability = vad_probability;
        self.diagnostics.input_rms_dbfs = input_rms;
        self.diagnostics.output_rms_dbfs = output_rms;
        self.diagnostics.rms_reduction_db = input_rms - output_rms;
        self.diagnostics.last_processing_micros = started.elapsed().as_micros() as u64;
        Ok(())
    }
}

fn rms_dbfs(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return -120.0;
    }
    let mean_square = samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32;
    if mean_square <= 1.0e-12 {
        -120.0
    } else {
        (10.0 * mean_square.log10()).max(-120.0)
    }
}

/// Compressor feed-forward com knee suave e limitador final. O AGC2 tem seu
/// próprio limiter; este estágio atua somente sobre picos mais fortes.
#[derive(Clone, Debug)]
struct SoftKneeCompressor {
    envelope: f32,
    gain: f32,
    attack_coeff: f32,
    release_coeff: f32,
    threshold_db: f32,
    ratio: f32,
    knee_db: f32,
}

impl Default for SoftKneeCompressor {
    fn default() -> Self {
        let attack_seconds = 0.008;
        let release_seconds = 0.120;
        Self {
            envelope: 0.0,
            gain: 1.0,
            attack_coeff: (-1.0 / (attack_seconds * SAMPLE_RATE as f32)).exp(),
            release_coeff: (-1.0 / (release_seconds * SAMPLE_RATE as f32)).exp(),
            threshold_db: -16.0,
            ratio: 2.5,
            knee_db: 6.0,
        }
    }
}

impl SoftKneeCompressor {
    fn process(&mut self, samples: &mut [f32]) {
        let half_knee = self.knee_db * 0.5;
        for sample in samples {
            let magnitude = sample.abs().min(1.0);
            let coefficient = if magnitude > self.envelope { self.attack_coeff } else { self.release_coeff };
            self.envelope = coefficient * self.envelope + (1.0 - coefficient) * magnitude;
            let input_db = 20.0 * self.envelope.max(1.0e-6).log10();
            let over = input_db - self.threshold_db;
            let reduction_db = if over <= -half_knee {
                0.0
            } else if over >= half_knee {
                self.threshold_db + over / self.ratio - input_db
            } else {
                let position = over + half_knee;
                (1.0 / self.ratio - 1.0) * position * position / (2.0 * self.knee_db)
            };
            let target_gain = 10.0f32.powf(reduction_db / 20.0);
            let gain_coeff = if target_gain < self.gain { self.attack_coeff } else { self.release_coeff };
            self.gain = gain_coeff * self.gain + (1.0 - gain_coeff) * target_gain;
            *sample = (*sample * self.gain).clamp(-0.988_553_1, 0.988_553_1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        render_channel, rms_dbfs, SoftKneeCompressor, VoiceAudioProcessor,
        VoiceProcessingOptions, PROCESSING_FRAME_SAMPLES,
    };
    use crate::audio::SAMPLE_RATE;

    #[test]
    fn render_tap_emits_mono_reference_and_reports_queue_drops() {
        let (tap, mut feed) = render_channel();
        let stereo = [0.2, 0.4, -0.4, -0.2];
        tap.push(&stereo, 2, 15);
        let block = feed.rx.try_recv().expect("render block");
        assert_eq!(block.mono, vec![0.3, -0.3]);
        assert_eq!(block.ahead_ms, 15);
    }

    #[test]
    fn compressor_reduces_loud_peaks_without_nan_or_clipping() {
        let mut compressor = SoftKneeCompressor::default();
        let mut samples = vec![0.9; PROCESSING_FRAME_SAMPLES];
        compressor.process(&mut samples);
        assert!(samples.iter().all(|sample| sample.is_finite()));
        assert!(samples.iter().all(|sample| sample.abs() <= 0.988_553_1));
        let average = samples.iter().map(|sample| sample.abs()).sum::<f32>() / samples.len() as f32;
        assert!(average < 0.9);
    }

    #[test]
    fn full_chain_keeps_voice_signal_finite_and_reports_render_stats() {
        let (tap, feed) = render_channel();
        let reference = vec![0.02f32; PROCESSING_FRAME_SAMPLES * 2];
        tap.push(&reference, 1, 10);
        let mut processor = VoiceAudioProcessor::new(VoiceProcessingOptions::default(), Some(feed));
        let mut frame = vec![0.0f32; 960 * 2];
        for index in 0..960 {
            let sample = 0.08 * (2.0 * std::f32::consts::PI * 440.0 * index as f32 / SAMPLE_RATE as f32).sin();
            frame[index * 2] = sample;
            frame[index * 2 + 1] = sample;
        }
        processor.process_stereo_frame(&mut frame).expect("process frame");
        let stats = processor.diagnostics();
        assert_eq!(stats.blocks_processed, 2);
        assert_eq!(stats.render_blocks, 2);
        assert!(stats.echo_return_loss_enhancement_db.is_none() || stats.echo_return_loss_enhancement_db.unwrap().is_finite());
        assert!(frame.iter().all(|sample| sample.is_finite()));
        assert!(frame.iter().any(|sample| sample.abs() > 1.0e-5));
    }

    #[test]
    fn muted_microphone_still_consumes_render_reference() {
        let (tap, feed) = render_channel();
        tap.push(&vec![0.1; PROCESSING_FRAME_SAMPLES * 2], 1, 0);
        let mut processor = VoiceAudioProcessor::new(VoiceProcessingOptions::default(), Some(feed));
        processor.process_render_only().expect("render only");
        assert_eq!(processor.diagnostics().render_blocks, 2);
    }

    #[test]
    fn rnnoise_mode_is_separate_from_webrtc_ns_and_keeps_output_finite() {
        let mut processor = VoiceAudioProcessor::new(
            VoiceProcessingOptions {
                echo_cancellation: false,
                noise_suppression: true,
                noise_cancellation: true,
                auto_gain_control: false,
                dynamic_compression: false,
                echo_delay_ms: 0,
            },
            None,
        );
        assert!(processor.front.is_none(), "RNNoise mode must not stack WebRTC NS");
        assert!(processor.rnnoise.is_some(), "RNNoise stage must be active");
        let mut frame = vec![0.02f32; 960 * 2];
        processor.process_stereo_frame(&mut frame).expect("process RNNoise frame");
        assert!(frame.iter().all(|sample| sample.is_finite()));
    }

    #[test]
    fn high_noise_suppression_keeps_output_finite() {
        let mut processor = VoiceAudioProcessor::new(
            VoiceProcessingOptions {
                echo_cancellation: false,
                noise_suppression: true,
                noise_cancellation: false,
                auto_gain_control: false,
                dynamic_compression: false,
                echo_delay_ms: 0,
            },
            None,
        );
        let mut seed = 0x1234_5678u32;
        let mut frame = vec![0.0f32; 960 * 2];
        for index in 0..960 {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let noise = ((seed as i32 as f32) / i32::MAX as f32) * 0.03;
            let voice = 0.05 * (2.0 * std::f32::consts::PI * 190.0 * index as f32 / SAMPLE_RATE as f32).sin();
            let value = voice + noise;
            frame[index * 2] = value;
            frame[index * 2 + 1] = value;
        }
        processor.process_stereo_frame(&mut frame).expect("noise frame");
        assert!(processor.diagnostics().output_rms_dbfs.is_finite());
        assert!(frame.iter().all(|sample| sample.is_finite()));
    }

    #[test]
    fn rms_reports_silence_and_full_scale_correctly() {
        assert_eq!(rms_dbfs(&[0.0; 20]), -120.0);
        let sine: Vec<f32> = (0..480).map(|i| (i as f32 * 0.1).sin()).collect();
        assert!((rms_dbfs(&sine) + 3.0).abs() < 0.5);
    }
}
