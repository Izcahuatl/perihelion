use crate::engine::AsrEngine;
use crate::events::TranscriptionEvent;
use crate::text::clean_transcription;
use eframe::egui;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Sender, SyncSender, TrySendError};

mod buffer;
pub mod devices;
mod resample;

use buffer::{AudioBuffer, compute_rms};
use resample::resample_linear;

const MAX_SEGMENT_SECONDS: usize = 10;
const MAX_CAPTURE_BUFFER_SECONDS: usize = 15;
const UTTERANCE_QUEUE_CAPACITY: usize = 2;
const VAD_IDLE_MAX_SECONDS: usize = 3;

pub struct VadConfig {
    threshold_bits: AtomicU32,
    silence_ms: AtomicU32,
}

impl VadConfig {
    pub fn new(threshold: f32, silence_ms: u32) -> Self {
        Self {
            threshold_bits: AtomicU32::new(threshold.to_bits()),
            silence_ms: AtomicU32::new(silence_ms),
        }
    }

    pub fn update(&self, threshold: f32, silence_ms: u32) {
        self.threshold_bits
            .store(threshold.to_bits(), Ordering::Relaxed);
        self.silence_ms.store(silence_ms, Ordering::Relaxed);
    }

    pub fn threshold(&self) -> f32 {
        f32::from_bits(self.threshold_bits.load(Ordering::Relaxed))
    }

    pub fn silence_ms(&self) -> u32 {
        self.silence_ms.load(Ordering::Relaxed)
    }
}

pub(super) fn silence_chunks_for(sample_rate: u32, chunk_size: usize, silence_ms: u32) -> usize {
    let sample_rate = sample_rate.max(1) as u64;
    let chunk_size = chunk_size.max(1) as u64;
    let silence_samples = sample_rate.saturating_mul(silence_ms as u64) / 1000;
    silence_samples.div_ceil(chunk_size).max(1) as usize
}

#[cfg(test)]
#[path = "audio/tests.rs"]
mod tests;

pub(super) fn downmix_to_mono<'a, T: Copy + 'a>(
    data: &'a [T],
    channels: usize,
    convert: impl Fn(T) -> f32 + 'a,
) -> impl Iterator<Item = f32> + 'a {
    let ch = channels.max(1);
    data.chunks(ch).map(move |frame| {
        if frame.len() == 1 {
            convert(frame[0])
        } else {
            let sum: f32 = frame.iter().copied().map(&convert).sum();
            sum / frame.len() as f32
        }
    })
}

pub(super) struct VadSegmenter {
    sample_rate: u32,
    chunk_size: usize,
    max_segment_samples: usize,
    idle_max_samples: usize,
    rms_threshold: f32,
    silence_chunks_limit: usize,
    pending: Vec<f32>,
    read_pos: usize,
    is_speaking: bool,
    silence_chunks: usize,
}

impl VadSegmenter {
    #[cfg(test)]
    pub fn new(sample_rate: u32, chunk_size: usize, max_segment_samples: usize) -> Self {
        Self::with_params(
            sample_rate,
            chunk_size,
            max_segment_samples,
            crate::config::DEFAULT_VAD_THRESHOLD,
            crate::config::DEFAULT_VAD_SILENCE_MS,
        )
    }

    pub fn with_params(
        sample_rate: u32,
        chunk_size: usize,
        max_segment_samples: usize,
        rms_threshold: f32,
        silence_ms: u32,
    ) -> Self {
        let chunk_size = chunk_size.max(1);
        let max_segment_samples = max_segment_samples.max(chunk_size);
        Self {
            sample_rate,
            chunk_size,
            max_segment_samples,
            idle_max_samples: (sample_rate as usize).saturating_mul(VAD_IDLE_MAX_SECONDS),
            rms_threshold,
            silence_chunks_limit: silence_chunks_for(sample_rate, chunk_size, silence_ms),
            pending: Vec::with_capacity(max_segment_samples),
            read_pos: 0,
            is_speaking: false,
            silence_chunks: 0,
        }
    }

    pub fn set_params(&mut self, rms_threshold: f32, silence_ms: u32) {
        self.rms_threshold = rms_threshold;
        self.silence_chunks_limit =
            silence_chunks_for(self.sample_rate, self.chunk_size, silence_ms);
    }

    pub fn push_and_segment(
        &mut self,
        incoming: &[f32],
        mut on_level: impl FnMut(f32),
        mut on_segment: impl FnMut(Vec<f32>),
    ) {
        self.push_and_segment_with_activity(incoming, &mut on_level, &mut |_| {}, &mut on_segment);
    }

    pub fn push_and_segment_with_activity(
        &mut self,
        incoming: &[f32],
        mut on_level: impl FnMut(f32),
        mut on_activity: impl FnMut(bool),
        mut on_segment: impl FnMut(Vec<f32>),
    ) {
        self.pending.extend_from_slice(incoming);
        while self.pending.len().saturating_sub(self.read_pos) >= self.chunk_size {
            let next_pos = self.read_pos + self.chunk_size;
            let rms = compute_rms(&self.pending[self.read_pos..next_pos]);
            self.read_pos = next_pos;
            on_level(rms);

            if rms < self.rms_threshold {
                self.silence_chunks += 1;
            } else {
                self.silence_chunks = 0;
                if !self.is_speaking {
                    self.is_speaking = true;
                    on_activity(true);
                }
            }

            if !self.is_speaking {
                if self.read_pos > self.idle_max_samples {
                    // Discard only already-inspected silence so uninspected speech is preserved.
                    self.pending.drain(..self.read_pos);
                    self.read_pos = 0;
                }
                continue;
            }

            if self.silence_chunks >= self.silence_chunks_limit
                || self.read_pos >= self.max_segment_samples
            {
                let take = self.read_pos.min(self.max_segment_samples);
                let segment = self.take_prefix(take);
                self.silence_chunks = 0;
                self.is_speaking = false;
                on_activity(false);
                if !segment.is_empty() {
                    on_segment(segment);
                }
            }
        }
    }

    pub fn flush_tail(&mut self) -> Option<Vec<f32>> {
        if !self.is_speaking || self.pending.is_empty() {
            self.pending.clear();
            self.read_pos = 0;
            self.is_speaking = false;
            self.silence_chunks = 0;
            return None;
        }
        let take = self.pending.len().min(self.max_segment_samples);
        let segment = self.take_prefix(take);
        self.pending.clear();
        self.read_pos = 0;
        self.is_speaking = false;
        self.silence_chunks = 0;
        (!segment.is_empty()).then_some(segment)
    }

    fn take_prefix(&mut self, take: usize) -> Vec<f32> {
        let mut segment = Vec::with_capacity(take);
        if take == self.pending.len() {
            std::mem::swap(&mut segment, &mut self.pending);
            self.read_pos = 0;
        } else {
            segment.extend_from_slice(&self.pending[..take]);
            self.pending.drain(..take);
            self.read_pos = self.read_pos.saturating_sub(take);
        }
        segment
    }
}

fn enqueue_utterance(
    utterance_tx: &SyncSender<Vec<f32>>,
    segment: Vec<f32>,
    event_tx: &Sender<TranscriptionEvent>,
    ctx: &egui::Context,
) {
    match utterance_tx.try_send(segment) {
        Ok(()) => {}
        Err(TrySendError::Full(_)) => {
            eprintln!("Audio utterance queue full; dropping segment");
            let _ = event_tx.send(TranscriptionEvent::Warning(
                "Audio processing is behind; dropped an utterance.".to_string(),
            ));
            ctx.request_repaint();
        }
        Err(TrySendError::Disconnected(_)) => {
            eprintln!("Audio worker disconnected before segment could be queued");
        }
    }
}

fn try_transcribe_and_send(
    engine: &AsrEngine,
    samples: &[f32],
    sample_rate: u32,
    tx: &Sender<TranscriptionEvent>,
    ctx: &egui::Context,
    resample_scratch: &mut Vec<f32>,
) {
    let _ = tx.send(TranscriptionEvent::Processing);
    ctx.request_repaint();
    let resampled = resample_linear(samples, sample_rate, 16000, resample_scratch);
    send_decode_result(
        engine
            .transcribe_samples(16000, resampled)
            .map_err(|e| e.to_string()),
        tx,
    );
    ctx.request_repaint();
}

fn send_decode_result(result: Result<String, String>, tx: &Sender<TranscriptionEvent>) {
    let event = match result {
        Ok(text) => TranscriptionEvent::FinalResult(clean_transcription(&text)),
        Err(error) => TranscriptionEvent::Error(format!("Recognition failed: {error}")),
    };
    let _ = tx.send(event);
}

pub fn run_audio_capture(
    tx: Sender<TranscriptionEvent>,
    engine: Arc<AsrEngine>,
    running: Arc<AtomicBool>,
    vad_config: Arc<VadConfig>,
    selected_device: devices::InputDevice,
    ctx: egui::Context,
) {
    use cpal::traits::{DeviceTrait, StreamTrait};

    let host = cpal::default_host();

    let device = match devices::resolve_input_device(&host, &selected_device) {
        Ok(device) => device,
        Err(error) => {
            let _ = tx.send(TranscriptionEvent::Error(error));
            ctx.request_repaint();
            return;
        }
    };
    let device_label = devices::capture_device_label(&device);

    let config = match device.default_input_config() {
        Ok(c) => c,
        Err(e) => {
            let _ = tx.send(TranscriptionEvent::Error(format!(
                "Failed to get config: {}",
                e
            )));
            ctx.request_repaint();
            return;
        }
    };

    let sample_rate = config.sample_rate();
    let channels = config.channels() as usize;
    let chunk_size = ((sample_rate as usize) / 10).max(1024);
    let max_segment_samples = sample_rate as usize * MAX_SEGMENT_SECONDS;
    let max_buffer_samples = (sample_rate as usize)
        .saturating_mul(MAX_CAPTURE_BUFFER_SECONDS)
        .max(chunk_size);

    let audio_buffer = Arc::new(AudioBuffer::with_max_samples(max_buffer_samples));
    let mut drain_scratch = Vec::with_capacity(chunk_size * 2);
    let mut segmenter = VadSegmenter::with_params(
        sample_rate,
        chunk_size,
        max_segment_samples,
        vad_config.threshold(),
        vad_config.silence_ms(),
    );

    macro_rules! build_stream {
        ($device:expr, $config:expr, $running:expr, $audio_buffer:expr, $ch:expr, $ty:ty, $convert:expr) => {{
            let running = $running.clone();
            let audio_buffer = $audio_buffer.clone();
            let error_tx = tx.clone();
            let error_ctx = ctx.clone();
            let error_running = $running.clone();
            $device.build_input_stream(
                &$config.config(),
                move |data: &[$ty], _: &cpal::InputCallbackInfo| {
                    if !running.load(Ordering::Relaxed) {
                        return;
                    }
                    if $ch <= 1 {
                        audio_buffer.extend_samples(data.iter().copied().map($convert));
                    } else {
                        audio_buffer.extend_samples(downmix_to_mono(data, $ch, $convert));
                    }
                },
                move |err| {
                    error_running.store(false, Ordering::Relaxed);
                    let _ = error_tx.send(TranscriptionEvent::Error(format!(
                        "Microphone stream error: {err}"
                    )));
                    error_ctx.request_repaint();
                },
                None,
            )
        }};
    }

    let stream_result = match config.sample_format() {
        cpal::SampleFormat::F32 => {
            build_stream!(
                device,
                config,
                running,
                audio_buffer,
                channels,
                f32,
                |v: f32| v
            )
        }
        cpal::SampleFormat::I16 => build_stream!(
            device,
            config,
            running,
            audio_buffer,
            channels,
            i16,
            |v: i16| v as f32 / 32768.0
        ),
        cpal::SampleFormat::U16 => build_stream!(
            device,
            config,
            running,
            audio_buffer,
            channels,
            u16,
            |v: u16| (v as f32 - 32768.0) / 32768.0
        ),
        _ => {
            let _ = tx.send(TranscriptionEvent::Error(
                "Unsupported audio sample format".to_string(),
            ));
            ctx.request_repaint();
            return;
        }
    };

    match stream_result {
        Ok(stream) => {
            if let Err(e) = stream.play() {
                let _ = tx.send(TranscriptionEvent::Error(format!(
                    "Failed to play stream: {}",
                    e
                )));
                ctx.request_repaint();
                return;
            }

            let (utterance_tx, utterance_rx) =
                std::sync::mpsc::sync_channel::<Vec<f32>>(UTTERANCE_QUEUE_CAPACITY);
            let worker_engine = engine.clone();
            let worker_tx = tx.clone();
            let worker_ctx = ctx.clone();
            let worker_running = running.clone();
            let worker = std::thread::spawn(move || {
                let mut resample_scratch = Vec::new();
                while let Ok(segment) = utterance_rx.recv() {
                    try_transcribe_and_send(
                        &worker_engine,
                        &segment,
                        sample_rate,
                        &worker_tx,
                        &worker_ctx,
                        &mut resample_scratch,
                    );
                    if !worker_running.load(Ordering::Relaxed) {
                        // Do not block shutdown draining additional queued segments.
                        let mut dropped = 0usize;
                        while utterance_rx.try_recv().is_ok() {
                            dropped += 1;
                        }
                        if dropped > 0 {
                            eprintln!(
                                "Dropped {dropped} queued audio segment(s) while stopping capture"
                            );
                        }
                        break;
                    }
                }
            });

            let _ = tx.send(TranscriptionEvent::Started(device_label));
            ctx.request_repaint();

            while running.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(50));

                let dropped = audio_buffer.drain_into(&mut drain_scratch);
                if dropped > 0 {
                    eprintln!("Audio capture buffer overflowed; dropped {dropped} sample(s)");
                    let _ = tx.send(TranscriptionEvent::Warning(
                        "Microphone buffer overflowed; some audio was dropped.".to_string(),
                    ));
                    ctx.request_repaint();
                }
                if drain_scratch.is_empty() {
                    continue;
                }
                segmenter.set_params(vad_config.threshold(), vad_config.silence_ms());
                segmenter.push_and_segment_with_activity(
                    &drain_scratch,
                    |rms| {
                        let _ = tx.send(TranscriptionEvent::InputLevel(rms));
                        ctx.request_repaint();
                    },
                    |speaking| {
                        let _ = tx.send(TranscriptionEvent::SpeechActivity(speaking));
                        ctx.request_repaint();
                    },
                    |segment| enqueue_utterance(&utterance_tx, segment, &tx, &ctx),
                );
            }

            // Release the microphone stream immediately before waiting for the worker.
            drop(stream);

            let _ = audio_buffer.drain_into(&mut drain_scratch);
            if !drain_scratch.is_empty() {
                segmenter.push_and_segment(
                    &drain_scratch,
                    |_| {},
                    |segment| enqueue_utterance(&utterance_tx, segment, &tx, &ctx),
                );
            }
            if let Some(tail) = segmenter.flush_tail() {
                enqueue_utterance(&utterance_tx, tail, &tx, &ctx);
            }
            drop(utterance_tx);
            let _ = worker.join();
        }
        Err(e) => {
            let _ = tx.send(TranscriptionEvent::Error(format!(
                "Failed to build stream: {}",
                e
            )));
            ctx.request_repaint();
        }
    }
}
