use super::PerihelionApp;
use crate::audio::run_audio_capture;
use crate::config::ListeningMode;
use crate::events::TranscriptionEvent;
use crate::osc::run_osc_listener;
use eframe::egui;
use std::borrow::Cow;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::channel,
};
use std::thread;

impl PerihelionApp {
    pub(super) fn ensure_osc_listener(&mut self, ctx: &egui::Context) {
        if self.settings.listening_mode == ListeningMode::ToggleOsc && self.osc_rx.is_none() {
            let (tx, rx) = channel();
            self.osc_rx = Some(rx);
            let ctx_clone = ctx.clone();
            let running = Arc::new(AtomicBool::new(true));
            self.osc_running = Some(running.clone());
            thread::spawn(move || run_osc_listener(tx, ctx_clone, running));
        }
        if self.settings.listening_mode != ListeningMode::ToggleOsc {
            self.osc_rx = None;
            if let Some(running) = self.osc_running.take() {
                running.store(false, Ordering::Relaxed);
            }
        }
    }

    pub(super) fn handle_osc_events(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.osc_rx.take() else { return };
        while let Ok(on) = rx.try_recv() {
            self.set_listening(on, ctx);
        }
        self.osc_rx = Some(rx);
    }

    pub(super) fn handle_transcription_events(&mut self) {
        use std::sync::mpsc::TryRecvError;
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
                Ok(TranscriptionEvent::Processing) => {
                    if !self.capture_failed {
                        self.status_message = Cow::Borrowed("Transcribing...");
                    }
                }
                Ok(TranscriptionEvent::FinalResult(text)) => {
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
                }
                Ok(TranscriptionEvent::Error(error)) => {
                    self.audio_running.store(false, Ordering::Relaxed);
                    self.is_listening = false;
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
        self.input_level = 0.0;
        self.active_input = None;
        self.status_message = Cow::Borrowed("Starting microphone...");
        let running = self.audio_running.clone();
        let ctx_clone = ctx.clone();
        thread::spawn(move || {
            run_audio_capture(tx.clone(), engine, running, device, ctx_clone.clone());

            let _ = tx.send(TranscriptionEvent::Stopped);
            ctx_clone.request_repaint();
        });
        true
    }

    pub(super) fn stop_audio_capture(&mut self) {
        self.audio_running.store(false, Ordering::Relaxed);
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
            self.stop_audio_capture();
        }
        self.send_osc_typing(listening);
    }
}
