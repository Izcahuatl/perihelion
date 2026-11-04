use crate::engine::AsrEngine;
use crate::events::TranscriptionEvent;
use crate::text::clean_transcription;
use eframe::egui;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;

mod buffer;
pub mod devices;
mod resample;

use buffer::AudioBuffer;
use resample::resample_linear;

const MAX_SEGMENT_SECONDS: usize = 10;

#[cfg(test)]
#[path = "audio/tests.rs"]
mod tests;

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

    let audio_buffer = Arc::new(AudioBuffer::default());
    let mut samples_to_process = Vec::with_capacity(buffer::INITIAL_CAPACITY);
    let mut resample_scratch = Vec::new();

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
                    if $ch == 1 {
                        audio_buffer.extend_samples(data.iter().map($convert));
                    } else {
                        audio_buffer.extend_samples(data.iter().step_by($ch).map($convert));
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
                |&v: &f32| v
            )
        }
        cpal::SampleFormat::I16 => build_stream!(
            device,
            config,
            running,
            audio_buffer,
            channels,
            i16,
            |&v: &i16| v as f32 / 32768.0
        ),
        cpal::SampleFormat::U16 => build_stream!(
            device,
            config,
            running,
            audio_buffer,
            channels,
            u16,
            |&v: &u16| (v as f32 - 32768.0) / 32768.0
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

            let _ = tx.send(TranscriptionEvent::Started(device_label));
            ctx.request_repaint();
            let mut last_len = 0;
            let mut silence_chunks = 0;
            let mut is_speaking = false;

            while running.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(100));

                if let Some((rms, total_len)) = audio_buffer.check_new_audio(last_len, chunk_size) {
                    last_len = total_len;
                    let _ = tx.send(TranscriptionEvent::InputLevel(rms));
                    ctx.request_repaint();

                    if rms < 0.005 {
                        silence_chunks += 1;
                    } else {
                        silence_chunks = 0;
                        is_speaking = true;
                    }

                    if !is_speaking {
                        if total_len > sample_rate as usize * 3 {
                            audio_buffer.discard();
                            last_len = 0;
                        }
                        continue;
                    }

                    if silence_chunks >= 6 || total_len >= max_segment_samples {
                        audio_buffer.take_prefix_into(&mut samples_to_process, max_segment_samples);
                        last_len = 0;
                        silence_chunks = 0;
                        is_speaking = false;

                        if !samples_to_process.is_empty() {
                            try_transcribe_and_send(
                                &engine,
                                &samples_to_process,
                                sample_rate,
                                &tx,
                                &ctx,
                                &mut resample_scratch,
                            );
                        }
                        continue;
                    }
                }
            }

            let mut first_tail = true;
            while audio_buffer.take_prefix_into(&mut samples_to_process, max_segment_samples) {
                let speech_in_tail = if first_tail && is_speaking {
                    true
                } else {
                    samples_to_process
                        .iter()
                        .any(|sample| sample.abs() >= 0.005)
                };
                first_tail = false;
                if !speech_in_tail {
                    continue;
                }
                try_transcribe_and_send(
                    &engine,
                    &samples_to_process,
                    sample_rate,
                    &tx,
                    &ctx,
                    &mut resample_scratch,
                );
            }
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
