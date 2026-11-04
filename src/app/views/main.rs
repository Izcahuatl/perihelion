use crate::app::{PerihelionApp, View};
use crate::config::{Language, ListeningMode};
use eframe::egui;
use std::borrow::Cow;

impl PerihelionApp {
    pub(super) fn show_main(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let lang = self.settings.language;
        let muted = egui::Color32::from_rgb(155, 158, 164);
        let accent = egui::Color32::from_rgb(112, 202, 158);
        ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);

        let processing = self.status_message == "Transcribing...";
        let finishing = !self.is_listening && self.transcription_rx.is_some();
        let (state, state_color) = if self.capture_failed {
            ("Input error", egui::Color32::from_rgb(239, 170, 115))
        } else if processing {
            ("Transcribing...", egui::Color32::from_rgb(142, 182, 241))
        } else if finishing {
            ("Finishing...", egui::Color32::from_rgb(142, 182, 241))
        } else if self.is_listening {
            ("Listening", accent)
        } else if self.engine.is_some() {
            ("Ready", muted)
        } else {
            ("No model loaded", muted)
        };

        egui::Frame::none()
            .fill(egui::Color32::from_rgb(32, 34, 37))
            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(55, 58, 62)))
            .rounding(10.0)
            .inner_margin(egui::Margin::same(14.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2((ui.available_width() - 162.0).max(160.0), 44.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_min_width((ui.available_width()).max(160.0));
                            ui.horizontal(|ui| {
                                let (dot, _) = ui.allocate_exact_size(
                                    egui::vec2(10.0, 10.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().circle_filled(dot.center(), 4.0, state_color);
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(lang.tr(state)).size(20.0).strong(),
                                    )
                                    .truncate(),
                                );
                            });
                            if let Some(model) = self.active_model {
                                ui.label(
                                    egui::RichText::new(model.label()).size(12.0).color(muted),
                                );
                            }
                        },
                    );
                    if self.engine.is_none() {
                        if ui
                            .add_sized([150.0, 44.0], egui::Button::new(lang.tr("Manage Models")))
                            .clicked()
                        {
                            self.view = View::Manage;
                        }
                    } else {
                        let manual = self.settings.listening_mode == ListeningMode::ToggleButton;
                        let label = if manual {
                            if self.is_listening {
                                "Stop listening"
                            } else {
                                "Start listening"
                            }
                        } else {
                            match self.settings.listening_mode {
                                ListeningMode::AlwaysOn => "Always On",
                                _ => "OSC (VRChat)",
                            }
                        };
                        let button =
                            egui::Button::new(egui::RichText::new(lang.tr(label)).strong())
                                .fill(if self.is_listening {
                                    egui::Color32::from_rgb(42, 80, 64)
                                } else {
                                    egui::Color32::from_rgb(62, 81, 99)
                                })
                                .min_size(egui::vec2(150.0, 44.0));
                        if ui.add_enabled(manual && !finishing, button).clicked() {
                            self.set_listening(!self.is_listening, ctx);
                        }
                    }
                });
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    let mode = self.settings.listening_mode.as_str();
                    let input_name = self
                        .active_input
                        .as_deref()
                        .or_else(|| {
                            self.available_devices
                                .get(self.selected_device)
                                .map(|d| d.label.as_str())
                        })
                        .unwrap_or(lang.tr("Unknown"));
                    let name_width = (ui.available_width() - 100.0).max(120.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(name_width, 18.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_min_width(name_width);
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(input_name).size(12.0).color(muted),
                                )
                                .truncate(),
                            )
                            .on_hover_text(input_name);
                        },
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(lang.tr(mode)).size(12.0).color(muted));
                    });
                });
                let db = 20.0 * self.input_level.max(0.000001).log10();
                let level = if self.is_listening {
                    ((db + 60.0) / 60.0).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let (meter, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 6.0),
                    egui::Sense::hover(),
                );
                ui.painter()
                    .rect_filled(meter, 3.0, egui::Color32::from_rgb(51, 55, 59));
                if level > 0.0 {
                    let filled = egui::Rect::from_min_size(
                        meter.min,
                        egui::vec2(meter.width() * level, meter.height()),
                    );
                    let color = if self.input_level > 0.8 {
                        egui::Color32::from_rgb(239, 170, 115)
                    } else {
                        accent
                    };
                    ui.painter().rect_filled(filled, 3.0, color);
                }
            });

        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(lang.tr("Transcript"))
                    .size(15.0)
                    .strong(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().button_padding = egui::vec2(12.0, 5.0);
                let has_text = !self.recognized_text.is_empty();
                if ui
                    .add_enabled(has_text, egui::Button::new(lang.tr("Clear")))
                    .clicked()
                {
                    self.clear_text();
                }
                if ui
                    .add_enabled(has_text, egui::Button::new(lang.tr("Copy")))
                    .clicked()
                {
                    self.copy_to_clipboard(&self.recognized_text);
                    self.status_message = Cow::Borrowed("Copied");
                }
            });
        });

        let transcript_height = (ui.available_height() - 66.0).max(60.0);
        egui::Frame::none()
            .fill(egui::Color32::from_rgb(23, 24, 27))
            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(48, 51, 55)))
            .rounding(8.0)
            .inner_margin(egui::Margin::same(12.0))
            .show(ui, |ui| {
                ui.set_min_height(transcript_height);
                ui.set_max_height(transcript_height);
                if self.recognized_text.is_empty() {
                    ui.add_space((transcript_height * 0.5 - 12.0).max(0.0));
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new(lang.tr("No transcript yet"))
                                .size(14.0)
                                .color(muted),
                        );
                    });
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("main_transcript")
                        .max_height(transcript_height)
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&self.recognized_text).size(16.0),
                                )
                                .wrap()
                                .selectable(true),
                            );
                        });
                }
            });

        ui.horizontal(|ui| {
            let show_status = !matches!(
                self.status_message.as_ref(),
                "Ready" | "No model loaded" | "Listening..." | "Transcribing..."
            );
            let status = if show_status {
                lang.tr(self.status_message.as_ref())
            } else {
                ""
            };
            let status_width = (ui.available_width() - 110.0).max(100.0);
            ui.allocate_ui_with_layout(
                egui::vec2(status_width, 24.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_width(status_width);
                    ui.add(
                        egui::Label::new(egui::RichText::new(status).size(12.0).color(muted))
                            .truncate(),
                    )
                    .on_hover_text(status);
                },
            );
            ui.spacing_mut().button_padding = egui::vec2(8.0, 4.0);
            let previous = self.settings.language;
            egui::ComboBox::from_id_salt("lang_toggle")
                .width(90.0)
                .selected_text(match self.settings.language {
                    Language::English => "English",
                    Language::Japanese => "日本語",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.settings.language, Language::English, "English");
                    ui.selectable_value(&mut self.settings.language, Language::Japanese, "日本語");
                });
            if self.settings.language != previous {
                self.save_config();
            }
        });
    }
}
