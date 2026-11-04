use super::*;

#[test]
fn dictionary_is_passed_to_qwen_without_transducer_settings() {
    let settings = Settings {
        hotwords: "Perihelion\n 日本語 \nPerihelion\nuser name".into(),
        num_threads: 4,
        ..Default::default()
    };
    let config = recognizer_config(Path::new("unused-model-directory"), &settings).unwrap();
    assert_eq!(
        config.model_config.qwen3_asr.hotwords.as_deref(),
        Some("Perihelion,日本語,user name")
    );
    assert!(config.hotwords_file.is_none());
    assert_eq!(config.decoding_method.as_deref(), Some("greedy_search"));
    assert_eq!(config.model_config.num_threads, 4);
    assert_eq!(config.model_config.qwen3_asr.max_total_len, 512);
    assert_eq!(config.model_config.qwen3_asr.max_new_tokens, 128);
}

#[test]
fn invalid_dictionary_is_rejected_before_native_model_creation() {
    let settings = Settings {
        hotwords: "x".repeat(257),
        ..Default::default()
    };
    assert!(recognizer_config(Path::new("unused-model-directory"), &settings).is_err());
}

#[test]
#[ignore = "requires PERIHELION_TEST_MODEL and PERIHELION_TEST_WAV; never downloads models"]
fn installed_model_can_decode_speech_again_after_silence() {
    let model = std::env::var("PERIHELION_TEST_MODEL").expect("set PERIHELION_TEST_MODEL");
    let wav =
        std::env::var("PERIHELION_TEST_WAV").expect("set PERIHELION_TEST_WAV to a spoken test WAV");
    let settings = Settings {
        hotwords: "Perihelion\nmicrophone".into(),
        ..Default::default()
    };
    let engine = AsrEngine::new(Path::new(&model), &settings).unwrap();
    for attempt in 0..2 {
        let start = std::time::Instant::now();
        let text = engine.transcribe_file(Path::new(&wav)).unwrap();
        println!(
            "Speech {} completed in {:?}: {text}",
            attempt + 1,
            start.elapsed()
        );
        assert!(!crate::text::clean_transcription(&text).is_empty());
        let start = std::time::Instant::now();
        let _ = engine.transcribe_samples(16000, &[0.0; 16000]).unwrap();
        println!("Silence completed in {:?}", start.elapsed());
    }
}
