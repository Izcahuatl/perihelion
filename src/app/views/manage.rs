use crate::app::{ModelStatus, PerihelionApp};
use crate::model::ModelVariant;
use eframe::egui;
use std::borrow::Cow;

impl PerihelionApp {
    pub(super) fn show_manage(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let lang = self.settings.language;

        egui::ScrollArea::vertical().show(ui, |ui| {
            for variant in &[ModelVariant::Small, ModelVariant::Large] {
                let variant = *variant;
                let is_active = self.active_model == Some(variant) && self.engine.is_some();
                let status = self.model_status(variant).clone();

                egui::Frame::group(&ctx.style())
                    .inner_margin(egui::Margin::same(12.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.strong(egui::RichText::new(variant.label()).size(16.0));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if is_active {
                                        ui.colored_label(egui::Color32::GREEN, lang.tr("Running"));
                                    } else {
                                        match &status {
                                            ModelStatus::Ready => {
                                                ui.colored_label(
                                                    egui::Color32::from_rgb(180, 180, 180),
                                                    lang.tr("Downloaded"),
                                                );
                                            }
                                            ModelStatus::NotDownloaded => {
                                                ui.colored_label(
                                                    egui::Color32::YELLOW,
                                                    lang.tr("Not downloaded"),
                                                );
                                            }
                                            ModelStatus::Downloading { .. } => {
                                                ui.add_sized([12.0, 12.0], egui::Spinner::new());
                                                ui.label(lang.tr("Downloading..."));
                                            }
                                            ModelStatus::Initializing => {
                                                ui.add_sized([12.0, 12.0], egui::Spinner::new());
                                                ui.label(lang.tr("Starting..."));
                                            }
                                            ModelStatus::Error(_) => {
                                                ui.colored_label(
                                                    egui::Color32::RED,
                                                    lang.tr("Error"),
                                                );
                                            }
                                        }
                                    }
                                },
                            );
                        });

                        if variant == ModelVariant::Large
                            && let Some(ram) = self.total_ram_gb
                            && ram < 15.8
                        {
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.colored_label(
                                    egui::Color32::from_rgb(255, 180, 50),
                                    format!(
                                        "{}{}{}",
                                        lang.tr("Your system has "),
                                        ram,
                                        lang.tr(" GB RAM. The model may crash or run very slowly.")
                                    ),
                                );
                            });
                        }

                        if let ModelStatus::Downloading {
                            current_file,
                            file_index,
                            file_count,
                            current_bytes,
                            total_bytes,
                            overall_bytes,
                            overall_total,
                            bytes_per_sec,
                        } = &status
                        {
                            ui.add_space(4.0);
                            let overall_progress = if *overall_total > 0 {
                                (*overall_bytes as f32 / *overall_total as f32).clamp(0.0, 1.0)
                            } else if *total_bytes > 0 {
                                (*current_bytes as f32 / *total_bytes as f32).clamp(0.0, 1.0)
                            } else {
                                0.0
                            };
                            let text = if *total_bytes > 0 {
                                let speed_mb = *bytes_per_sec / 1_000_000.0;
                                format!(
                                    "{}/{}  {}  {} / {} MB  ({:.1} MB/s)",
                                    file_index,
                                    file_count,
                                    current_file,
                                    current_bytes / 1_000_000,
                                    total_bytes / 1_000_000,
                                    speed_mb
                                )
                            } else if *file_index > 0 {
                                format!("{file_index}/{file_count}  {current_file}")
                            } else {
                                current_file.to_string()
                            };
                            ui.add_sized(
                                [ui.available_width(), 16.0],
                                egui::ProgressBar::new(overall_progress).text(text),
                            );
                        }

                        if let ModelStatus::Error(e) = &status {
                            ui.add_space(4.0);
                            ui.colored_label(egui::Color32::RED, e.as_str());
                        }

                        ui.add_space(8.0);
                        ui.horizontal(|ui| match &status {
                            ModelStatus::Downloading { .. }
                                if ui.button(lang.tr("Cancel")).clicked() =>
                            {
                                self.cancel_download();
                            }
                            ModelStatus::NotDownloaded | ModelStatus::Error(_) => {
                                let already_downloading = self.download_rx.is_some()
                                    || self.init_rx.is_some()
                                    || self.transcription_rx.is_some();
                                let btn = ui.add_enabled(
                                    !already_downloading,
                                    egui::Button::new(lang.tr(
                                        if matches!(status, ModelStatus::Error(_)) {
                                            "Retry / Repair"
                                        } else {
                                            "Download"
                                        },
                                    )),
                                );
                                if btn.clicked() {
                                    self.start_download(variant, ctx);
                                }
                                if matches!(status, ModelStatus::Error(_)) {
                                    ui.add_space(8.0);
                                    let confirming = self.confirm_delete_model == Some(variant);
                                    let delete_label = if confirming {
                                        lang.tr("Confirm Delete?")
                                    } else {
                                        lang.tr("Delete")
                                    };
                                    if ui
                                        .add_enabled(
                                            !already_downloading,
                                            egui::Button::new(
                                                egui::RichText::new(delete_label)
                                                    .color(egui::Color32::from_rgb(200, 80, 80)),
                                            ),
                                        )
                                        .clicked()
                                    {
                                        if confirming {
                                            self.confirm_delete_model = None;
                                            if is_active {
                                                if self.is_listening {
                                                    self.set_listening(false, ctx);
                                                }
                                                self.engine = None;
                                                self.active_model = None;
                                            }
                                            match std::fs::remove_dir_all(variant.model_dir()) {
                                                Ok(()) => {
                                                    self.set_model_status(
                                                        variant,
                                                        ModelStatus::NotDownloaded,
                                                    );
                                                    self.status_message =
                                                        Cow::Borrowed("Model deleted");
                                                }
                                                Err(error)
                                                    if error.kind()
                                                        == std::io::ErrorKind::NotFound =>
                                                {
                                                    self.set_model_status(
                                                        variant,
                                                        ModelStatus::NotDownloaded,
                                                    );
                                                    self.status_message =
                                                        Cow::Borrowed("Model deleted");
                                                }
                                                Err(error) => {
                                                    self.status_message = Cow::Owned(format!(
                                                        "Could not delete model: {error}"
                                                    ))
                                                }
                                            }
                                        } else {
                                            self.confirm_delete_model = Some(variant);
                                        }
                                    }
                                }
                            }
                            ModelStatus::Ready => {
                                if is_active {
                                    if ui.button(lang.tr("Stop")).clicked() {
                                        if self.is_listening {
                                            self.set_listening(false, ctx);
                                        }
                                        self.engine = None;
                                        self.active_model = None;
                                        self.status_message = Cow::Borrowed("Model stopped");
                                    }
                                } else {
                                    let initializing_any = self.init_rx.is_some();
                                    let btn = ui.add_enabled(
                                        !initializing_any,
                                        egui::Button::new(lang.tr("Start")),
                                    );
                                    if btn.clicked() {
                                        self.start_init_engine(variant, Some(ctx));
                                    }
                                }

                                ui.add_space(8.0);
                                let can_repair = !is_active
                                    && self.download_rx.is_none()
                                    && self.init_rx.is_none()
                                    && self.transcription_rx.is_none();
                                if ui
                                    .add_enabled(
                                        can_repair,
                                        egui::Button::new(lang.tr("Verify / Repair")),
                                    )
                                    .clicked()
                                {
                                    self.start_download(variant, ctx);
                                }
                                ui.add_space(8.0);
                                let confirming = self.confirm_delete_model == Some(variant);
                                let delete_label = if confirming {
                                    lang.tr("Confirm Delete?")
                                } else {
                                    lang.tr("Delete")
                                };
                                if ui
                                    .add_enabled(
                                        self.transcription_rx.is_none()
                                            && self.download_rx.is_none()
                                            && self.init_rx.is_none(),
                                        egui::Button::new(
                                            egui::RichText::new(delete_label)
                                                .color(egui::Color32::from_rgb(200, 80, 80)),
                                        ),
                                    )
                                    .clicked()
                                {
                                    if confirming {
                                        self.confirm_delete_model = None;
                                        if is_active {
                                            if self.is_listening {
                                                self.set_listening(false, ctx);
                                            }
                                            self.engine = None;
                                            self.active_model = None;
                                        }
                                        match std::fs::remove_dir_all(variant.model_dir()) {
                                            Ok(()) => {
                                                self.set_model_status(
                                                    variant,
                                                    ModelStatus::NotDownloaded,
                                                );
                                                self.status_message =
                                                    Cow::Borrowed("Model deleted");
                                            }
                                            Err(error) => {
                                                self.status_message = Cow::Owned(format!(
                                                    "Could not delete model: {error}"
                                                ))
                                            }
                                        }
                                    } else {
                                        self.confirm_delete_model = Some(variant);
                                    }
                                }
                            }
                            _ => {}
                        });
                    });
                ui.add_space(8.0);
            }
        });
    }
}
