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

#[test]
fn corrupt_config_is_backed_up_before_falling_back_to_defaults() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target/config-tests")
        .join(format!("corrupt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("config.json");
    let first_corrupt = "{not valid json";
    std::fs::write(&path, first_corrupt).unwrap();

    assert!(AppConfig::load_from(&path).is_none());
    assert!(!path.exists());
    let bak = root.join("config.json.bak");
    assert_eq!(std::fs::read_to_string(&bak).unwrap(), first_corrupt);

    // Saving defaults does not overwrite the backup.
    let defaults = AppConfig {
        settings: Settings::default(),
        selected_device: 0,
        selected_device_id: String::new(),
        preferred_model: None,
    };
    defaults.save_to(&path).unwrap();
    assert_eq!(std::fs::read_to_string(&bak).unwrap(), first_corrupt);

    // A second corrupt file gets a distinct timestamped backup instead of clobbering .bak.
    let second_corrupt = "{\"settings\": broken";
    std::fs::write(&path, second_corrupt).unwrap();
    assert!(AppConfig::load_from(&path).is_none());
    assert_eq!(std::fs::read_to_string(&bak).unwrap(), first_corrupt);
    let extra_backups = std::fs::read_dir(&root)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                n.starts_with("config.json.") && n.ends_with(".bak") && n != "config.json.bak"
            })
        })
        .collect::<Vec<_>>();
    assert_eq!(extra_backups.len(), 1);
    assert_eq!(
        std::fs::read_to_string(&extra_backups[0]).unwrap(),
        second_corrupt
    );

    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn legacy_config_gets_safe_nonzero_defaults_and_sanitize_clamps_values() {
    let legacy = r#"{"settings":{"language":"English","listening_mode":"ToggleButton","auto_copy":true,"append_mode":true,"num_threads":6,"hotwords":""},"selected_device":0}"#;
    let mut config = AppConfig::deserialize_json(legacy).unwrap();
    assert!((config.settings.vad_threshold - DEFAULT_VAD_THRESHOLD).abs() < 1e-6);
    assert_eq!(config.settings.vad_silence_ms, DEFAULT_VAD_SILENCE_MS);
    assert_eq!(config.settings.osc_send_port, DEFAULT_OSC_SEND_PORT);
    assert_eq!(config.settings.osc_receive_port, DEFAULT_OSC_RECEIVE_PORT);
    assert_eq!(config.settings.osc_param_path, DEFAULT_OSC_PARAM_PATH);
    assert!(config.settings.osc_chatbox_enabled);
    assert!(config.settings.osc_chatbox_sfx);
    assert!(!config.settings.always_on_top);
    assert_eq!(config.settings.num_threads, 6);

    config.settings.num_threads = 99;
    config.settings.vad_threshold = f32::NAN;
    config.settings.vad_silence_ms = 10;
    config.settings.osc_send_port = 0;
    config.settings.osc_receive_port = 0;
    config.settings.osc_param_path = "avatar/parameters/custom".into();
    config.settings.sanitize();

    assert_eq!(config.settings.num_threads, 16);
    assert!((config.settings.vad_threshold - DEFAULT_VAD_THRESHOLD).abs() < 1e-6);
    assert_eq!(config.settings.vad_silence_ms, MIN_VAD_SILENCE_MS);
    assert_eq!(config.settings.osc_send_port, DEFAULT_OSC_SEND_PORT);
    assert_eq!(config.settings.osc_receive_port, DEFAULT_OSC_RECEIVE_PORT);
    assert_eq!(config.settings.osc_param_path, "/avatar/parameters/custom");

    let threads = default_num_threads();
    assert!((1..=8).contains(&threads));
}

#[test]
fn language_variants_roundtrip_and_cover_all_ui_keys() {
    for language in [Language::English, Language::Japanese, Language::Chinese] {
        let config = AppConfig {
            settings: Settings {
                language,
                ..Default::default()
            },
            selected_device: 0,
            selected_device_id: String::new(),
            preferred_model: None,
        };
        let restored = AppConfig::deserialize_json(&config.serialize_json()).unwrap();
        assert_eq!(restored.settings.language, language);
    }

    assert_eq!(Language::English.display_name(), "English");
    assert_eq!(Language::Japanese.display_name(), "日本語");
    assert_eq!(Language::Chinese.display_name(), "简体中文");

    let config_src = include_str!("../config.rs");
    let extract_keys = |fn_header: &str| -> Vec<String> {
        let start = config_src.find(fn_header).expect("function header missing");
        let body = &config_src[start..];
        let end = body
            .find("_ => return None")
            .expect("arm terminator missing");
        body[..end]
            .lines()
            .filter_map(|line| {
                let trimmed = line.trim();
                let rest = trimmed.strip_prefix('"')?;
                let (key, after) = rest.split_once("\" =>")?;
                let _ = after;
                Some(key.to_string())
            })
            .collect()
    };

    let ja_keys = extract_keys("fn tr_ja(");
    let zh_keys = extract_keys("fn tr_zh(");
    assert_eq!(ja_keys, zh_keys, "JP and CN translation key sets drifted");
    assert!(ja_keys.len() > 100);
    for key in &ja_keys {
        assert!(!tr_ja(key).unwrap().is_empty(), "empty JP for {key:?}");
        assert!(!tr_zh(key).unwrap().is_empty(), "empty CN for {key:?}");
    }

    // Verify every `lang.tr("...")` string literal in src/app/views exists in JP and CN maps.
    let view_sources = [
        ("mod.rs", include_str!("../app/views/mod.rs")),
        ("main.rs", include_str!("../app/views/main.rs")),
        ("manage.rs", include_str!("../app/views/manage.rs")),
        ("settings.rs", include_str!("../app/views/settings.rs")),
        ("debug.rs", include_str!("../app/views/debug.rs")),
    ];
    for (file, source) in view_sources {
        let mut cursor = source;
        while let Some(pos) = cursor.find("lang.tr(\"") {
            let after = &cursor[pos + "lang.tr(\"".len()..];
            let end = after.find('"').unwrap();
            let key = &after[..end];
            assert!(
                tr_ja(key).is_some(),
                "missing JP translation for {key:?} in {file}"
            );
            assert!(
                tr_zh(key).is_some(),
                "missing CN translation for {key:?} in {file}"
            );
            cursor = &after[end + 1..];
        }
    }
}
