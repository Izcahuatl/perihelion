use super::{ModelStatus, PerihelionApp};
use crate::download::{install_model, verify_model};
use crate::engine::AsrEngine;
use crate::events::{DownloadEvent, InitEvent};
use crate::model::ModelVariant;
use eframe::egui;
use std::borrow::Cow;
use std::sync::{
    Arc,
    mpsc::{TryRecvError, channel},
};
use std::thread;

impl PerihelionApp {
    pub(super) fn model_status(&self, variant: ModelVariant) -> &ModelStatus {
        match variant {
            ModelVariant::Small => &self.model_status_small,
            ModelVariant::Large => &self.model_status_large,
        }
    }

    pub(super) fn set_model_status(&mut self, variant: ModelVariant, status: ModelStatus) {
        match variant {
            ModelVariant::Small => self.model_status_small = status,
            ModelVariant::Large => self.model_status_large = status,
        }
    }

    pub(super) fn start_download(&mut self, variant: ModelVariant) {
        if self.download_rx.is_some()
            || self.init_rx.is_some()
            || self.transcription_rx.is_some()
            || (self.active_model == Some(variant) && self.engine.is_some())
        {
            self.status_message = Cow::Borrowed(
                "Stop the model and wait for transcription to finish before repairing it.",
            );
            return;
        }
        self.set_model_status(
            variant,
            ModelStatus::Downloading {
                current_file: Arc::from("Checking model files..."),
                current_bytes: 0,
                total_bytes: 0,
            },
        );
        self.downloading_variant = Some(variant);
        let (tx, rx) = channel();
        self.download_rx = Some(rx);
        thread::spawn(move || {
            let event = match install_model(&variant.model_dir(), variant, &tx) {
                Ok(()) => DownloadEvent::AllDone,
                Err(error) => DownloadEvent::Error(error.to_string()),
            };
            let _ = tx.send(event);
        });
    }

    pub(super) fn take_startup_model(&mut self) -> Option<ModelVariant> {
        if !std::mem::take(&mut self.startup_pending) || !self.settings.auto_load_model {
            return None;
        }
        self.preferred_model
    }

    pub(super) fn handle_startup_model(&mut self, ctx: &egui::Context) {
        let Some(variant) = self.take_startup_model() else {
            return;
        };
        if !variant.files_have_expected_sizes(&variant.model_dir()) {
            self.status_message =
                Cow::Borrowed("Remembered model is unavailable. Download or repair it in Manage.");
            return;
        }
        self.start_init_engine(variant, Some(ctx));
    }

    pub(super) fn start_init_engine(&mut self, variant: ModelVariant, ctx: Option<&egui::Context>) {
        if self.init_rx.is_some() || self.download_rx.is_some() {
            return;
        }
        if let Err(error) = self.settings.qwen_hotwords() {
            self.status_message = Cow::Owned(error);
            return;
        }
        if let Some(ctx) = ctx
            && self.is_listening
        {
            self.set_listening(false, ctx);
        }
        if self.transcription_rx.is_some() {
            self.queued_model = Some(variant);
            self.status_message = Cow::Borrowed("Finishing previous transcription...");
            return;
        }
        self.queued_model = None;
        self.engine = None;
        if let Some(old) = self.active_model
            && old != variant
        {
            self.set_model_status(
                old,
                if old.files_have_expected_sizes(&old.model_dir()) {
                    ModelStatus::Ready
                } else {
                    ModelStatus::NotDownloaded
                },
            );
        }
        self.set_model_status(variant, ModelStatus::Initializing);
        self.active_model = Some(variant);
        self.status_message = Cow::Borrowed("Verifying and loading model...");
        let (tx, rx) = channel();
        self.init_rx = Some(rx);
        let settings = self.settings.clone();
        let ctx = ctx.cloned();
        thread::spawn(move || {
            let model_dir = variant.model_dir();
            let event = match verify_model(&model_dir, variant) {
                Ok(()) => match AsrEngine::new(&model_dir, &settings) {
                    Ok(engine) => InitEvent::Success(Arc::new(engine)),
                    Err(error) => InitEvent::Error(format!("Engine error: {error}")),
                },
                Err(error) => InitEvent::Error(format!(
                    "Model validation failed: {error}. Use Verify / Repair."
                )),
            };
            let _ = tx.send(event);
            if let Some(ctx) = ctx {
                ctx.request_repaint();
            }
        });
    }

    pub(super) fn handle_init_events(&mut self) {
        let Some(rx) = self.init_rx.take() else {
            return;
        };
        let event = match rx.try_recv() {
            Ok(event) => event,
            Err(TryRecvError::Empty) => {
                self.init_rx = Some(rx);
                return;
            }
            Err(TryRecvError::Disconnected) => {
                InitEvent::Error("Model loader stopped unexpectedly. Try starting it again.".into())
            }
        };
        let variant = self.active_model.unwrap_or(ModelVariant::Small);
        match event {
            InitEvent::Success(engine) => {
                self.engine = Some(engine);
                self.preferred_model = Some(variant);
                self.capture_failed = false;
                self.set_model_status(variant, ModelStatus::Ready);
                self.status_message = Cow::Borrowed("Ready");
                self.save_config();
            }
            InitEvent::Error(error) => {
                self.set_model_status(variant, ModelStatus::Error(error));
                self.status_message = Cow::Borrowed("Initialization failed");
            }
        }
    }

    pub(super) fn handle_download_events(&mut self) {
        let Some(rx) = self.download_rx.take() else {
            return;
        };
        let variant = self.downloading_variant.unwrap_or(ModelVariant::Small);
        loop {
            match rx.try_recv() {
                Ok(DownloadEvent::Checking(file)) => self.set_model_status(
                    variant,
                    ModelStatus::Downloading {
                        current_file: Arc::from(format!("Checking: {file}")),
                        current_bytes: 0,
                        total_bytes: 0,
                    },
                ),
                Ok(DownloadEvent::Progress { file, bytes, total }) => self.set_model_status(
                    variant,
                    ModelStatus::Downloading {
                        current_file: file,
                        current_bytes: bytes,
                        total_bytes: total,
                    },
                ),
                Ok(DownloadEvent::FileDone(file)) => {
                    self.status_message = Cow::Owned(format!("Verified: {file}"))
                }
                Ok(DownloadEvent::Error(error)) => {
                    self.set_model_status(variant, ModelStatus::Error(error));
                    self.downloading_variant = None;
                    self.status_message =
                        Cow::Borrowed("Download failed. Retry / Repair is available in Manage.");
                    return;
                }
                Ok(DownloadEvent::AllDone) => {
                    self.set_model_status(variant, ModelStatus::Ready);
                    self.downloading_variant = None;
                    self.status_message = Cow::Borrowed("Download complete");
                    return;
                }
                Err(TryRecvError::Empty) => {
                    self.download_rx = Some(rx);
                    return;
                }
                Err(TryRecvError::Disconnected) => {
                    self.set_model_status(
                        variant,
                        ModelStatus::Error(
                            "Download stopped unexpectedly. Retry / Repair to continue.".into(),
                        ),
                    );
                    self.downloading_variant = None;
                    return;
                }
            }
        }
    }
}
