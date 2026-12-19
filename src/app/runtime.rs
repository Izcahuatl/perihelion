use super::PerihelionApp;
use crate::audio::run_audio_capture;
use crate::config::ListeningMode;
use crate::events::TranscriptionEvent;
use crate::osc::{OscEvent, run_osc_listener_on};
use crate::text::clean_transcription;
use eframe::egui;
use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{TryRecvError, channel},
};
use std::thread;

impl PerihelionApp {
    pub(super) fn stop_osc_listener(&mut self) {
        self.osc_rx = None;
        if let Some(running) = self.osc_running.take() {
            running.store(false, Ordering::Relaxed);
        }
        if let Some(handle) = self.osc_thread.take() {
            let _ = handle.join();
        }
    }

    pub(super) fn rebind_osc_send_socket(&mut self) {
        self.osc_socket = super::bind_osc_send_socket(self.settings.osc_send_port);
    }

    pub(super) fn restart_osc_listener(&mut self, ctx: &egui::Context) {
        self.stop_osc_listener();
        self.osc_failed = false;
        self.ensure_osc_listener(ctx);
    }

    pub(super) fn apply_listening_mode_transition(
        &mut self,
        previous: ListeningMode,
        ctx: &egui::Context,
    ) -> bool {
        if self.settings.listening_mode == previous {
            return false;
        }
        self.set_listening(false, ctx);
        self.osc_failed = false;
        if self.settings.listening_mode != ListeningMode::ToggleOsc {
            self.stop_osc_listener();
        }
        true
    }

    pub(super) fn on_listening_mode_changed(
        &mut self,
        previous: ListeningMode,
        ctx: &egui::Context,
    ) {
        if self.apply_listening_mode_transition(previous, ctx) {
            self.save_config();
        }
    }

    pub(super) fn ensure_osc_listener(&mut self, ctx: &egui::Context) {
        if self.settings.listening_mode == ListeningMode::ToggleOsc {
            if self.osc_rx.is_none() && !self.osc_failed {
                // Stop and join any prior listener before rebinding to avoid AddrInUse races.
                self.stop_osc_listener();
                let (tx, rx) = channel();
                self.osc_rx = Some(rx);
                let ctx_clone = ctx.clone();
                let running = Arc::new(AtomicBool::new(true));
                self.osc_running = Some(running.clone());
                let bind_addr = format!("127.0.0.1:{}", self.settings.osc_receive_port);
                let param_path = self.settings.osc_param_path.clone();
                self.osc_thread = Some(thread::spawn(move || {
                    run_osc_listener_on(&bind_addr, &param_path, tx, ctx_clone, running);
                }));
            }
        } else {
            self.stop_osc_listener();
            self.osc_failed = false;
        }
    }

    pub(super) fn handle_osc_events(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.osc_rx.take() else { return };
        loop {
            match rx.try_recv() {
                Ok(OscEvent::Listening(on)) => {
                    self.set_listening(on, ctx);
                }
                Ok(OscEvent::Error(error)) => {
                    drop(rx);
                    self.stop_osc_listener();
                    self.osc_failed = true;
                    self.status_message = Cow::Owned(error);
                    return;
                }
                Err(TryRecvError::Empty) => {
                    self.osc_rx = Some(rx);
                    return;
                }
                Err(TryRecvError::Disconnected) => {
                    drop(rx);
                    self.stop_osc_listener();
                    self.osc_failed = true;
                    self.status_message = Cow::Borrowed("OSC listener disconnected");
                    return;
                }
            }
        }
    }

    pub(super) fn start_debug_transcription(&mut self, path: PathBuf, ctx: &egui::Context) {
        if self.debug_rx.is_some() {
            return;
        }
        let Some(engine) = self.engine.clone() else {
            self.status_message = Cow::Borrowed("Model not ready");
            return;
        };
        let (tx, rx) = channel();
        self.debug_rx = Some(rx);
        self.status_message = Cow::Borrowed("Transcribing...");
        let ctx_clone = ctx.clone();
        thread::spawn(move || {
            let result = engine
                .transcribe_file(&path)
                .map(|text| clean_transcription(&text))
                .map_err(|e| e.to_string());
            let _ = tx.send(result);
            ctx_clone.request_repaint();
        });
    }

    pub(super) fn handle_debug_events(&mut self) {
        let Some(rx) = self.debug_rx.take() else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(text)) => {
                if text.is_empty() {
                    self.status_message = Cow::Borrowed("Ready");
                } else {
                    self.append_text_with_osc(&text, false);
                    if !self.settings.auto_copy {
                        self.status_message = Cow::Borrowed("Ready");
                    }
                }
            }
            Ok(Err(error)) => {
                self.status_message = Cow::Owned(format!("Error: {error}"));
            }
            Err(TryRecvError::Empty) => {
                self.debug_rx = Some(rx);
            }
            Err(TryRecvError::Disconnected) => {
                self.status_message = Cow::Borrowed("Error: debug transcription stopped");
            }
        }
    }

    pub(super) fn handle_transcription_events(&mut self) {
        let Some(rx) = self.transcription_rx.take() else {
            return;
        };
        loop {
            match rx.try_recv() {
                Ok(TranscriptionEvent::Started(device)) => {
                    if self.is_listening {
                        self.active_input = Some(device);
                        self.status_message = Cow::Borrowed("Listening...");
                    }
                }
                Ok(TranscriptionEvent::InputLevel(level)) => {
                    if self.is_listening {
                        self.input_level = level;
                    }
                }
                Ok(TranscriptionEvent::SpeechActivity(speaking)) => {
                    self.is_speech_active = speaking && self.is_listening;
                    self.update_osc_typing_state();
                }
                Ok(TranscriptionEvent::Processing) => {
                    self.is_processing = true;
                    if !self.capture_failed {
                        self.status_message = Cow::Borrowed("Transcribing...");
                    }
                    self.update_osc_typing_state();
                }
                Ok(TranscriptionEvent::FinalResult(text)) => {
                    self.is_processing = false;
                    let failure = self.capture_failed.then(|| self.status_message.clone());
                    if !text.is_empty() {
                        self.append_text(&text);
                    }
                    if let Some(failure) = failure {
                        self.status_message = failure;
                    } else if text.is_empty() {
                        self.status_message = Cow::Borrowed(if self.is_listening {
                            "No speech recognized. Listening..."
                        } else {
                            "Ready"
                        });
                    } else if self.is_listening && !self.settings.auto_copy {
                        self.status_message = Cow::Borrowed("Listening...");
                    }
                    self.update_osc_typing_state();
                }
                Ok(TranscriptionEvent::Warning(warning)) => {
                    if !self.capture_failed {
                        self.status_message = Cow::Owned(warning);
                    }
                }
                Ok(TranscriptionEvent::Error(error)) => {
                    self.audio_running.store(false, Ordering::Relaxed);
                    self.is_listening = false;
                    self.is_speech_active = false;
                    self.is_processing = false;
                    self.input_level = 0.0;
                    self.capture_failed = true;
                    self.send_osc_typing(false);
                    self.status_message =
                        Cow::Owned(format!("Microphone / transcription error: {error}"));
                }
                Ok(TranscriptionEvent::Stopped) | Err(TryRecvError::Disconnected) => {
                    let unexpected = self.is_listening && !self.capture_failed;
                    self.audio_running.store(false, Ordering::Relaxed);
                    self.is_listening = false;
                    self.is_speech_active = false;
                    self.is_processing = false;
                    self.input_level = 0.0;
                    self.active_input = None;
                    self.send_osc_typing(false);
                    if unexpected {
                        self.capture_failed = true;
                        self.status_message = Cow::Borrowed(
                            "Microphone capture stopped unexpectedly. Try starting again.",
                        );
                    } else if !self.capture_failed {
                        self.status_message = Cow::Borrowed("Ready");
                    }
                    return;
                }
                Err(TryRecvError::Empty) => {
                    self.transcription_rx = Some(rx);
                    return;
                }
            }
        }
    }

    pub(super) fn start_audio_capture(&mut self, ctx: &egui::Context) -> bool {
        if self.transcription_rx.is_some() {
            self.status_message = Cow::Borrowed("Finishing previous transcription...");
            return false;
        }
        let Some(engine) = self.engine.clone() else {
            self.status_message = Cow::Borrowed("Engine not ready");
            return false;
        };
        let Some(device) = self.available_devices.get(self.selected_device).cloned() else {
            self.status_message = Cow::Borrowed("Select a microphone first");
            return false;
        };
        let (tx, rx) = channel();
        self.transcription_rx = Some(rx);
        self.audio_running = Arc::new(AtomicBool::new(true));
        self.capture_failed = false;
        self.is_speech_active = false;
        self.is_processing = false;
        self.input_level = 0.0;
        self.active_input = None;
        self.status_message = Cow::Borrowed("Starting microphone...");
        let running = self.audio_running.clone();
        let vad_config = self.vad_config.clone();
        let ctx_clone = ctx.clone();
        thread::spawn(move || {
            run_audio_capture(
                tx.clone(),
                engine,
                running,
                vad_config,
                device,
                ctx_clone.clone(),
            );

            let _ = tx.send(TranscriptionEvent::Stopped);
            ctx_clone.request_repaint();
        });
        true
    }

    pub(super) fn stop_audio_capture(&mut self) {
        self.audio_running.store(false, Ordering::Relaxed);
        self.is_speech_active = false;
        self.input_level = 0.0;
        if self.transcription_rx.is_some() && !self.capture_failed {
            self.status_message = Cow::Borrowed("Finishing previous transcription...");
        }
    }

    pub(super) fn sync_listening_state(&mut self, ctx: &egui::Context) {
        if self.settings.listening_mode == ListeningMode::AlwaysOn
            && !self.is_listening
            && self.engine.is_some()
            && self.transcription_rx.is_none()
            && !self.capture_failed
        {
            self.set_listening(true, ctx);
        }
    }

    pub(super) fn set_listening(&mut self, listening: bool, ctx: &egui::Context) {
        if self.is_listening == listening {
            return;
        }
        if listening {
            if !self.start_audio_capture(ctx) {
                return;
            }
            self.is_listening = true;
        } else {
            self.is_listening = false;
            self.is_speech_active = false;
            self.stop_audio_capture();
            self.update_osc_typing_state();
        }
    }
}
