use super::*;
use crate::config::Language;

fn test_app() -> PerihelionApp {
    PerihelionApp {
        view: View::Main,
        model_status_small: ModelStatus::NotDownloaded,
        model_status_large: ModelStatus::NotDownloaded,
        active_model: None,
        preferred_model: None,
        startup_pending: false,
        queued_model: None,
        download_rx: None,
        download_cancel: None,
        downloading_variant: None,
        init_rx: None,
        debug_rx: None,
        osc_rx: None,
        transcription_rx: None,
        recognized_entries: VecDeque::new(),
        recognized_text: String::new(),
        clipboard: None,
        is_listening: false,
        is_speech_active: false,
        is_processing: false,
        osc_typing_sent: false,
        osc_pending_chunks: VecDeque::new(),
        osc_next_send_at: None,
        input_level: 0.0,
        active_input: None,
        capture_failed: false,
        osc_failed: false,
        status_message: Cow::Borrowed("No model loaded"),
        settings: Settings {
            auto_copy: false,
            ..Default::default()
        },
        vad_config: Arc::new(VadConfig::new(
            crate::config::DEFAULT_VAD_THRESHOLD,
            crate::config::DEFAULT_VAD_SILENCE_MS,
        )),
        test_file_path: String::new(),
        engine: None,
        audio_running: Arc::new(AtomicBool::new(false)),
        osc_running: None,
        osc_thread: None,
        osc_socket: None,
        available_devices: vec![InputDevice {
            label: "Test microphone".to_string(),
            id: None,
        }],
        selected_device: 0,
        total_ram_gb: Some(8.0),
        confirm_delete_model: None,
        confirm_reset_config: false,
        window_level_applied: false,
    }
}

#[test]
fn extracted_views_render_in_both_interface_languages() {
    let ctx = egui::Context::default();
    let mut app = test_app();
    for language in [Language::English, Language::Japanese, Language::Chinese] {
        app.settings.language = language;
        for view in [View::Main, View::Manage, View::Settings, View::Debug] {
            app.view = view;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(600.0, 500.0),
                )),
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| app.render(ctx));
            assert!(!output.shapes.is_empty(), "{language:?} {view:?}");
            assert!(!app.is_listening);
            assert!(app.recognized_text.is_empty());
        }
    }
}

#[test]
fn remembered_model_is_requested_once_only_when_startup_loading_is_enabled() {
    let mut app = test_app();
    app.preferred_model = Some(ModelVariant::Large);
    app.startup_pending = true;
    assert_eq!(app.take_startup_model(), None);
    app.settings.auto_load_model = true;
    assert_eq!(app.take_startup_model(), None);
    app.startup_pending = true;
    assert_eq!(app.take_startup_model(), Some(ModelVariant::Large));
    assert_eq!(app.take_startup_model(), None);
    assert!(!app.is_listening);
    assert!(app.transcription_rx.is_none());
    app.startup_pending = true;
    app.preferred_model = None;
    assert_eq!(app.take_startup_model(), None);
}

#[test]
fn download_error_and_disconnection_clear_retry_blocking_state() {
    for explicit_error in [true, false] {
        let mut app = test_app();
        let (tx, rx) = std::sync::mpsc::channel();
        app.download_rx = Some(rx);
        app.downloading_variant = Some(ModelVariant::Small);
        if explicit_error {
            tx.send(DownloadEvent::Error("network failed".into()))
                .unwrap();
        }
        drop(tx);
        app.handle_download_events();
        assert!(app.download_rx.is_none());
        assert!(app.downloading_variant.is_none());
        assert!(matches!(app.model_status_small, ModelStatus::Error(_)));
    }
}

#[test]
fn completed_download_clears_task_state_and_marks_model_installed() {
    let mut app = test_app();
    let (tx, rx) = std::sync::mpsc::channel();
    app.download_rx = Some(rx);
    app.downloading_variant = Some(ModelVariant::Large);
    tx.send(DownloadEvent::AllDone).unwrap();
    app.handle_download_events();
    assert!(app.download_rx.is_none());
    assert!(app.downloading_variant.is_none());
    assert_eq!(app.model_status_large, ModelStatus::Ready);
}

#[test]
fn model_reload_waits_for_capture_completion() {
    let mut app = test_app();
    let (_tx, rx) = std::sync::mpsc::channel();
    app.transcription_rx = Some(rx);
    app.is_listening = true;
    app.start_init_engine(ModelVariant::Large, Some(&egui::Context::default()));
    assert!(!app.is_listening);
    assert_eq!(app.queued_model, Some(ModelVariant::Large));
    assert!(app.init_rx.is_none());
}

#[test]
fn transcript_append_replace_and_clear_preserve_existing_behavior() {
    let mut app = test_app();
    app.append_text("first");
    app.append_text("日本語 🌞");
    assert_eq!(app.recognized_text, "first\n日本語 🌞");
    app.settings.append_mode = false;
    app.append_text("replacement");
    assert_eq!(app.recognized_text, "replacement");
    app.clear_text();
    assert!(app.recognized_text.is_empty());
    assert_eq!(app.status_message, "Cleared");
}

#[test]
fn listening_cannot_start_without_a_loaded_model() {
    let mut app = test_app();
    app.set_listening(true, &egui::Context::default());
    assert!(!app.is_listening);
    assert!(app.transcription_rx.is_none());
    assert_eq!(app.status_message, "Engine not ready");
}

#[test]
fn stopping_preserves_the_final_result_and_waits_before_restart() {
    let mut app = test_app();
    let (tx, rx) = std::sync::mpsc::channel();
    app.transcription_rx = Some(rx);
    app.is_listening = true;
    app.audio_running
        .store(true, std::sync::atomic::Ordering::Relaxed);
    let ctx = egui::Context::default();
    app.set_listening(false, &ctx);
    assert!(!app.audio_running.load(std::sync::atomic::Ordering::Relaxed));
    assert!(app.transcription_rx.is_some());
    app.set_listening(true, &ctx);
    assert!(!app.is_listening);
    assert_eq!(app.status_message, "Finishing previous transcription...");
    tx.send(TranscriptionEvent::FinalResult("last sentence".into()))
        .unwrap();
    tx.send(TranscriptionEvent::Stopped).unwrap();
    app.handle_transcription_events();
    assert_eq!(app.recognized_text, "last sentence");
    assert!(app.transcription_rx.is_none());
    assert_eq!(app.status_message, "Ready");
}

#[test]
fn stream_errors_turn_listening_off_and_preserve_the_error() {
    let mut app = test_app();
    let (tx, rx) = std::sync::mpsc::channel();
    app.transcription_rx = Some(rx);
    app.is_listening = true;
    app.input_level = 0.5;
    tx.send(TranscriptionEvent::Error("device disconnected".into()))
        .unwrap();
    tx.send(TranscriptionEvent::Stopped).unwrap();
    app.handle_transcription_events();
    assert!(!app.is_listening);
    assert!(app.capture_failed);
    assert_eq!(app.input_level, 0.0);
    assert!(app.transcription_rx.is_none());
    assert!(app.status_message.contains("device disconnected"));
}

#[test]
fn acknowledged_input_and_meter_events_reach_the_main_view() {
    let mut app = test_app();
    let (tx, rx) = std::sync::mpsc::channel();
    app.transcription_rx = Some(rx);
    app.is_listening = true;
    tx.send(TranscriptionEvent::Started("Real microphone".into()))
        .unwrap();
    tx.send(TranscriptionEvent::InputLevel(0.025)).unwrap();
    app.handle_transcription_events();
    assert_eq!(app.active_input.as_deref(), Some("Real microphone"));
    assert_eq!(app.input_level, 0.025);
    assert_eq!(app.status_message, "Listening...");
    drop(tx);
    app.handle_transcription_events();
    assert!(!app.is_listening);
    assert!(app.capture_failed);
    assert!(app.transcription_rx.is_none());
}

#[test]
fn empty_decode_exits_processing_without_erasing_history_and_next_phrase_works() {
    let mut app = test_app();
    app.settings.append_mode = false;
    app.recognized_text = "previous sentence".into();
    let (tx, rx) = std::sync::mpsc::channel();
    app.transcription_rx = Some(rx);
    app.is_listening = true;
    tx.send(TranscriptionEvent::Processing).unwrap();
    app.handle_transcription_events();
    assert_eq!(app.status_message, "Transcribing...");
    tx.send(TranscriptionEvent::FinalResult(String::new()))
        .unwrap();
    app.handle_transcription_events();
    assert_eq!(app.status_message, "No speech recognized. Listening...");
    assert_eq!(app.recognized_text, "previous sentence");
    assert!(app.is_listening);
    for _ in 0..5 {
        tx.send(TranscriptionEvent::InputLevel(0.02)).unwrap();
        tx.send(TranscriptionEvent::Processing).unwrap();
        tx.send(TranscriptionEvent::FinalResult(String::new()))
            .unwrap();
    }
    tx.send(TranscriptionEvent::Processing).unwrap();
    tx.send(TranscriptionEvent::FinalResult("next sentence".into()))
        .unwrap();
    app.handle_transcription_events();
    assert_eq!(app.recognized_text, "next sentence");
    assert_eq!(app.status_message, "Listening...");
}

#[test]
fn osc_output_preserves_wire_format_and_unicode_boundary() {
    let receiver = UdpSocket::bind("127.0.0.1:0").unwrap();
    receiver
        .set_read_timeout(Some(std::time::Duration::from_secs(1)))
        .unwrap();
    let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
    sender.connect(receiver.local_addr().unwrap()).unwrap();
    let mut app = test_app();
    app.osc_socket = Some(sender);
    app.settings.osc_chatbox_sfx = false;
    let phrase = "🌞".repeat(145);
    app.append_text(&phrase);

    assert_eq!(app.recognized_text, phrase);
    let mut bytes = [0; 2048];
    let len = receiver.recv(&mut bytes).unwrap();
    let (_, packet) = rosc::decoder::decode_udp(&bytes[..len]).unwrap();
    let rosc::OscPacket::Message(message) = packet else {
        panic!("expected OSC message")
    };
    assert_eq!(message.addr, "/chatbox/input");
    assert_eq!(
        message.args,
        [
            rosc::OscType::String("🌞".repeat(144)),
            rosc::OscType::Bool(true),
            rosc::OscType::Bool(false),
        ]
    );
    assert_eq!(app.osc_pending_chunks.len(), 1);
    assert_eq!(app.osc_pending_chunks[0], "🌞");

    app.osc_next_send_at = Some(Instant::now());
    app.flush_pending_osc_chunks(&egui::Context::default());
    let len = receiver.recv(&mut bytes).unwrap();
    let (_, packet) = rosc::decoder::decode_udp(&bytes[..len]).unwrap();
    let rosc::OscPacket::Message(message) = packet else {
        panic!("expected OSC message")
    };
    assert_eq!(message.addr, "/chatbox/input");
    assert_eq!(
        message.args,
        [
            rosc::OscType::String("🌞".into()),
            rosc::OscType::Bool(true),
            rosc::OscType::Bool(false),
        ]
    );
    assert!(app.osc_pending_chunks.is_empty());

    app.send_osc_typing(false);
    let len = receiver.recv(&mut bytes).unwrap();
    let (_, packet) = rosc::decoder::decode_udp(&bytes[..len]).unwrap();
    let rosc::OscPacket::Message(message) = packet else {
        panic!("expected OSC message")
    };
    assert_eq!(message.addr, "/chatbox/typing");
    assert_eq!(message.args, [rosc::OscType::Bool(false)]);
}

#[test]
fn transcript_history_is_capped_and_latest_utterance_tracked() {
    let mut app = test_app();
    for i in 0..(MAX_TRANSCRIPT_ENTRIES + 5) {
        app.append_text_with_osc(&format!("line-{i}"), false);
    }
    assert_eq!(app.recognized_entries.len(), MAX_TRANSCRIPT_ENTRIES);
    assert_eq!(app.recognized_entries.front().unwrap(), "line-5");
    assert_eq!(
        app.latest_utterance(),
        format!("line-{}", MAX_TRANSCRIPT_ENTRIES + 4)
    );
    assert!(app.recognized_text.starts_with("line-5\n"));
}

#[test]
fn osc_typing_tracks_speech_and_processing_activity_and_respects_chatbox_toggle() {
    let receiver = UdpSocket::bind("127.0.0.1:0").unwrap();
    receiver
        .set_read_timeout(Some(std::time::Duration::from_millis(200)))
        .unwrap();
    let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
    sender.connect(receiver.local_addr().unwrap()).unwrap();
    let mut app = test_app();
    app.osc_socket = Some(sender);
    let (tx, rx) = std::sync::mpsc::channel();
    app.transcription_rx = Some(rx);
    app.is_listening = true;

    let mut bytes = [0; 2048];
    let mut recv_typing = || {
        let len = receiver.recv(&mut bytes).unwrap();
        let (_, packet) = rosc::decoder::decode_udp(&bytes[..len]).unwrap();
        let rosc::OscPacket::Message(msg) = packet else {
            panic!("expected OSC message");
        };
        assert_eq!(msg.addr, "/chatbox/typing");
        msg.args[0].clone()
    };

    tx.send(TranscriptionEvent::SpeechActivity(true)).unwrap();
    app.handle_transcription_events();
    assert_eq!(recv_typing(), rosc::OscType::Bool(true));

    tx.send(TranscriptionEvent::SpeechActivity(false)).unwrap();
    app.handle_transcription_events();
    assert_eq!(recv_typing(), rosc::OscType::Bool(false));

    tx.send(TranscriptionEvent::Processing).unwrap();
    app.handle_transcription_events();
    assert_eq!(recv_typing(), rosc::OscType::Bool(true));

    tx.send(TranscriptionEvent::FinalResult(String::new()))
        .unwrap();
    app.handle_transcription_events();
    assert_eq!(recv_typing(), rosc::OscType::Bool(false));

    app.settings.osc_chatbox_enabled = false;
    app.append_text("muted chatbox");
    assert!(receiver.recv(&mut bytes).is_err());
}

#[test]
fn debug_transcription_appends_without_sending_osc_and_download_cancel_resets_state() {
    let receiver = UdpSocket::bind("127.0.0.1:0").unwrap();
    receiver
        .set_read_timeout(Some(std::time::Duration::from_millis(100)))
        .unwrap();
    let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
    sender.connect(receiver.local_addr().unwrap()).unwrap();
    let mut app = test_app();
    app.osc_socket = Some(sender);

    let (dtx, drx) = std::sync::mpsc::channel();
    app.debug_rx = Some(drx);
    dtx.send(Ok("debug line".into())).unwrap();
    app.handle_debug_events();
    assert!(app.debug_rx.is_none());
    assert_eq!(app.recognized_text, "debug line");
    let mut buf = [0; 256];
    assert!(receiver.recv(&mut buf).is_err());

    let (tx, rx) = std::sync::mpsc::channel();
    app.download_rx = Some(rx);
    app.download_cancel = Some(Arc::new(AtomicBool::new(false)));
    app.downloading_variant = Some(ModelVariant::Small);
    app.cancel_download();
    assert!(
        app.download_cancel
            .as_ref()
            .unwrap()
            .load(std::sync::atomic::Ordering::Relaxed)
    );
    tx.send(DownloadEvent::Cancelled).unwrap();
    app.handle_download_events();
    assert!(app.download_rx.is_none());
    assert!(app.download_cancel.is_none());
    assert!(app.downloading_variant.is_none());
    assert_eq!(app.status_message, "Download cancelled");
}

#[test]
fn osc_error_and_disconnect_clear_receiver_and_surface_status() {
    let ctx = egui::Context::default();

    let mut app = test_app();
    app.settings.listening_mode = crate::config::ListeningMode::ToggleOsc;
    let (tx, rx) = std::sync::mpsc::channel();
    app.osc_rx = Some(rx);
    tx.send(OscEvent::Error(
        "OSC listener failed to bind 127.0.0.1:9001".into(),
    ))
    .unwrap();
    drop(tx);
    app.handle_osc_events(&ctx);
    assert!(app.osc_rx.is_none());
    assert!(app.osc_failed);
    assert!(app.status_message.contains("failed to bind"));

    let mut app = test_app();
    app.settings.listening_mode = crate::config::ListeningMode::ToggleOsc;
    let (tx, rx) = std::sync::mpsc::channel();
    app.osc_rx = Some(rx);
    drop(tx);
    app.handle_osc_events(&ctx);
    assert!(app.osc_rx.is_none());
    assert!(app.osc_failed);
    assert_eq!(app.status_message, "OSC listener disconnected");
}

#[test]
fn switching_listening_mode_stops_active_capture_and_resets_osc_failure() {
    let ctx = egui::Context::default();
    let mut app = test_app();
    app.settings.listening_mode = crate::config::ListeningMode::ToggleButton;
    let (_tx, rx) = std::sync::mpsc::channel();
    app.transcription_rx = Some(rx);
    app.is_listening = true;
    app.audio_running
        .store(true, std::sync::atomic::Ordering::Relaxed);
    app.osc_failed = true;

    app.settings.listening_mode = crate::config::ListeningMode::ToggleOsc;
    assert!(app.apply_listening_mode_transition(crate::config::ListeningMode::ToggleButton, &ctx));

    assert!(!app.is_listening);
    assert!(!app.audio_running.load(std::sync::atomic::Ordering::Relaxed));
    assert!(!app.osc_failed);
}
