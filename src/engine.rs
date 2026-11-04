use crate::config::Settings;
use parking_lot::Mutex;
use sherpa_onnx::{OfflineModelConfig, OfflineRecognizer, OfflineRecognizerConfig, Wave};
use std::path::Path;

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;

pub fn recognizer_config(
    model_dir: &Path,
    settings: &Settings,
) -> Result<OfflineRecognizerConfig, String> {
    let hotwords = settings.qwen_hotwords()?;
    Ok(OfflineRecognizerConfig {
        decoding_method: Some("greedy_search".to_string()),
        model_config: OfflineModelConfig {
            qwen3_asr: sherpa_onnx::OfflineQwen3ASRModelConfig {
                conv_frontend: Some(
                    model_dir
                        .join("conv_frontend.onnx")
                        .to_string_lossy()
                        .into_owned(),
                ),
                encoder: Some(
                    model_dir
                        .join("encoder.int8.onnx")
                        .to_string_lossy()
                        .into_owned(),
                ),
                decoder: Some(
                    model_dir
                        .join("decoder.int8.onnx")
                        .to_string_lossy()
                        .into_owned(),
                ),
                tokenizer: Some(model_dir.join("tokenizer").to_string_lossy().into_owned()),
                hotwords: (!hotwords.is_empty()).then_some(hotwords),
                ..Default::default()
            },
            num_threads: settings.num_threads.clamp(1, 16),
            provider: Some("cpu".to_string()),
            debug: false,
            ..Default::default()
        },
        ..Default::default()
    })
}

pub fn build_recognizer(
    model_dir: &Path,
    settings: &Settings,
) -> Result<OfflineRecognizer, Box<dyn std::error::Error>> {
    let config = recognizer_config(model_dir, settings)?;
    OfflineRecognizer::create(&config).ok_or("Failed to create OfflineRecognizer".into())
}

pub struct AsrEngine {
    recognizer: Mutex<OfflineRecognizer>,
}

impl AsrEngine {
    pub fn new(model_dir: &Path, settings: &Settings) -> Result<Self, Box<dyn std::error::Error>> {
        let recognizer = build_recognizer(model_dir, settings)?;
        Ok(Self {
            recognizer: Mutex::new(recognizer),
        })
    }

    pub fn transcribe_samples(
        &self,
        sample_rate: i32,
        samples: &[f32],
    ) -> Result<String, Box<dyn std::error::Error>> {
        let recognizer = self.recognizer.lock();
        let stream = recognizer.create_stream();
        stream.accept_waveform(sample_rate, samples);
        recognizer.decode(&stream);
        let result = stream.get_result();
        Ok(result.map(|r| r.text).unwrap_or_default())
    }

    pub fn transcribe_file(&self, wav_path: &Path) -> Result<String, Box<dyn std::error::Error>> {
        let wave = Wave::read(wav_path.to_str().unwrap_or("")).ok_or("Failed to read WAV file")?;
        let recognizer = self.recognizer.lock();
        let stream = recognizer.create_stream();
        stream.accept_waveform(wave.sample_rate(), wave.samples());
        recognizer.decode(&stream);
        let result = stream
            .get_result()
            .ok_or("Failed to get recognition result")?;
        Ok(result.text)
    }
}
