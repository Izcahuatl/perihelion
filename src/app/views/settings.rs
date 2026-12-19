use crate::app::PerihelionApp;
use crate::audio::devices::{get_available_devices, restore_selection};
use crate::config::{
    Language, ListeningMode, MAX_VAD_SILENCE_MS, MAX_VAD_THRESHOLD, MIN_VAD_SILENCE_MS,
    MIN_VAD_THRESHOLD,
};
use eframe::egui;
use std::borrow::Cow;

impl PerihelionApp {
    pub(super) fn show_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let lang = self.settings.language;

        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Frame::group(&ctx.style())
                .inner_margin(egui::Margin::same(12.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(lang.tr("Language:"));
                        let previous_lang = self.settings.language;
                        egui::ComboBox::from_id_salt("settings_lang_cb")
                            .width(120.0)
                            .selected_text(self.settings.language.display_name())
                            .show_ui(ui, |ui| {
                                for language in
                                    [Language::English, Language::Japanese, Language::Chinese]
                                {
                                    ui.selectable_value(
                                        &mut self.settings.language,
                                        language,
                                        language.display_name(),
                                    );
                                }
                            });
                        if self.settings.language != previous_lang {
                            self.save_config();
                        }
                    });
                    ui.add_space(4.0);
                    ui.checkbox(
                        &mut self.settings.auto_copy,
                        lang.tr("Auto-copy to clipboard"),
                    );
                    ui.add_space(4.0);
                    ui.checkbox(
                        &mut self.settings.append_mode,
                        lang.tr("Append transcriptions"),
                    );
                });

            ui.add_space(16.0);
            egui::Frame::group(&ctx.style())
                .inner_margin(egui::Margin::same(12.0))
                .show(ui, |ui| {
                    if ui
                        .checkbox(
                            &mut self.settings.auto_load_model,
                            lang.tr("Load remembered model at startup"),
                        )
                        .changed()
                    {
                        self.save_config();
                    }
                    ui.label(format!(
                        "{} {}",
                        lang.tr("Remembered model:"),
                        self.preferred_model
                            .map(|v| v.label())
                            .unwrap_or(lang.tr("none"))
                    ));
                });

            ui.add_space(16.0);
            ui.label(
                egui::RichText::new(lang.tr("Activation Mode"))
                    .size(16.0)
                    .strong(),
            );
            ui.add_space(4.0);
            egui::Frame::group(&ctx.style())
                .inner_margin(egui::Margin::same(12.0))
                .show(ui, |ui| {
                    let previous_mode = self.settings.listening_mode;
                    ui.horizontal_wrapped(|ui| {
                        ui.radio_value(
                            &mut self.settings.listening_mode,
                            ListeningMode::ToggleButton,
                            lang.tr("Toggle-Button (Manual)"),
                        );
                        ui.radio_value(
                            &mut self.settings.listening_mode,
                            ListeningMode::AlwaysOn,
                            lang.tr("Always On"),
                        );
                        ui.radio_value(
                            &mut self.settings.listening_mode,
                            ListeningMode::ToggleOsc,
                            lang.tr("OSC (VRChat)"),
                        );
                    });
                    if self.settings.listening_mode != previous_mode {
                        self.on_listening_mode_changed(previous_mode, ctx);
                    }
                });

            ui.add_space(16.0);
            ui.label(
                egui::RichText::new(lang.tr("Microphone"))
                    .size(16.0)
                    .strong(),
            );
            ui.add_space(4.0);
            egui::Frame::group(&ctx.style())
                .inner_margin(egui::Margin::same(12.0))
                .show(ui, |ui| {
                    let previous_selection = self
                        .available_devices
                        .get(self.selected_device)
                        .and_then(|d| d.id.clone());
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("device_cb")
                            .selected_text(
                                self.available_devices
                                    .get(self.selected_device)
                                    .map(|d| d.label.as_str())
                                    .unwrap_or(lang.tr("Unknown")),
                            )
                            .width(260.0)
                            .show_ui(ui, |ui| {
                                for (i, name) in self.available_devices.iter().enumerate() {
                                    ui.selectable_value(
                                        &mut self.selected_device,
                                        i,
                                        name.label.as_str(),
                                    );
                                }
                            });

                        if ui.button(lang.tr("Refresh")).clicked() {
                            let saved = self
                                .available_devices
                                .get(self.selected_device)
                                .and_then(|d| d.id.clone())
                                .unwrap_or_default();
                            self.available_devices = get_available_devices();
                            self.selected_device =
                                restore_selection(&mut self.available_devices, &saved);
                            self.status_message = Cow::Borrowed("Devices refreshed");
                        }
                    });
                    let new_selection = self
                        .available_devices
                        .get(self.selected_device)
                        .and_then(|d| d.id.clone());
                    if previous_selection != new_selection {
                        self.set_listening(false, ctx);
                        self.capture_failed = false;
                        self.save_config();
                    }
                });

            ui.add_space(16.0);
            ui.label(
                egui::RichText::new(lang.tr("Voice Detection"))
                    .size(16.0)
                    .strong(),
            );
            ui.add_space(4.0);
            egui::Frame::group(&ctx.style())
                .inner_margin(egui::Margin::same(12.0))
                .show(ui, |ui| {
                    let threshold_resp = ui.horizontal(|ui| {
                        ui.label(lang.tr("Sensitivity Threshold:"));
                        ui.add(
                            egui::Slider::new(
                                &mut self.settings.vad_threshold,
                                MIN_VAD_THRESHOLD..=MAX_VAD_THRESHOLD,
                            )
                            .logarithmic(true)
                            .max_decimals(4),
                        )
                    });
                    if threshold_resp.inner.changed() {
                        self.vad_config
                            .update(self.settings.vad_threshold, self.settings.vad_silence_ms);
                    }
                    if threshold_resp.inner.drag_stopped() {
                        self.save_config();
                    }

                    ui.add_space(4.0);
                    let silence_resp = ui.horizontal(|ui| {
                        ui.label(lang.tr("Pause Duration (ms):"));
                        ui.add(egui::Slider::new(
                            &mut self.settings.vad_silence_ms,
                            MIN_VAD_SILENCE_MS..=MAX_VAD_SILENCE_MS,
                        ))
                    });
                    if silence_resp.inner.changed() {
                        self.vad_config
                            .update(self.settings.vad_threshold, self.settings.vad_silence_ms);
                    }
                    if silence_resp.inner.drag_stopped() {
                        self.save_config();
                    }
                });

            ui.add_space(16.0);
            ui.label(
                egui::RichText::new(lang.tr("VRChat OSC"))
                    .size(16.0)
                    .strong(),
            );
            ui.add_space(4.0);
            egui::Frame::group(&ctx.style())
                .inner_margin(egui::Margin::same(12.0))
                .show(ui, |ui| {
                    if ui
                        .checkbox(
                            &mut self.settings.osc_chatbox_enabled,
                            lang.tr("Send to VRChat Chatbox"),
                        )
                        .changed()
                    {
                        if !self.settings.osc_chatbox_enabled {
                            self.osc_pending_chunks.clear();
                            self.osc_next_send_at = None;
                            self.send_osc_typing(false);
                        }
                        self.save_config();
                    }
                    ui.add_space(4.0);
                    if ui
                        .add_enabled(
                            self.settings.osc_chatbox_enabled,
                            egui::Checkbox::new(
                                &mut self.settings.osc_chatbox_sfx,
                                lang.tr("Play Chatbox SFX"),
                            ),
                        )
                        .changed()
                    {
                        self.save_config();
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(lang.tr("Send Port:"));
                        let send_resp = ui.add(
                            egui::DragValue::new(&mut self.settings.osc_send_port)
                                .speed(1)
                                .range(1..=65535),
                        );
                        if send_resp.changed() {
                            self.rebind_osc_send_socket();
                            self.save_config();
                        }
                        ui.add_space(16.0);
                        ui.label(lang.tr("Receive Port:"));
                        let recv_resp = ui.add(
                            egui::DragValue::new(&mut self.settings.osc_receive_port)
                                .speed(1)
                                .range(1..=65535),
                        );
                        if recv_resp.changed() {
                            self.restart_osc_listener(ctx);
                            self.save_config();
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(lang.tr("Parameter Path:"));
                        let path_resp = ui.add(
                            egui::TextEdit::singleline(&mut self.settings.osc_param_path)
                                .desired_width(ui.available_width()),
                        );
                        if path_resp.lost_focus() {
                            self.settings.sanitize();
                            self.restart_osc_listener(ctx);
                            self.save_config();
                        }
                    });
                });

            ui.add_space(20.0);
            ui.heading(
                egui::RichText::new(lang.tr("AI Preferences"))
                    .size(18.0)
                    .strong(),
            );
            ui.add_space(8.0);

            egui::Frame::group(&ctx.style())
                .inner_margin(egui::Margin::same(12.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(lang.tr("CPU Threads:"));
                        ui.add(
                            egui::DragValue::new(&mut self.settings.num_threads)
                                .speed(1)
                                .range(1..=16),
                        );
                    });
                });

            ui.add_space(16.0);
            ui.label(
                egui::RichText::new(lang.tr("Custom Dictionary"))
                    .size(16.0)
                    .strong(),
            );
            ui.add(
                egui::Label::new(
                    egui::RichText::new(
                        lang.tr("One term per line / 32 terms / 256 characters max"),
                    )
                    .color(egui::Color32::GRAY),
                )
                .wrap(),
            );
            ui.add_space(4.0);
            ui.add(
                egui::TextEdit::multiline(&mut self.settings.hotwords)
                    .desired_rows(4)
                    .desired_width(ui.available_width())
                    .font(egui::TextStyle::Monospace),
            );
            if let Err(error) = self.settings.qwen_hotwords() {
                ui.colored_label(egui::Color32::RED, error);
            }
            ui.add_space(16.0);
            if ui
                .button(egui::RichText::new(lang.tr("Apply Settings & Reload")).size(16.0))
                .clicked()
            {
                if let Err(error) = self.settings.qwen_hotwords() {
                    self.status_message = Cow::Owned(error);
                    return;
                }
                self.save_config();
                if let Some(variant) = self.active_model {
                    self.start_init_engine(variant, Some(ctx));
                }
            }
        });
    }
}
