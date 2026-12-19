mod models;
mod output;
mod runtime;
mod views;

#[cfg(test)]
mod tests;

use eframe::egui;
use std::borrow::Cow;
use std::collections::VecDeque;
use std::net::UdpSocket;
use std::sync::{Arc, atomic::AtomicBool, mpsc::Receiver};
use std::time::Instant;

use crate::audio::VadConfig;
use crate::audio::devices::{InputDevice, get_available_devices, restore_selection};
use crate::config::{AppConfig, Settings};
use crate::engine::AsrEngine;
use crate::events::{DownloadEvent, InitEvent, TranscriptionEvent};
use crate::hardware::get_total_ram_gb;
use crate::model::ModelVariant;
use crate::osc::OscEvent;

pub(super) const MAX_TRANSCRIPT_ENTRIES: usize = 200;

#[derive(Debug, Clone)]
pub enum ModelStatus {
    NotDownloaded,
    Downloading {
        current_file: Arc<str>,
        file_index: usize,
        file_count: usize,
        current_bytes: u64,
        total_bytes: u64,
        overall_bytes: u64,
        overall_total: u64,
        bytes_per_sec: f64,
    },
    Initializing,
    Ready,
    Error(String),
}

impl PartialEq for ModelStatus {
    fn eq(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}
impl Eq for ModelStatus {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Main,
    Manage,
    Settings,
    Debug,
}

pub struct PerihelionApp {
    view: View,
    model_status_small: ModelStatus,
    model_status_large: ModelStatus,
    active_model: Option<ModelVariant>,
    preferred_model: Option<ModelVariant>,
    startup_pending: bool,
    queued_model: Option<ModelVariant>,
    download_rx: Option<Receiver<DownloadEvent>>,
    download_cancel: Option<Arc<AtomicBool>>,
    downloading_variant: Option<ModelVariant>,
    init_rx: Option<Receiver<InitEvent>>,
    debug_rx: Option<Receiver<Result<String, String>>>,
    osc_rx: Option<Receiver<OscEvent>>,
    transcription_rx: Option<Receiver<TranscriptionEvent>>,
    recognized_entries: VecDeque<String>,
    recognized_text: String,
    clipboard: Option<arboard::Clipboard>,
    is_listening: bool,
    is_speech_active: bool,
    is_processing: bool,
    osc_typing_sent: bool,
    osc_pending_chunks: VecDeque<String>,
    osc_next_send_at: Option<Instant>,
    input_level: f32,
    active_input: Option<String>,
    capture_failed: bool,
    osc_failed: bool,
    status_message: Cow<'static, str>,
    settings: Settings,
    vad_config: Arc<VadConfig>,
    test_file_path: String,
    engine: Option<Arc<AsrEngine>>,
    audio_running: Arc<AtomicBool>,
    osc_running: Option<Arc<AtomicBool>>,
    osc_thread: Option<std::thread::JoinHandle<()>>,
    osc_socket: Option<UdpSocket>,
    available_devices: Vec<InputDevice>,
    selected_device: usize,
    total_ram_gb: Option<f64>,
    confirm_delete_model: Option<ModelVariant>,
    confirm_reset_config: bool,
    window_level_applied: bool,
}

pub(super) fn bind_osc_send_socket(port: u16) -> Option<UdpSocket> {
    UdpSocket::bind("127.0.0.1:0")
        .ok()
        .and_then(|s| s.connect(("127.0.0.1", port)).ok().map(|_| s))
}

impl PerihelionApp {
    fn save_config(&mut self) {
        self.settings.sanitize();
        self.vad_config
            .update(self.settings.vad_threshold, self.settings.vad_silence_ms);
        let config = AppConfig {
            settings: self.settings.clone(),
            selected_device: self.selected_device,
            preferred_model: self.preferred_model,
            selected_device_id: self
                .available_devices
                .get(self.selected_device)
                .and_then(|d| d.id.clone())
                .unwrap_or_default(),
        };
        if let Err(error) = config.save() {
            self.status_message = Cow::Owned(format!("Could not save settings: {error}"));
        }
    }

    fn apply_window_level(&self, ctx: &egui::Context) {
        let level = if self.settings.always_on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
    }

    fn set_view(&mut self, view: View) {
        if self.view != view {
            self.view = view;
            self.confirm_delete_model = None;
            self.confirm_reset_config = false;
        }
    }
}

impl Default for PerihelionApp {
    fn default() -> Self {
        let small_exists =
            ModelVariant::Small.files_have_expected_sizes(&ModelVariant::Small.model_dir());
        let large_exists =
            ModelVariant::Large.files_have_expected_sizes(&ModelVariant::Large.model_dir());
        let mut available_devices = get_available_devices();

        let (mut settings, saved_device_id, preferred_model) = match AppConfig::load() {
            Some(c) => (c.settings, c.selected_device_id, c.preferred_model),
            None => (Settings::default(), String::new(), None),
        };
        settings.sanitize();

        let osc_socket = bind_osc_send_socket(settings.osc_send_port);
        let vad_config = Arc::new(VadConfig::new(
            settings.vad_threshold,
            settings.vad_silence_ms,
        ));
        let selected_device = restore_selection(&mut available_devices, &saved_device_id);

        Self {
            view: View::default(),
            model_status_small: if small_exists {
                ModelStatus::Ready
            } else {
                ModelStatus::NotDownloaded
            },
            model_status_large: if large_exists {
                ModelStatus::Ready
            } else {
                ModelStatus::NotDownloaded
            },
            active_model: None,
            preferred_model,
            startup_pending: true,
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
            settings,
            vad_config,
            test_file_path: String::new(),
            engine: None,
            audio_running: Arc::new(AtomicBool::new(false)),
            osc_running: None,
            osc_thread: None,
            osc_socket,
            available_devices,
            selected_device,
            total_ram_gb: get_total_ram_gb(),
            confirm_delete_model: None,
            confirm_reset_config: false,
            window_level_applied: false,
        }
    }
}

impl eframe::App for PerihelionApp {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.audio_running
            .store(false, std::sync::atomic::Ordering::Relaxed);
        if let Some(cancel) = &self.download_cancel {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.stop_osc_listener();
        self.send_osc_typing(false);
        self.save_config();
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.window_level_applied {
            self.apply_window_level(ctx);
            self.window_level_applied = true;
        }
        self.handle_startup_model(ctx);
        self.handle_download_events();
        self.handle_init_events();
        self.handle_debug_events();
        self.handle_transcription_events();
        if self.transcription_rx.is_none()
            && let Some(variant) = self.queued_model.take()
        {
            self.start_init_engine(variant, Some(ctx));
        }
        self.ensure_osc_listener(ctx);
        self.handle_osc_events(ctx);
        self.flush_pending_osc_chunks(ctx);
        self.sync_listening_state(ctx);

        let any_busy = matches!(
            self.model_status_small,
            ModelStatus::Downloading { .. } | ModelStatus::Initializing
        ) || matches!(
            self.model_status_large,
            ModelStatus::Downloading { .. } | ModelStatus::Initializing
        ) || self.debug_rx.is_some();
        if any_busy || self.is_listening || self.transcription_rx.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }

        self.render(ctx);
    }
}
