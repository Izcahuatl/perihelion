use super::*;

#[test]
fn legacy_configuration_and_friend_build_keys_remain_readable() {
    let legacy = r#"{"settings":{"language":"Japanese","listening_mode":"ToggleOsc","auto_copy":false,"append_mode":true,"num_threads":6,"high_accuracy":true,"search_depth":3,"hotwords":"Perihelion\n日本語","hotwords_boost":2.5},"selected_device":2}"#;
    for json in [
        legacy.to_string(),
        legacy.replace(
            "\"auto_copy\":false",
            "\"auto_copy\":false,\"obs_output_enabled\":true,\"obs_output_file\":\"captions.txt\"",
        ),
    ] {
        let config = AppConfig::deserialize_json(&json).unwrap();
        assert_eq!(config.settings.language, Language::Japanese);
        assert_eq!(config.settings.listening_mode, ListeningMode::ToggleOsc);
        assert!(!config.settings.auto_copy);
        assert!(config.settings.append_mode);
        assert_eq!(config.settings.num_threads, 6);
        assert_eq!(config.settings.hotwords, "Perihelion\n日本語");
        assert_eq!(config.selected_device, 2);
        assert_eq!(config.selected_device_id, "");
        assert!(!config.settings.auto_load_model);
        assert!(config.preferred_model.is_none());
        let serialized = config.serialize_json();
        let roundtrip = AppConfig::deserialize_json(&serialized).unwrap();
        assert_eq!(roundtrip.serialize_json(), serialized);
        assert!(!serialized.contains("obs_output"));
        assert!(!serialized.contains("high_accuracy"));
        assert!(!serialized.contains("search_depth"));
        assert!(!serialized.contains("hotwords_boost"));
    }
}

#[test]
fn microphone_identity_roundtrips_independently_of_legacy_index() {
    let config = AppConfig {
        settings: Settings::default(),
        selected_device: 3,
        preferred_model: Some(ModelVariant::Large),
        selected_device_id: "wasapi:stable-microphone-id".into(),
    };
    let restored = AppConfig::deserialize_json(&config.serialize_json()).unwrap();
    assert_eq!(restored.selected_device_id, "wasapi:stable-microphone-id");
    assert_eq!(restored.preferred_model, Some(ModelVariant::Large));
}

#[test]
fn startup_settings_roundtrip_without_changing_activation_mode() {
    let config = AppConfig {
        settings: Settings {
            auto_load_model: true,
            listening_mode: ListeningMode::ToggleButton,
            ..Default::default()
        },
        preferred_model: Some(ModelVariant::Small),
        selected_device: 0,
        selected_device_id: String::new(),
    };
    let restored = AppConfig::deserialize_json(&config.serialize_json()).unwrap();
    assert!(restored.settings.auto_load_model);
    assert_eq!(restored.preferred_model, Some(ModelVariant::Small));
    assert_eq!(
        restored.settings.listening_mode,
        ListeningMode::ToggleButton
    );
}

#[test]
fn saved_startup_preferences_replace_previous_config_atomically() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/config-tests");
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join(format!("startup-{}.json", std::process::id()));
    let mut config = AppConfig {
        settings: Settings::default(),
        preferred_model: None,
        selected_device: 0,
        selected_device_id: String::new(),
    };
    config.save_to(&path).unwrap();
    config.preferred_model = Some(ModelVariant::Large);
    config.settings.auto_load_model = true;
    config.save_to(&path).unwrap();
    let read = AppConfig::deserialize_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(read.preferred_model, Some(ModelVariant::Large));
    assert!(read.settings.auto_load_model);
    assert!(!path.with_extension("json.tmp").exists());
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn dictionary_normalizes_separators_whitespace_and_duplicate_terms() {
    let settings = Settings {
        hotwords: "\r\n Perihelion \n日本語,Perihelion\r\nuser\t name\n".into(),
        ..Default::default()
    };
    assert_eq!(
        settings.qwen_hotwords().unwrap(),
        "Perihelion,日本語,user name"
    );
    assert_eq!(Settings::default().qwen_hotwords().unwrap(), "");
}

#[test]
fn dictionary_limits_reject_instead_of_silently_truncating() {
    let mut settings = Settings {
        hotwords: (0..33)
            .map(|i| format!("w{i}"))
            .collect::<Vec<_>>()
            .join("\n"),
        ..Default::default()
    };
    assert!(settings.qwen_hotwords().is_err());
    settings.hotwords = "字".repeat(256);
    assert!(settings.qwen_hotwords().is_ok());
    settings.hotwords.push('字');
    assert!(settings.qwen_hotwords().is_err());
    settings.hotwords = "bad\0term".into();
    assert!(settings.qwen_hotwords().is_err());
}
